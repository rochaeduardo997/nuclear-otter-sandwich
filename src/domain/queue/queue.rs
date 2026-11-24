pub trait IQueue<T: Send + Sync>: Send + Sync {
    fn enqueue(&self, job: T) -> Result<(), anyhow::Error>;
    fn dequeue(&self) -> Result<Option<T>, anyhow::Error>;
    fn cancel(&self, job_id: uuid::Uuid) -> Result<(), anyhow::Error>;
}
