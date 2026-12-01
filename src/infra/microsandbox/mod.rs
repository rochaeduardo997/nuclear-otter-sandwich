//! Microsandbox adapter layer ([SDK](https://github.com/superradcompany/microsandbox)).
//!
//! Real path: [`runner::MicrosandboxRunner`].
//! Local stand-in: [`fake::FakeMicrosandboxRunner`].

pub mod config;
pub mod fake;
pub mod runner;

pub use config::MicrosandboxRunnerConfig;
pub use fake::FakeMicrosandboxRunner;
pub use runner::MicrosandboxRunner;
