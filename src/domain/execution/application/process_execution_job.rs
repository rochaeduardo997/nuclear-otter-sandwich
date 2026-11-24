use std::sync::Arc;

use chrono::Utc;

use crate::domain::execution::entity::execution::SExecution;
use crate::domain::execution::execution_repository::IExecutionRepository;
use crate::domain::execution::value_object::execution_job::SExecutionJob;
use crate::domain::execution::value_object::execution_status::EExecutionStatus;
use crate::domain::project::project_repository::IProjectRepository;
use crate::domain::sandbox::sandbox_runner::{ISandboxRunner, SSandboxInput};

pub struct SProcessExecutionJobUseCase {
    project_repo: Arc<dyn IProjectRepository>,
    execution_repo: Arc<dyn IExecutionRepository>,
    sandbox_runner: Arc<dyn ISandboxRunner>,
    default_timeout_secs: Option<u64>,
}

impl SProcessExecutionJobUseCase {
    pub fn new(
        project_repo: Arc<dyn IProjectRepository>,
        execution_repo: Arc<dyn IExecutionRepository>,
        sandbox_runner: Arc<dyn ISandboxRunner>,
        default_timeout_secs: Option<u64>,
    ) -> Self {
        Self {
            project_repo,
            execution_repo,
            sandbox_runner,
            default_timeout_secs,
        }
    }

    pub fn execute(&self, job: SExecutionJob) -> Result<SExecution, anyhow::Error> {
        let mut execution = self
            .execution_repo
            .find_by_id(job.execution_id)?
            .ok_or_else(|| anyhow::anyhow!("execution not found"))?;

        if execution.status != EExecutionStatus::Queued {
            return Ok(execution);
        }

        execution.status = EExecutionStatus::Running;
        execution.started_at = Some(Utc::now());
        execution = self.execution_repo.update(execution)?;

        let project = match self.project_repo.find_by_id(job.project_id)? {
            Some(project) => project,
            None => {
                execution.status = EExecutionStatus::Failure;
                execution.finished_at = Some(Utc::now());
                execution.error_code = Some("PROJECT_NOT_FOUND".to_string());
                execution.error_message = Some("project not found".to_string());
                return self.execution_repo.update(execution);
            }
        };

        let sandbox_input = SSandboxInput {
            execution_id: execution.id,
            language: project.language,
            folders: project.folders,
            execution_code: execution.execution_code.clone(),
            timeout_secs: self.default_timeout_secs,
        };

        match self.sandbox_runner.run(sandbox_input) {
            Ok(output) => {
                execution.finished_at = Some(Utc::now());
                execution.exit_code = output.exit_code;
                execution.stdout = Some(output.stdout);
                execution.stderr = Some(output.stderr);

                if output.timed_out {
                    execution.status = EExecutionStatus::TimedOut;
                    execution.error_code = Some("EXECUTION_TIMED_OUT".to_string());
                    execution.error_message = Some("sandbox execution timed out".to_string());
                } else if output.exit_code == Some(0) {
                    execution.status = EExecutionStatus::Success;
                } else {
                    execution.status = EExecutionStatus::Failure;
                    execution.error_code = Some("NON_ZERO_EXIT_CODE".to_string());
                }
            }
            Err(err) => {
                execution.finished_at = Some(Utc::now());
                execution.status = EExecutionStatus::Failure;
                execution.error_code = Some("SANDBOX_ERROR".to_string());
                execution.error_message = Some(err.to_string());
            }
        }

        self.execution_repo.update(execution)
    }
}
