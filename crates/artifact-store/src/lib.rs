use std::{
    fs,
    path::{Path, PathBuf},
};

use anyhow::Result;
use review_core::{ConversationRole, ReviewSession};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};

pub fn write_markdown(repo_root: &Path, session: &ReviewSession) -> Result<PathBuf> {
    let review_dir = repo_root.join("review");
    fs::create_dir_all(&review_dir)?;
    let timestamp = OffsetDateTime::now_utc()
        .format(&Rfc3339)?
        .replace(':', "-");
    let path = review_dir.join(format!("review-{}-{}.md", timestamp, session.session_id));
    let mut markdown = String::new();
    markdown.push_str(
        "# Review Session

",
    );
    markdown.push_str(&format!(
        "- Session ID: {}
",
        session.session_id
    ));
    markdown.push_str(&format!(
        "- Scope: {}

",
        session.scope
    ));
    markdown.push_str(
        "## Findings

",
    );
    for finding in &session.findings {
        markdown.push_str(&format!(
            "### {} [{} / {}]
",
            finding.title,
            finding.category.label(),
            finding.verdict.label()
        ));
        markdown.push_str(&format!(
            "{}

",
            finding.summary
        ));
        for evidence in &finding.evidence {
            markdown.push_str(&format!(
                "- Evidence: {} {:?}:{:?}
",
                evidence.source, evidence.file, evidence.line
            ));
        }
        markdown.push('\n');
    }
    markdown.push_str(
        "## Conversation

",
    );
    for turn in &session.conversation {
        let who = match turn.role {
            ConversationRole::User => "User",
            ConversationRole::Assistant => "Assistant",
        };
        markdown.push_str(&format!(
            "**{}:** {}

",
            who, turn.content
        ));
    }
    if let Some(summary) = &session.profiler_summary {
        markdown.push_str(
            "## Profiler Summary

",
        );
        markdown.push_str(summary);
        markdown.push('\n');
    }
    fs::write(&path, markdown)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use review_core::{EvidenceRef, Finding, FindingCategory, ReviewSession, VerdictLevel};

    use super::write_markdown;

    #[test]
    fn writes_review_markdown() {
        let dir = tempdir().unwrap();
        let session = ReviewSession::new(
            "session-1".into(),
            dir.path().display().to_string(),
            "git diff".into(),
            vec![Finding {
                id: "f1".into(),
                title: "Test finding".into(),
                category: FindingCategory::Logic,
                verdict: VerdictLevel::ReviewNow,
                summary: "Needs inspection".into(),
                evidence: vec![EvidenceRef {
                    source: "unit".into(),
                    file: Some("src/main.rs".into()),
                    line: Some(1),
                    excerpt: None,
                }],
            }],
            None,
        );
        let path = write_markdown(dir.path(), &session).unwrap();
        let content = std::fs::read_to_string(path).unwrap();
        assert!(content.contains("Test finding"));
    }
}
