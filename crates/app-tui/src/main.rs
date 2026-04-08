use std::{
    env,
    io::IsTerminal,
    path::{Path, PathBuf},
    process,
};

use adapters::{
    analyzers::run_default,
    profilers::{probe_instruments, summarize_instruments_fixture},
};
use anyhow::{Context, Result, anyhow, bail};
use artifact_store::write_markdown;
use context_engine::build_context;
use crossterm::{
    event::{self, Event, KeyCode},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use git_intake::capture_review_target;
use ratatui::{
    Terminal,
    backend::CrosstermBackend,
    layout::{Constraint, Layout},
    text::Line,
    widgets::{Block, Borders, Paragraph},
};
use review_core::{
    EvidenceRef, Finding, FindingCategory, ReviewBundle, ReviewSession, VerdictLevel,
    build_session_from_bundle,
};
use time::OffsetDateTime;
use tracing_subscriber::EnvFilter;

#[derive(Debug, Clone, PartialEq, Eq)]
struct ReviewArgs {
    repo_root: PathBuf,
    staged_only: bool,
    plain: bool,
    instruments_probe: bool,
    profile_fixture: Option<PathBuf>,
    question: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum CliCommand {
    Help,
    Review(ReviewArgs),
    Latest { repo_root: PathBuf },
}

#[tokio::main]
async fn main() {
    if let Err(error) = run() {
        eprintln!("error: {error:#}");
        process::exit(1);
    }
}

fn run() -> Result<()> {
    init_tracing();
    match parse_cli(&env::args().skip(1).collect::<Vec<_>>())? {
        CliCommand::Help => {
            print_help();
            Ok(())
        }
        CliCommand::Review(args) => run_review(args),
        CliCommand::Latest { repo_root } => print_latest_review(repo_root),
    }
}

fn init_tracing() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .try_init();
}

fn parse_cli(args: &[String]) -> Result<CliCommand> {
    match args.first().map(String::as_str) {
        None => Ok(CliCommand::Review(ReviewArgs::default_for(
            env::current_dir()?,
        ))),
        Some("--help" | "-h" | "help") => Ok(CliCommand::Help),
        Some("review") if contains_help_flag(&args[1..]) => Ok(CliCommand::Help),
        Some("latest") if contains_help_flag(&args[1..]) => Ok(CliCommand::Help),
        Some("review") => Ok(CliCommand::Review(parse_review_args(&args[1..])?)),
        Some("latest") => Ok(CliCommand::Latest {
            repo_root: parse_repo_flag(&args[1..])?,
        }),
        Some(flag) if flag.starts_with('-') => Ok(CliCommand::Review(parse_review_args(args)?)),
        Some(other) => bail!("unknown command: {other}"),
    }
}

fn parse_review_args(args: &[String]) -> Result<ReviewArgs> {
    let mut parsed = ReviewArgs::default_for(env::current_dir()?);
    let mut idx = 0;

    while idx < args.len() {
        match args[idx].as_str() {
            "--repo" => {
                idx += 1;
                parsed.repo_root = take_path(args, idx, "--repo")?;
            }
            "--staged" => parsed.staged_only = true,
            "--plain" => parsed.plain = true,
            "--probe-instruments" => parsed.instruments_probe = true,
            "--profile-fixture" => {
                idx += 1;
                parsed.profile_fixture = Some(take_path(args, idx, "--profile-fixture")?);
            }
            "--question" => {
                idx += 1;
                parsed.question = Some(take_string(args, idx, "--question")?);
            }
            other => bail!("unknown review flag: {other}"),
        }
        idx += 1;
    }

    Ok(parsed)
}

fn parse_repo_flag(args: &[String]) -> Result<PathBuf> {
    let mut repo_root = env::current_dir()?;
    let mut idx = 0;

    while idx < args.len() {
        match args[idx].as_str() {
            "--repo" => {
                idx += 1;
                repo_root = take_path(args, idx, "--repo")?;
            }
            other => bail!("unknown latest flag: {other}"),
        }
        idx += 1;
    }

    Ok(repo_root)
}

fn take_path(args: &[String], idx: usize, flag: &str) -> Result<PathBuf> {
    args.get(idx)
        .map(PathBuf::from)
        .ok_or_else(|| anyhow!("missing value for {flag}"))
}

fn take_string(args: &[String], idx: usize, flag: &str) -> Result<String> {
    args.get(idx)
        .cloned()
        .ok_or_else(|| anyhow!("missing value for {flag}"))
}

fn contains_help_flag(args: &[String]) -> bool {
    args.iter().any(|arg| arg == "--help" || arg == "-h")
}

fn print_help() {
    println!("CodeReviewer v1");
    println!("Usage:");
    println!("  app-tui review [--repo PATH] [--staged] [--plain] [--question TEXT]");
    println!("  app-tui latest [--repo PATH]");
    println!("  app-tui --repo PATH --staged --question TEXT");
}

fn run_review(args: ReviewArgs) -> Result<()> {
    let target = capture_review_target(&args.repo_root, args.staged_only)?;
    let contexts = build_context(&target)?;
    let mut findings = run_default(&target, &contexts)?;
    let profiler_summary = read_profiler_summary(&args)?;

    if let Some(summary) = &profiler_summary {
        findings.push(Finding {
            id: "profiler-summary".into(),
            title: "Profiler summary available".into(),
            category: FindingCategory::Performance,
            verdict: VerdictLevel::Later,
            summary: summary.clone(),
            evidence: vec![EvidenceRef {
                source: "profiler-adapter".into(),
                file: None,
                line: None,
                excerpt: Some(summary.clone()),
            }],
        });
    }

    let scope = if args.staged_only {
        "staged changes"
    } else {
        "git diff"
    }
    .to_string();
    let session_id = OffsetDateTime::now_utc().unix_timestamp().to_string();
    let session = build_session_from_bundle(ReviewBundle {
        session_id,
        repo_root: args.repo_root.display().to_string(),
        scope,
        findings,
        profiler_summary,
        follow_up_question: args.question,
    })
    .map_err(anyhow::Error::msg)?;

    let artifact_path = write_markdown(&args.repo_root, &session)?;
    if args.plain || !std::io::stdout().is_terminal() {
        print_plain(&session, &artifact_path);
        return Ok(());
    }

    render_tui(&session, &artifact_path)
}

fn read_profiler_summary(args: &ReviewArgs) -> Result<Option<String>> {
    if let Some(path) = &args.profile_fixture {
        let fixture_path = if path.is_absolute() {
            path.clone()
        } else {
            args.repo_root.join(path)
        };
        let raw = std::fs::read_to_string(&fixture_path).with_context(|| {
            format!("failed to read profiler fixture {}", fixture_path.display())
        })?;
        let parsed = summarize_instruments_fixture(&raw)?;
        return Ok(Some(format!(
            "{}: {} hotspot(s) - {}",
            parsed.backend,
            parsed.hotspots.len(),
            parsed.narrative
        )));
    }

    if args.instruments_probe {
        let available = probe_instruments()?;
        return Ok(Some(if available {
            "instruments probe succeeded".into()
        } else {
            "instruments probe unavailable on this machine".into()
        }));
    }

    Ok(None)
}

fn print_plain(session: &ReviewSession, artifact_path: &Path) {
    println!("Artifact: {}", artifact_path.display());
    println!("Scope: {}", session.scope);
    for finding in &session.findings {
        println!("- [{}] {}", finding.verdict.label(), finding.title);
    }
    if let Some(answer) = latest_assistant_turn(session) {
        println!("Assistant: {answer}");
    }
}

fn latest_assistant_turn(session: &ReviewSession) -> Option<&str> {
    session
        .conversation
        .iter()
        .rev()
        .find(|turn| matches!(turn.role, review_core::ConversationRole::Assistant))
        .map(|turn| turn.content.as_str())
}

fn render_tui(session: &ReviewSession, artifact_path: &Path) -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = std::io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let _cleanup = TerminalCleanup;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    loop {
        terminal.draw(|frame| {
            let areas = Layout::default()
                .direction(ratatui::layout::Direction::Vertical)
                .constraints([Constraint::Percentage(65), Constraint::Percentage(35)])
                .split(frame.area());

            let summary_lines =
                std::iter::once(Line::from(format!("Artifact: {}", artifact_path.display())))
                    .chain(std::iter::once(Line::from(
                        "Press q, Enter, or Esc to exit.",
                    )))
                    .chain(session.findings.iter().take(8).map(render_finding_line))
                    .collect::<Vec<_>>();
            let summary = Paragraph::new(summary_lines)
                .block(Block::default().title("CodeReviewer").borders(Borders::ALL));
            frame.render_widget(summary, areas[0]);

            let dialogue_lines = session
                .conversation
                .iter()
                .take(6)
                .map(|turn| Line::from(format!("{:?}: {}", turn.role, turn.content)))
                .collect::<Vec<_>>();
            let dialogue = Paragraph::new(dialogue_lines)
                .block(Block::default().title("Dialogue").borders(Borders::ALL));
            frame.render_widget(dialogue, areas[1]);
        })?;

        if let Event::Key(key) = event::read()? {
            match key.code {
                KeyCode::Char('q') | KeyCode::Enter | KeyCode::Esc => break,
                _ => {}
            }
        }
    }

    Ok(())
}

fn render_finding_line(finding: &Finding) -> Line<'static> {
    Line::from(format!("[{}] {}", finding.verdict.label(), finding.title))
}

fn print_latest_review(repo_root: PathBuf) -> Result<()> {
    let review_dir = repo_root.join("review");
    let latest = std::fs::read_dir(&review_dir)
        .with_context(|| format!("missing review directory at {}", review_dir.display()))?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .max();

    if let Some(path) = latest {
        println!("{}", path.display());
        Ok(())
    } else {
        bail!("no review artifacts found")
    }
}

impl ReviewArgs {
    fn default_for(repo_root: PathBuf) -> Self {
        Self {
            repo_root,
            staged_only: false,
            plain: false,
            instruments_probe: false,
            profile_fixture: None,
            question: None,
        }
    }
}

struct TerminalCleanup;

impl Drop for TerminalCleanup {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(std::io::stdout(), LeaveAlternateScreen);
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::{CliCommand, parse_cli};

    #[test]
    fn defaults_flags_only_invocation_to_review() {
        let args = vec!["--staged".to_string(), "--plain".to_string()];
        let parsed = parse_cli(&args).unwrap();
        match parsed {
            CliCommand::Review(review) => {
                assert!(review.staged_only);
                assert!(review.plain);
            }
            other => panic!("expected review command, got {other:?}"),
        }
    }

    #[test]
    fn parses_latest_repo_flag() {
        let args = vec![
            "latest".to_string(),
            "--repo".to_string(),
            "/tmp/demo".to_string(),
        ];
        let parsed = parse_cli(&args).unwrap();
        match parsed {
            CliCommand::Latest { repo_root } => {
                assert_eq!(repo_root, PathBuf::from("/tmp/demo"));
            }
            other => panic!("expected latest command, got {other:?}"),
        }
    }

    #[test]
    fn parses_profile_fixture_flag() {
        let args = vec![
            "--profile-fixture".to_string(),
            "fixtures/profilers/instruments-summary.json".to_string(),
        ];
        let parsed = parse_cli(&args).unwrap();
        match parsed {
            CliCommand::Review(review) => {
                assert_eq!(
                    review.profile_fixture,
                    Some(PathBuf::from("fixtures/profilers/instruments-summary.json"))
                );
            }
            other => panic!("expected review command, got {other:?}"),
        }
    }
}
