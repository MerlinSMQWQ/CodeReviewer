pub mod dialogue;
pub mod finding;
pub mod orchestrator;
pub mod prioritizer;
pub mod session;
pub mod verdict;

pub use dialogue::answer_follow_up;
pub use finding::{EvidenceRef, Finding, FindingCategory};
pub use orchestrator::{ReviewBundle, build_session_from_bundle};
pub use prioritizer::{assert_high_severity_evidence, prioritize_findings};
pub use session::{ConversationRole, ConversationTurn, ReviewSession};
pub use verdict::VerdictLevel;
