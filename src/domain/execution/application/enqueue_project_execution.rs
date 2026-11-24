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

    pub fn execute(
        &self,
        input: SEnqueueProjectExecutionInput,
    ) -> Result<SExecution, anyhow::Error> {
        let project = self
            .project_repo
            .find_by_id(input.project_id)?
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

        self.queue.enqueue(job)?;

        Ok(created)
    }
}
