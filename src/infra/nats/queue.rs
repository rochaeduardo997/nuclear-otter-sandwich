use std::collections::HashSet;
use std::sync::Mutex;

use async_trait::async_trait;
use bytes::Bytes;
use futures_util::StreamExt;
use tokio::sync::Mutex as AsyncMutex;
use uuid::Uuid;

use crate::domain::execution::value_object::execution_job::SExecutionJob;
use crate::domain::queue::queue::IQueue;
use crate::infra::nats::config::NatsQueueConfig;

pub struct NatsExecutionQueue {
    client: async_nats::Client,
    config: NatsQueueConfig,
    /// `None` on a publisher connection. Joining the queue group there steals
    /// jobs into a subscription that never calls `dequeue`.
    subscriber: Option<AsyncMutex<async_nats::Subscriber>>,
    cancelled: Mutex<HashSet<Uuid>>,
}

impl NatsExecutionQueue {
    async fn connect_client(config: &NatsQueueConfig) -> Result<async_nats::Client, anyhow::Error> {
        async_nats::connect(&config.url)
            .await
            .map_err(|err| anyhow::anyhow!("nats connect failed ({}): {err}", config.url))
    }

    /// Publish-only connection. Does not join `queue_group`.
    pub async fn connect_publisher(config: NatsQueueConfig) -> Result<Self, anyhow::Error> {
        let client = Self::connect_client(&config).await?;
        Ok(Self {
            client,
            config,
            subscriber: None,
            cancelled: Mutex::new(HashSet::new()),
        })
    }

    /// Worker connection. Joins `queue_group` and competes for jobs.
    ///
    /// Subscribe before the first publish: core NATS does not persist messages
    /// that arrive with no member in the group.
    pub async fn connect(config: NatsQueueConfig) -> Result<Self, anyhow::Error> {
        let client = Self::connect_client(&config).await?;
        let subscriber = client
            .queue_subscribe(config.jobs_subject.clone(), config.queue_group.clone())
            .await
            .map_err(|err| {
                anyhow::anyhow!(
                    "nats queue subscribe failed ({} / {}): {err}",
                    config.jobs_subject,
                    config.queue_group
                )
            })?;

        Ok(Self {
            client,
            config,
            subscriber: Some(AsyncMutex::new(subscriber)),
            cancelled: Mutex::new(HashSet::new()),
        })
    }

    pub fn config(&self) -> &NatsQueueConfig {
        &self.config
    }
}

#[async_trait]
impl IQueue<SExecutionJob> for NatsExecutionQueue {
    async fn enqueue(&self, job: SExecutionJob) -> Result<(), anyhow::Error> {
        let payload = serde_json::to_vec(&job)?;
        self.client
            .publish(self.config.jobs_subject.clone(), Bytes::from(payload))
            .await
            .map_err(|err| anyhow::anyhow!("nats publish failed: {err}"))?;
        self.client
            .flush()
            .await
            .map_err(|err| anyhow::anyhow!("nats flush failed: {err}"))?;
        Ok(())
    }

    async fn dequeue(&self) -> Result<Option<SExecutionJob>, anyhow::Error> {
        let Some(subscriber_slot) = &self.subscriber else {
            return Err(anyhow::anyhow!(
                "nats dequeue called on a publisher connection; use NatsExecutionQueue::connect for workers"
            ));
        };

        loop {
            let mut subscriber = subscriber_slot.lock().await;
            let Some(message) = subscriber.next().await else {
                return Ok(None);
            };
            drop(subscriber);

            let job: SExecutionJob = serde_json::from_slice(&message.payload)
                .map_err(|err| anyhow::anyhow!("invalid execution job payload: {err}"))?;

            let cancelled = self.cancelled.lock().unwrap().remove(&job.execution_id);
            if cancelled {
                continue;
            }
            return Ok(Some(job));
        }
    }

    async fn cancel(&self, job_id: Uuid) -> Result<(), anyhow::Error> {
        self.cancelled.lock().unwrap().insert(job_id);
        Ok(())
    }
}
