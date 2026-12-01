use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use ::microsandbox::{ExecOutput, MicrosandboxError, Sandbox};
use async_trait::async_trait;
use tokio::sync::Semaphore;

use crate::domain::project::value_object::folder::SFolder;
use crate::domain::sandbox::sandbox_runner::{ISandboxRunner, SSandboxInput, SSandboxOutput};
use crate::infra::microsandbox::config::MicrosandboxRunnerConfig;

pub struct MicrosandboxRunner {
    config: MicrosandboxRunnerConfig,
    gate: Arc<Semaphore>,
}

impl MicrosandboxRunner {
    pub fn new(config: MicrosandboxRunnerConfig) -> Self {
        let permits = config.max_concurrent.max(1);
        Self {
            gate: Arc::new(Semaphore::new(permits)),
            config,
        }
    }

    pub fn config(&self) -> &MicrosandboxRunnerConfig {
        &self.config
    }

    async fn materialize_tree(
        &self,
        sandbox: &Sandbox,
        folders: &[SFolder],
    ) -> Result<(), anyhow::Error> {
        let fs = sandbox.fs();
        fs.mkdir(&self.config.workdir).await?;

        for folder in folders {
            self.materialize_folder(sandbox, folder).await?;
        }
        Ok(())
    }

    async fn materialize_folder(
        &self,
        sandbox: &Sandbox,
        folder: &SFolder,
    ) -> Result<(), anyhow::Error> {
        let fs = sandbox.fs();
        let dir = guest_path(&self.config.workdir, &folder.path);
        fs.mkdir(&dir).await?;

        for file in &folder.files {
            let path = guest_path(&self.config.workdir, &file.path);
            if let Some(parent) = Path::new(&path).parent() {
                let parent = parent.to_string_lossy();
                if parent.as_ref() != self.config.workdir {
                    fs.mkdir(parent.as_ref()).await?;
                }
            }
            fs.write(&path, file.content.as_bytes()).await?;
        }

        for nested in &folder.folder {
            Box::pin(self.materialize_folder(sandbox, nested)).await?;
        }
        Ok(())
    }

    async fn destroy_sandbox(&self, sandbox: &Sandbox) -> Result<(), anyhow::Error> {
        let destroy_timeout = Duration::from_secs(self.config.destroy_timeout_secs);
        match tokio::time::timeout(destroy_timeout, sandbox.destroy()).await {
            Ok(Ok(())) => Ok(()),
            Ok(Err(err)) => Err(anyhow::anyhow!("microsandbox destroy failed: {err}")),
            Err(_) => Err(anyhow::anyhow!(
                "microsandbox destroy timed out after {destroy_timeout:?}"
            )),
        }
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

        let image = self.config.image_for(&input.language);
        // Stable per-execution name still unique, but we destroy after each run so the
        // local catalog does not accumulate hundreds of stopped sandboxes.
        let name = format!("nos-{}", input.execution_id);
        let create_timeout = Duration::from_secs(self.config.create_timeout_secs);

        let sandbox = match tokio::time::timeout(
            create_timeout,
            Sandbox::builder(name.clone())
                .image(image)
                .cpus(self.config.cpus)
                .memory(self.config.memory_mb)
                .replace()
                .create(),
        )
        .await
        {
            Ok(Ok(sandbox)) => sandbox,
            Ok(Err(err)) => {
                let _ = Sandbox::remove(&name).await;
                return Err(anyhow::anyhow!("microsandbox create failed: {err}"));
            }
            Err(_) => {
                let _ = Sandbox::remove(&name).await;
                return Err(anyhow::anyhow!(
                    "microsandbox create timed out after {create_timeout:?}"
                ));
            }
        };

        let run_result = async {
            self.materialize_tree(&sandbox, &input.folders)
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
        .await;

        // Always remove from the local catalog. `stop` alone leaves stopped VMs behind
        // and eventually stalls create under catalog/storage pressure.
        let destroy_result = self.destroy_sandbox(&sandbox).await;
        match (run_result, destroy_result) {
            (Ok(output), Ok(())) => Ok(output),
            (Ok(_), Err(destroy_err)) => Err(destroy_err),
            (Err(run_err), Ok(())) => Err(run_err),
            (Err(run_err), Err(destroy_err)) => Err(anyhow::anyhow!("{run_err:#}; {destroy_err:#}")),
        }
    }
}
