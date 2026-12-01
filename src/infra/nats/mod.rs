//! NATS adapter layer (`async-nats`).
//!
//! Real path: [`queue::NatsExecutionQueue`].
//! Local stand-in: [`fake::FakeNatsExecutionQueue`].

pub mod config;
pub mod fake;
pub mod queue;

pub use config::NatsQueueConfig;
pub use fake::FakeNatsExecutionQueue;
pub use queue::NatsExecutionQueue;
