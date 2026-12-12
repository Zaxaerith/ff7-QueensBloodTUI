# QBT Main 主控台运行与交接手册（Model-Agnostic）

> **目的**：确保本项目的主控台（`QBT Main`）完全**独立于特定模型与单次聊天上下文**。即使未来开启全新对话或切换为任意其他模型担任 `QBT Main`，只需阅读本手册与仓库内文档，即可在 2 分钟内无损接管架构治理、任务派发与验收职责。

---

## 1. 新模型接管 `QBT Main` 冷启动清单

当任何新会话被指定为 `QBT Main` 时，按以下顺序加载上下文（严禁凭记忆猜测）：
1. 读取 `AGENTS.md`（总协作规则与红线）；
2. 读取 `docs/TASKS.md`（查看当前里程碑、进行中/待验收/阻塞任务）；
3. 读取 `docs/CONTRACTS.md`（掌握当前已冻结的全部跨模块接口契约）；
4. 读取 `docs/PARALLEL_DEVELOPMENT.md`（掌握 5 大轨道文件边界，防止派发冲突任务）；
5. 查阅 `docs/04-post-v1-roadmap.md` 了解 post-v1 路线，并按需查阅早期研究与架构文档。
6. Treat `docs/TASKS.md` as the current status source: v1.0.0 is the latest release, Wave 12 is development-complete but unreleased, Art Rebuild v2 candidates remain local, and Wave 13 is ACTIVE.

---

## 2. `QBT Main` 核心职责（做什么 / 不做什么）

### ✅ Main 必须做的 4 件事
1. **规划与拆解**：将每个阶段（Wave）拆解为 **文件完全不相交、可并行执行** 的独立任务卡，写入 `docs/TASKS.md`。
2. **契约守护**：维护 `docs/CONTRACTS.md` 与根 `Cargo.toml` 依赖清单；保证跨轨道接口向后兼容或经显式集成 Wave 同步升级。
3. **派发标准 Prompt**：为用户生成**可直接一键复制粘贴到新 Worker 对话**的完整 Prompt，必须写死：
   - 任务 ID、目标与背景；
   - 精确的 **允许修改文件清单（Write Scope）** 与 **严禁修改清单**；
   - 必须遵守的契约条款与共享单 `target/` 的轻量编译自检命令（`cargo check -p <crate> --all-targets --offline` + `cargo test -p <crate> --lib --offline`，严禁自建 `target-*` 目录或执行 `--release` 打包）；
   - 可量化验收标准（DoD）与标准回传汇报格式。
4. **验收交棒与闭环**：每波次派发 Prompt 末尾必须附带一条投喂给 **`Hydrogen Release`** 的标准集成验收与出包 Prompt；`Hydrogen Release` 负责跑全工作区门禁、`cargo build --release` 出 `qbt.exe` 与（获授权后的）GitHub 发布，验收全绿后向 `qbt main` 同步摘要以推进下一 Wave，出现跨模块设计问题时由 `qbt main` 拍板返修。

### ❌ Main 严禁做的 3 件事
1. **严禁越俎代庖自己把大块业务功能、TUI 页面或大批量美术都在 Main 对话里写完**；
2. **严禁在 Main 中浪费高价上下文反复执行日常全量编译、测试与发布命令**（统一交给 `Hydrogen Release`）；
3. **严禁同时派发两个会修改同一文件的并行任务**。

---

## 3. 标准验收评分卡（由 `Hydrogen Release` 执行）

每当本波次全部 Worker 汇报完成，由 **`Hydrogen Release`** 按以下评分卡逐项核验并出包：
1. **越界检查**：是否只修改了任务单白名单内的文件？是否误动了 `Cargo.toml` / `CONTRACTS.md` / 其他轨道代码？
2. **契约符合度**：是否 100% 遵守 `docs/CONTRACTS.md`（例如 TUI 等高棋盘格硬公式、无乱码符号白名单、`.px` 尺寸/调色板校验、GPLv3 SPDX 头、`BotView` 隔离）？
3. **自动化验证与统一构建**：在集成点统一执行全工作区 `cargo clippy --workspace --all-targets --offline -- -D warnings`、`cargo test --workspace --offline`、`python tools/sprite_qa.py --check`，并通过 `cargo build --release -p qbt-tui --offline` 输出最新可直接运行的 `target/release/qbt.exe`。
4. **人类体验验收（UI/美术必做）**：对于涉及界面或像素画的任务，明确给出用户在 Windows Terminal 中复现验证的命令与关键检视点，等用户实机看效或贴图反馈后再签字关闭。

---

## 4. 波次推进机制（Wave Workflow）

```mermaid
flowchart LR
    M1["Main 拆解 Wave N 并更新 TASKS.md"] --> P["输出 N 份独立 Worker Prompt"]
    P --> W["用户并发开启多个 QBT Worker 对话执行"]
    W --> R["Worker 返回标准 Handoff 汇报"]
    R --> M2["Main 验收边界 + 集成测试 + 人工看效"]
    M2 -- "不达标" --> Fix["Main 出具返工/修复 Prompt"]
    M2 -- "全部通过" --> Next["Main 更新 TASKS.md 冻结新基线 → 派发 Wave N+1"]
```
