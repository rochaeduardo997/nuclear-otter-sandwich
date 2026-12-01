use async_trait::async_trait;

use crate::domain::sandbox::sandbox_runner::{ISandboxRunner, SSandboxInput, SSandboxOutput};

pub struct FakeSandboxRunner {
    result: Result<SSandboxOutput, String>,
}

impl FakeSandboxRunner {
    pub fn succeeding(output: SSandboxOutput) -> Self {
        Self { result: Ok(output) }
    }

    pub fn failing(message: impl Into<String>) -> Self {
        Self {
            result: Err(message.into()),
        }
    }
}

#[async_trait]
impl ISandboxRunner for FakeSandboxRunner {
    async fn run(&self, _input: SSandboxInput) -> Result<SSandboxOutput, anyhow::Error> {
        match &self.result {
            Ok(output) => Ok(output.clone()),
            Err(msg) => Err(anyhow::anyhow!("{}", msg)),
        }
    }
}
