use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use nuclear_otter_sandwich::domain::execution::value_object::execution_job::SExecutionJob;
use nuclear_otter_sandwich::domain::project::value_object::file::SFile;
use nuclear_otter_sandwich::domain::project::value_object::folder::SFolder;
use nuclear_otter_sandwich::domain::project::value_object::language::ELanguage;
use nuclear_otter_sandwich::domain::queue::queue::IQueue;
use nuclear_otter_sandwich::domain::sandbox::sandbox_runner::{
    ISandboxRunner, SSandboxInput, SSandboxOutput,
};
use nuclear_otter_sandwich::infra::microsandbox::{
    ESandboxMode, MicrosandboxRunner, MicrosandboxRunnerConfig,
};
use nuclear_otter_sandwich::infra::nats::{NatsExecutionQueue, NatsQueueConfig};
use tokio::sync::{Barrier, mpsc};
use tokio::task::JoinSet;
use uuid::Uuid;

const DEFAULT_PER_LANGUAGE: usize = 33;
const DEFAULT_WORKER_COUNT: usize = 30;
const DEFAULT_BOOT_CONCURRENCY: usize = 8;
const DEFAULT_MEMORY_MB: u32 = 128;
const DEFAULT_RUN_TIMEOUT_SECS: u64 = 90;

fn env_usize(name: &str, default: usize) -> usize {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|&v| v > 0)
        .unwrap_or(default)
}

fn env_u32(name: &str, default: u32) -> u32 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .filter(|&v| v > 0)
        .unwrap_or(default)
}

fn env_u64(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse::<u64>().ok())
        .filter(|&v| v > 0)
        .unwrap_or(default)
}

fn env_mode() -> ESandboxMode {
    match std::env::var("SANDBOX_MODE")
        .unwrap_or_default()
        .to_ascii_lowercase()
        .as_str()
    {
        "pool" | "warm" | "warm_pool" => ESandboxMode::WarmPool,
        "fork" => ESandboxMode::Fork,
        _ => ESandboxMode::Cold,
    }
}

#[derive(Clone)]
struct LanguageCase {
    language: ELanguage,
    label: &'static str,
    folders: Vec<SFolder>,
    execution_code: &'static str,
    timeout_secs: u64,
}

fn cases() -> Vec<LanguageCase> {
    vec![
        LanguageCase {
            language: ELanguage::PY,
            label: "PY",
            folders: vec![root_with_files(&[
                (
                    "math_ops.py",
                    concat!(
                        "def fib(n):\n",
                        "    a, b = 0, 1\n",
                        "    for _ in range(n):\n",
                        "        a, b = b, a + b\n",
                        "    return a\n",
                        "\n",
                        "def factorial(n):\n",
                        "    result = 1\n",
                        "    for i in range(2, n + 1):\n",
                        "        result *= i\n",
                        "    return result\n",
                    ),
                ),
                (
                    "main.py",
                    concat!(
                        "from math_ops import fib, factorial\n",
                        "\n",
                        "print('hello world')\n",
                        "print(f'fib(5)={fib(5)}')\n",
                        "print(f'factorial(5)={factorial(5)}')\n",
                    ),
                ),
            ])],
            execution_code: "python main.py",
            timeout_secs: 60,
        },
        LanguageCase {
            language: ELanguage::NODEJS,
            label: "NODEJS",
            folders: vec![root_with_files(&[
                (
                    "package.json",
                    concat!(
                        "{\n",
                        "  \"name\": \"hello-sandbox\",\n",
                        "  \"version\": \"1.0.0\",\n",
                        "  \"type\": \"module\"\n",
                        "}\n",
                    ),
                ),
                (
                    "math.mjs",
                    concat!(
                        "export function fib(n) {\n",
                        "  let a = 0;\n",
                        "  let b = 1;\n",
                        "  for (let i = 0; i < n; i += 1) {\n",
                        "    const next = a + b;\n",
                        "    a = b;\n",
                        "    b = next;\n",
                        "  }\n",
                        "  return a;\n",
                        "}\n",
                        "\n",
                        "export function factorial(n) {\n",
                        "  let result = 1;\n",
                        "  for (let i = 2; i <= n; i += 1) {\n",
                        "    result *= i;\n",
                        "  }\n",
                        "  return result;\n",
                        "}\n",
                    ),
                ),
                (
                    "main.js",
                    concat!(
                        "import { fib, factorial } from './math.mjs';\n",
                        "\n",
                        "console.log('hello world');\n",
                        "console.log(`fib(5)=${fib(5)}`);\n",
                        "console.log(`factorial(5)=${factorial(5)}`);\n",
                    ),
                ),
            ])],
            execution_code: "node main.js",
            timeout_secs: 60,
        },
        LanguageCase {
            language: ELanguage::CCPP,
            label: "CCPP",
            folders: vec![root_with_files(&[
                (
                    "math.h",
                    concat!(
                        "#ifndef MATH_H\n",
                        "#define MATH_H\n",
                        "\n",
                        "unsigned long fib(unsigned n);\n",
                        "unsigned long factorial(unsigned n);\n",
                        "\n",
                        "#endif\n",
                    ),
                ),
                (
                    "math.c",
                    concat!(
                        "#include \"math.h\"\n",
                        "\n",
                        "unsigned long fib(unsigned n) {\n",
                        "    unsigned long a = 0;\n",
                        "    unsigned long b = 1;\n",
                        "    for (unsigned i = 0; i < n; i++) {\n",
                        "        unsigned long next = a + b;\n",
                        "        a = b;\n",
                        "        b = next;\n",
                        "    }\n",
                        "    return a;\n",
                        "}\n",
                        "\n",
                        "unsigned long factorial(unsigned n) {\n",
                        "    unsigned long result = 1;\n",
                        "    for (unsigned i = 2; i <= n; i++) {\n",
                        "        result *= i;\n",
                        "    }\n",
                        "    return result;\n",
                        "}\n",
                    ),
                ),
                (
                    "main.c",
                    concat!(
                        "#include <stdio.h>\n",
                        "#include \"math.h\"\n",
                        "\n",
                        "int main(void) {\n",
                        "    puts(\"hello world\");\n",
                        "    printf(\"fib(5)=%lu\\n\", fib(5));\n",
                        "    printf(\"factorial(5)=%lu\\n\", factorial(5));\n",
                        "    return 0;\n",
                        "}\n",
                    ),
                ),
            ])],
            execution_code: "gcc -Wall -Wextra -o main main.c math.c && ./main",
            timeout_secs: 60,
        },
    ]
}

fn root_with_files(files: &[(&str, &str)]) -> SFolder {
    SFolder {
        id: Uuid::new_v4(),
        name: "root".to_string(),
        path: String::new(),
        folder: vec![],
        files: files
            .iter()
            .map(|(name, content)| SFile {
                id: Uuid::new_v4(),
                name: (*name).to_string(),
                size: content.len() as u32,
                content: (*content).to_string(),
                path: (*name).to_string(),
            })
            .collect(),
    }
}

fn assert_hello(label: &str, output: &SSandboxOutput) -> Result<(), String> {
    if output.timed_out {
        return Err(format!("{label}: timed out\nstderr={}", output.stderr));
    }
    if output.exit_code != Some(0) {
        return Err(format!(
            "{label}: exit_code={:?}\nstdout={}\nstderr={}",
            output.exit_code, output.stdout, output.stderr
        ));
    }
    let stdout = output.stdout.to_lowercase();
    for expected in ["hello world", "fib(5)=5", "factorial(5)=120"] {
        if !stdout.contains(expected) {
            return Err(format!(
                "{label}: stdout missing `{expected}`\nstdout={}\nstderr={}",
                output.stdout, output.stderr
            ));
        }
    }
    Ok(())
}

fn queue_config() -> NatsQueueConfig {
    let url = std::env::var("NATS_URL").unwrap_or_else(|_| NatsQueueConfig::default().url);
    NatsQueueConfig {
        url,
        jobs_subject: format!("executions.jobs.hello.{}", Uuid::new_v4()),
        queue_group: "hello-sandbox-workers".to_string(),
    }
}

struct JobResult {
    worker_id: usize,
    label: &'static str,
    execution_id: Uuid,
    elapsed: Duration,
    error: Option<String>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let per_language = env_usize("PER_LANGUAGE", DEFAULT_PER_LANGUAGE);
    let worker_count = env_usize("WORKER_COUNT", DEFAULT_WORKER_COUNT);
    let boot_concurrency = env_usize("BOOT_CONCURRENCY", DEFAULT_BOOT_CONCURRENCY);
    let memory_mb = env_u32("MEMORY_MB", DEFAULT_MEMORY_MB);
    let run_timeout_secs = env_u64("RUN_TIMEOUT_SECS", DEFAULT_RUN_TIMEOUT_SECS);
    let create_timeout_secs = env_u64("CREATE_TIMEOUT_SECS", 45);
    let destroy_timeout_secs = env_u64("DESTROY_TIMEOUT_SECS", 30);
    let mode = env_mode();
    let warm_pool_per_language = env_usize("WARM_POOL_SIZE", (worker_count / 3).max(1));

    let templates = cases();
    let total_jobs = per_language * templates.len();

    let config = queue_config();
    let nats_client = NatsExecutionQueue::connect_client(&config)
        .await
        .map_err(|err| {
            anyhow::anyhow!(
                "{err:#}\n\nstart NATS first, e.g.:\n  nats-server -D\n  # or: docker run -d --rm --name nos-nats -p 4222:4222 nats:2.10"
            )
        })?;
    let producer = NatsExecutionQueue::from_client_publisher(nats_client.clone(), config.clone());

    let runner = Arc::new(MicrosandboxRunner::new(MicrosandboxRunnerConfig {
        memory_mb,
        create_timeout_secs,
        destroy_timeout_secs,
        max_concurrent: worker_count,
        max_concurrent_boots: boot_concurrency,
        mode,
        warm_pool_per_language,
        ..MicrosandboxRunnerConfig::default()
    }));

    if mode != ESandboxMode::Cold {
        let warm_start = Instant::now();
        println!("warming up sandboxes (mode={mode:?}, pool_per_lang={warm_pool_per_language})...");
        runner
            .warm_up(&[ELanguage::PY, ELanguage::NODEJS, ELanguage::CCPP])
            .await?;
        println!("warm_up ready in {:?}", warm_start.elapsed());
    }

    let catalog = Arc::new(Mutex::new(HashMap::<Uuid, LanguageCase>::new()));
    let mut jobs = Vec::with_capacity(total_jobs);

    for _ in 0..per_language {
        for template in &templates {
            let execution_id = Uuid::new_v4();
            jobs.push(SExecutionJob {
                execution_id,
                project_id: Uuid::new_v4(),
                session_id: Uuid::new_v4(),
            });
            catalog
                .lock()
                .unwrap()
                .insert(execution_id, template.clone());
        }
    }

    let (result_tx, mut result_rx) = mpsc::channel::<JobResult>(total_jobs);
    let completed = Arc::new(AtomicUsize::new(0));
    let in_flight = Arc::new(AtomicUsize::new(0));
    let peak_in_flight = Arc::new(AtomicUsize::new(0));
    let ready = Arc::new(Barrier::new(worker_count + 1));
    let mut workers = JoinSet::new();

    for worker_id in 0..worker_count {
        let config = config.clone();
        let nats_client = nats_client.clone();
        let runner = Arc::clone(&runner);
        let catalog = Arc::clone(&catalog);
        let ready = Arc::clone(&ready);
        let completed = Arc::clone(&completed);
        let in_flight = Arc::clone(&in_flight);
        let peak_in_flight = Arc::clone(&peak_in_flight);
        let result_tx = result_tx.clone();

        workers.spawn(async move {
            let queue = NatsExecutionQueue::from_client_worker(nats_client, config).await?;
            ready.wait().await;

            loop {
                if completed.load(Ordering::SeqCst) >= total_jobs {
                    break;
                }

                let job = match tokio::time::timeout(Duration::from_secs(2), queue.dequeue()).await
                {
                    Ok(Ok(Some(job))) => job,
                    Ok(Ok(None)) => break,
                    Ok(Err(err)) => return Err(err),
                    Err(_) => continue,
                };

                if completed.load(Ordering::SeqCst) >= total_jobs {
                    break;
                }

                let case = catalog.lock().unwrap().remove(&job.execution_id);
                let Some(case) = case else {
                    let _ = result_tx
                        .send(JobResult {
                            worker_id,
                            label: "UNKNOWN",
                            execution_id: job.execution_id,
                            elapsed: Duration::ZERO,
                            error: Some(format!("unknown execution_id {}", job.execution_id)),
                        })
                        .await;
                    completed.fetch_add(1, Ordering::SeqCst);
                    continue;
                };

                println!(
                    "==> worker {worker_id} dequeued {} ({})",
                    case.label, job.execution_id
                );

                let started = Instant::now();
                let current = in_flight.fetch_add(1, Ordering::SeqCst) + 1;
                peak_in_flight.fetch_max(current, Ordering::SeqCst);
                let run = runner.run(SSandboxInput {
                    execution_id: job.execution_id,
                    language: case.language,
                    folders: case.folders,
                    execution_code: case.execution_code.to_string(),
                    timeout_secs: Some(case.timeout_secs),
                });
                let result =
                    match tokio::time::timeout(Duration::from_secs(run_timeout_secs), run).await {
                        Ok(Ok(output)) => match assert_hello(case.label, &output) {
                            Ok(()) => JobResult {
                                worker_id,
                                label: case.label,
                                execution_id: job.execution_id,
                                elapsed: started.elapsed(),
                                error: None,
                            },
                            Err(err) => JobResult {
                                worker_id,
                                label: case.label,
                                execution_id: job.execution_id,
                                elapsed: started.elapsed(),
                                error: Some(err),
                            },
                        },
                        Ok(Err(err)) => JobResult {
                            worker_id,
                            label: case.label,
                            execution_id: job.execution_id,
                            elapsed: started.elapsed(),
                            error: Some(format!("{err:#}")),
                        },
                        Err(_) => JobResult {
                            worker_id,
                            label: case.label,
                            execution_id: job.execution_id,
                            elapsed: started.elapsed(),
                            error: Some(format!("sandbox run timed out after {run_timeout_secs}s")),
                        },
                    };
                in_flight.fetch_sub(1, Ordering::SeqCst);

                completed.fetch_add(1, Ordering::SeqCst);
                if result_tx.send(result).await.is_err() {
                    break;
                }
            }

            Ok::<_, anyhow::Error>(())
        });
    }
    drop(result_tx);

    ready.wait().await;
    let wall = Instant::now();
    println!(
        "enqueueing {total_jobs} jobs ({per_language}×{}) on {} ({}) with {worker_count} workers (mode={mode:?}, boot_concurrency={boot_concurrency}, memory_mb={memory_mb})",
        templates.len(),
        config.jobs_subject,
        config.url
    );
    producer.enqueue_batch(&jobs).await?;

    let mut ok_by_label: HashMap<&'static str, usize> = HashMap::new();
    let mut failures = Vec::new();
    let mut job_elapsed = Vec::with_capacity(total_jobs);

    for _ in 0..total_jobs {
        let Some(result) = result_rx.recv().await else {
            anyhow::bail!(
                "result channel closed early after {} ok + {} fail",
                ok_by_label.values().sum::<usize>(),
                failures.len()
            );
        };

        job_elapsed.push(result.elapsed);
        match result.error {
            None => {
                *ok_by_label.entry(result.label).or_default() += 1;
                println!(
                    "ok {} worker={} id={} elapsed={:?}",
                    result.label, result.worker_id, result.execution_id, result.elapsed
                );
            }
            Some(err) => {
                eprintln!(
                    "fail {} worker={} id={} elapsed={:?}: {err}",
                    result.label, result.worker_id, result.execution_id, result.elapsed
                );
                failures.push(format!("{}:{}", result.label, result.execution_id));
            }
        }
    }

    workers.abort_all();
    while workers.join_next().await.is_some() {}
    runner.shutdown().await;

    let ran = ok_by_label.values().sum::<usize>();
    let wall_elapsed = wall.elapsed();
    let min_job = job_elapsed.iter().copied().min().unwrap_or(Duration::ZERO);
    let max_job = job_elapsed.iter().copied().max().unwrap_or(Duration::ZERO);
    let avg_job = if job_elapsed.is_empty() {
        Duration::ZERO
    } else {
        job_elapsed.iter().copied().sum::<Duration>() / job_elapsed.len() as u32
    };
    let jobs_per_sec = if wall_elapsed.is_zero() {
        0.0
    } else {
        total_jobs as f64 / wall_elapsed.as_secs_f64()
    };

    println!("metrics");
    println!("  ran {ran}/{total_jobs}  failures {}", failures.len());
    println!("  wall {wall_elapsed:?}  throughput {jobs_per_sec:.2} jobs/s");
    println!(
        "  peak_in_flight {} / {worker_count} workers",
        peak_in_flight.load(Ordering::SeqCst)
    );
    println!("  job min {min_job:?}  avg {avg_job:?}  max {max_job:?}");
    println!(
        "  PY {}  NODEJS {}  CCPP {}",
        ok_by_label.get("PY").copied().unwrap_or(0),
        ok_by_label.get("NODEJS").copied().unwrap_or(0),
        ok_by_label.get("CCPP").copied().unwrap_or(0),
    );

    if failures.is_empty()
        && ok_by_label.get("PY") == Some(&per_language)
        && ok_by_label.get("NODEJS") == Some(&per_language)
        && ok_by_label.get("CCPP") == Some(&per_language)
    {
        println!("all {total_jobs} executions passed (parallel via NATS, {worker_count} workers)");
        Ok(())
    } else {
        anyhow::bail!(
            "{} failure(s); counts PY/NODEJS/CCPP = {}/{}/{}",
            failures.len(),
            ok_by_label.get("PY").copied().unwrap_or(0),
            ok_by_label.get("NODEJS").copied().unwrap_or(0),
            ok_by_label.get("CCPP").copied().unwrap_or(0)
        );
    }
}
