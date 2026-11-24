use std::sync::Arc;

use crate::domain::execution::entity::execution::SExecution;
use crate::domain::execution::execution_repository::IExecutionRepository;

pub struct SFindAllExecutionsUseCase {
    execution_repo: Arc<dyn IExecutionRepository>,
}

impl SFindAllExecutionsUseCase {
    pub fn new(execution_repo: Arc<dyn IExecutionRepository>) -> Self {
        Self { execution_repo }
    }

    pub fn execute(&self, project_id: uuid::Uuid) -> Result<Vec<SExecution>, anyhow::Error> {
        self.execution_repo.find_all(project_id)
    }
}
