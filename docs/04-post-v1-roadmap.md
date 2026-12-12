# Queen's Blood TUI (QBT) — v1.0.0 之后路线规划

> **维护者**：`qbt main`
> **确立日期**：2026-12-08
> **当前状态**：历史路线规划；Wave 12 已完成开发但未发行，Wave 13 已恢复为 ACTIVE。当前任务状态以 [`TASKS.md`](TASKS.md) 为准。
> **核心定位铁律**：QBT 的本质是一款**纯粹、轻量、好玩、单文件便携的原生终端版《女王之血》小游戏**。坚决拒绝“XX 研究平台”式的过度膨胀与无意义抽象；所有新功能都必须直接服务于**好玩、顺手或轻巧有趣的极客折腾感**。

---

## 一、明确边界（当前不做）

- **暂不做联机功能**（TCP/SSH/中心服务器/实时联机对战均延后，不引入网络复杂度）；
- **不做账号/云存档/重型平台化生态**；
- **严守版权与自由软件红线**：纯 `GPL-3.0-only` 源码、100% 原创低分像素立绘、严禁改动只读参考基线 `FF7QueensBloodClassic`。

---

## 二、v1.0.0 正式发版前最后冲刺（Wave 11）

当前主干已完整具备 166 卡规则与原创像素画、RB 两段式操作锁、多协议手柄与 `[K]` 键位自定义、对手左上角寻路与逐行结算动画、RB 模式大厅、8 槽位自建牌组、33 巡回挑战者 + 血之女王、神罗号 5+1 锦标赛、金碟 6 挑战 + 3 生存战、生涯 12 段位/145 全收集、荣誉战绩室与双语 Banter。

发版 `v1.0.0` 前仅需完成以下 **2 项精准修补（Wave 11）**：

1. **彻底理顺「自由模式 / 自由对战」免生涯锁卡**：
   - 从主菜单进入「自由对战」永远免生涯锁（全 166 卡、8 官方预设与 8 自建槽位无条件开放）；
   - 大厅与「牌组工坊 & 图鉴」顶部清晰标明 `[Tab] 生涯模式（收集锁）↔ 自由模式（全卡开放）`，自由模式下 145 张可用卡全部点亮可自由组牌。
2. **i18n 升级为 4 语完整支持（`zh-CN` / `zh-TW` / `en` / `ja`）**：
   - 与参考基线 Banter 原生语种 100% 对齐，全面覆盖卡牌名、AST 自动技能说明、挑战者/残局/锦标赛/金碟/生涯名称、双语→四语台词与全部 TUI 界面文案；
   - 新增 `--lang <zh-CN|zh-TW|en|ja>` 启动参数，按 `[L]` 实时循环切换并自动持久化。

> Wave 11 完成后，升级根 `Cargo.toml` 版本号为 `1.0.0`，交由 **`Hydrogen Release`（4H）** 执行最终全工作区门禁验收、单文件打包，并在获得用户明确授权后推送 GitHub 并发布 **`v1.0.0`** 首个正式发行版。

---

## 三、v1.0.0 之后的趣味路线储备（v1.x / v2.0+，不求大求全，按兴趣挑着做）

待 `v1.0.0` 正式发版后，所有非联机的高趣味方向按“轻量好玩”原则归档如下，后续逐项拍板推进：

| 方向 | 轻量定位（拒绝平台化臃肿） | 核心体验亮点 |
| :--- | :--- | :--- |
| **1. 复古终端主题包 + 本地热座双人** | 纯终端风味与线下同屏乐趣 | `--theme` 切换 `Wireframe / FF7 深蓝 / 魔晄绿 / 金碟紫金 / 琥珀 CRT / 黑白`；本地双人同屏（换手防窥幕布）随时线下切磋 |
| **2. 可视化残局工坊（Puzzle Workshop）** | 玩家自制残局小编辑器 | TUI 内直接摆棋子/地形 `+2`/固定手牌，实时调内置 DFS 求解器验可解性与步数，一键导出 `QBP1-` 考朋友 |
| **3. 实用对局分析条 & 更像真人的 AI** | 让练习和复盘更过瘾，而非科研大平台 | 练习/回放模式可选开启 Top-5 候选手评估条（Multi-PV）；在 `qbt-ai` 中探索基于公开卡池手牌猜测的轻量 IS-MCTS / Beam Search，提升 Hard 难度棋力 |
| **4. 轻量 CLI 小工具与外部 Bot 接口（`qbt-engine` / 简版 `QBI`）** | 给爱折腾的极客留个趣味后门 | 小巧的命令行残局求解/看招工具（`solve` / `analyze` / `legal-moves`）+ 极简 stdio `QBI` 接口，允许玩家挂载自己写的小脚本 Bot 陪练（绝不搞臃肿平台） |
| **5. 高重玩碎片单人玩法** | 适配终端 10 分钟一局的轻快节奏 | **每日统一种子挑战**（离线按日期 `YYYYMMDD` 生成同题挑战）与 **魔晄轮抽模式**（Draft 15 轮三选一现场组牌打连胜） |

---

## 四、当前开发基线（2026-12-12）

- **Latest public release:** `v1.0.0`. Wave 12 development has not been packaged as a release.
- **Wave 12 DONE:** six terminal themes and local hotseat two-player mode are available in the TUI. Top-5 Multi-PV, lightweight IS-MCTS, daily challenge, and Mako Draft engines are implemented; their complete TUI workflows remain unintegrated.
- **Art Rebuild v2:** public `.px v2` parsing, rendering, and authoring tools are available. Candidate artwork, third-party reference downloads, source review records, and previews remain local. Existing public fallback sprites remain the embedded default.
- **Wave 13 ACTIVE:** W13-A1, W13-E1, W13-X1, W13-E2, and W13-R1 are registered in [`TASKS.md`](TASKS.md). No Wave 13 implementation is included in this progress sync.
