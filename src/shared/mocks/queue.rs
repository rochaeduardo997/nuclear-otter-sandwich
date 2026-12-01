use std::collections::VecDeque;
use std::sync::Mutex;

use async_trait::async_trait;
use uuid::Uuid;

use crate::domain::execution::value_object::execution_job::SExecutionJob;
use crate::domain::queue::queue::IQueue;

pub struct FakeExecutionQueue {
    jobs: Mutex<VecDeque<SExecutionJob>>,
    should_fail: bool,
}

impl FakeExecutionQueue {
    pub fn new() -> Self {
        Self {
            jobs: Mutex::new(VecDeque::new()),
            should_fail: false,
        }
    }

    pub fn failing() -> Self {
        Self {
            jobs: Mutex::new(VecDeque::new()),
            should_fail: true,
        }
    }
}

#[async_trait]
impl IQueue<SExecutionJob> for FakeExecutionQueue {
    async fn enqueue(&self, job: SExecutionJob) -> Result<(), anyhow::Error> {
        if self.should_fail {
            return Err(anyhow::anyhow!("queue unavailable"));
        }
        self.jobs.lock().unwrap().push_back(job);
        Ok(())
    }

    async fn dequeue(&self) -> Result<Option<SExecutionJob>, anyhow::Error> {
        if self.should_fail {
            return Err(anyhow::anyhow!("queue unavailable"));
        }
        Ok(self.jobs.lock().unwrap().pop_front())
    }

    async fn cancel(&self, job_id: Uuid) -> Result<(), anyhow::Error> {
        if self.should_fail {
            return Err(anyhow::anyhow!("queue unavailable"));
        }
        self.jobs
            .lock()
            .unwrap()
            .retain(|j| j.execution_id != job_id);
        Ok(())
    }
}
