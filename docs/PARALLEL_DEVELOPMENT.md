# QBT 并行多 Agent 工程规范与轨道所有权矩阵

> 本规范保证多个独立对话（Worker Agent）可以在同一本地工作区 `D:\Project\FF7QueensBloodTUI` 中**安全并发工作，零文件冲突、零编译锁死、零隐性破坏**。

---

## 1. 长期功能对话与五大解耦轨道（Disjoint Persistent Channels）

按功能域开设长期驻留对话（可按需随时在侧边栏加开细分对话，如 `qbt carnival`、`qbt arttoken`、`qbt release`），各对话共享 `D:\Project\FF7QueensBloodTUI` 工作区但**文件写边界完全互斥**：

| 长期功能对话 | 对应轨道 | 独占写权限范围（Write Scope） | 专属构建目录 | 并发扩容方式 |
| :--- | :---: | :--- | :--- | :--- |
| **`qbt main`** | 主控台 | `AGENTS.md`、`docs/**`、根与成员 `Cargo.toml`、`Cargo.lock`、`.github/**` | 默认 `target/` | 模型无关，随时可换模型接班 |
| **`qbt core`** | Track A | `crates/qbt-core/src/**` | root `target/` | 可按需拆分 puzzle 模块 |
| **`qbt data`** | Track B | `tools/export_classic_data.py`、`assets/data/**`、`assets/i18n/**`、`tests/differential/**`、`crates/qbt-core/tests/differential.rs` | root `target/` | 与全轨道零冲突并行 |
| **`qbt ai`** | Track C | `crates/qbt-ai/src/**`、`crates/qbt-ai/tests/**` | root `target/` | AI 搜索与复盘 |
| **`qbt art`** | Track D | `assets/sprites/**`、`tools/sprite_qa.py`、`tools/img2px.py` | 无需 Cargo（Python） | 一卡一 `.px` 文件；只有经确认可公开分发的素材可进入资产树 |
| **`qbt ui`** | Track E | `crates/qbt-tui/src/**` | root `target/` | TUI screens、renderer、widgets |

### 共享协调文件（仅 `QBT Main` 审批或专项集成任务可改）
- `Cargo.toml`、`Cargo.lock`、各成员 `crates/*/Cargo.toml`
- `AGENTS.md`、`docs/MAIN_CONSOLE.md`、`docs/PARALLEL_DEVELOPMENT.md`、`docs/CONTRACTS.md`、`docs/TASKS.md`
- `.github/workflows/**`、`.gitignore`、`README.md`、`LICENSE`

---

## 2. 接口向后兼容与集成合流法则

为了支持 **Track A（引擎演进）** 与 **Track E（TUI 演进）** 同时运行且互相编译通过：
1. **扩展优先、禁止破坏**：在并行 Wave 内，底层 crate（`qbt-core` / `qbt-ai`）只允许**新增**结构体、字段（带 `Default` 或新构造器）与新函数；**不得修改或删除已被 `docs/CONTRACTS.md` 冻结的既有函数签名与结构体字段**。
2. **两阶段接入**：当 Track D 产出新资产（如 `assets/sprites/cards/*.px`）或 Track B 产出 `assets/data/cards.v1.json` 时，**本 Wave 仅负责按契约落盘并通过独立校验脚本**；将它们接入 Rust 运行时由**下一 Wave 的集成任务**完成，彻底消除并发编译竞态。

---

## 3. 统一单 `target/` 构建与验收分工规范

项目统一共用根目录唯一的 `target/`，**不为每个对话建独立 target 目录**：
- **功能对话（Worker）自检**：只跑轻量的增量检查与本 crate 单元测试，复用同一份依赖缓存（Cargo 会在并发瞬间自动短暂排队，不会报错也不重复占空间）：
  ```powershell
  cargo check -p <your-crate> --all-targets --offline
  cargo test -p <your-crate> --lib --offline
  ```
- **主控台（`qbt main`）统一出包**：每波结束后由 `qbt main` 一次性运行全工作区 `clippy -D warnings`、全量集成测试与 `cargo build --release -p qbt-tui --offline`，并将最新单文件 `qbt.exe` 同步到便于双击启动的位置。

---

## 4. Worker 标准交付汇报模板（Handoff Report）

每个 Worker 任务完成时，必须在最终回复末尾严格输出以下结构化汇报，方便用户直接粘贴给 `QBT Main` 验收：

```markdown
### Worker Handoff Report
- **Task ID**: W1-XX
- **Status**: READY_FOR_REVIEW / BLOCKED
- **Modified / Added Files** (仅限白名单):
  - `path/to/file1`
  - `path/to/file2`
- **Verification Commands & Results**:
  - `cargo test ...` -> PASS (N passed, 0 failed)
  - `cargo clippy ...` -> PASS (0 warnings)
- **Contract Compliance Check**:
  - [x] SPDX GPL-3.0-only 头已添加
  - [x] 未触碰白名单外文件与 Cargo.toml
  - [x] 符合 `docs/CONTRACTS.md` 对应条款
- **Notes / Follow-ups for Main**:
  - （列出需要 Main 验收或下一 Wave 集成的要点）
```
