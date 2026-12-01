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

    pub async fn execute(
        &self,
        input: SCancelExecutionInput,
    ) -> Result<SExecution, anyhow::Error> {
        let mut execution = self
            .execution_repo
            .find_by_id(input.execution_id)?
            .ok_or_else(|| anyhow::anyhow!("execution not found"))?;

        let cancelled_at = Utc::now();
        execution.cancel(input.user_id, cancelled_at)?;

        self.queue.cancel(input.execution_id).await?;

        self.execution_repo
            .cancel(input.execution_id, input.user_id, cancelled_at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::execution::value_object::execution_status::EExecutionStatus;
    use crate::shared::mocks::execution_repository::FakeExecutionRepository;
    use crate::shared::mocks::queue::FakeExecutionQueue;

    fn sample_execution(status: EExecutionStatus) -> SExecution {
        SExecution {
            id: uuid::Uuid::new_v4(),
            project_id: uuid::Uuid::new_v4(),
            session_id: uuid::Uuid::new_v4(),
            user_id: None,
            status,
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

    #[tokio::test]
    async fn cancels_queued_execution_removes_from_queue_and_sets_metadata() {
        let execution = sample_execution(EExecutionStatus::Queued);
        let execution_repo =
            Arc::new(FakeExecutionRepository::with_executions(vec![execution.clone()]));
        let queue = Arc::new(FakeExecutionQueue::new());
        queue
            .enqueue(SExecutionJob {
                execution_id: execution.id,
                project_id: execution.project_id,
                session_id: execution.session_id,
            })
            .await
            .unwrap();

        let user_id = uuid::Uuid::new_v4();
        let use_case = SCancelExecutionUseCase::new(execution_repo, queue.clone());
        let cancelled = use_case
            .execute(SCancelExecutionInput {
                execution_id: execution.id,
                user_id,
            })
            .await
            .unwrap();

        assert_eq!(cancelled.status, EExecutionStatus::Cancelled);
        assert_eq!(cancelled.cancelled_by, Some(user_id));
        assert!(cancelled.cancelled_at.is_some());
        assert!(cancelled.finished_at.is_some());
        assert!(queue.dequeue().await.unwrap().is_none());
    }

    #[tokio::test]
    async fn cancels_running_execution() {
        let execution = sample_execution(EExecutionStatus::Running);
        let execution_repo =
            Arc::new(FakeExecutionRepository::with_executions(vec![execution.clone()]));
        let queue = Arc::new(FakeExecutionQueue::new());
        let user_id = uuid::Uuid::new_v4();

        let cancelled = SCancelExecutionUseCase::new(execution_repo, queue)
            .execute(SCancelExecutionInput {
                execution_id: execution.id,
                user_id,
            })
            .await
            .unwrap();

        assert_eq!(cancelled.status, EExecutionStatus::Cancelled);
        assert_eq!(cancelled.cancelled_by, Some(user_id));
    }

    #[tokio::test]
    async fn returns_error_when_execution_does_not_exist() {
        let execution_repo = Arc::new(FakeExecutionRepository::new());
        let queue = Arc::new(FakeExecutionQueue::new());
        let use_case = SCancelExecutionUseCase::new(execution_repo, queue);

        let result = use_case
            .execute(SCancelExecutionInput {
                execution_id: uuid::Uuid::new_v4(),
                user_id: uuid::Uuid::new_v4(),
            })
            .await;

        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("execution not found")
        );
    }

    #[tokio::test]
    async fn returns_error_when_execution_already_finished() {
        let execution = sample_execution(EExecutionStatus::Success);
        let execution_repo =
            Arc::new(FakeExecutionRepository::with_executions(vec![execution.clone()]));
        let queue = Arc::new(FakeExecutionQueue::new());
        let use_case = SCancelExecutionUseCase::new(execution_repo, queue);

        let result = use_case
            .execute(SCancelExecutionInput {
                execution_id: execution.id,
                user_id: uuid::Uuid::new_v4(),
            })
            .await;

        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("cannot be cancelled")
        );
    }

    #[tokio::test]
    async fn returns_error_when_repository_fails() {
        let execution_repo = Arc::new(FakeExecutionRepository::failing());
        let queue = Arc::new(FakeExecutionQueue::new());
        let use_case = SCancelExecutionUseCase::new(execution_repo, queue);

        let result = use_case
            .execute(SCancelExecutionInput {
                execution_id: uuid::Uuid::new_v4(),
                user_id: uuid::Uuid::new_v4(),
            })
            .await;

        assert!(result.is_err());
    }
}
