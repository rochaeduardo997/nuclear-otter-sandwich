//! NATS adapter layer (`async-nats`).
//!
//! Real runtime will connect with `async_nats::connect(url)` and publish/subscribe
//! JSON-encoded [`SExecutionJob`](crate::domain::execution::value_object::execution_job::SExecutionJob)
//! on configured subjects.
//!
//! The fake keeps the same config shape and queue semantics so workers can be integrated
//! before a broker is available.

pub mod fake;

pub use fake::{FakeNatsExecutionQueue, NatsQueueConfig};
