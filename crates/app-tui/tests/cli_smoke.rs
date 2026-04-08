use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn cli_writes_review_artifact_for_staged_changes() {
    let repo = temp_repo("cli-smoke");
    run(repo.as_path(), ["git", "init"]).assert_success();
    run(
        repo.as_path(),
        ["git", "config", "user.email", "test@example.com"],
    )
    .assert_success();
    run(repo.as_path(), ["git", "config", "user.name", "Test User"]).assert_success();

    fs::write(
        repo.join("sample.rs"),
        "fn main() {\n    println!(\"hello\");\n}\n",
    )
    .unwrap();
    run(repo.as_path(), ["git", "add", "sample.rs"]).assert_success();
    run(repo.as_path(), ["git", "commit", "-m", "init"]).assert_success();

    fs::write(
        repo.join("sample.rs"),
        "fn main() {\n    let token = \"abc\";\n    dbg!(token);\n}\n",
    )
    .unwrap();
    run(repo.as_path(), ["git", "add", "sample.rs"]).assert_success();

    let output = Command::new(binary_path())
        .args([
            "--repo",
            repo.to_str().unwrap(),
            "--staged",
            "--question",
            "What should I check first?",
        ])
        .output()
        .unwrap();

    assert!(output.status.success(), "binary failed: {:?}", output);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("Artifact:"), "stdout was {stdout}");

    let review_dir = repo.join("review");
    let entries = fs::read_dir(&review_dir)
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(entries.len(), 1);
    let artifact = fs::read_to_string(entries[0].path()).unwrap();
    assert!(artifact.contains("Security-sensitive edits"));
    assert!(artifact.contains("What should I check first?"));

    let latest = Command::new(binary_path())
        .args(["latest", "--repo", repo.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(latest.status.success(), "latest failed: {:?}", latest);
    let latest_stdout = String::from_utf8_lossy(&latest.stdout);
    assert!(
        latest_stdout.contains("review-"),
        "stdout was {latest_stdout}"
    );
}

fn temp_repo(label: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("code-reviewer-{label}-{unique}"));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn binary_path() -> String {
    if let Ok(path) = std::env::var("CARGO_BIN_EXE_app-tui") {
        return path;
    }

    let exe = std::env::current_exe().expect("integration test binary path");
    let debug_dir = exe
        .parent()
        .and_then(|path| path.parent())
        .expect("target/debug directory");
    let candidate = debug_dir.join(format!("app-tui{}", std::env::consts::EXE_SUFFIX));
    assert!(
        candidate.exists(),
        "expected app binary at {}",
        candidate.display()
    );
    candidate.display().to_string()
}

trait OutputAssert {
    fn assert_success(self);
}

impl OutputAssert for std::process::Output {
    fn assert_success(self) {
        assert!(
            self.status.success(),
            "command failed\nstdout: {}\nstderr: {}",
            String::from_utf8_lossy(&self.stdout),
            String::from_utf8_lossy(&self.stderr),
        );
    }
}

fn run<const N: usize>(repo: &std::path::Path, args: [&str; N]) -> std::process::Output {
    let (program, rest) = args.split_first().unwrap();
    Command::new(program)
        .args(rest)
        .current_dir(repo)
        .output()
        .unwrap()
}
