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

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;
    use crate::domain::execution::value_object::execution_status::EExecutionStatus;
    use crate::shared::mocks::execution_repository::FakeExecutionRepository;

    fn sample_execution() -> SExecution {
        SExecution {
            id: uuid::Uuid::new_v4(),
            project_id: uuid::Uuid::new_v4(),
            session_id: uuid::Uuid::new_v4(),
            user_id: None,
            status: EExecutionStatus::Queued,
            queued_at: Utc::now(),
            started_at: None,
            finished_at: None,
            cancelled_by: None,
            cancelled_at: None,
            exit_code: None,
            stdout: None,
            stderr: None,
            error_code: None,
            error_message: None,
            execution_code: "python main.py".to_string(),
        }
    }

    #[test]
    fn returns_execution_when_found() {
        let execution = sample_execution();
        let execution_repo =
            Arc::new(FakeExecutionRepository::with_executions(vec![execution.clone()]));
        let use_case = SFindExecutionByIdUseCase::new(execution_repo);

        let found = use_case
            .execute(execution.id)
            .expect("should find execution")
            .expect("execution should exist");

        assert_eq!(found.id, execution.id);
        assert_eq!(found.project_id, execution.project_id);
        assert_eq!(found.status, EExecutionStatus::Queued);
    }

    #[test]
    fn returns_none_when_missing() {
        let execution_repo = Arc::new(FakeExecutionRepository::new());
        let use_case = SFindExecutionByIdUseCase::new(execution_repo);

        let found = use_case
            .execute(uuid::Uuid::new_v4())
            .expect("should not error");

        assert!(found.is_none());
    }

    #[test]
    fn returns_error_when_repository_fails() {
        let execution_repo = Arc::new(FakeExecutionRepository::failing());
        let use_case = SFindExecutionByIdUseCase::new(execution_repo);

        let result = use_case.execute(uuid::Uuid::new_v4());

        assert!(result.is_err());
    }
}
