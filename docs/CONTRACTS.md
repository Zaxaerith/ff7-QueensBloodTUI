# QBT 冻结跨模块接口与质量契约（v1）

> **治理规则**：本文件由 `QBT Main` 维护。所有并行 Worker 必须严格遵循本契约；若需变更契约，必须在 Handoff Report 中向 Main 提出，严禁私自修改。

---

## 契约 1：卡牌数据资产契约（`assets/data/cards.v1.json`）

- **唯一只读来源**：`D:\Project\FF7QueensBloodClassic\data\card-catalog.json` + `src/cards.ts`（`deckPresets`）+ `src/i18n/terms-data.ts`。
- **覆盖范围**：全部 **145 张编号卡（`id: 1..=145`）+ 21 张衍生卡（`id >= 1000`）= 166 张** + 8 套官方预设卡组。
- **JSON 顶层 Schema**：
  ```json
  {
    "schema_version": 1,
    "source_project": "FF7QueensBloodClassic",
    "source_version": "1.7.0",
    "rules_version": "qb-classic-turn-draw-v1",
    "cards": [
      {
        "id": 1,
        "name": "Security Officer",
        "cost": 1,
        "power": 1,
        "influence": [[0, 1], [-1, 0], [1, 0], [0, -1]],
        "abilities": [],
        "rarity": "standard",
        "placement": "normal",
        "pawn_boost": 1,
        "lane_bonus": 0,
        "score_policy": "normal"
      }
    ],
    "tokens": [ /* 同 cards 结构，rarity = "token"，含 generated_by: [parent_id] */ ],
    "presets": [
      { "id": "starter", "name": "经典基础", "cards": [1, 1, 4, ...] }
    ]
  }
  ```
- **i18n 拆分**：
  - `assets/i18n/cards.zh-CN.json`：`{ "1": "神罗保安兵", ..., "1961": "钻石星尘 2" }`
  - `assets/i18n/cards.en.json`：`{ "1": "Security Officer", ... }`
- **能力 JSON 枚举值必须与 `FF7QueensBloodClassic` `data/card-catalog.json` 保持 1:1 字段语义对齐**（`timing`: `aura | dynamic | threshold | onPlay | onDestroy | onReplace | firstEnhanced | firstEnfeebled | onCardPlayed | onCardDestroyed | onCardAddedToHand`；`kind`: `power | destroy | addToHand | spawn`）。

---

## 契约 2：像素立绘一卡一文件资产契约（`assets/sprites/`）

为支持多个美术 Agent 零冲突并发生产 166 张 FFRK/FF6 原创像素画，强制采用**一卡一文件**纯文本 `.px` 格式 + 统一调色板：

1. **目录结构**：
   - `assets/sprites/palette.json`：统一 FFRK/FF6 64 色以内主调色板（字符键 → `[R, G, B]`；`.` 恒为透明 `None`）。
   - `assets/sprites/cards/{id:03}_{slug}.px`（编号卡，如 `001_security_officer.px`、`086_cloud.px`）及 `assets/sprites/cards/token_{id}_{slug}.px`（衍生卡，如 `token_1961_diamond_dust.px`）。
2. **`.px` 文件纯文本格式**：
   ```text
   # SPDX-License-Identifier: GPL-3.0-only
   id: 86
   slug: cloud
   style: FFRK Chibi
   ---palette---
   K=#141824
   Y=#F8E24C
   （可选段 `.px v2`：单卡自定义最多 16 色精准 RGB Hex，`.` 恒为透明；省略时兼容 v1 回退全局 `palette.json`）
   ---32x32---
   （`.px v2` 推荐：严格 32 行×32 列；兼容旧版 `---24x24---`）
   ---16x16---
   （`.px v2` 推荐：严格 16 行×16 列；兼容旧版 `---12x12---`）
   ```
3. **美术与 QA 硬标准（Art Pipeline v2 · 推倒重做铁律）**：
   - **零望文生义**：每张卡动笔前必须严格核对 `docs/art_bible_part1.md` / `part2.md`（100% 吸收用户 `完全不像.md` 批注 + FF7 Rebirth 原卡构图/配色/道具实证），严禁凭卡名臆造；
   - **构图对齐原卡 & 正统 16-bit 像素美学**：
     - 原卡为正面肖像/半身像的角色（如 `#143 萨菲罗斯`、`#130 伊莉娜`、`#131 曾`、`#134 乔尼军团` 等）须采用清晰帅气的肖像/半身构图，绝不硬塞畸形全身火柴人；
     - 全身人形参考 FFRK 经典 16-bit 比例（清晰发型剪影、明亮眼神，**黑线仅用于最外轮廓，严禁在脸部/头发/衣褶内部乱画粗黑框分割**）；
     - 怪物/机械/召唤兽采用 FF6 战斗像素风格（饱满立体剪影、精准原卡涂装与关键解剖特征）；
   - **严禁盲写 ASCII + 强制视觉审图闭环（Vision-in-the-Loop）**：
     - 统一使用 `image-generator` 产出 100% 原创像素风概念原图（纯色绿幕/洋红背景，**严禁使用/缩放任何 Square Enix 原版贴图或 FFRK 原始解包素材**）→ `tools/img2px.py` 智能去背/紧致居中/保锐下采样至 `32×32` & `16×16`/16 色感知量化 → 输出四联高清拼图至 `local_art_scratch/`（已 gitignore）→ **画师必须用 `read_file` 肉眼审图并对眼睛/五官/道具做手工像素精修**；
   - **自动门禁**：`python tools/sprite_qa.py --check` 校验全部 `.px`（兼容 v1/v2）的行数、列宽、色数（v1 ≤ 12 色，v2 ≤ 16 色）、调色板合法性与非空覆盖率。

---

### `.px v2` 外部资产兼容边界

- `.px v2` is supported by the external asset loader and public tools. It uses a 32×32 detail grid, a 16×16 board grid, and an optional inline palette of up to 16 RGB colors; `.` is transparent. `.px v1` remains supported.
- The public built-in fallback asset set remains the default. External assets passed through `--assets-dir` override matching card IDs only at runtime; this does not change the embedded assets or license status of supplied artwork.
- Art tools may process original or appropriately licensed material. Third-party references and adaptations require independent distribution rights; an SPDX marker or GPL-3.0-only project license does not grant those rights.

## 契约 3：`qbt-core` / `qbt-ai` 公共 Rust 边界（Wave 1 冻结）

Wave 1 期间，以下既有导出符号**严禁破坏性修改**（仅允许向后兼容扩展）：
- `qbt_core::{ROWS, COLS, CardId, InstanceId, Player, Phase, RulesVersion, PlacedCard, Tile, Move, Command, RuleEvent, EventType, EventStage, Outcome, ScoreBreakdown, MovePreview, DestroyedCellPreview, ChangedCellPreview, EngineError, Game, BotView, CardDef, Rarity, Offset, Ability, Action, Trigger, Placement, ScorePolicy, SAMPLE_CARD_IDS}`
- `qbt_core::{card_by_id, sample_cards, all_sample_cards, card_status, legal_moves, play, pass, outcome, score_breakdown, preview_influence, preview_effects, simulate_move_preview, observe_game}`
- `Game::demo_showcase()`, `Game::sample_skirmish(seed: u32)`
- `qbt_ai::{BotAction, BotDecision, decide}`（**铁律：`qbt-ai` 任何入口永远只接收 `&BotView`，严禁接收 `&Game`**）

---

## 契约 4：TUI 视觉几何与符号硬红线（针对 M0 验收缺陷定死标准）

> M0 实测截图暴露出「棋盘格高度不等」「`♦` 字符在 Windows Terminal 字体中乱码错位」「黑框留白过多、质感简陋」三大缺陷。所有 `qbt-tui` 重构与后续界面开发必须死守以下 6 条硬红线：

1. **红线 1 — 棋盘 15 格绝对严格等宽等高（Pixel-Perfect Uniform Grid）**：
   - **严禁**对 3 行或 5 列使用 `Constraint::Ratio(1, 3)` / `Constraint::Ratio(1, 5)`（Ratatui 会把余数分给某一行或某一列，肉眼立刻看出某行高 1 格或矮 1 格！）。
   - **强制数学公式**：先算出精确整除后的统一单格宽高 `cell_w` 与 `cell_h`（例如 `cell_h = usable_h / 3`，`cell_w = usable_w / 5`，且设合理上限避免大屏把格子拉成空洞巨框！），将 `3 * cell_h` 与 `5 * cell_w` **整体居中**在棋盘工作区内，每行/每列显式使用 `Constraint::Length(cell_h)` / `Constraint::Length(cell_w)`！
   - **自动化测试强制断言**：在 `TestBackend` 测试中对 `(80,24)`、`(100,30)`、`(120,40)`、`(160,50)` 及非整除奇数尺寸 `(121,41)`、`(137,38)` **断言 15 个 `board_cells[r][c]` 的 `width` 全部相等、`height` 全部相等！**
2. **红线 2 — 棋盘格比例紧凑美观，禁止巨大空洞黑框**：
   - 当渲染 `12×12` 精灵（`12 col × 6 row`）时，单格推荐紧凑外尺寸为 **宽 `16`–`18` 列 × 高 `9`–`10` 行**（上框标题含阵营/战力/状态 + 内顶空 0 行 + 6 行精灵 + 1 行居中牌名 + 下框，刚好塞满、视觉饱满！），绝不把单格拉成 `24×13` 的大黑空洞！
   - 若终端宽敞（如 `160×50`），多余空间应优先分给右侧检视面板/事件日志，并让精致的 3×5 棋盘居中成块，呈现出类似 `chess-tui` 棋盘的“紧凑桌面焦点感”。
3. **红线 3 — Windows Terminal 安全等宽字符白名单（彻底封杀 `♦` 等错位符号）**：
   - **禁止使用**：`♦`、`♠`、`♥`、`♣`、`❖`、`✦` 等在 Windows Terminal（Cascadia Mono / 中文混合回退字体）中宽度不定或容易与紧邻数字重叠的符号。
   - **推荐安全字符**：
     - 费用/等级：纯 ASCII `[R1]`/`[R2]`/`[R3]` 或 `★1`/`★2`/`★3`（或圆点 `●` / `●●` / `●●●`）+ 替换卡 `[⇄]` / `[REP]`；
     - 占格/状态：P1 棋子 `●`（实心圆），P2 棋子 `◆`（或统一验证宽度为 1 的符号，并配 1 空格间隔），强化 `↑`、弱化 `↓`、摧毁预警 `✕`（或 `[!]`）；
     - 5×5 范围图：中心 `C`、占格 `■`（黄）、效果 `◆`/`+`（红）、重叠 `▣`/`#`（橙）、空位 `·`（暗灰），格间保持固定 2 列步距对齐；
     - 边框：统一简洁终端线条（单线 `┌─┐│└─┘`、圆角 `╭─╮│╰─╯`、焦点/选中双线 `╔═╗║╚═╝`）。
4. **红线 4 — 手牌区与右侧检视区视觉层次**：
   - 手牌卡片须有清晰呼吸感与比例（展示序号 `[1]`、等级标记、力量徽章、中文名、英文名/关键词、选中时上浮 1 行或双线高亮，参考 `Balatrust` 选牌的“提牌感”！）；
   - 右侧检视区在 `24×24` 立绘旁合理排布 **5×5 影响范围图**（避免贴边挤压），信息分层清晰：立绘+5×5 → 卡牌铭牌与能力 → 实时 `MovePreview` 对比条 → 精炼事件日志。
5. **红线 5 — `qbt-tui` 内部模块解耦**：
   - 严禁把所有 UI 代码堆在单一 `ui.rs` 中！拆分为：
     - `renderer/halfblock.rs`
     - `widgets/board.rs`（含严格等高网格数学与棋盘格组件）
     - `widgets/hand.rs`（带选中“提牌”视觉反馈的手牌 Dock）
     - `widgets/inspector.rs` & `widgets/pattern5x5.rs`
     - `screens/tabletop.rs` & `screens/gallery.rs`
6. **红线 6 — CJK 宽度安全**：
   - 所有中文截断、居中、对齐一律走 `unicode-width`，并保留 `80×24` 紧凑降级模式零崩溃、零重叠。
