// SPDX-License-Identifier: GPL-3.0-only
//! Lightweight pure-stdlib stdio `QBI` (Queen's Blood Interface) external bot client.
//!
//! Security & fairness invariants:
//! - Only transmits strictly sanitized `&BotView` JSON via `position botview <json>` (never leaks
//!   opponent hidden hand, deck order, or match seed).
//! - Validates every `bestmove` returned by the external process against the legal move set.
//! - Uses a dedicated stdout reader thread + `mpsc::Receiver::recv_timeout` so a stalled/buggy
//!   external process NEVER hangs the TUI main loop.
//! - Gracefully sends `quit` and reaps/kills the child process on disconnect or `Drop` (no zombies).

use qbt_ai::{BotAction, BotDifficulty, BotStrategy};
use qbt_core::{BotView, COLS, Move, ROWS};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

const DEFAULT_HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(3);
const DEFAULT_MOVE_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_PROTOCOL_LINES_PER_STEP: usize = 256;

/// Error returned when spawning, talking to, or validating an external QBI engine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QbiClientError {
    InvalidCommand(String),
    SpawnFailed(String),
    IoError(String),
    Timeout(&'static str),
    ProtocolError(String),
    EngineError(String),
    IllegalMove(String),
}

impl std::fmt::Display for QbiClientError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidCommand(m) => write!(f, "invalid command: {m}"),
            Self::SpawnFailed(m) => write!(f, "spawn failed: {m}"),
            Self::IoError(m) => write!(f, "stdio error: {m}"),
            Self::Timeout(stage) => write!(f, "timed out during {stage}"),
            Self::ProtocolError(m) => write!(f, "protocol error: {m}"),
            Self::EngineError(m) => write!(f, "engine error: {m}"),
            Self::IllegalMove(m) => write!(f, "illegal move: {m}"),
        }
    }
}

/// Handshake metadata reported by a QBI engine via `id name ...` / `id protocol ...`.
#[cfg(test)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QbiHandshakeInfo {
    pub name: String,
    pub protocol: Option<String>,
}

/// Split a shell-like command line string into `(program, args)` supporting `'...'` and `"..."` quotes.
/// Backslashes on Windows paths (e.g. `C:\dir\qbt-engine.exe`) are preserved verbatim unless escaping a quote.
pub fn parse_command_line(raw: &str) -> Result<(String, Vec<String>), QbiClientError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(QbiClientError::InvalidCommand(
            "empty --engine-p2 command".into(),
        ));
    }

    let mut tokens: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut in_token = false;
    let mut quote: Option<char> = None;
    let mut chars = trimmed.chars().peekable();

    while let Some(ch) = chars.next() {
        match quote {
            Some(q) => {
                if ch == q {
                    quote = None;
                } else if ch == '\\' && q == '"' && matches!(chars.peek(), Some('"') | Some('\\')) {
                    if let Some(escaped) = chars.next() {
                        cur.push(escaped);
                    }
                } else {
                    cur.push(ch);
                }
            }
            None => match ch {
                '\'' | '"' => {
                    quote = Some(ch);
                    in_token = true;
                }
                c if c.is_whitespace() => {
                    if in_token {
                        tokens.push(std::mem::take(&mut cur));
                        in_token = false;
                    }
                }
                c => {
                    cur.push(c);
                    in_token = true;
                }
            },
        }
    }

    if quote.is_some() {
        return Err(QbiClientError::InvalidCommand(
            "unterminated quote in command".into(),
        ));
    }
    if in_token {
        tokens.push(cur);
    }
    if tokens.is_empty() {
        return Err(QbiClientError::InvalidCommand(
            "empty --engine-p2 command".into(),
        ));
    }

    let program = tokens.remove(0);
    Ok((program, tokens))
}

/// Auto-detect a sibling or workspace-built `qbt-engine` binary, returning its ready-to-run QBI command.
pub fn detect_local_qbt_engine() -> Option<String> {
    let exe_name = if cfg!(windows) {
        "qbt-engine.exe"
    } else {
        "qbt-engine"
    };

    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(cur_exe) = std::env::current_exe()
        && let Some(dir) = cur_exe.parent()
    {
        candidates.push(dir.join(exe_name));
        // When running tests from `target/debug/deps` or `target/debug/build/...`
        if let Some(parent) = dir.parent() {
            candidates.push(parent.join(exe_name));
        }
    }
    candidates.push(PathBuf::from("target").join("release").join(exe_name));
    candidates.push(PathBuf::from("target").join("debug").join(exe_name));

    for path in candidates {
        if path.is_file() {
            let p = path.to_string_lossy();
            if p.contains(char::is_whitespace) {
                return Some(format!("\"{p}\" qbi"));
            }
            return Some(format!("{p} qbi"));
        }
    }
    None
}

/// Format a strictly sanitized `position botview <json>` QBI line from `&BotView`.
pub fn format_position_botview_line(view: &BotView) -> Result<String, QbiClientError> {
    let json = serde_json::to_string(view)
        .map_err(|e| QbiClientError::ProtocolError(format!("serialize BotView: {e}")))?;
    Ok(format!("position botview {json}"))
}

/// Format a `go ...` QBI search command for a fair-AI decision turn.
pub fn format_go_line(difficulty: BotDifficulty, strategy: BotStrategy) -> String {
    let diff = match difficulty {
        BotDifficulty::Easy => "easy",
        BotDifficulty::Normal => "normal",
        BotDifficulty::Hard => "hard",
    };
    format!(
        "go difficulty {diff} strategy {} multipv 1",
        strategy.as_str()
    )
}

/// Parse a QBI `bestmove ...` line into a `BotAction`.
/// Supports:
/// - `bestmove pass [score cp ...]`
/// - `bestmove h<idx>@r<row>,c<col> [score cp ...]` (frozen `protocol.rs` format)
/// - `bestmove play h<idx>@r<row>,c<col>`
/// - `bestmove play <idx> <row> <col>`
pub fn parse_bestmove_line(line: &str) -> Result<BotAction, QbiClientError> {
    let tokens: Vec<&str> = line.split_whitespace().collect();
    if tokens
        .first()
        .is_none_or(|t| !t.eq_ignore_ascii_case("bestmove"))
    {
        return Err(QbiClientError::ProtocolError(format!(
            "expected 'bestmove ...', got '{line}'"
        )));
    }
    let Some(&first) = tokens.get(1) else {
        return Err(QbiClientError::ProtocolError(
            "missing move token after 'bestmove'".into(),
        ));
    };

    if first.eq_ignore_ascii_case("pass") {
        return Ok(BotAction::Pass);
    }

    if first.eq_ignore_ascii_case("play") {
        let Some(&second) = tokens.get(2) else {
            return Err(QbiClientError::ProtocolError(
                "missing coordinates after 'bestmove play'".into(),
            ));
        };
        if second.contains('@') {
            return parse_move_notation(second).map(BotAction::Play);
        }
        if let (Some(&r_tok), Some(&c_tok)) = (tokens.get(3), tokens.get(4)) {
            let hand_index = second.parse::<usize>().map_err(|_| {
                QbiClientError::ProtocolError(format!("invalid hand index '{second}'"))
            })?;
            let row = r_tok
                .parse::<usize>()
                .map_err(|_| QbiClientError::ProtocolError(format!("invalid row '{r_tok}'")))?;
            let col = c_tok
                .parse::<usize>()
                .map_err(|_| QbiClientError::ProtocolError(format!("invalid col '{c_tok}'")))?;
            if row >= ROWS || col >= COLS {
                return Err(QbiClientError::IllegalMove(format!(
                    "coordinates ({row},{col}) out of 3x5 bounds"
                )));
            }
            return Ok(BotAction::Play(Move {
                hand_index,
                row,
                col,
            }));
        }
        return Err(QbiClientError::ProtocolError(format!(
            "unsupported 'bestmove play' syntax: '{line}'"
        )));
    }

    parse_move_notation(first).map(BotAction::Play)
}

fn parse_move_notation(token: &str) -> Result<Move, QbiClientError> {
    let norm = token.trim().to_ascii_lowercase();
    let Some((h_part, rc_part)) = norm.split_once('@') else {
        return Err(QbiClientError::ProtocolError(format!(
            "invalid move notation '{token}' (expected 'pass' or 'h<idx>@r<row>,c<col>')"
        )));
    };
    let Some(h_str) = h_part.strip_prefix('h') else {
        return Err(QbiClientError::ProtocolError(format!(
            "missing 'h' prefix in move '{token}'"
        )));
    };
    let hand_index: usize = h_str.parse().map_err(|_| {
        QbiClientError::ProtocolError(format!("invalid hand index '{h_str}' in '{token}'"))
    })?;
    let Some((r_part, c_part)) = rc_part.split_once(',') else {
        return Err(QbiClientError::ProtocolError(format!(
            "invalid coordinate '{rc_part}' in '{token}'"
        )));
    };
    let Some(r_str) = r_part.strip_prefix('r') else {
        return Err(QbiClientError::ProtocolError(format!(
            "missing 'r' prefix in '{token}'"
        )));
    };
    let Some(c_str) = c_part.strip_prefix('c') else {
        return Err(QbiClientError::ProtocolError(format!(
            "missing 'c' prefix in '{token}'"
        )));
    };
    let row: usize = r_str.parse().map_err(|_| {
        QbiClientError::ProtocolError(format!("invalid row '{r_str}' in '{token}'"))
    })?;
    let col: usize = c_str.parse().map_err(|_| {
        QbiClientError::ProtocolError(format!("invalid col '{c_str}' in '{token}'"))
    })?;
    if row >= ROWS || col >= COLS {
        return Err(QbiClientError::IllegalMove(format!(
            "coordinates ({row},{col}) out of 3x5 bounds"
        )));
    }
    Ok(Move {
        hand_index,
        row,
        col,
    })
}

/// Validate that a decoded `BotAction` is legal for the current `BotView` & `legal_moves`.
pub fn validate_action_against_legal(
    action: BotAction,
    view: &BotView,
    legal_moves: &[Move],
) -> Result<BotAction, QbiClientError> {
    match action {
        BotAction::Pass => Ok(BotAction::Pass),
        BotAction::Play(mv) => {
            if mv.hand_index < view.own_hand.len() && legal_moves.contains(&mv) {
                Ok(BotAction::Play(mv))
            } else {
                Err(QbiClientError::IllegalMove(format!(
                    "h{}@r{},c{} is not in legal_moves",
                    mv.hand_index, mv.row, mv.col
                )))
            }
        }
    }
}

/// Pure stream-level QBI handshake (`qbi` -> `qbiok`, `isready` -> `readyok`).
/// Generic over any `BufRead` + `Write` so unit tests can verify protocol logic in-memory.
#[cfg(test)]
pub fn handshake_streams<R: BufRead, W: Write>(
    reader: &mut R,
    writer: &mut W,
) -> Result<QbiHandshakeInfo, QbiClientError> {
    writeln!(writer, "qbi").map_err(|e| QbiClientError::IoError(e.to_string()))?;
    writer
        .flush()
        .map_err(|e| QbiClientError::IoError(e.to_string()))?;

    let mut name: Option<String> = None;
    let mut protocol: Option<String> = None;
    let mut got_qbiok = false;

    for _ in 0..MAX_PROTOCOL_LINES_PER_STEP {
        let mut line = String::new();
        let n = reader
            .read_line(&mut line)
            .map_err(|e| QbiClientError::IoError(e.to_string()))?;
        if n == 0 {
            return Err(QbiClientError::ProtocolError(
                "EOF while waiting for qbiok".into(),
            ));
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("id name ") {
            let trimmed_name = rest.trim();
            if !trimmed_name.is_empty() {
                name = Some(trimmed_name.to_string());
            }
        } else if let Some(rest) = trimmed.strip_prefix("id protocol ") {
            let trimmed_proto = rest.trim();
            if !trimmed_proto.is_empty() {
                protocol = Some(trimmed_proto.to_string());
            }
        } else if trimmed.eq_ignore_ascii_case("qbiok") {
            got_qbiok = true;
            break;
        } else if let Some(err) = trimmed.strip_prefix("error ") {
            return Err(QbiClientError::EngineError(err.trim().to_string()));
        }
    }

    if !got_qbiok {
        return Err(QbiClientError::ProtocolError(
            "engine did not reply with qbiok".into(),
        ));
    }

    writeln!(writer, "isready").map_err(|e| QbiClientError::IoError(e.to_string()))?;
    writer
        .flush()
        .map_err(|e| QbiClientError::IoError(e.to_string()))?;

    let mut got_readyok = false;
    for _ in 0..MAX_PROTOCOL_LINES_PER_STEP {
        let mut line = String::new();
        let n = reader
            .read_line(&mut line)
            .map_err(|e| QbiClientError::IoError(e.to_string()))?;
        if n == 0 {
            return Err(QbiClientError::ProtocolError(
                "EOF while waiting for readyok".into(),
            ));
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.eq_ignore_ascii_case("readyok") {
            got_readyok = true;
            break;
        } else if let Some(err) = trimmed.strip_prefix("error ") {
            return Err(QbiClientError::EngineError(err.trim().to_string()));
        }
    }

    if !got_readyok {
        return Err(QbiClientError::ProtocolError(
            "engine did not reply with readyok".into(),
        ));
    }

    Ok(QbiHandshakeInfo {
        name: name.unwrap_or_else(|| "External QBI Bot".into()),
        protocol,
    })
}

/// Pure stream-level fair-AI turn query (`position botview <json>` + `go ...` -> `bestmove ...`).
#[cfg(test)]
pub fn request_bestmove_streams<R: BufRead, W: Write>(
    reader: &mut R,
    writer: &mut W,
    view: &BotView,
    difficulty: BotDifficulty,
    strategy: BotStrategy,
    legal_moves: &[Move],
) -> Result<BotAction, QbiClientError> {
    let pos_line = format_position_botview_line(view)?;
    let go_line = format_go_line(difficulty, strategy);
    writeln!(writer, "{pos_line}").map_err(|e| QbiClientError::IoError(e.to_string()))?;
    writeln!(writer, "{go_line}").map_err(|e| QbiClientError::IoError(e.to_string()))?;
    writer
        .flush()
        .map_err(|e| QbiClientError::IoError(e.to_string()))?;

    for _ in 0..MAX_PROTOCOL_LINES_PER_STEP {
        let mut line = String::new();
        let n = reader
            .read_line(&mut line)
            .map_err(|e| QbiClientError::IoError(e.to_string()))?;
        if n == 0 {
            return Err(QbiClientError::ProtocolError(
                "EOF while waiting for bestmove".into(),
            ));
        }
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("info ") || trimmed == "info" {
            continue;
        }
        if let Some(err) = trimmed.strip_prefix("error ") {
            return Err(QbiClientError::EngineError(err.trim().to_string()));
        }
        if trimmed
            .split_whitespace()
            .next()
            .is_some_and(|w| w.eq_ignore_ascii_case("bestmove"))
        {
            let action = parse_bestmove_line(trimmed)?;
            return validate_action_against_legal(action, view, legal_moves);
        }
    }

    Err(QbiClientError::ProtocolError(
        "exceeded max protocol lines without bestmove".into(),
    ))
}

/// Live stdio subprocess client managing a single external `QBI` bot process.
pub struct QbiBotClient {
    command_line: String,
    engine_name: String,
    child: Child,
    stdin: Option<ChildStdin>,
    rx: Receiver<std::io::Result<String>>,
    handshake_timeout: Duration,
    move_timeout: Duration,
}

impl QbiBotClient {
    /// Spawn the external command and perform the `qbi`/`qbiok` + `isready`/`readyok` handshake.
    pub fn spawn(command_line: &str) -> Result<Self, QbiClientError> {
        let (program, args) = parse_command_line(command_line)?;
        let mut child = Command::new(&program)
            .args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| QbiClientError::SpawnFailed(format!("{program}: {e}")))?;

        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| QbiClientError::SpawnFailed("failed to open child stdin".into()))?;
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| QbiClientError::SpawnFailed("failed to open child stdout".into()))?;

        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            loop {
                let mut line = String::new();
                match reader.read_line(&mut line) {
                    Ok(0) => break,
                    Ok(_) => {
                        if tx.send(Ok(line)).is_err() {
                            break;
                        }
                    }
                    Err(e) => {
                        let _ = tx.send(Err(e));
                        break;
                    }
                }
            }
        });

        let mut client = Self {
            command_line: command_line.to_string(),
            engine_name: program,
            child,
            stdin: Some(stdin),
            rx,
            handshake_timeout: DEFAULT_HANDSHAKE_TIMEOUT,
            move_timeout: DEFAULT_MOVE_TIMEOUT,
        };

        if let Err(err) = client.perform_handshake() {
            client.shutdown();
            return Err(err);
        }

        Ok(client)
    }

    pub fn command_line(&self) -> &str {
        &self.command_line
    }

    pub fn engine_name(&self) -> &str {
        &self.engine_name
    }

    fn send_line(&mut self, line: &str) -> Result<(), QbiClientError> {
        let Some(ref mut stdin) = self.stdin else {
            return Err(QbiClientError::IoError("engine stdin closed".into()));
        };
        writeln!(stdin, "{line}").map_err(|e| QbiClientError::IoError(e.to_string()))?;
        stdin
            .flush()
            .map_err(|e| QbiClientError::IoError(e.to_string()))
    }

    fn read_line_until(
        &self,
        deadline: Instant,
        stage: &'static str,
    ) -> Result<String, QbiClientError> {
        let now = Instant::now();
        let Some(remaining) = deadline.checked_duration_since(now) else {
            return Err(QbiClientError::Timeout(stage));
        };
        match self.rx.recv_timeout(remaining) {
            Ok(Ok(line)) => Ok(line),
            Ok(Err(e)) => Err(QbiClientError::IoError(e.to_string())),
            Err(RecvTimeoutError::Timeout) => Err(QbiClientError::Timeout(stage)),
            Err(RecvTimeoutError::Disconnected) => {
                Err(QbiClientError::ProtocolError(format!("EOF during {stage}")))
            }
        }
    }

    fn perform_handshake(&mut self) -> Result<(), QbiClientError> {
        let deadline = Instant::now() + self.handshake_timeout;
        self.send_line("qbi")?;

        let mut name: Option<String> = None;
        let mut got_qbiok = false;
        for _ in 0..MAX_PROTOCOL_LINES_PER_STEP {
            let line = self.read_line_until(deadline, "handshake (qbi)")?;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Some(rest) = trimmed.strip_prefix("id name ") {
                let n = rest.trim();
                if !n.is_empty() {
                    name = Some(n.to_string());
                }
            } else if trimmed.eq_ignore_ascii_case("qbiok") {
                got_qbiok = true;
                break;
            } else if let Some(err) = trimmed.strip_prefix("error ") {
                return Err(QbiClientError::EngineError(err.trim().to_string()));
            }
        }
        if !got_qbiok {
            return Err(QbiClientError::ProtocolError(
                "engine did not reply with qbiok".into(),
            ));
        }

        self.send_line("isready")?;
        let mut got_readyok = false;
        for _ in 0..MAX_PROTOCOL_LINES_PER_STEP {
            let line = self.read_line_until(deadline, "handshake (isready)")?;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if trimmed.eq_ignore_ascii_case("readyok") {
                got_readyok = true;
                break;
            } else if let Some(err) = trimmed.strip_prefix("error ") {
                return Err(QbiClientError::EngineError(err.trim().to_string()));
            }
        }
        if !got_readyok {
            return Err(QbiClientError::ProtocolError(
                "engine did not reply with readyok".into(),
            ));
        }

        if let Some(n) = name {
            self.engine_name = n;
        }
        Ok(())
    }

    /// Ask the mounted external QBI bot for a fair-AI decision strictly from `&BotView`.
    pub fn request_bestmove(
        &mut self,
        view: &BotView,
        difficulty: BotDifficulty,
        strategy: BotStrategy,
        legal_moves: &[Move],
    ) -> Result<BotAction, QbiClientError> {
        let pos_line = format_position_botview_line(view)?;
        let go_line = format_go_line(difficulty, strategy);
        self.send_line(&pos_line)?;
        self.send_line(&go_line)?;

        let deadline = Instant::now() + self.move_timeout;
        for _ in 0..MAX_PROTOCOL_LINES_PER_STEP {
            let line = self.read_line_until(deadline, "bestmove")?;
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with("info ") || trimmed == "info" {
                continue;
            }
            if let Some(err) = trimmed.strip_prefix("error ") {
                return Err(QbiClientError::EngineError(err.trim().to_string()));
            }
            if trimmed
                .split_whitespace()
                .next()
                .is_some_and(|w| w.eq_ignore_ascii_case("bestmove"))
            {
                let action = parse_bestmove_line(trimmed)?;
                return validate_action_against_legal(action, view, legal_moves);
            }
        }

        Err(QbiClientError::ProtocolError(
            "exceeded max protocol lines without bestmove".into(),
        ))
    }

    /// Gracefully send `quit`, close stdin, and reap/kill the child so no zombie process remains.
    pub fn shutdown(&mut self) {
        if let Some(mut stdin) = self.stdin.take() {
            let _ = writeln!(stdin, "quit");
            let _ = stdin.flush();
        }
        let wait_deadline = Instant::now() + Duration::from_millis(150);
        loop {
            match self.child.try_wait() {
                Ok(Some(_)) => return,
                Ok(None) => {
                    if Instant::now() >= wait_deadline {
                        break;
                    }
                    thread::sleep(Duration::from_millis(10));
                }
                Err(_) => break,
            }
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for QbiBotClient {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use qbt_core::{CardCatalog, Game, Player, legal_moves_with_catalog, observe_game};
    use std::io::Cursor;

    #[test]
    fn parse_command_line_handles_quotes_and_windows_paths() {
        let (prog, args) =
            parse_command_line(r#""target/release/qbt-engine.exe" qbi --verbose"#).unwrap();
        assert_eq!(prog, "target/release/qbt-engine.exe");
        assert_eq!(args, vec!["qbi", "--verbose"]);

        let (p2, a2) = parse_command_line("python tools/sample_qbi_bot.py").unwrap();
        assert_eq!(p2, "python");
        assert_eq!(a2, vec!["tools/sample_qbi_bot.py"]);

        let (p3, a3) = parse_command_line(r#""C:\Program Files\QBT\qbt-engine.exe" qbi"#).unwrap();
        assert_eq!(p3, r#"C:\Program Files\QBT\qbt-engine.exe"#);
        assert_eq!(a3, vec!["qbi"]);

        assert!(parse_command_line("   ").is_err());
        assert!(parse_command_line(r#""unclosed quote"#).is_err());
    }

    #[test]
    fn parse_bestmove_variants_and_reject_invalid_formats() {
        assert_eq!(
            parse_bestmove_line("bestmove pass").unwrap(),
            BotAction::Pass
        );
        assert_eq!(
            parse_bestmove_line("bestmove pass score cp -20").unwrap(),
            BotAction::Pass
        );
        assert_eq!(
            parse_bestmove_line("bestmove h2@r1,c4 score cp 135").unwrap(),
            BotAction::Play(Move {
                hand_index: 2,
                row: 1,
                col: 4
            })
        );
        assert_eq!(
            parse_bestmove_line("bestmove play h0@r2,c3").unwrap(),
            BotAction::Play(Move {
                hand_index: 0,
                row: 2,
                col: 3
            })
        );
        assert_eq!(
            parse_bestmove_line("bestmove play 1 0 4").unwrap(),
            BotAction::Play(Move {
                hand_index: 1,
                row: 0,
                col: 4
            })
        );
        // Out of 3x5 board bounds or malformed must fail cleanly
        assert!(parse_bestmove_line("bestmove h0@r3,c0").is_err());
        assert!(parse_bestmove_line("bestmove h0@r0,c5").is_err());
        assert!(parse_bestmove_line("bestmove garbage").is_err());
        assert!(parse_bestmove_line("info pv 1").is_err());
    }

    #[test]
    fn botview_serialization_strictly_excludes_opponent_hidden_hand_and_deck() {
        let game = Game::demo_showcase();
        let view = observe_game(&game, Player::P2);
        let line = format_position_botview_line(&view).unwrap();
        assert!(line.starts_with("position botview {"));
        // Verify JSON decodes strictly back to BotView and contains zero hidden fields
        let json = line.strip_prefix("position botview ").unwrap();
        let decoded: BotView = serde_json::from_str(json).unwrap();
        assert_eq!(decoded.player, Player::P2);
        assert_eq!(decoded.own_hand, game.hands[1]);
        assert!(!json.contains("\"hands\""));
        assert!(!json.contains("\"decks\""));
        assert!(!json.contains("\"seed\""));
    }

    #[test]
    fn in_memory_qbi_stream_handshake_bestmove_and_illegal_fallback() {
        let catalog = CardCatalog::embedded();
        let mut game = Game::demo_showcase();
        game.turn = Player::P2;
        let view = observe_game(&game, Player::P2);
        let legal = legal_moves_with_catalog(&game, Player::P2, catalog);
        assert!(!legal.is_empty());
        let first_legal = legal[0];

        // 1. Handshake over in-memory streams
        let mut fake_in = Cursor::new(
            "id name MockPythonBot 0.1\nid protocol qbi-1\noption name Difficulty type combo\nqbiok\nreadyok\n",
        );
        let mut fake_out: Vec<u8> = Vec::new();
        let info = handshake_streams(&mut fake_in, &mut fake_out).unwrap();
        assert_eq!(info.name, "MockPythonBot 0.1");
        assert_eq!(info.protocol.as_deref(), Some("qbi-1"));
        let sent = String::from_utf8(fake_out).unwrap();
        assert_eq!(sent, "qbi\nisready\n");

        // 2. Legal bestmove play
        let reply = format!(
            "info string position loaded\ninfo pv 1 score cp 42\nbestmove h{}@r{},c{} score cp 42\n",
            first_legal.hand_index, first_legal.row, first_legal.col
        );
        let mut r2 = Cursor::new(reply);
        let mut w2: Vec<u8> = Vec::new();
        let act = request_bestmove_streams(
            &mut r2,
            &mut w2,
            &view,
            BotDifficulty::Hard,
            BotStrategy::Neutral,
            &legal,
        )
        .unwrap();
        assert_eq!(act, BotAction::Play(first_legal));
        let sent2 = String::from_utf8(w2).unwrap();
        assert!(sent2.contains("position botview {"));
        assert!(sent2.contains("go difficulty hard strategy neutral multipv 1"));

        // 3. Legal bestmove pass
        let mut r3 = Cursor::new("bestmove pass\n");
        let mut w3: Vec<u8> = Vec::new();
        let pass_act = request_bestmove_streams(
            &mut r3,
            &mut w3,
            &view,
            BotDifficulty::Normal,
            BotStrategy::Neutral,
            &legal,
        )
        .unwrap();
        assert_eq!(pass_act, BotAction::Pass);

        // 4. Illegal move (e.g. hand_index 99) must be rejected cleanly
        let mut r4 = Cursor::new("bestmove h99@r0,c0\n");
        let mut w4: Vec<u8> = Vec::new();
        let err = request_bestmove_streams(
            &mut r4,
            &mut w4,
            &view,
            BotDifficulty::Normal,
            BotStrategy::Neutral,
            &legal,
        )
        .unwrap_err();
        assert!(matches!(err, QbiClientError::IllegalMove(_)));

        // 5. Engine error response must be surfaced cleanly for automatic fallback
        let mut r5 = Cursor::new("error invalid_input bad json\n");
        let mut w5: Vec<u8> = Vec::new();
        let err5 = request_bestmove_streams(
            &mut r5,
            &mut w5,
            &view,
            BotDifficulty::Normal,
            BotStrategy::Neutral,
            &legal,
        )
        .unwrap_err();
        assert!(matches!(err5, QbiClientError::EngineError(_)));
    }
}
