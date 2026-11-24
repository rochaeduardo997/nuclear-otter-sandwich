pub mod cancel_execution;
pub mod enqueue_project_execution;
pub mod find_all_executions;
pub mod find_execution_by_id;
pub mod process_execution_job;

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use uuid::Uuid;

    use super::cancel_execution::{SCancelExecutionInput, SCancelExecutionUseCase};
    use super::enqueue_project_execution::{
        SEnqueueProjectExecutionInput, SEnqueueProjectExecutionUseCase,
    };
    use super::process_execution_job::SProcessExecutionJobUseCase;
    use crate::domain::execution::value_object::execution_status::EExecutionStatus;
    use crate::domain::project::entity::project::SProject;
    use crate::domain::project::value_object::language::ELanguage;
    use crate::domain::queue::queue::IQueue;
    use crate::domain::sandbox::sandbox_runner::SSandboxOutput;
    use crate::shared::mocks::execution_repository::FakeExecutionRepository;
    use crate::shared::mocks::project_repository::FakeProjectRepository;
    use crate::shared::mocks::queue::FakeExecutionQueue;
    use crate::shared::mocks::sandbox_runner::FakeSandboxRunner;

    fn sample_project() -> SProject {
        SProject {
            id: Uuid::new_v4(),
            session_id: Uuid::new_v4(),
            name: "demo".to_string(),
            language: ELanguage::PY,
            folders: vec![],
        }
    }

    #[test]
    fn enqueue_and_process_success() {
        let project = sample_project();
        let project_repo = Arc::new(FakeProjectRepository::with_projects(vec![project.clone()]));
        let execution_repo = Arc::new(FakeExecutionRepository::new());
        let queue = Arc::new(FakeExecutionQueue::new());
        let sandbox = Arc::new(FakeSandboxRunner::succeeding(SSandboxOutput {
            exit_code: Some(0),
            stdout: "hello\n".to_string(),
            stderr: String::new(),
            timed_out: false,
        }));

        let enqueue_uc = SEnqueueProjectExecutionUseCase::new(
            project_repo.clone(),
            execution_repo.clone(),
            queue.clone(),
        );
        let execution = enqueue_uc
            .execute(SEnqueueProjectExecutionInput {
                project_id: project.id,
                session_id: project.session_id,
                user_id: None,
                execution_code: "python main.py".to_string(),
            })
            .unwrap();

        assert_eq!(execution.status, EExecutionStatus::Queued);

        let job = queue.dequeue().unwrap().expect("job should be queued");
        let process_uc =
            SProcessExecutionJobUseCase::new(project_repo, execution_repo, sandbox, Some(30));
        let finished = process_uc.execute(job).unwrap();

        assert_eq!(finished.status, EExecutionStatus::Success);
        assert_eq!(finished.exit_code, Some(0));
        assert_eq!(finished.stdout.as_deref(), Some("hello\n"));
        assert!(finished.started_at.is_some());
        assert!(finished.finished_at.is_some());
    }

    #[test]
    fn cancel_queued_execution_removes_from_queue_and_sets_metadata() {
        let project = sample_project();
        let project_repo = Arc::new(FakeProjectRepository::with_projects(vec![project.clone()]));
        let execution_repo = Arc::new(FakeExecutionRepository::new());
        let queue = Arc::new(FakeExecutionQueue::new());

        let enqueue_uc = SEnqueueProjectExecutionUseCase::new(
            project_repo,
            execution_repo.clone(),
            queue.clone(),
        );
        let execution = enqueue_uc
            .execute(SEnqueueProjectExecutionInput {
                project_id: project.id,
                session_id: project.session_id,
                user_id: None,
                execution_code: "python main.py".to_string(),
            })
            .unwrap();

        let user_id = Uuid::new_v4();
        let cancel_uc = SCancelExecutionUseCase::new(execution_repo, queue.clone());
        let cancelled = cancel_uc
            .execute(SCancelExecutionInput {
                execution_id: execution.id,
                user_id,
            })
            .unwrap();

        assert_eq!(cancelled.status, EExecutionStatus::Cancelled);
        assert_eq!(cancelled.cancelled_by, Some(user_id));
        assert!(cancelled.cancelled_at.is_some());
        assert!(queue.dequeue().unwrap().is_none());
    }

    #[test]
    fn process_timeout_marks_timed_out() {
        let project = sample_project();
        let project_repo = Arc::new(FakeProjectRepository::with_projects(vec![project.clone()]));
        let execution_repo = Arc::new(FakeExecutionRepository::new());
        let queue = Arc::new(FakeExecutionQueue::new());
        let sandbox = Arc::new(FakeSandboxRunner::succeeding(SSandboxOutput {
            exit_code: None,
            stdout: String::new(),
            stderr: "killed".to_string(),
            timed_out: true,
        }));

        let enqueue_uc = SEnqueueProjectExecutionUseCase::new(
            project_repo.clone(),
            execution_repo.clone(),
            queue.clone(),
        );
        enqueue_uc
            .execute(SEnqueueProjectExecutionInput {
                project_id: project.id,
                session_id: project.session_id,
                user_id: None,
                execution_code: "python loop.py".to_string(),
            })
            .unwrap();

        let job = queue.dequeue().unwrap().unwrap();
        let process_uc =
            SProcessExecutionJobUseCase::new(project_repo, execution_repo, sandbox, Some(5));
        let finished = process_uc.execute(job).unwrap();

        assert_eq!(finished.status, EExecutionStatus::TimedOut);
        assert_eq!(finished.error_code.as_deref(), Some("EXECUTION_TIMED_OUT"));
    }
}
