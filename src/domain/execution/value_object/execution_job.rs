use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SExecutionJob {
    pub execution_id: uuid::Uuid,
    pub project_id: uuid::Uuid,
    pub session_id: uuid::Uuid,
}
