pub mod cancel_execution;
pub mod enqueue_project_execution;
pub mod find_all_executions;
pub mod find_execution_by_id;
pub mod process_execution_job;

#[cfg(test)]
mod tests {
    use std::collections::{HashMap, VecDeque};
    use std::sync::{Arc, Mutex};

    use chrono::{DateTime, Utc};
    use uuid::Uuid;

    use super::cancel_execution::{SCancelExecutionInput, SCancelExecutionUseCase};
    use super::enqueue_project_execution::{
        SEnqueueProjectExecutionInput, SEnqueueProjectExecutionUseCase,
    };
    use super::process_execution_job::SProcessExecutionJobUseCase;
    use crate::domain::execution::entity::execution::SExecution;
    use crate::domain::execution::execution_repository::IExecutionRepository;
    use crate::domain::execution::value_object::execution_job::SExecutionJob;
    use crate::domain::execution::value_object::execution_status::EExecutionStatus;
    use crate::domain::project::entity::project::SProject;
    use crate::domain::project::project_repository::IProjectRepository;
    use crate::domain::project::value_object::language::ELanguage;
    use crate::domain::queue::queue::IQueue;
    use crate::domain::sandbox::sandbox_runner::{ISandboxRunner, SSandboxInput, SSandboxOutput};

    struct FakeProjectRepo {
        projects: Mutex<HashMap<Uuid, SProject>>,
    }

    impl FakeProjectRepo {
        fn new(initial: Vec<SProject>) -> Self {
            let mut map = HashMap::new();
            for p in initial {
                map.insert(p.id, p);
            }
            Self {
                projects: Mutex::new(map),
            }
        }
    }

    impl IProjectRepository for FakeProjectRepo {
        fn create(
            &self,
            project: SProject,
            _session_id: Uuid,
            _user_id: Option<Uuid>,
        ) -> Result<SProject, anyhow::Error> {
            self.projects
                .lock()
                .unwrap()
                .insert(project.id, project.clone());
            Ok(project)
        }

        fn update(
            &self,
            project: SProject,
            _session_id: Uuid,
            _user_id: Option<Uuid>,
        ) -> Result<SProject, anyhow::Error> {
            self.projects
                .lock()
                .unwrap()
                .insert(project.id, project.clone());
            Ok(project)
        }

        fn find_by_id(&self, project_id: Uuid) -> Result<Option<SProject>, anyhow::Error> {
            Ok(self.projects.lock().unwrap().get(&project_id).cloned())
        }
    }

    struct FakeExecutionRepo {
        executions: Mutex<HashMap<Uuid, SExecution>>,
    }

    impl FakeExecutionRepo {
        fn new() -> Self {
            Self {
                executions: Mutex::new(HashMap::new()),
            }
        }
    }

    impl IExecutionRepository for FakeExecutionRepo {
        fn create(&self, execution: SExecution) -> Result<SExecution, anyhow::Error> {
            self.executions
                .lock()
                .unwrap()
                .insert(execution.id, execution.clone());
            Ok(execution)
        }

        fn update(&self, execution: SExecution) -> Result<SExecution, anyhow::Error> {
            self.executions
                .lock()
                .unwrap()
                .insert(execution.id, execution.clone());
            Ok(execution)
        }

        fn update_status(
            &self,
            execution_id: Uuid,
            status: EExecutionStatus,
        ) -> Result<SExecution, anyhow::Error> {
            let mut guard = self.executions.lock().unwrap();
            let exec = guard
                .get_mut(&execution_id)
                .ok_or_else(|| anyhow::anyhow!("execution not found"))?;
            exec.status = status;
            Ok(exec.clone())
        }

        fn find_by_id(&self, execution_id: Uuid) -> Result<Option<SExecution>, anyhow::Error> {
            Ok(self.executions.lock().unwrap().get(&execution_id).cloned())
        }

        fn find_all(&self, project_id: Uuid) -> Result<Vec<SExecution>, anyhow::Error> {
            Ok(self
                .executions
                .lock()
                .unwrap()
                .values()
                .filter(|e| e.project_id == project_id)
                .cloned()
                .collect())
        }

        fn cancel(
            &self,
            execution_id: Uuid,
            user_id: Uuid,
            cancelled_at: DateTime<Utc>,
        ) -> Result<SExecution, anyhow::Error> {
            let mut guard = self.executions.lock().unwrap();
            let exec = guard
                .get_mut(&execution_id)
                .ok_or_else(|| anyhow::anyhow!("execution not found"))?;
            exec.cancel(user_id, cancelled_at)?;
            Ok(exec.clone())
        }
    }

    struct FakeQueue {
        jobs: Mutex<VecDeque<SExecutionJob>>,
    }

    impl FakeQueue {
        fn new() -> Self {
            Self {
                jobs: Mutex::new(VecDeque::new()),
            }
        }
    }

    impl IQueue<SExecutionJob> for FakeQueue {
        fn enqueue(&self, job: SExecutionJob) -> Result<(), anyhow::Error> {
            self.jobs.lock().unwrap().push_back(job);
            Ok(())
        }

        fn dequeue(&self) -> Result<Option<SExecutionJob>, anyhow::Error> {
            Ok(self.jobs.lock().unwrap().pop_front())
        }

        fn cancel(&self, job_id: Uuid) -> Result<(), anyhow::Error> {
            self.jobs.lock().unwrap().retain(|j| j.execution_id != job_id);
            Ok(())
        }
    }

    struct FakeSandboxRunner {
        output: SSandboxOutput,
    }

    impl ISandboxRunner for FakeSandboxRunner {
        fn run(&self, _input: SSandboxInput) -> Result<SSandboxOutput, anyhow::Error> {
            Ok(self.output.clone())
        }
    }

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
        let project_repo = Arc::new(FakeProjectRepo::new(vec![project.clone()]));
        let execution_repo = Arc::new(FakeExecutionRepo::new());
        let queue = Arc::new(FakeQueue::new());
        let sandbox = Arc::new(FakeSandboxRunner {
            output: SSandboxOutput {
                exit_code: Some(0),
                stdout: "hello\n".to_string(),
                stderr: String::new(),
                timed_out: false,
            },
        });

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
        let process_uc = SProcessExecutionJobUseCase::new(
            project_repo,
            execution_repo,
            sandbox,
            Some(30),
        );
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
        let project_repo = Arc::new(FakeProjectRepo::new(vec![project.clone()]));
        let execution_repo = Arc::new(FakeExecutionRepo::new());
        let queue = Arc::new(FakeQueue::new());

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
        let project_repo = Arc::new(FakeProjectRepo::new(vec![project.clone()]));
        let execution_repo = Arc::new(FakeExecutionRepo::new());
        let queue = Arc::new(FakeQueue::new());
        let sandbox = Arc::new(FakeSandboxRunner {
            output: SSandboxOutput {
                exit_code: None,
                stdout: String::new(),
                stderr: "killed".to_string(),
                timed_out: true,
            },
        });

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
        let process_uc = SProcessExecutionJobUseCase::new(
            project_repo,
            execution_repo,
            sandbox,
            Some(5),
        );
        let finished = process_uc.execute(job).unwrap();

        assert_eq!(finished.status, EExecutionStatus::TimedOut);
        assert_eq!(finished.error_code.as_deref(), Some("EXECUTION_TIMED_OUT"));
    }
}
