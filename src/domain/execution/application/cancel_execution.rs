use std::sync::Arc;

use chrono::Utc;

use crate::domain::execution::entity::execution::SExecution;
use crate::domain::execution::execution_repository::IExecutionRepository;
use crate::domain::execution::value_object::execution_job::SExecutionJob;
use crate::domain::queue::queue::IQueue;

#[derive(Debug, Clone)]
pub struct SCancelExecutionInput {
    pub execution_id: uuid::Uuid,
    pub user_id: uuid::Uuid,
}

pub struct SCancelExecutionUseCase {
    execution_repo: Arc<dyn IExecutionRepository>,
    queue: Arc<dyn IQueue<SExecutionJob>>,
}

impl SCancelExecutionUseCase {
    pub fn new(
        execution_repo: Arc<dyn IExecutionRepository>,
        queue: Arc<dyn IQueue<SExecutionJob>>,
    ) -> Self {
        Self {
            execution_repo,
            queue,
        }
    }

    pub fn execute(&self, input: SCancelExecutionInput) -> Result<SExecution, anyhow::Error> {
        let mut execution = self
            .execution_repo
            .find_by_id(input.execution_id)?
            .ok_or_else(|| anyhow::anyhow!("execution not found"))?;

        let cancelled_at = Utc::now();
        execution.cancel(input.user_id, cancelled_at)?;

        self.queue.cancel(input.execution_id)?;

        self.execution_repo
            .cancel(input.execution_id, input.user_id, cancelled_at)
    }
}
