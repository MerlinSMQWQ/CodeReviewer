use serde::{Deserialize, Serialize};

use crate::Finding;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConversationRole {
    User,
    Assistant,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConversationTurn {
    pub role: ConversationRole,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReviewSession {
    pub session_id: String,
    pub repo_root: String,
    pub scope: String,
    pub findings: Vec<Finding>,
    pub profiler_summary: Option<String>,
    pub conversation: Vec<ConversationTurn>,
}

impl ReviewSession {
    pub fn new(
        session_id: String,
        repo_root: String,
        scope: String,
        findings: Vec<Finding>,
        profiler_summary: Option<String>,
    ) -> Self {
        Self {
            session_id,
            repo_root,
            scope,
            findings,
            profiler_summary,
            conversation: Vec::new(),
        }
    }

    pub fn add_turn(&mut self, role: ConversationRole, content: impl Into<String>) {
        self.conversation.push(ConversationTurn {
            role,
            content: content.into(),
        });
    }
}
