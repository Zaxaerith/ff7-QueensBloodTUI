# SPDX-License-Identifier: GPL-3.0-only
"""Minimal pure-stdlib QBI external bot example for `qbt --engine-p2`."""

import json
from pathlib import Path
import sys

ROWS, COLS = 3, 5
FALLBACK_CARD = {"cost": 1, "power": 1, "placement": "normal", "influence": []}


def load_catalog():
    path = Path(__file__).resolve().parent.parent / "assets" / "data" / "cards.v1.json"
    if not path.is_file():
        return {}
    return {int(c["id"]): c for c in json.loads(path.read_text(encoding="utf-8")).get("cards", [])}


def norm_player(raw):
    key = str(raw).strip().lower()
    return "P1" if key in ("p1", "0") else ("P2" if key in ("p2", "1") else None)


class SampleQbiBot:
    def __init__(self, catalog):
        self.catalog = catalog
        self.view = None  # Stores ONLY public BotView fields: player, board, own_hand

    def legal_moves(self):
        player, board, hand = self.view["player"], self.view["board"], self.view["own_hand"]
        moves = []
        for idx, cid in enumerate(hand):
            card = self.catalog.get(cid, FALLBACK_CARD)
            placement, cost = card.get("placement", "normal"), int(card.get("cost", 1))
            if cost == 0 and placement != "replace":
                continue
            for r in range(ROWS):
                for c in range(COLS):
                    tile, placed = board[r][c], board[r][c].get("card")
                    ok = (placed is not None and norm_player(placed.get("owner")) == player) if placement == "replace" else (
                        placed is None and norm_player(tile.get("owner")) == player and int(tile.get("pawns", 0)) >= cost
                    )
                    if ok:
                        moves.append((idx, cid, r, c, card))
        return moves

    def score_move(self, r, c, card):
        player, board = self.view["player"], self.view["board"]
        tile = board[r][c]
        score = float(card.get("power", 0)) + float(tile.get("tile_bonus", 0))
        if card.get("placement") == "replace" and tile.get("card"):
            score -= float(tile["card"].get("power", 0))
        dx_sign = 1 if player == "P1" else -1
        for dx, dy in card.get("influence", []):
            tr, tc = r - int(dy), c + dx_sign * int(dx)
            if 0 <= tr < ROWS and 0 <= tc < COLS and board[tr][tc].get("card") is None:
                owner = norm_player(board[tr][tc].get("owner"))
                score += 1.2 if owner is None else (1.8 if owner != player else (0.6 if int(board[tr][tc].get("pawns", 0)) < 3 else 0.0))
        score += (0.15 if r == 1 else 0.0) + 0.05 * (c if player == "P1" else COLS - 1 - c)
        return int(round(score * 100))

    def handle_line(self, raw_line):
        line = raw_line.strip()
        if not line or line.startswith("#"):
            return [], False
        parts = line.split(None, 1)
        cmd, rest = parts[0].lower(), (parts[1] if len(parts) > 1 else "")
        if cmd == "qbi":
            return ["id name Sample Python QBI Bot", "id author QBT Community", "id protocol qbi-1", "qbiok"], False
        if cmd == "isready":
            return ["readyok"], False
        if cmd == "setoption":
            return ["info string option ignored"], False
        if cmd == "stop":
            return ["info string idle"], False
        if cmd in ("quit", "exit"):
            return [], True
        if cmd == "position":
            sub = rest.split(None, 1)
            kind, payload = (sub[0].lower(), sub[1] if len(sub) > 1 else "") if sub else ("", "")
            if kind == "clear":
                self.view = None
                return ["info string position cleared"], False
            if kind != "botview":
                return [f"error invalid_input unsupported position kind '{kind}'"], False
            try:
                raw = json.loads(payload)
                player, board, hand = norm_player(raw["player"]), raw["board"], [int(x) for x in raw["own_hand"]]
                if not player or len(board) != ROWS or any(len(row) != COLS for row in board):
                    raise ValueError("invalid BotView shape")
            except Exception as exc:
                return [f"error invalid_input invalid BotView JSON: {exc}"], False
            self.view = {"player": player, "board": board, "own_hand": hand}
            return [f"info string position loaded mode=fair-ai-botview source=qbi-botview player={player.lower()}"], False
        if cmd == "go":
            if not self.view:
                return ["error no_position load a position first with 'position botview <JSON>'"], False
            ranked = sorted(((self.score_move(r, c, card), idx, cid, r, c) for idx, cid, r, c, card in self.legal_moves()),
                            key=lambda item: (-item[0], item[1], item[3], item[4]))
            p_tag = self.view["player"].lower()
            if not ranked:
                return [f"info mode fair-ai-botview player {p_tag} candidates 0", "bestmove pass score cp 0"], False
            cp, idx, cid, r, c = ranked[0]
            mv = f"h{idx}@r{r},c{c}"
            return [f"info mode fair-ai-botview player {p_tag} candidates {len(ranked)}",
                    f"info pv 1 score cp {cp} move {mv} card {cid}", f"bestmove {mv} score cp {cp}"], False
        return [f"error unknown_command {cmd}"], False


def run_self_test():
    bot = SampleQbiBot(load_catalog())
    empty = {"owner": None, "pawns": 0, "card": None, "tile_bonus": 0}
    board = [[{"owner": "P1", "pawns": 1, "card": None, "tile_bonus": 0} if c == 0 else
              ({"owner": "P2", "pawns": 1, "card": None, "tile_bonus": 0} if c == 4 else dict(empty))
              for c in range(COLS)] for _ in range(ROWS)]
    view_p2 = {"player": "P2", "board": board, "own_hand": [1, 4, 12], "enemy_hand_count": 5, "passes": 0}
    view_pass = {"player": "P2", "board": [[dict(empty) for _ in range(COLS)] for _ in range(ROWS)], "own_hand": [1]}
    checks = [
        ("qbi", ["id name Sample Python QBI Bot", "id author QBT Community", "qbiok"]),
        ("isready", ["readyok"]),
        ("setoption name Difficulty value normal", ["info string option ignored"]),
        (f"position botview {json.dumps(view_p2)}", ["info string position loaded"]),
        ("go nodes 100", ["info pv 1 ", "bestmove h", "@r", ",c4 score cp "]),
        (f"position botview {json.dumps(view_pass)}", ["info string position loaded"]),
        ("go", ["bestmove pass score cp 0"]),
    ]
    for cmd, expects in checks:
        out, quit_flag = bot.handle_line(cmd)
        assert not quit_flag and all(tok in "\n".join(out) for tok in expects), f"failed on {cmd}: {out}"
    assert bot.handle_line("quit") == ([], True)
    print("sample_qbi_bot self-test OK (qbi/isready/setoption/position/go/pass/quit verified)")
    return 0


def main():
    if "--self-test" in sys.argv[1:]:
        return run_self_test()
    bot = SampleQbiBot(load_catalog())
    for raw_line in sys.stdin:
        out, should_quit = bot.handle_line(raw_line)
        for line in out:
            print(line, flush=True)
        if should_quit:
            break
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
