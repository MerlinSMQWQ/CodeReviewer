use crate::verdict::VerdictLevel;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord)]
pub enum FindingCategory {
    Logic,
    Security,
    Performance,
    Maintainability,
    Tooling,
}

impl FindingCategory {
    pub fn sort_rank(&self) -> u8 {
        match self {
            Self::Logic => 0,
            Self::Security => 1,
            Self::Performance => 2,
            Self::Maintainability => 3,
            Self::Tooling => 4,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Logic => "logic",
            Self::Security => "security",
            Self::Performance => "performance",
            Self::Maintainability => "maintainability",
            Self::Tooling => "tooling",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceRef {
    pub source: String,
    pub file: Option<String>,
    pub line: Option<usize>,
    pub excerpt: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finding {
    pub id: String,
    pub title: String,
    pub category: FindingCategory,
    pub verdict: VerdictLevel,
    pub summary: String,
    pub evidence: Vec<EvidenceRef>,
}

impl Finding {
    pub fn has_evidence(&self) -> bool {
        !self.evidence.is_empty()
    }
}
