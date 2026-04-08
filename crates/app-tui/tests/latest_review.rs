use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn latest_prints_newest_review_artifact_for_selected_repo() {
    let repo = temp_repo("latest");
    let review_dir = repo.join("review");
    fs::create_dir_all(&review_dir).unwrap();

    let older = review_dir.join("review-2026-04-07T00-00-00Z-1.md");
    let newer = review_dir.join("review-2026-04-07T00-00-01Z-2.md");
    fs::write(&older, "older").unwrap();
    fs::write(&newer, "newer").unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_app-tui"))
        .args(["latest", "--repo", repo.to_str().unwrap()])
        .output()
        .unwrap();

    assert!(output.status.success(), "binary failed: {:?}", output);
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(newer.to_str().unwrap()),
        "stdout was {stdout}"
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
