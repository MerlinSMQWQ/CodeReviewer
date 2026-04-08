use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord)]
pub enum VerdictLevel {
    Block,
    ReviewNow,
    Later,
    Info,
}

impl VerdictLevel {
    pub fn sort_rank(self) -> u8 {
        match self {
            Self::Block => 0,
            Self::ReviewNow => 1,
            Self::Later => 2,
            Self::Info => 3,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Block => "block",
            Self::ReviewNow => "review-now",
            Self::Later => "later",
            Self::Info => "info",
        }
    }
}
