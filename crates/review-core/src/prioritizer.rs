use crate::{Finding, VerdictLevel};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum PrioritizationError {
    #[error("high-severity finding '{0}' is missing evidence")]
    MissingEvidence(String),
}

pub fn prioritize_findings(mut findings: Vec<Finding>) -> Vec<Finding> {
    findings.sort_by_key(|finding| {
        (
            finding.category.sort_rank(),
            finding.verdict.sort_rank(),
            finding.id.clone(),
        )
    });
    findings
}

pub fn assert_high_severity_evidence(findings: &[Finding]) -> Result<(), PrioritizationError> {
    for finding in findings {
        if matches!(
            finding.verdict,
            VerdictLevel::Block | VerdictLevel::ReviewNow
        ) && !finding.has_evidence()
        {
            return Err(PrioritizationError::MissingEvidence(finding.id.clone()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::{EvidenceRef, Finding, FindingCategory, VerdictLevel};

    use super::{assert_high_severity_evidence, prioritize_findings};

    fn evidence() -> EvidenceRef {
        EvidenceRef {
            source: "unit".into(),
            file: Some("src/lib.rs".into()),
            line: Some(3),
            excerpt: None,
        }
    }

    #[test]
    fn orders_by_category_then_verdict() {
        let findings = vec![
            Finding {
                id: "2".into(),
                title: "perf".into(),
                category: FindingCategory::Performance,
                verdict: VerdictLevel::Later,
                summary: String::new(),
                evidence: vec![evidence()],
            },
            Finding {
                id: "1".into(),
                title: "logic".into(),
                category: FindingCategory::Logic,
                verdict: VerdictLevel::ReviewNow,
                summary: String::new(),
                evidence: vec![evidence()],
            },
            Finding {
                id: "3".into(),
                title: "security".into(),
                category: FindingCategory::Security,
                verdict: VerdictLevel::Block,
                summary: String::new(),
                evidence: vec![evidence()],
            },
        ];
        let ordered = prioritize_findings(findings);
        assert_eq!(ordered[0].category, FindingCategory::Logic);
        assert_eq!(ordered[1].category, FindingCategory::Security);
        assert_eq!(ordered[2].category, FindingCategory::Performance);
    }

    #[test]
    fn rejects_missing_evidence_for_high_severity() {
        let findings = vec![Finding {
            id: "f-1".into(),
            title: "logic".into(),
            category: FindingCategory::Logic,
            verdict: VerdictLevel::Block,
            summary: String::new(),
            evidence: vec![],
        }];
        assert!(assert_high_severity_evidence(&findings).is_err());
    }
}
