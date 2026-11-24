use std::sync::Arc;

use crate::domain::execution::entity::execution::SExecution;
use crate::domain::execution::execution_repository::IExecutionRepository;

pub struct SFindExecutionByIdUseCase {
    execution_repo: Arc<dyn IExecutionRepository>,
}

impl SFindExecutionByIdUseCase {
    pub fn new(execution_repo: Arc<dyn IExecutionRepository>) -> Self {
        Self { execution_repo }
    }

    pub fn execute(&self, execution_id: uuid::Uuid) -> Result<Option<SExecution>, anyhow::Error> {
        self.execution_repo.find_by_id(execution_id)
    }
}
