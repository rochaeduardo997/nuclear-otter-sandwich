#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EExecutionStatus {
    Queued,
    Running,
    Success,
    Failure,
    Cancelled,
    TimedOut,
}
