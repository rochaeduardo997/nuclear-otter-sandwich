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

#[cfg(test)]
mod tests {
    use chrono::Utc;

    use super::*;
    use crate::domain::execution::value_object::execution_status::EExecutionStatus;
    use crate::shared::mocks::execution_repository::FakeExecutionRepository;

    fn sample_execution(project_id: uuid::Uuid) -> SExecution {
        SExecution {
            id: uuid::Uuid::new_v4(),
            project_id,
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
    fn returns_only_executions_for_given_project() {
        let project_a = uuid::Uuid::new_v4();
        let project_b = uuid::Uuid::new_v4();
        let exec_a1 = sample_execution(project_a);
        let exec_a2 = sample_execution(project_a);
        let exec_b = sample_execution(project_b);
        let execution_repo = Arc::new(FakeExecutionRepository::with_executions(vec![
            exec_a1.clone(),
            exec_a2.clone(),
            exec_b,
        ]));
        let use_case = SFindAllExecutionsUseCase::new(execution_repo);

        let mut found = use_case
            .execute(project_a)
            .expect("should list executions");
        found.sort_by_key(|e| e.id);

        let mut expected_ids = vec![exec_a1.id, exec_a2.id];
        expected_ids.sort();

        assert_eq!(found.len(), 2);
        assert_eq!(found[0].id, expected_ids[0]);
        assert_eq!(found[1].id, expected_ids[1]);
    }

    #[test]
    fn returns_empty_when_none_for_project() {
        let execution_repo = Arc::new(FakeExecutionRepository::new());
        let use_case = SFindAllExecutionsUseCase::new(execution_repo);

        let found = use_case
            .execute(uuid::Uuid::new_v4())
            .expect("should not error");

        assert!(found.is_empty());
    }

    #[test]
    fn returns_error_when_repository_fails() {
        let execution_repo = Arc::new(FakeExecutionRepository::failing());
        let use_case = SFindAllExecutionsUseCase::new(execution_repo);

        let result = use_case.execute(uuid::Uuid::new_v4());

        assert!(result.is_err());
    }
}
