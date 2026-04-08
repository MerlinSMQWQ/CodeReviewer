use std::process::Command;

use anyhow::Result;
use context_engine::ContextSlice;
use git_intake::{DiffHunk, ReviewTarget};
use review_core::{EvidenceRef, Finding, FindingCategory, VerdictLevel};

pub fn run_default(target: &ReviewTarget, contexts: &[ContextSlice]) -> Result<Vec<Finding>> {
    let mut findings = Vec::new();
    findings.extend(run_rust_checks(&target.repo_root)?);
    findings.extend(analyze_security_sensitive_edits(target));
    findings.extend(analyze_context_gaps(contexts));
    Ok(findings)
}

fn run_rust_checks(repo_root: &std::path::Path) -> Result<Vec<Finding>> {
    if !repo_root.join("Cargo.toml").exists() {
        return Ok(Vec::new());
    }

    let output = Command::new("cargo")
        .arg("check")
        .arg("--workspace")
        .current_dir(repo_root)
        .output()?;

    if output.status.success() {
        return Ok(Vec::new());
    }

    let stderr = String::from_utf8_lossy(&output.stderr);
    Ok(stderr
        .lines()
        .take(5)
        .enumerate()
        .map(|(idx, line)| Finding {
            id: format!("cargo-check-{idx}"),
            title: "Rust workspace check failed".into(),
            category: FindingCategory::Logic,
            verdict: VerdictLevel::Block,
            summary: line.to_string(),
            evidence: vec![EvidenceRef {
                source: "cargo check".into(),
                file: None,
                line: None,
                excerpt: Some(line.to_string()),
            }],
        })
        .collect())
}

fn analyze_security_sensitive_edits(target: &ReviewTarget) -> Vec<Finding> {
    let suspicious = target
        .hunks
        .iter()
        .flat_map(suspicious_lines)
        .take(3)
        .collect::<Vec<_>>();

    if suspicious.is_empty() {
        return Vec::new();
    }

    let evidence = suspicious
        .iter()
        .map(|item| EvidenceRef {
            source: "diff-heuristics".into(),
            file: Some(item.file.clone()),
            line: Some(item.line),
            excerpt: Some(item.excerpt.clone()),
        })
        .collect::<Vec<_>>();

    vec![Finding {
        id: "security-sensitive-edits".into(),
        title: "Security-sensitive edits".into(),
        category: FindingCategory::Security,
        verdict: VerdictLevel::ReviewNow,
        summary: "The changed lines appear to add credentials, auth-like identifiers, or debug-style disclosure. Confirm no secrets or sensitive values are being committed or logged."
            .into(),
        evidence,
    }]
}

fn analyze_context_gaps(contexts: &[ContextSlice]) -> Vec<Finding> {
    contexts
        .iter()
        .enumerate()
        .filter(|(_, context)| context.related_matches.is_empty())
        .map(|(idx, context)| Finding {
            id: format!("context-gap-{idx}"),
            title: format!("Review changed {} context", context.file_path.display()),
            category: FindingCategory::Logic,
            verdict: VerdictLevel::ReviewNow,
            summary: format!(
                "Changed node '{}' spans lines {}-{}. No matching nearby pattern was found elsewhere in the repo, so this edit deserves direct review.",
                context.node_kind, context.line_start, context.line_end
            ),
            evidence: vec![EvidenceRef {
                source: "context-engine".into(),
                file: Some(context.file_path.display().to_string()),
                line: Some(context.line_start),
                excerpt: Some(context.excerpt.clone()),
            }],
        })
        .collect()
}

fn suspicious_lines(hunk: &DiffHunk) -> impl Iterator<Item = SuspiciousLine> + '_ {
    hunk.lines.iter().enumerate().filter_map(|(idx, line)| {
        if !line.starts_with('+') || line.starts_with("+++") {
            return None;
        }

        let normalized = line.to_ascii_lowercase();
        let has_secret_hint = ["token", "secret", "password", "api_key", "apikey", "bearer"]
            .iter()
            .any(|hint| normalized.contains(hint));
        let has_debug_hint = ["dbg!(", "println!(", "eprintln!(", "console.log("]
            .iter()
            .any(|hint| normalized.contains(hint));

        if !has_secret_hint && !has_debug_hint {
            return None;
        }

        Some(SuspiciousLine {
            file: hunk.file_path.display().to_string(),
            line: hunk.new_start + idx,
            excerpt: line.to_string(),
        })
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SuspiciousLine {
    file: String,
    line: usize,
    excerpt: String,
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use context_engine::ContextSlice;
    use git_intake::{DiffHunk, ReviewTarget};

    use super::{analyze_context_gaps, analyze_security_sensitive_edits};

    #[test]
    fn flags_security_sensitive_edits_from_diff_lines() {
        let target = ReviewTarget {
            repo_root: PathBuf::from("."),
            staged_only: true,
            raw_diff: String::new(),
            changed_files: vec![PathBuf::from("src/main.rs")],
            hunks: vec![DiffHunk {
                file_path: PathBuf::from("src/main.rs"),
                header: "@@ -1 +1,2 @@".into(),
                new_start: 1,
                new_len: 2,
                lines: vec!["+let token = \"abc\";".into(), "+dbg!(token);".into()],
            }],
        };

        let findings = analyze_security_sensitive_edits(&target);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].title, "Security-sensitive edits");
        assert_eq!(findings[0].evidence.len(), 2);
    }

    #[test]
    fn promotes_contexts_without_related_matches() {
        let findings = analyze_context_gaps(&[ContextSlice {
            file_path: PathBuf::from("src/lib.rs"),
            node_kind: "function_item".into(),
            symbol: Some("compute".into()),
            line_start: 3,
            line_end: 7,
            excerpt: "fn compute() {}".into(),
            related_matches: Vec::new(),
        }]);

        assert_eq!(findings.len(), 1);
        assert!(findings[0].summary.contains("No matching nearby pattern"));
    }
}
