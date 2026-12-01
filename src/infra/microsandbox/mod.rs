//! Microsandbox adapter layer.
//!
//! Real runtime: [`microsandbox`](https://github.com/superradcompany/microsandbox) SDK
//! (`Sandbox::builder(...).create()` → write project files → `exec` / `shell` → `stop`).
//!
//! For now we ship an in-process fake that mirrors that lifecycle so workers can be wired
//! without requiring microVMs locally.

pub mod fake;

pub use fake::{FakeMicrosandboxRunner, MicrosandboxRunnerConfig};
