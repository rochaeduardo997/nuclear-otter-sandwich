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

    pub fn failing() -> Self {
        Self {
            executions: Mutex::new(HashMap::new()),
            should_fail: true,
        }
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
