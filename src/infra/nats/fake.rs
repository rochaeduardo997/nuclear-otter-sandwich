use std::collections::VecDeque;
use std::sync::Mutex;

use async_trait::async_trait;
use uuid::Uuid;

use crate::domain::execution::value_object::execution_job::SExecutionJob;
use crate::domain::queue::queue::IQueue;

#[derive(Debug, Clone)]
pub struct NatsQueueConfig {
    pub url: String,
    pub jobs_subject: String,
}

impl Default for NatsQueueConfig {
    fn default() -> Self {
        Self {
            url: "nats://127.0.0.1:4222".to_string(),
            jobs_subject: "executions.jobs".to_string(),
        }
    }
}

pub struct FakeNatsExecutionQueue {
    config: NatsQueueConfig,
    jobs: Mutex<VecDeque<SExecutionJob>>,
    should_fail: bool,
}

impl FakeNatsExecutionQueue {
    pub fn new(config: NatsQueueConfig) -> Self {
        Self {
            config,
            jobs: Mutex::new(VecDeque::new()),
            should_fail: false,
        }
    }

    pub fn failing(config: NatsQueueConfig) -> Self {
        Self {
            config,
            jobs: Mutex::new(VecDeque::new()),
            should_fail: true,
        }
    }

    pub fn config(&self) -> &NatsQueueConfig {
        &self.config
    }

    pub fn len(&self) -> usize {
        self.jobs.lock().unwrap().len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

#[async_trait]
impl IQueue<SExecutionJob> for FakeNatsExecutionQueue {
    async fn enqueue(&self, job: SExecutionJob) -> Result<(), anyhow::Error> {
        if self.should_fail {
            return Err(anyhow::anyhow!(
                "nats unavailable ({})",
                self.config.jobs_subject
            ));
        }

        let _payload = serde_json::to_vec(&job)?;
        self.jobs.lock().unwrap().push_back(job);
        Ok(())
    }

    async fn dequeue(&self) -> Result<Option<SExecutionJob>, anyhow::Error> {
        if self.should_fail {
            return Err(anyhow::anyhow!(
                "nats unavailable ({})",
                self.config.jobs_subject
            ));
        }

        Ok(self.jobs.lock().unwrap().pop_front())
    }

    async fn cancel(&self, job_id: Uuid) -> Result<(), anyhow::Error> {
        if self.should_fail {
            return Err(anyhow::anyhow!(
                "nats unavailable ({})",
                self.config.jobs_subject
            ));
        }

        self.jobs
            .lock()
            .unwrap()
            .retain(|job| job.execution_id != job_id);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_job() -> SExecutionJob {
        SExecutionJob {
            execution_id: Uuid::new_v4(),
            project_id: Uuid::new_v4(),
            session_id: Uuid::new_v4(),
        }
    }

    #[tokio::test]
    async fn enqueue_dequeue_roundtrip() {
        let queue = FakeNatsExecutionQueue::new(NatsQueueConfig::default());
        let job = sample_job();

        queue.enqueue(job.clone()).await.unwrap();
        assert_eq!(queue.len(), 1);
        assert_eq!(queue.config().jobs_subject, "executions.jobs");

        let dequeued = queue.dequeue().await.unwrap().unwrap();
        assert_eq!(dequeued, job);
        assert!(queue.is_empty());
    }

    #[tokio::test]
    async fn cancel_removes_pending_job() {
        let queue = FakeNatsExecutionQueue::new(NatsQueueConfig::default());
        let job = sample_job();
        queue.enqueue(job.clone()).await.unwrap();

        queue.cancel(job.execution_id).await.unwrap();
        assert!(queue.dequeue().await.unwrap().is_none());
    }

    #[tokio::test]
    async fn failing_queue_errors_on_ops() {
        let queue = FakeNatsExecutionQueue::failing(NatsQueueConfig::default());
        let err = queue.enqueue(sample_job()).await.unwrap_err();
        assert!(err.to_string().contains("nats unavailable"));
    }

    #[tokio::test]
    async fn job_payload_is_json_serializable() {
        let job = sample_job();
        let bytes = serde_json::to_vec(&job).unwrap();
        let decoded: SExecutionJob = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(decoded, job);
    }
}
