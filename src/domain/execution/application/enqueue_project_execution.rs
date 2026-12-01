use std::sync::Arc;

use chrono::Utc;

use crate::domain::execution::entity::execution::SExecution;
use crate::domain::execution::execution_repository::IExecutionRepository;
use crate::domain::execution::value_object::execution_job::SExecutionJob;
use crate::domain::execution::value_object::execution_status::EExecutionStatus;
use crate::domain::project::project_repository::IProjectRepository;
use crate::domain::queue::queue::IQueue;

#[derive(Debug, Clone)]
pub struct SEnqueueProjectExecutionInput {
    pub project_id: uuid::Uuid,
    pub session_id: uuid::Uuid,
    pub user_id: Option<uuid::Uuid>,
    pub execution_code: String,
}

pub struct SEnqueueProjectExecutionUseCase {
    project_repo: Arc<dyn IProjectRepository>,
    execution_repo: Arc<dyn IExecutionRepository>,
    queue: Arc<dyn IQueue<SExecutionJob>>,
}

impl SEnqueueProjectExecutionUseCase {
    pub fn new(
        project_repo: Arc<dyn IProjectRepository>,
        execution_repo: Arc<dyn IExecutionRepository>,
        queue: Arc<dyn IQueue<SExecutionJob>>,
    ) -> Self {
        Self {
            project_repo,
            execution_repo,
            queue,
        }
    }

    pub async fn execute(
        &self,
        input: SEnqueueProjectExecutionInput,
    ) -> Result<SExecution, anyhow::Error> {
        let project = self
            .project_repo
            .find_meta_by_id(input.project_id)
            .await?
            .ok_or_else(|| anyhow::anyhow!("project not found"))?;

        let execution = SExecution {
            id: uuid::Uuid::new_v4(),
            project_id: project.id,
            session_id: input.session_id,
            user_id: input.user_id,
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
            execution_code: input.execution_code,
        };

        let created = self.execution_repo.create(execution)?;

        let job = SExecutionJob {
            execution_id: created.id,
            project_id: created.project_id,
            session_id: created.session_id,
        };

        self.queue.enqueue(job).await?;

        Ok(created)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::project::entity::project::SProject;
    use crate::domain::project::value_object::language::ELanguage;
    use crate::shared::mocks::execution_repository::FakeExecutionRepository;
    use crate::shared::mocks::project_repository::FakeProjectRepository;
    use crate::shared::mocks::queue::FakeExecutionQueue;

    fn sample_project() -> SProject {
        SProject {
            id: uuid::Uuid::new_v4(),
            session_id: uuid::Uuid::new_v4(),
            name: "demo".to_string(),
            language: ELanguage::PY,
            folders: vec![],
        }
    }

    #[tokio::test]
    async fn creates_queued_execution_and_puts_job_in_queue() {
        let project = sample_project();
        let project_repo = Arc::new(FakeProjectRepository::with_projects(vec![project.clone()]));
        let execution_repo = Arc::new(FakeExecutionRepository::new());
        let queue = Arc::new(FakeExecutionQueue::new());

        let use_case = SEnqueueProjectExecutionUseCase::new(
            project_repo,
            execution_repo.clone(),
            queue.clone(),
        );
        let execution = use_case
            .execute(SEnqueueProjectExecutionInput {
                project_id: project.id,
                session_id: project.session_id,
                user_id: None,
                execution_code: "python main.py".to_string(),
            })
            .await
            .expect("should enqueue execution");

        assert_eq!(execution.status, EExecutionStatus::Queued);
        assert_eq!(execution.project_id, project.id);
        assert_eq!(execution_repo.count(), 1);

        let job = queue
            .dequeue()
            .await
            .unwrap()
            .expect("job should be queued");
        assert_eq!(job.execution_id, execution.id);
        assert_eq!(job.project_id, project.id);
    }

    #[tokio::test]
    async fn returns_error_when_project_does_not_exist() {
        let project_repo = Arc::new(FakeProjectRepository::new());
        let execution_repo = Arc::new(FakeExecutionRepository::new());
        let queue = Arc::new(FakeExecutionQueue::new());

        let use_case =
            SEnqueueProjectExecutionUseCase::new(project_repo, execution_repo.clone(), queue);

        let result = use_case
            .execute(SEnqueueProjectExecutionInput {
                project_id: uuid::Uuid::new_v4(),
                session_id: uuid::Uuid::new_v4(),
                user_id: None,
                execution_code: "python main.py".to_string(),
            })
            .await;

        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("project not found")
        );
        assert_eq!(execution_repo.count(), 0);
    }

    #[tokio::test]
    async fn returns_error_when_project_repository_fails() {
        let project_repo = Arc::new(FakeProjectRepository::failing());
        let execution_repo = Arc::new(FakeExecutionRepository::new());
        let queue = Arc::new(FakeExecutionQueue::new());

        let use_case = SEnqueueProjectExecutionUseCase::new(project_repo, execution_repo, queue);

        let result = use_case
            .execute(SEnqueueProjectExecutionInput {
                project_id: uuid::Uuid::new_v4(),
                session_id: uuid::Uuid::new_v4(),
                user_id: None,
                execution_code: "python main.py".to_string(),
            })
            .await;

        assert!(result.is_err());
    }

    #[tokio::test]
    async fn returns_error_when_execution_repository_fails() {
        let project = sample_project();
        let project_repo = Arc::new(FakeProjectRepository::with_projects(vec![project.clone()]));
        let execution_repo = Arc::new(FakeExecutionRepository::failing());
        let queue = Arc::new(FakeExecutionQueue::new());

        let use_case = SEnqueueProjectExecutionUseCase::new(project_repo, execution_repo, queue);

        let result = use_case
            .execute(SEnqueueProjectExecutionInput {
                project_id: project.id,
                session_id: project.session_id,
                user_id: None,
                execution_code: "python main.py".to_string(),
            })
            .await;

        assert!(result.is_err());
    }

    #[tokio::test]
    async fn returns_error_when_queue_fails() {
        let project = sample_project();
        let project_repo = Arc::new(FakeProjectRepository::with_projects(vec![project.clone()]));
        let execution_repo = Arc::new(FakeExecutionRepository::new());
        let queue = Arc::new(FakeExecutionQueue::failing());

        let use_case =
            SEnqueueProjectExecutionUseCase::new(project_repo, execution_repo.clone(), queue);

        let result = use_case
            .execute(SEnqueueProjectExecutionInput {
                project_id: project.id,
                session_id: project.session_id,
                user_id: None,
                execution_code: "python main.py".to_string(),
            })
            .await;

        assert!(result.is_err());
        assert_eq!(execution_repo.count(), 1);
    }
}
