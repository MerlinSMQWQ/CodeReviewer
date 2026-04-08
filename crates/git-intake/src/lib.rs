use std::{
    path::{Path, PathBuf},
    process::Command,
};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffHunk {
    pub file_path: PathBuf,
    pub header: String,
    pub new_start: usize,
    pub new_len: usize,
    pub lines: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewTarget {
    pub repo_root: PathBuf,
    pub staged_only: bool,
    pub raw_diff: String,
    pub changed_files: Vec<PathBuf>,
    pub hunks: Vec<DiffHunk>,
}

pub fn capture_review_target(repo_root: &Path, staged_only: bool) -> Result<ReviewTarget> {
    let diff = run_git(
        repo_root,
        if staged_only {
            &[
                "diff",
                "--staged",
                "--unified=0",
                "--no-color",
                "--no-ext-diff",
            ]
        } else {
            &["diff", "--unified=0", "--no-color", "--no-ext-diff"]
        },
    )?;
    let changed_files = run_git(
        repo_root,
        if staged_only {
            &["diff", "--staged", "--name-only"]
        } else {
            &["diff", "--name-only"]
        },
    )?;
    let changed_files = changed_files
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(PathBuf::from)
        .collect::<Vec<_>>();
    let hunks = parse_diff(&diff)?;
    Ok(ReviewTarget {
        repo_root: repo_root.to_path_buf(),
        staged_only,
        raw_diff: diff,
        changed_files,
        hunks,
    })
}

fn run_git(repo_root: &Path, args: &[&str]) -> Result<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(repo_root)
        .args(args)
        .output()
        .with_context(|| format!("failed to run git {:?}", args))?;
    if !output.status.success() {
        bail!(
            "git {:?} failed: {}",
            args,
            String::from_utf8_lossy(&output.stderr)
        );
    }
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}

pub fn parse_diff(raw: &str) -> Result<Vec<DiffHunk>> {
    let mut hunks = Vec::new();
    let mut current_file: Option<PathBuf> = None;
    let mut current_hunk: Option<DiffHunk> = None;

    for line in raw.lines() {
        if let Some(rest) = line.strip_prefix("+++ b/") {
            current_file = Some(PathBuf::from(rest));
            continue;
        }
        if line.starts_with("@@") {
            if let Some(hunk) = current_hunk.take() {
                hunks.push(hunk);
            }
            let file_path = current_file.clone().unwrap_or_default();
            let (new_start, new_len) =
                parse_hunk_header(line).with_context(|| format!("invalid hunk header: {line}"))?;
            current_hunk = Some(DiffHunk {
                file_path,
                header: line.to_string(),
                new_start,
                new_len,
                lines: Vec::new(),
            });
            continue;
        }
        if let Some(hunk) = current_hunk.as_mut() {
            hunk.lines.push(line.to_string());
        }
    }
    if let Some(hunk) = current_hunk.take() {
        hunks.push(hunk);
    }
    Ok(hunks)
}

fn parse_hunk_header(header: &str) -> Option<(usize, usize)> {
    let plus_part = header
        .split_whitespace()
        .find(|part| part.starts_with('+'))?;
    let plus = plus_part.trim_start_matches('+');
    let mut parts = plus.split(',');
    let start = parts.next()?.parse().ok()?;
    let len = parts.next().and_then(|part| part.parse().ok()).unwrap_or(1);
    Some((start, len))
}

#[cfg(test)]
mod tests {
    use std::{fs, process::Command};

    use tempfile::tempdir;

    use super::capture_review_target;

    fn git(dir: &std::path::Path, args: &[&str]) {
        let output = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "git {:?} failed: {}",
            args,
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn parses_staged_and_unstaged_diff() {
        let temp = tempdir().unwrap();
        git(temp.path(), &["init"]);
        git(temp.path(), &["config", "user.email", "test@example.com"]);
        git(temp.path(), &["config", "user.name", "Test"]);
        fs::write(
            temp.path().join("src.rs"),
            "fn main() {\n    println!(\"hi\");\n}\n",
        )
        .unwrap();
        git(temp.path(), &["add", "."]);
        git(temp.path(), &["commit", "-m", "init"]);
        fs::write(
            temp.path().join("src.rs"),
            "fn main() {\n    println!(\"changed\");\n}\n",
        )
        .unwrap();
        let unstaged = capture_review_target(temp.path(), false).unwrap();
        assert_eq!(unstaged.changed_files.len(), 1);
        assert!(!unstaged.hunks.is_empty());
        git(temp.path(), &["add", "src.rs"]);
        let staged = capture_review_target(temp.path(), true).unwrap();
        assert_eq!(staged.changed_files.len(), 1);
        assert!(!staged.hunks.is_empty());
    }
}
