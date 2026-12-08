#[derive(Debug, Clone)]
pub struct NatsQueueConfig {
    pub url: String,
    pub jobs_subject: String,
    pub queue_group: String,
}

impl Default for NatsQueueConfig {
    fn default() -> Self {
        Self {
            url: "nats://127.0.0.1:4222".to_string(),
            jobs_subject: "executions.jobs".to_string(),
            queue_group: "execution-workers".to_string(),
        }
    }
}
