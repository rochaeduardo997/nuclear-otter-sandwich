use chrono::{DateTime, Utc};

use crate::domain::execution::entity::execution::SExecution;
use crate::domain::execution::value_object::execution_status::EExecutionStatus;

pub trait IExecutionRepository: Send + Sync {
    fn create(&self, execution: SExecution) -> Result<SExecution, anyhow::Error>;
    fn update(&self, execution: SExecution) -> Result<SExecution, anyhow::Error>;
    fn update_status(
        &self,
        execution_id: uuid::Uuid,
        status: EExecutionStatus,
    ) -> Result<SExecution, anyhow::Error>;
    fn find_by_id(&self, execution_id: uuid::Uuid) -> Result<Option<SExecution>, anyhow::Error>;
    fn find_all(&self, project_id: uuid::Uuid) -> Result<Vec<SExecution>, anyhow::Error>;
    fn cancel(
        &self,
        execution_id: uuid::Uuid,
        user_id: uuid::Uuid,
        cancelled_at: DateTime<Utc>,
    ) -> Result<SExecution, anyhow::Error>;
}
