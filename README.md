# CodeReviewer

[简体中文说明](README.zh-CN.md)

CodeReviewer is a Rust TUI-first code review assistant focused on `git diff` and staged changes.

The current V1 reads changed code from a local Git repository, expands bounded context around the edited code, produces evidence-backed findings, preserves a short review conversation, and writes every session to `review/*.md`.

## Current V1 Features

- Review the current working tree diff or staged changes.
- Build bounded context around changed hunks with the context engine.
- Generate evidence-backed findings from:
  - Rust workspace build failures
  - security-sensitive diff heuristics
  - context gaps where changed code has no nearby in-repo match
- Preserve a follow-up question in the review session artifact.
- Write a Markdown artifact for every run under `review/`.
- Show the latest generated review artifact path.
- Render either:
  - plain terminal output
  - a minimal ratatui screen with findings and dialogue
- Surface profiler information from:
  - a normalized profiler fixture
  - an `xcrun xctrace` availability probe on macOS

## What V1 Is Not

- Not a general repo indexer.
- Not an auto-fix tool.
- Not a deep multi-turn coding agent yet.
- Not a full live cross-platform profiler integration yet.

Current profiler support is intentionally narrow:

- macOS: `xcrun xctrace` availability probe plus normalized fixture ingestion
- Linux: contract direction exists, but no live `perf` execution path yet
- Windows: contract direction exists, but no live WPA execution path yet

## Requirements

- Rust toolchain with Cargo
- Git
- A local repository with changes to review

Optional:

- macOS with Xcode command line tools if you want to use `--probe-instruments`

## Build

```bash
cargo build --workspace
```

## Test

```bash
cargo test --workspace
cargo fmt --all --check
cargo check --workspace
```

## Usage

The binary crate is `app-tui`.

```bash
cargo run -p app-tui -- --help
```

### Review the current repository

Review the current working tree diff:

```bash
cargo run -p app-tui --
```

Equivalent explicit form:

```bash
cargo run -p app-tui -- review
```

### Review only staged changes

```bash
cargo run -p app-tui -- --staged
```

Or against a specific repository:

```bash
cargo run -p app-tui -- --repo /path/to/repo --staged
```

### Plain output mode

Use plain output when you do not want the TUI:

```bash
cargo run -p app-tui -- --repo /path/to/repo --staged --plain
```

### Ask a follow-up question

The question is stored in the session conversation and included in the Markdown artifact.

```bash
cargo run -p app-tui -- --repo /path/to/repo --staged --question "What should I check first?"
```

### Use a profiler fixture

```bash
cargo run -p app-tui -- \
  --repo /path/to/repo \
  --staged \
  --profile-fixture fixtures/profilers/instruments-summary.json
```

You can also pass an absolute fixture path.

### Probe Instruments availability on macOS

```bash
cargo run -p app-tui -- --repo /path/to/repo --staged --probe-instruments
```

### Print the latest review artifact

```bash
cargo run -p app-tui -- latest --repo /path/to/repo
```

## Output

Each review writes a Markdown artifact under:

```text
<repo>/review/review-<timestamp>-<session-id>.md
```

The artifact currently includes:

- session metadata
- findings with verdicts and evidence references
- preserved conversation turns
- optional profiler summary

## Typical V1 Flow

1. Make or stage changes in a Git repository.
2. Run CodeReviewer against that repository.
3. Inspect the findings in plain output or the TUI.
4. Open the generated Markdown artifact in `review/`.
5. Re-run with `--question` if you want a follow-up preserved in the session log.

## Workspace Layout

```text
crates/
  app-tui/         # CLI entrypoint and minimal ratatui shell
  review-core/     # session model, finding prioritization, dialogue shaping
  git-intake/      # git diff and staged diff capture
  context-engine/  # bounded code context extraction
  adapters/        # analyzers and profiler adapters
  artifact-store/  # Markdown artifact generation
fixtures/
  analyzers/
  diff/
  profilers/
```

## Notes for Contributors

- The current product boundary is intentionally small.
- Prefer improving review quality and evidence traceability over adding broad automation.
- Keep changes bounded to diff-centered review flows.

## Current Limitations

- The TUI is intentionally minimal and mainly acts as a review display shell.
- Findings are heuristic and currently narrow in scope.
- Interactive multi-turn review is persisted as short conversation history, not a full chat workflow.
- There is no retention or pruning policy yet for `review/` artifacts.
