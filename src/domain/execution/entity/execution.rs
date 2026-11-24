use chrono::{DateTime, Utc};

use crate::domain::execution::value_object::execution_status::EExecutionStatus;

#[derive(Debug, Clone)]
pub struct SExecution {
    pub id: uuid::Uuid,
    pub project_id: uuid::Uuid,
    pub session_id: uuid::Uuid,
    pub user_id: Option<uuid::Uuid>,
    pub status: EExecutionStatus,
    pub queued_at: DateTime<Utc>,
    pub started_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
    pub cancelled_by: Option<uuid::Uuid>,
    pub cancelled_at: Option<DateTime<Utc>>,
    pub exit_code: Option<i32>,
    pub stdout: Option<String>,
    pub stderr: Option<String>,
    pub error_code: Option<String>,
    pub error_message: Option<String>,
    pub execution_code: String,
}

impl SExecution {
    pub fn cancel(
        &mut self,
        user_id: uuid::Uuid,
        cancelled_at: DateTime<Utc>,
    ) -> Result<(), anyhow::Error> {
        match self.status {
            EExecutionStatus::Queued | EExecutionStatus::Running => {
                self.status = EExecutionStatus::Cancelled;
                self.cancelled_by = Some(user_id);
                self.cancelled_at = Some(cancelled_at);
                self.finished_at = Some(cancelled_at);
                Ok(())
            }
            _ => Err(anyhow::anyhow!(
                "execution cannot be cancelled in status {:?}",
                self.status
            )),
        }
    }
}
