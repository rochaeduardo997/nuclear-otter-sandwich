use std::sync::Mutex;

use async_trait::async_trait;

use crate::domain::project::value_object::language::ELanguage;
use crate::domain::sandbox::sandbox_runner::{ISandboxRunner, SSandboxInput, SSandboxOutput};

#[derive(Debug, Clone)]
pub struct MicrosandboxRunnerConfig {
    pub cpus: u32,
    pub memory_mb: u32,
    pub python_image: String,
    pub nodejs_image: String,
    pub ccpp_image: String,
}

impl Default for MicrosandboxRunnerConfig {
    fn default() -> Self {
        Self {
            cpus: 1,
            memory_mb: 512,
            python_image: "python".to_string(),
            nodejs_image: "node".to_string(),
            ccpp_image: "gcc".to_string(),
        }
    }
}

impl MicrosandboxRunnerConfig {
    pub fn image_for(&self, language: &ELanguage) -> &str {
        match language {
            ELanguage::PY => &self.python_image,
            ELanguage::NODEJS => &self.nodejs_image,
            ELanguage::CCPP => &self.ccpp_image,
        }
    }
}

#[derive(Debug, Clone)]
enum FakeOutcome {
    Output(SSandboxOutput),
    Error(String),
}

pub struct FakeMicrosandboxRunner {
    config: MicrosandboxRunnerConfig,
    outcome: FakeOutcome,
    last_input: Mutex<Option<SSandboxInput>>,
    last_image: Mutex<Option<String>>,
}

impl FakeMicrosandboxRunner {
    pub fn succeeding(output: SSandboxOutput) -> Self {
        Self::with_outcome(
            MicrosandboxRunnerConfig::default(),
            FakeOutcome::Output(output),
        )
    }

    pub fn failing(message: impl Into<String>) -> Self {
        Self::with_outcome(
            MicrosandboxRunnerConfig::default(),
            FakeOutcome::Error(message.into()),
        )
    }

    pub fn with_config(config: MicrosandboxRunnerConfig, output: SSandboxOutput) -> Self {
        Self::with_outcome(config, FakeOutcome::Output(output))
    }

    fn with_outcome(config: MicrosandboxRunnerConfig, outcome: FakeOutcome) -> Self {
        Self {
            config,
            outcome,
            last_input: Mutex::new(None),
            last_image: Mutex::new(None),
        }
    }

    pub fn config(&self) -> &MicrosandboxRunnerConfig {
        &self.config
    }

    pub fn last_input(&self) -> Option<SSandboxInput> {
        self.last_input.lock().unwrap().clone()
    }

    pub fn last_image(&self) -> Option<String> {
        self.last_image.lock().unwrap().clone()
    }
}

#[async_trait]
impl ISandboxRunner for FakeMicrosandboxRunner {
    async fn run(&self, input: SSandboxInput) -> Result<SSandboxOutput, anyhow::Error> {
        let image = self.config.image_for(&input.language).to_string();
        *self.last_image.lock().unwrap() = Some(image);
        *self.last_input.lock().unwrap() = Some(input);

        match &self.outcome {
            FakeOutcome::Output(output) => Ok(output.clone()),
            FakeOutcome::Error(message) => Err(anyhow::anyhow!("{message}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    fn sample_input(language: ELanguage) -> SSandboxInput {
        SSandboxInput {
            execution_id: Uuid::new_v4(),
            language,
            folders: vec![],
            execution_code: "python main.py".to_string(),
            timeout_secs: Some(30),
        }
    }

    #[tokio::test]
    async fn records_image_and_input_on_success() {
        let runner = FakeMicrosandboxRunner::with_config(
            MicrosandboxRunnerConfig::default(),
            SSandboxOutput {
                exit_code: Some(0),
                stdout: "ok\n".to_string(),
                stderr: String::new(),
                timed_out: false,
            },
        );

        let output = runner.run(sample_input(ELanguage::PY)).await.unwrap();

        assert_eq!(output.exit_code, Some(0));
        assert_eq!(runner.last_image().as_deref(), Some("python"));
        assert_eq!(
            runner.last_input().unwrap().execution_code,
            "python main.py"
        );
    }

    #[tokio::test]
    async fn maps_language_to_configured_image() {
        let mut config = MicrosandboxRunnerConfig::default();
        config.nodejs_image = "node:20".to_string();
        let runner = FakeMicrosandboxRunner::with_config(
            config,
            SSandboxOutput {
                exit_code: Some(0),
                stdout: String::new(),
                stderr: String::new(),
                timed_out: false,
            },
        );

        runner.run(sample_input(ELanguage::NODEJS)).await.unwrap();
        assert_eq!(runner.last_image().as_deref(), Some("node:20"));
    }

    #[tokio::test]
    async fn propagates_failure() {
        let runner = FakeMicrosandboxRunner::failing("vm boot failed");
        let err = runner.run(sample_input(ELanguage::CCPP)).await.unwrap_err();
        assert!(err.to_string().contains("vm boot failed"));
        assert_eq!(runner.last_image().as_deref(), Some("gcc"));
    }
}
