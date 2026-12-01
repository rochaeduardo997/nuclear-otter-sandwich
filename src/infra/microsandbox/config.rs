use crate::domain::project::value_object::language::ELanguage;

/// Settings consumed when creating a microsandbox VM.
#[derive(Debug, Clone)]
pub struct MicrosandboxRunnerConfig {
    pub cpus: u8,
    pub memory_mb: u32,
    pub workdir: String,
    pub python_image: String,
    pub nodejs_image: String,
    pub ccpp_image: String,
    /// Hard deadline for `Sandbox::create` (boot / image prepare).
    pub create_timeout_secs: u64,
    /// Hard deadline for `Sandbox::destroy` (stop + remove).
    pub destroy_timeout_secs: u64,
    /// Max concurrent create/run/destroy cycles sharing this runner.
    pub max_concurrent: usize,
}

impl Default for MicrosandboxRunnerConfig {
    fn default() -> Self {
        Self {
            cpus: 1,
            memory_mb: 256,
            workdir: "/workspace".to_string(),
            python_image: "python".to_string(),
            nodejs_image: "node".to_string(),
            ccpp_image: "gcc".to_string(),
            create_timeout_secs: 60,
            destroy_timeout_secs: 60,
            max_concurrent: 2,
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
