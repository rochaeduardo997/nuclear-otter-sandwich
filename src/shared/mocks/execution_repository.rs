use std::collections::HashMap;
use std::sync::Mutex;

use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::domain::execution::entity::execution::SExecution;
use crate::domain::execution::execution_repository::IExecutionRepository;
use crate::domain::execution::value_object::execution_status::EExecutionStatus;

pub struct FakeExecutionRepository {
    executions: Mutex<HashMap<Uuid, SExecution>>,
    should_fail: bool,
}

impl FakeExecutionRepository {
    pub fn new() -> Self {
        Self {
            executions: Mutex::new(HashMap::new()),
            should_fail: false,
        }
    }

    pub fn with_executions(initial: Vec<SExecution>) -> Self {
        let mut map = HashMap::new();
        for execution in initial {
            map.insert(execution.id, execution);
        }
        Self {
            executions: Mutex::new(map),
            should_fail: false,
        }
    }

    pub fn failing() -> Self {
        Self {
            executions: Mutex::new(HashMap::new()),
            should_fail: true,
        }
    }

    pub fn count(&self) -> usize {
        self.executions.lock().unwrap().len()
    }
}

impl IExecutionRepository for FakeExecutionRepository {
    fn create(&self, execution: SExecution) -> Result<SExecution, anyhow::Error> {
        if self.should_fail {
            return Err(anyhow::anyhow!("database unavailable"));
        }
        self.executions
            .lock()
            .unwrap()
            .insert(execution.id, execution.clone());
        Ok(execution)
    }

    fn update(&self, execution: SExecution) -> Result<SExecution, anyhow::Error> {
        if self.should_fail {
            return Err(anyhow::anyhow!("database unavailable"));
        }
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
        if self.should_fail {
            return Err(anyhow::anyhow!("database unavailable"));
        }
        let mut guard = self.executions.lock().unwrap();
        let exec = guard
            .get_mut(&execution_id)
            .ok_or_else(|| anyhow::anyhow!("execution not found"))?;
        exec.status = status;
        Ok(exec.clone())
    }

    fn find_by_id(&self, execution_id: Uuid) -> Result<Option<SExecution>, anyhow::Error> {
        if self.should_fail {
            return Err(anyhow::anyhow!("database unavailable"));
        }
        Ok(self.executions.lock().unwrap().get(&execution_id).cloned())
    }

    fn find_all(&self, project_id: Uuid) -> Result<Vec<SExecution>, anyhow::Error> {
        if self.should_fail {
            return Err(anyhow::anyhow!("database unavailable"));
        }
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
        if self.should_fail {
            return Err(anyhow::anyhow!("database unavailable"));
        }
        let mut guard = self.executions.lock().unwrap();
        let exec = guard
            .get_mut(&execution_id)
            .ok_or_else(|| anyhow::anyhow!("execution not found"))?;
        exec.cancel(user_id, cancelled_at)?;
        Ok(exec.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_execution(project_id: Uuid) -> SExecution {
        SExecution {
            id: Uuid::new_v4(),
            project_id,
            session_id: Uuid::new_v4(),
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
    fn create_persists_execution_and_find_by_id_returns_it() {
        let repo = FakeExecutionRepository::new();
        let execution = sample_execution(Uuid::new_v4());

        let created = repo.create(execution.clone()).expect("create should succeed");

        assert_eq!(created.id, execution.id);
        assert_eq!(repo.count(), 1);

        let found = repo
            .find_by_id(execution.id)
            .expect("find_by_id should succeed")
            .expect("execution should exist");
        assert_eq!(found.status, EExecutionStatus::Queued);
        assert_eq!(found.execution_code, "python main.py");
    }

    #[test]
    fn create_returns_error_when_failing() {
        let repo = FakeExecutionRepository::failing();
        let execution = sample_execution(Uuid::new_v4());

        let result = repo.create(execution);

        assert!(result.is_err());
        assert_eq!(repo.count(), 0);
    }

    #[test]
    fn update_replaces_full_execution_state() {
        let mut execution = sample_execution(Uuid::new_v4());
        let repo = FakeExecutionRepository::with_executions(vec![execution.clone()]);
        execution.status = EExecutionStatus::Success;
        execution.exit_code = Some(0);
        execution.stdout = Some("ok\n".to_string());
        execution.finished_at = Some(Utc::now());

        let updated = repo.update(execution.clone()).expect("update should succeed");

        assert_eq!(updated.status, EExecutionStatus::Success);
        assert_eq!(updated.exit_code, Some(0));
        assert_eq!(updated.stdout.as_deref(), Some("ok\n"));

        let stored = repo.find_by_id(execution.id).unwrap().unwrap();
        assert_eq!(stored.status, EExecutionStatus::Success);
        assert!(stored.finished_at.is_some());
    }

    #[test]
    fn update_returns_error_when_failing() {
        let repo = FakeExecutionRepository::failing();
        let execution = sample_execution(Uuid::new_v4());

        assert!(repo.update(execution).is_err());
    }

    #[test]
    fn update_status_changes_only_status() {
        let execution = sample_execution(Uuid::new_v4());
        let repo = FakeExecutionRepository::with_executions(vec![execution.clone()]);

        let updated = repo
            .update_status(execution.id, EExecutionStatus::Running)
            .expect("update_status should succeed");

        assert_eq!(updated.status, EExecutionStatus::Running);
        assert_eq!(updated.execution_code, execution.execution_code);
        assert!(updated.started_at.is_none());
    }

    #[test]
    fn update_status_returns_error_when_execution_missing() {
        let repo = FakeExecutionRepository::new();

        let result = repo.update_status(Uuid::new_v4(), EExecutionStatus::Running);

        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("execution not found")
        );
    }

    #[test]
    fn update_status_returns_error_when_failing() {
        let repo = FakeExecutionRepository::failing();

        assert!(
            repo.update_status(Uuid::new_v4(), EExecutionStatus::Running)
                .is_err()
        );
    }

    #[test]
    fn find_by_id_returns_none_when_missing() {
        let repo = FakeExecutionRepository::new();

        let found = repo
            .find_by_id(Uuid::new_v4())
            .expect("find_by_id should succeed");

        assert!(found.is_none());
    }

    #[test]
    fn find_by_id_returns_error_when_failing() {
        let repo = FakeExecutionRepository::failing();

        assert!(repo.find_by_id(Uuid::new_v4()).is_err());
    }

    #[test]
    fn find_all_filters_by_project_id() {
        let project_a = Uuid::new_v4();
        let project_b = Uuid::new_v4();
        let exec_a1 = sample_execution(project_a);
        let exec_a2 = sample_execution(project_a);
        let exec_b = sample_execution(project_b);
        let repo = FakeExecutionRepository::with_executions(vec![
            exec_a1.clone(),
            exec_a2.clone(),
            exec_b,
        ]);

        let mut found = repo.find_all(project_a).expect("find_all should succeed");
        found.sort_by_key(|e| e.id);

        let mut expected = vec![exec_a1.id, exec_a2.id];
        expected.sort();

        assert_eq!(found.len(), 2);
        assert_eq!(found[0].id, expected[0]);
        assert_eq!(found[1].id, expected[1]);
    }

    #[test]
    fn find_all_returns_empty_when_no_matches() {
        let repo = FakeExecutionRepository::with_executions(vec![sample_execution(Uuid::new_v4())]);

        let found = repo
            .find_all(Uuid::new_v4())
            .expect("find_all should succeed");

        assert!(found.is_empty());
    }

    #[test]
    fn find_all_returns_error_when_failing() {
        let repo = FakeExecutionRepository::failing();

        assert!(repo.find_all(Uuid::new_v4()).is_err());
    }

    #[test]
    fn cancel_marks_queued_execution_as_cancelled() {
        let execution = sample_execution(Uuid::new_v4());
        let repo = FakeExecutionRepository::with_executions(vec![execution.clone()]);
        let user_id = Uuid::new_v4();
        let cancelled_at = Utc::now();

        let cancelled = repo
            .cancel(execution.id, user_id, cancelled_at)
            .expect("cancel should succeed");

        assert_eq!(cancelled.status, EExecutionStatus::Cancelled);
        assert_eq!(cancelled.cancelled_by, Some(user_id));
        assert_eq!(cancelled.cancelled_at, Some(cancelled_at));
        assert_eq!(cancelled.finished_at, Some(cancelled_at));

        let stored = repo.find_by_id(execution.id).unwrap().unwrap();
        assert_eq!(stored.status, EExecutionStatus::Cancelled);
    }

    #[test]
    fn cancel_allows_running_execution() {
        let mut execution = sample_execution(Uuid::new_v4());
        execution.status = EExecutionStatus::Running;
        let repo = FakeExecutionRepository::with_executions(vec![execution.clone()]);

        let cancelled = repo
            .cancel(execution.id, Uuid::new_v4(), Utc::now())
            .expect("cancel should succeed for running");

        assert_eq!(cancelled.status, EExecutionStatus::Cancelled);
    }

    #[test]
    fn cancel_returns_error_when_execution_missing() {
        let repo = FakeExecutionRepository::new();

        let result = repo.cancel(Uuid::new_v4(), Uuid::new_v4(), Utc::now());

        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("execution not found")
        );
    }

    #[test]
    fn cancel_returns_error_when_status_is_terminal() {
        let mut execution = sample_execution(Uuid::new_v4());
        execution.status = EExecutionStatus::Success;
        let repo = FakeExecutionRepository::with_executions(vec![execution.clone()]);

        let result = repo.cancel(execution.id, Uuid::new_v4(), Utc::now());

        assert!(result.is_err());
        assert!(
            result
                .unwrap_err()
                .to_string()
                .contains("cannot be cancelled")
        );
    }

    #[test]
    fn cancel_returns_error_when_failing() {
        let repo = FakeExecutionRepository::failing();

        assert!(repo.cancel(Uuid::new_v4(), Uuid::new_v4(), Utc::now()).is_err());
    }

    #[test]
    fn with_executions_seeds_initial_state() {
        let first = sample_execution(Uuid::new_v4());
        let second = sample_execution(Uuid::new_v4());
        let repo = FakeExecutionRepository::with_executions(vec![first.clone(), second.clone()]);

        assert_eq!(repo.count(), 2);
        assert!(repo.find_by_id(first.id).unwrap().is_some());
        assert!(repo.find_by_id(second.id).unwrap().is_some());
    }
}
