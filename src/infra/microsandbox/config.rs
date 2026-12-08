use crate::domain::project::value_object::language::ELanguage;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ESandboxMode {
    #[default]
    Cold,
    WarmPool,
    Fork,
}

#[derive(Debug, Clone)]
pub struct MicrosandboxRunnerConfig {
    pub cpus: u8,
    pub memory_mb: u32,
    pub workdir: String,
    pub python_image: String,
    pub nodejs_image: String,
    pub ccpp_image: String,
    pub create_timeout_secs: u64,
    pub destroy_timeout_secs: u64,
    pub max_concurrent: usize,
    pub max_concurrent_boots: usize,
    pub disable_network: bool,
    pub disable_metrics_sample: bool,
    pub quiet_logs: bool,
    pub force_destroy: bool,
    pub mode: ESandboxMode,
    pub warm_pool_per_language: usize,
}

impl Default for MicrosandboxRunnerConfig {
    fn default() -> Self {
        Self {
            cpus: 1,
            memory_mb: 128,
            workdir: "/workspace".to_string(),
            python_image: "python".to_string(),
            nodejs_image: "node".to_string(),
            ccpp_image: "gcc".to_string(),
            create_timeout_secs: 60,
            destroy_timeout_secs: 60,
            max_concurrent: 2,
            max_concurrent_boots: 8,
            disable_network: true,
            disable_metrics_sample: true,
            quiet_logs: true,
            force_destroy: true,
            mode: ESandboxMode::Cold,
            warm_pool_per_language: 4,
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
