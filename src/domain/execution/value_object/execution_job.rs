#[derive(Debug, Clone)]
pub struct SExecutionJob {
    pub execution_id: uuid::Uuid,
    pub project_id: uuid::Uuid,
    pub session_id: uuid::Uuid,
}
