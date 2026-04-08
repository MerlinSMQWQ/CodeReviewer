use crate::{ReviewSession, VerdictLevel};

pub fn answer_follow_up(question: &str, session: &ReviewSession) -> String {
    let lower = question.to_ascii_lowercase();
    if (lower.contains("why") || lower.contains("为什么"))
        && let Some(finding) = session.findings.first()
    {
        let evidence = finding
            .evidence
            .first()
            .and_then(|item| item.file.as_deref())
            .unwrap_or("available evidence");
        return format!(
            "Top finding is '{}' ({}) because category priority and evidence both point there. Start from {}.",
            finding.title,
            finding.verdict.label(),
            evidence
        );
    }
    if lower.contains("performance") || lower.contains("性能") {
        return session
            .profiler_summary
            .clone()
            .unwrap_or_else(|| "No profiler summary attached to this session yet.".into());
    }
    if lower.contains("block") {
        let blocked: Vec<_> = session
            .findings
            .iter()
            .filter(|finding| finding.verdict == VerdictLevel::Block)
            .map(|finding| finding.title.clone())
            .collect();
        if blocked.is_empty() {
            return "No block-level findings currently recorded.".into();
        }
        return format!("Block-level findings: {}", blocked.join(", "));
    }

    format!(
        "Session has {} findings. Ask why, ask about performance, or inspect the latest Markdown artifact for the full trail.",
        session.findings.len()
    )
}
