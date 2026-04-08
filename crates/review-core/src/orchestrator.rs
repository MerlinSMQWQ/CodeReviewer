use crate::{
    ConversationRole, EvidenceRef, Finding, FindingCategory, ReviewSession, VerdictLevel,
    answer_follow_up, assert_high_severity_evidence, prioritize_findings,
};

#[derive(Debug, Clone)]
pub struct ReviewBundle {
    pub session_id: String,
    pub repo_root: String,
    pub scope: String,
    pub findings: Vec<Finding>,
    pub profiler_summary: Option<String>,
    pub follow_up_question: Option<String>,
}

pub fn build_session_from_bundle(bundle: ReviewBundle) -> Result<ReviewSession, String> {
    let findings = prioritize_findings(bundle.findings);
    assert_high_severity_evidence(&findings).map_err(|err| err.to_string())?;
    let mut session = ReviewSession::new(
        bundle.session_id,
        bundle.repo_root,
        bundle.scope,
        findings,
        bundle.profiler_summary,
    );

    if session.findings.is_empty() {
        session.findings.push(Finding {
            id: "info-empty".into(),
            title: "No analyzer findings surfaced".into(),
            category: FindingCategory::Tooling,
            verdict: VerdictLevel::Info,
            summary: "The session still captured git/context evidence even though no analyzer issues were reported.".into(),
            evidence: vec![EvidenceRef {
                source: "review-core".into(),
                file: None,
                line: None,
                excerpt: Some("Git/context evidence captured".into()),
            }],
        });
    }

    session.add_turn(
        ConversationRole::Assistant,
        format!(
            "Started review for {} with {} finding(s).",
            session.scope,
            session.findings.len()
        ),
    );

    if let Some(question) = bundle.follow_up_question {
        session.add_turn(ConversationRole::User, question.clone());
        let answer = answer_follow_up(&question, &session);
        session.add_turn(ConversationRole::Assistant, answer);
    }

    Ok(session)
}
