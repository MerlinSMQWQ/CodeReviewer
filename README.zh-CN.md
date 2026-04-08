# CodeReviewer

[English README](README.md)

CodeReviewer 是一个以 Rust 编写、以 TUI 为优先交互方式的代码评审助手，聚焦于 `git diff` 和已暂存变更。

当前的 V1 版本会从本地 Git 仓库读取变更代码，为编辑过的代码片段补充受限上下文，生成带证据支撑的评审结论，保留一段简短的评审对话，并将每次会话写入 `review/*.md`。

## 当前 V1 功能

- 评审当前工作区 diff 或已暂存变更。
- 通过上下文引擎为变更 hunk 构建受限上下文。
- 基于以下来源生成带证据的评审发现：
  - Rust 工作区构建失败
  - 安全敏感变更启发式规则
  - 变更代码在仓库附近缺少匹配上下文时的上下文缺口
- 在评审会话产物中保留一条追问问题。
- 为每次运行在 `review/` 下写出 Markdown 产物。
- 展示最近一次生成的评审产物路径。
- 支持以下渲染方式：
  - 纯终端输出
  - 一个最小化的 ratatui 界面，用于展示发现和对话
- 暴露性能分析相关信息，来源包括：
  - 标准化的 profiler fixture
  - macOS 上对 `xcrun xctrace` 可用性的探测

## V1 目前不做什么

- 不是通用的仓库索引器。
- 不是自动修复工具。
- 还不是一个深度多轮的编码 Agent。
- 还不是完整的、跨平台的实时 profiler 集成方案。

当前对 profiler 的支持范围是有意收窄的：

- macOS：支持 `xcrun xctrace` 可用性探测，以及标准化 fixture 导入
- Linux：已有接口方向，但还没有实时 `perf` 执行链路
- Windows：已有接口方向，但还没有实时 WPA 执行链路

## 环境要求

- 安装 Rust toolchain 和 Cargo
- Git
- 一个包含待评审变更的本地仓库

可选项：

- macOS 与 Xcode Command Line Tools，如果你想使用 `--probe-instruments`

## 构建

```bash
cargo build --workspace
```

## 测试

```bash
cargo test --workspace
cargo fmt --all --check
cargo check --workspace
```

## 使用方式

二进制 crate 名称为 `app-tui`。

```bash
cargo run -p app-tui -- --help
```

### 评审当前仓库

评审当前工作区 diff：

```bash
cargo run -p app-tui --
```

等价的显式写法：

```bash
cargo run -p app-tui -- review
```

### 只评审已暂存变更

```bash
cargo run -p app-tui -- --staged
```

或者针对指定仓库执行：

```bash
cargo run -p app-tui -- --repo /path/to/repo --staged
```

### 纯文本输出模式

如果你不想使用 TUI，可以改用纯文本输出：

```bash
cargo run -p app-tui -- --repo /path/to/repo --staged --plain
```

### 添加追问问题

这个问题会被保存在会话对话中，并写入 Markdown 产物。

```bash
cargo run -p app-tui -- --repo /path/to/repo --staged --question "我应该先检查什么？"
```

### 使用 profiler fixture

```bash
cargo run -p app-tui -- \
  --repo /path/to/repo \
  --staged \
  --profile-fixture fixtures/profilers/instruments-summary.json
```

你也可以传入 fixture 的绝对路径。

### 在 macOS 上探测 Instruments 可用性

```bash
cargo run -p app-tui -- --repo /path/to/repo --staged --probe-instruments
```

### 打印最近一次评审产物

```bash
cargo run -p app-tui -- latest --repo /path/to/repo
```

## 输出内容

每次评审都会在以下位置写出一个 Markdown 产物：

```text
<repo>/review/review-<timestamp>-<session-id>.md
```

当前产物包含：

- 会话元数据
- 带结论与证据引用的评审发现
- 保留的对话轮次
- 可选的 profiler 摘要

## 典型 V1 流程

1. 在 Git 仓库中修改或暂存代码。
2. 对该仓库运行 CodeReviewer。
3. 在纯文本输出或 TUI 中查看评审发现。
4. 打开 `review/` 下生成的 Markdown 产物。
5. 如果想保留追问，可以带上 `--question` 重新运行。

## 工作区结构

```text
crates/
  app-tui/         # CLI 入口和最小化 ratatui 壳层
  review-core/     # 会话模型、发现优先级、对话组织
  git-intake/      # git diff 与 staged diff 采集
  context-engine/  # 受限代码上下文提取
  adapters/        # 分析器与 profiler 适配层
  artifact-store/  # Markdown 评审产物生成
fixtures/
  analyzers/
  diff/
  profilers/
```

## 给贡献者的说明

- 当前产品边界是刻意收窄的。
- 相比于扩展自动化能力，优先提升评审质量和证据可追溯性。
- 尽量将改动约束在以 diff 为中心的评审流程内。

## 当前限制

- TUI 是有意保持极简的，主要承担评审展示壳层的角色。
- 当前的评审发现依赖启发式规则，覆盖范围还比较窄。
- 交互式多轮评审目前只会持久化为简短的对话历史，还不是完整的聊天式工作流。
- `review/` 产物目前还没有保留策略或清理策略。
