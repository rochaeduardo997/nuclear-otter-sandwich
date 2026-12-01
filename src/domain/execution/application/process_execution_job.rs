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

    pub async fn execute(&self, job: SExecutionJob) -> Result<SExecution, anyhow::Error> {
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

        let project = match self.project_repo.find_by_id(job.project_id).await? {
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

        match self.sandbox_runner.run(sandbox_input).await {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::project::entity::project::SProject;
    use crate::domain::project::value_object::language::ELanguage;
    use crate::domain::sandbox::sandbox_runner::SSandboxOutput;
    use crate::shared::mocks::execution_repository::FakeExecutionRepository;
    use crate::shared::mocks::project_repository::FakeProjectRepository;
    use crate::shared::mocks::sandbox_runner::FakeSandboxRunner;

    fn sample_project() -> SProject {
        SProject {
            id: uuid::Uuid::new_v4(),
            session_id: uuid::Uuid::new_v4(),
            name: "demo".to_string(),
            language: ELanguage::PY,
            folders: vec![],
        }
    }

    fn sample_execution(project: &SProject, status: EExecutionStatus) -> SExecution {
        SExecution {
            id: uuid::Uuid::new_v4(),
            project_id: project.id,
            session_id: project.session_id,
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

    fn job_for(execution: &SExecution) -> SExecutionJob {
        SExecutionJob {
            execution_id: execution.id,
            project_id: execution.project_id,
            session_id: execution.session_id,
        }
    }

    #[tokio::test]
    async fn marks_success_when_sandbox_exits_zero() {
        let project = sample_project();
        let execution = sample_execution(&project, EExecutionStatus::Queued);
        let project_repo = Arc::new(FakeProjectRepository::with_projects(vec![project]));
        let execution_repo =
            Arc::new(FakeExecutionRepository::with_executions(vec![execution.clone()]));
        let sandbox = Arc::new(FakeSandboxRunner::succeeding(SSandboxOutput {
            exit_code: Some(0),
            stdout: "hello\n".to_string(),
            stderr: String::new(),
            timed_out: false,
        }));

        let finished = SProcessExecutionJobUseCase::new(
            project_repo,
            execution_repo,
            sandbox,
            Some(30),
        )
        .execute(job_for(&execution))
        .await
        .unwrap();

        assert_eq!(finished.status, EExecutionStatus::Success);
        assert_eq!(finished.exit_code, Some(0));
        assert_eq!(finished.stdout.as_deref(), Some("hello\n"));
        assert!(finished.started_at.is_some());
        assert!(finished.finished_at.is_some());
    }

    #[tokio::test]
    async fn marks_failure_on_non_zero_exit() {
        let project = sample_project();
        let execution = sample_execution(&project, EExecutionStatus::Queued);
        let project_repo = Arc::new(FakeProjectRepository::with_projects(vec![project]));
        let execution_repo =
            Arc::new(FakeExecutionRepository::with_executions(vec![execution.clone()]));
        let sandbox = Arc::new(FakeSandboxRunner::succeeding(SSandboxOutput {
            exit_code: Some(1),
            stdout: String::new(),
            stderr: "boom\n".to_string(),
            timed_out: false,
        }));

        let finished = SProcessExecutionJobUseCase::new(
            project_repo,
            execution_repo,
            sandbox,
            Some(30),
        )
        .execute(job_for(&execution))
        .await
        .unwrap();

        assert_eq!(finished.status, EExecutionStatus::Failure);
        assert_eq!(finished.exit_code, Some(1));
        assert_eq!(finished.error_code.as_deref(), Some("NON_ZERO_EXIT_CODE"));
        assert_eq!(finished.stderr.as_deref(), Some("boom\n"));
    }

    #[tokio::test]
    async fn marks_failure_on_sandbox_error() {
        let project = sample_project();
        let execution = sample_execution(&project, EExecutionStatus::Queued);
        let project_repo = Arc::new(FakeProjectRepository::with_projects(vec![project]));
        let execution_repo =
            Arc::new(FakeExecutionRepository::with_executions(vec![execution.clone()]));
        let sandbox = Arc::new(FakeSandboxRunner::failing("sandbox crashed"));

        let finished = SProcessExecutionJobUseCase::new(
            project_repo,
            execution_repo,
            sandbox,
            Some(30),
        )
        .execute(job_for(&execution))
        .await
        .unwrap();

        assert_eq!(finished.status, EExecutionStatus::Failure);
        assert_eq!(finished.error_code.as_deref(), Some("SANDBOX_ERROR"));
        assert!(
            finished
                .error_message
                .as_deref()
                .unwrap_or_default()
                .contains("sandbox crashed")
        );
    }

    #[tokio::test]
    async fn marks_failure_when_project_is_missing() {
        let project = sample_project();
        let execution = sample_execution(&project, EExecutionStatus::Queued);
        let project_repo = Arc::new(FakeProjectRepository::new());
        let execution_repo =
            Arc::new(FakeExecutionRepository::with_executions(vec![execution.clone()]));
        let sandbox = Arc::new(FakeSandboxRunner::succeeding(SSandboxOutput {
            exit_code: Some(0),
            stdout: String::new(),
            stderr: String::new(),
            timed_out: false,
        }));

        let finished = SProcessExecutionJobUseCase::new(
            project_repo,
            execution_repo,
            sandbox,
            Some(30),
        )
        .execute(job_for(&execution))
        .await
        .unwrap();

        assert_eq!(finished.status, EExecutionStatus::Failure);
        assert_eq!(finished.error_code.as_deref(), Some("PROJECT_NOT_FOUND"));
    }

    #[tokio::test]
    async fn skips_when_execution_is_not_queued() {
        let project = sample_project();
        let execution = sample_execution(&project, EExecutionStatus::Success);
        let project_repo = Arc::new(FakeProjectRepository::with_projects(vec![project]));
        let execution_repo =
            Arc::new(FakeExecutionRepository::with_executions(vec![execution.clone()]));
        let sandbox = Arc::new(FakeSandboxRunner::succeeding(SSandboxOutput {
            exit_code: Some(0),
            stdout: "should-not-run".to_string(),
            stderr: String::new(),
            timed_out: false,
        }));

        let finished = SProcessExecutionJobUseCase::new(
            project_repo,
            execution_repo,
            sandbox,
            Some(30),
        )
        .execute(job_for(&execution))
        .await
        .unwrap();

        assert_eq!(finished.status, EExecutionStatus::Success);
        assert!(finished.stdout.is_none());
    }

    #[tokio::test]
    async fn marks_timed_out_when_sandbox_times_out() {
        let project = sample_project();
        let execution = sample_execution(&project, EExecutionStatus::Queued);
        let project_repo = Arc::new(FakeProjectRepository::with_projects(vec![project]));
        let execution_repo =
            Arc::new(FakeExecutionRepository::with_executions(vec![execution.clone()]));
        let sandbox = Arc::new(FakeSandboxRunner::succeeding(SSandboxOutput {
            exit_code: None,
            stdout: String::new(),
            stderr: "killed".to_string(),
            timed_out: true,
        }));

        let finished =
            SProcessExecutionJobUseCase::new(project_repo, execution_repo, sandbox, Some(5))
                .execute(job_for(&execution))
                .await
                .unwrap();

        assert_eq!(finished.status, EExecutionStatus::TimedOut);
        assert_eq!(finished.error_code.as_deref(), Some("EXECUTION_TIMED_OUT"));
    }

    #[tokio::test]
    async fn returns_error_when_execution_does_not_exist() {
        let project = sample_project();
        let project_repo = Arc::new(FakeProjectRepository::with_projects(vec![project.clone()]));
        let execution_repo = Arc::new(FakeExecutionRepository::new());
        let sandbox = Arc::new(FakeSandboxRunner::succeeding(SSandboxOutput {
            exit_code: Some(0),
            stdout: String::new(),
            stderr: String::new(),
            timed_out: false,
        }));

        let result = SProcessExecutionJobUseCase::new(
            project_repo,
            execution_repo,
            sandbox,
            Some(30),
        )
        .execute(SExecutionJob {
            execution_id: uuid::Uuid::new_v4(),
            project_id: project.id,
            session_id: project.session_id,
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
}
