use async_trait::async_trait;

#[async_trait]
pub trait IQueue<T: Send + Sync>: Send + Sync {
    async fn enqueue(&self, job: T) -> Result<(), anyhow::Error>;
    async fn dequeue(&self) -> Result<Option<T>, anyhow::Error>;
    async fn cancel(&self, job_id: uuid::Uuid) -> Result<(), anyhow::Error>;
}
