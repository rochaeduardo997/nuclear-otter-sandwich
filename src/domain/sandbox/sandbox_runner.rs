use async_trait::async_trait;

use crate::domain::project::value_object::folder::SFolder;
use crate::domain::project::value_object::language::ELanguage;

#[derive(Debug, Clone)]
pub struct SSandboxInput {
    pub execution_id: uuid::Uuid,
    pub language: ELanguage,
    pub folders: Vec<SFolder>,
    pub execution_code: String,
    pub timeout_secs: Option<u64>,
}

#[derive(Debug, Clone)]
pub struct SSandboxOutput {
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
}

#[async_trait]
pub trait ISandboxRunner: Send + Sync {
    async fn run(&self, input: SSandboxInput) -> Result<SSandboxOutput, anyhow::Error>;
}
