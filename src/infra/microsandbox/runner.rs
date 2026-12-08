use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use ::microsandbox::sandbox::{DestroyOptions, PullPolicy};
use ::microsandbox::{ExecOutput, MicrosandboxError, Sandbox};
use async_trait::async_trait;
use futures_util::future::try_join_all;
use tokio::sync::{Mutex, OnceCell, Semaphore};
use uuid::Uuid;

use crate::domain::project::value_object::folder::SFolder;
use crate::domain::project::value_object::language::ELanguage;
use crate::domain::sandbox::sandbox_runner::{ISandboxRunner, SSandboxInput, SSandboxOutput};
use crate::infra::microsandbox::config::{ESandboxMode, MicrosandboxRunnerConfig};

pub struct MicrosandboxRunner {
    config: MicrosandboxRunnerConfig,
    gate: Arc<Semaphore>,
    boot_gate: Arc<Semaphore>,
    warm_pool: Arc<Mutex<HashMap<ELanguage, Vec<Sandbox>>>>,
    fork_bases: HashMap<ELanguage, Arc<OnceCell<Arc<Sandbox>>>>,
}

impl MicrosandboxRunner {
    pub fn new(config: MicrosandboxRunnerConfig) -> Self {
        let permits = config.max_concurrent.max(1);
        let boot_permits = if config.max_concurrent_boots == 0 {
            permits
        } else {
            config.max_concurrent_boots.min(permits).max(1)
        };
        let mut fork_bases = HashMap::new();
        for lang in [ELanguage::PY, ELanguage::NODEJS, ELanguage::CCPP] {
            fork_bases.insert(lang, Arc::new(OnceCell::new()));
        }

        Self {
            gate: Arc::new(Semaphore::new(permits)),
            boot_gate: Arc::new(Semaphore::new(boot_permits)),
            warm_pool: Arc::new(Mutex::new(HashMap::new())),
            fork_bases,
            config,
        }
    }

    pub fn config(&self) -> &MicrosandboxRunnerConfig {
        &self.config
    }

    pub async fn warm_up(&self, languages: &[ELanguage]) -> Result<(), anyhow::Error> {
        match self.config.mode {
            ESandboxMode::Cold => Ok(()),
            ESandboxMode::Fork => {
                let tasks = languages.iter().copied().map(|lang| async move {
                    self.get_or_create_fork_base(lang).await.map(|_| ())
                });
                try_join_all(tasks).await?;
                Ok(())
            }
            ESandboxMode::WarmPool => {
                let target = self.config.warm_pool_per_language;
                if target == 0 {
                    return Ok(());
                }
                let mut tasks = Vec::with_capacity(languages.len() * target);
                for &lang in languages {
                    for _ in 0..target {
                        tasks.push(async move {
                            let name = format!("nos-pool-{}", Uuid::new_v4());
                            let sandbox = self.create_sandbox(name, lang).await?;
                            Ok::<_, anyhow::Error>((lang, sandbox))
                        });
                    }
                }
                let created = try_join_all(tasks).await?;
                let mut pool = self.warm_pool.lock().await;
                for (lang, sandbox) in created {
                    pool.entry(lang).or_default().push(sandbox);
                }
                Ok(())
            }
        }
    }

    pub async fn shutdown(&self) {
        let pooled: Vec<Sandbox> = {
            let mut pool = self.warm_pool.lock().await;
            pool.drain().flat_map(|(_, v)| v).collect()
        };
        let destroy_pooled = pooled.into_iter().map(|sb| async move {
            let _ = self.destroy_sandbox(&sb).await;
        });
        futures_util::future::join_all(destroy_pooled).await;

        let base_futures = self.fork_bases.values().filter_map(|cell| {
            cell.get().map(|sb| {
                let sb = Arc::clone(sb);
                async move {
                    let _ = self.destroy_sandbox(&sb).await;
                }
            })
        });
        futures_util::future::join_all(base_futures).await;
    }

    async fn create_sandbox(
        &self,
        name: String,
        language: ELanguage,
    ) -> Result<Sandbox, anyhow::Error> {
        let _boot_permit = self
            .boot_gate
            .acquire()
            .await
            .map_err(|err| anyhow::anyhow!("microsandbox boot gate closed: {err}"))?;

        let image = self.config.image_for(&language);
        let create_timeout = Duration::from_secs(self.config.create_timeout_secs);

        let mut builder = Sandbox::builder(name.clone())
            .image(image)
            .cpus(self.config.cpus)
            .memory(self.config.memory_mb)
            .pull_policy(PullPolicy::IfMissing);

        if self.config.disable_network {
            builder = builder.disable_network();
        }
        if self.config.disable_metrics_sample {
            builder = builder.disable_metrics_sample();
        }
        if self.config.quiet_logs {
            builder = builder.quiet_logs();
        }

        match tokio::time::timeout(create_timeout, builder.create()).await {
            Ok(Ok(sandbox)) => Ok(sandbox),
            Ok(Err(err)) => {
                let _ = Sandbox::remove(&name).await;
                Err(anyhow::anyhow!("microsandbox create failed: {err}"))
            }
            Err(_) => {
                let _ = Sandbox::remove(&name).await;
                Err(anyhow::anyhow!(
                    "microsandbox create timed out after {create_timeout:?}"
                ))
            }
        }
    }

    async fn get_or_create_fork_base(
        &self,
        language: ELanguage,
    ) -> Result<Arc<Sandbox>, anyhow::Error> {
        let cell = self
            .fork_bases
            .get(&language)
            .ok_or_else(|| anyhow::anyhow!("unsupported language for fork pool"))?;

        cell.get_or_try_init(|| async {
            let name = format!("nos-base-{}", Uuid::new_v4());
            let sandbox = self.create_sandbox(name, language).await?;
            Ok(Arc::new(sandbox))
        })
        .await
        .map(Arc::clone)
    }

    async fn fork_sandbox(
        &self,
        name: String,
        language: ELanguage,
    ) -> Result<Sandbox, anyhow::Error> {
        let base = self.get_or_create_fork_base(language).await?;
        let _boot_permit = self
            .boot_gate
            .acquire()
            .await
            .map_err(|err| anyhow::anyhow!("microsandbox boot gate closed: {err}"))?;

        let create_timeout = Duration::from_secs(self.config.create_timeout_secs);
        match tokio::time::timeout(create_timeout, base.fork(name.clone()).fork()).await {
            Ok(Ok(sandbox)) => Ok(sandbox),
            Ok(Err(err)) => {
                let _ = Sandbox::remove(&name).await;
                Err(anyhow::anyhow!("microsandbox fork failed: {err}"))
            }
            Err(_) => {
                let _ = Sandbox::remove(&name).await;
                Err(anyhow::anyhow!(
                    "microsandbox fork timed out after {create_timeout:?}"
                ))
            }
        }
    }

    async fn acquire_warm_sandbox(&self, language: ELanguage) -> Result<Sandbox, anyhow::Error> {
        let pooled = {
            let mut pool = self.warm_pool.lock().await;
            pool.get_mut(&language).and_then(|v| v.pop())
        };
        if let Some(sandbox) = pooled {
            return Ok(sandbox);
        }
        let name = format!("nos-pool-{}", Uuid::new_v4());
        self.create_sandbox(name, language).await
    }

    async fn release_warm_sandbox(&self, language: ELanguage, sandbox: Sandbox) {
        let should_keep = {
            let mut pool = self.warm_pool.lock().await;
            let entry = pool.entry(language).or_default();
            if entry.len() < self.config.warm_pool_per_language {
                entry.push(sandbox);
                return;
            }
            false
        };
        if !should_keep {
            let _ = self.destroy_sandbox(&sandbox).await;
        }
    }

    async fn reset_workdir(&self, sandbox: &Sandbox) -> Result<(), anyhow::Error> {
        let fs = sandbox.fs();
        let _ = fs.remove_dir(&self.config.workdir).await;
        Ok(())
    }

    async fn materialize_tree(
        &self,
        sandbox: &Sandbox,
        folders: &[SFolder],
    ) -> Result<(), anyhow::Error> {
        let fs = sandbox.fs();
        let mut dirs = Vec::new();
        let mut seen_dirs = HashSet::new();
        let mut files: Vec<(String, &[u8])> = Vec::new();

        if seen_dirs.insert(self.config.workdir.clone()) {
            dirs.push(self.config.workdir.clone());
        }

        for folder in folders {
            collect_folder_entries(
                &self.config.workdir,
                folder,
                &mut seen_dirs,
                &mut dirs,
                &mut files,
            );
        }

        for dir in dirs {
            fs.mkdir(&dir).await?;
        }

        let write_futures = files.iter().map(|(path, content)| fs.write(path, *content));
        try_join_all(write_futures).await?;

        Ok(())
    }

    async fn exec_in_sandbox(
        &self,
        sandbox: &Sandbox,
        input: &SSandboxInput,
        clean_workdir: bool,
    ) -> Result<SSandboxOutput, anyhow::Error> {
        if clean_workdir {
            self.reset_workdir(sandbox).await?;
        }

        self.materialize_tree(sandbox, &input.folders)
            .await
            .map_err(|err| anyhow::anyhow!("microsandbox materialize failed: {err}"))?;

        let timeout = Duration::from_secs(input.timeout_secs.unwrap_or(60));
        let workdir = self.config.workdir.clone();
        let execution_code = input.execution_code.clone();

        match sandbox
            .shell_with(execution_code, |opts| opts.cwd(workdir).timeout(timeout))
            .await
        {
            Ok(output) => Ok(map_exec_output(output)),
            Err(MicrosandboxError::ExecTimeout(_)) => Ok(SSandboxOutput {
                exit_code: None,
                stdout: String::new(),
                stderr: "sandbox execution timed out".to_string(),
                timed_out: true,
            }),
            Err(err) => Err(anyhow::anyhow!("microsandbox exec failed: {err}")),
        }
    }

    async fn destroy_sandbox(&self, sandbox: &Sandbox) -> Result<(), anyhow::Error> {
        let destroy_timeout = Duration::from_secs(self.config.destroy_timeout_secs);
        let options = DestroyOptions {
            force: self.config.force_destroy,
            timeout: destroy_timeout,
        };
        match tokio::time::timeout(destroy_timeout, sandbox.destroy_with(options)).await {
            Ok(Ok(())) => Ok(()),
            Ok(Err(err)) => Err(anyhow::anyhow!("microsandbox destroy failed: {err}")),
            Err(_) => Err(anyhow::anyhow!(
                "microsandbox destroy timed out after {destroy_timeout:?}"
            )),
        }
    }
}

fn collect_folder_entries<'a>(
    workdir: &str,
    folder: &'a SFolder,
    seen_dirs: &mut HashSet<String>,
    dirs: &mut Vec<String>,
    files: &mut Vec<(String, &'a [u8])>,
) {
    let dir = guest_path(workdir, &folder.path);
    if seen_dirs.insert(dir.clone()) {
        dirs.push(dir);
    }

    for file in &folder.files {
        let path = guest_path(workdir, &file.path);
        if let Some(parent) = Path::new(&path).parent() {
            let parent = parent.to_string_lossy().into_owned();
            if seen_dirs.insert(parent.clone()) {
                dirs.push(parent);
            }
        }
        files.push((path, file.content.as_bytes()));
    }

    for nested in &folder.folder {
        collect_folder_entries(workdir, nested, seen_dirs, dirs, files);
    }
}

fn guest_path(workdir: &str, relative: &str) -> String {
    let relative = relative.trim_start_matches('/');
    if relative.is_empty() {
        workdir.to_string()
    } else {
        format!("{workdir}/{relative}")
    }
}

fn map_exec_output(output: ExecOutput) -> SSandboxOutput {
    let status = output.status();
    SSandboxOutput {
        exit_code: Some(status.code),
        stdout: output.stdout().unwrap_or_default(),
        stderr: output.stderr().unwrap_or_default(),
        timed_out: false,
    }
}

#[async_trait]
impl ISandboxRunner for MicrosandboxRunner {
    async fn run(&self, input: SSandboxInput) -> Result<SSandboxOutput, anyhow::Error> {
        let _permit = self
            .gate
            .acquire()
            .await
            .map_err(|err| anyhow::anyhow!("microsandbox concurrency gate closed: {err}"))?;

        match self.config.mode {
            ESandboxMode::Cold => {
                let name = format!("nos-{}", input.execution_id);
                let sandbox = self.create_sandbox(name, input.language).await?;
                let run_result = self.exec_in_sandbox(&sandbox, &input, false).await;
                let destroy_result = self.destroy_sandbox(&sandbox).await;
                match (run_result, destroy_result) {
                    (Ok(output), Ok(())) => Ok(output),
                    (Ok(_), Err(destroy_err)) => Err(destroy_err),
                    (Err(run_err), Ok(())) => Err(run_err),
                    (Err(run_err), Err(destroy_err)) => {
                        Err(anyhow::anyhow!("{run_err:#}; {destroy_err:#}"))
                    }
                }
            }
            ESandboxMode::Fork => {
                let name = format!("nos-fork-{}", input.execution_id);
                let sandbox = self.fork_sandbox(name, input.language).await?;
                let run_result = self.exec_in_sandbox(&sandbox, &input, false).await;
                let destroy_result = self.destroy_sandbox(&sandbox).await;
                match (run_result, destroy_result) {
                    (Ok(output), Ok(())) => Ok(output),
                    (Ok(_), Err(destroy_err)) => Err(destroy_err),
                    (Err(run_err), Ok(())) => Err(run_err),
                    (Err(run_err), Err(destroy_err)) => {
                        Err(anyhow::anyhow!("{run_err:#}; {destroy_err:#}"))
                    }
                }
            }
            ESandboxMode::WarmPool => {
                let sandbox = self.acquire_warm_sandbox(input.language).await?;
                let run_result = self.exec_in_sandbox(&sandbox, &input, true).await;
                match run_result {
                    Ok(output) if !output.timed_out => {
                        self.release_warm_sandbox(input.language, sandbox).await;
                        Ok(output)
                    }
                    Ok(output) => {
                        let destroy_result = self.destroy_sandbox(&sandbox).await;
                        match destroy_result {
                            Ok(()) => Ok(output),
                            Err(err) => Err(err),
                        }
                    }
                    Err(run_err) => {
                        let destroy_result = self.destroy_sandbox(&sandbox).await;
                        match destroy_result {
                            Ok(()) => Err(run_err),
                            Err(destroy_err) => Err(anyhow::anyhow!("{run_err:#}; {destroy_err:#}")),
                        }
                    }
                }
            }
        }
    }
}
