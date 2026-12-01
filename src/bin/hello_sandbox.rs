//! Smoke runner: enqueue 99 jobs (33× PY / NODEJS / CCPP) on NATS and drain them
//! with 30 competing workers (up to 30 in flight) via
//! `NatsExecutionQueue` + `MicrosandboxRunner`.
//!
//! Each language computes fib(5) and factorial(5) (no network I/O):
//! - PY: `math_ops.py` imported by `main.py`
//! - NODEJS: `math.mjs` imported by `main.js`
//! - CCPP: `math.h` / `math.c` linked from `main.c`
//!
//! Requires:
//! - microsandbox local runtime (`msb` on PATH)
//! - NATS on `NATS_URL` (default `nats://127.0.0.1:4222`)
//!
//! ```sh
//! nats-server -D &
//! # or: docker run -d --rm --name nos-nats -p 4222:4222 nats:2.10
//! cargo run --bin hello_sandbox
//! ```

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
use nuclear_otter_sandwich::infra::microsandbox::{MicrosandboxRunner, MicrosandboxRunnerConfig};
use nuclear_otter_sandwich::infra::nats::{NatsExecutionQueue, NatsQueueConfig};
use tokio::sync::{Barrier, mpsc};
use tokio::task::JoinSet;
use uuid::Uuid;

const PER_LANGUAGE: usize = 33;
const WORKER_COUNT: usize = 30;
/// Outer deadline around the whole sandbox run (create + exec + stop).
const RUN_TIMEOUT_SECS: u64 = 90;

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
        // Unique subject per run so leftover messages from previous smokes cannot interfere.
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
    let templates = cases();
    let total_jobs = PER_LANGUAGE * templates.len();
    assert_eq!(total_jobs, 99);

    let config = queue_config();
    let producer = NatsExecutionQueue::connect_publisher(config.clone())
        .await
        .map_err(|err| {
            anyhow::anyhow!(
                "{err:#}\n\nstart NATS first, e.g.:\n  nats-server -D\n  # or: docker run -d --rm --name nos-nats -p 4222:4222 nats:2.10"
            )
        })?;

    let runner = Arc::new(MicrosandboxRunner::new(MicrosandboxRunnerConfig {
        memory_mb: 256,
        create_timeout_secs: 45,
        destroy_timeout_secs: 45,
        max_concurrent: WORKER_COUNT,
        ..MicrosandboxRunnerConfig::default()
    }));

    // Stand-in for loading project payload by execution/project id after dequeue.
    let catalog = Arc::new(Mutex::new(HashMap::<Uuid, LanguageCase>::new()));
    let mut jobs = Vec::with_capacity(total_jobs);

    // Round-robin so PY/NODEJS/CCPP are interleaved on the queue.
    for _ in 0..PER_LANGUAGE {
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
    // Workers must subscribe before publish (core NATS has no persistence).
    let ready = Arc::new(Barrier::new(WORKER_COUNT + 1));
    let mut workers = JoinSet::new();

    for worker_id in 0..WORKER_COUNT {
        let config = config.clone();
        let runner = Arc::clone(&runner);
        let catalog = Arc::clone(&catalog);
        let ready = Arc::clone(&ready);
        let completed = Arc::clone(&completed);
        let in_flight = Arc::clone(&in_flight);
        let peak_in_flight = Arc::clone(&peak_in_flight);
        let result_tx = result_tx.clone();

        workers.spawn(async move {
            let queue = NatsExecutionQueue::connect(config).await?;
            ready.wait().await;

            loop {
                if completed.load(Ordering::SeqCst) >= total_jobs {
                    break;
                }

                // Timed dequeue so workers re-check completion instead of parking forever
                // after the subject is drained.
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
                    match tokio::time::timeout(Duration::from_secs(RUN_TIMEOUT_SECS), run).await {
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
                            error: Some(format!("sandbox run timed out after {RUN_TIMEOUT_SECS}s")),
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
        "enqueueing {total_jobs} jobs ({}×{}) on {} ({}) with {WORKER_COUNT} workers",
        PER_LANGUAGE,
        templates.len(),
        config.jobs_subject,
        config.url
    );
    for job in jobs {
        producer.enqueue(job).await?;
    }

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

    // Workers may still be blocked on dequeue after the last message; abort them.
    workers.abort_all();
    while workers.join_next().await.is_some() {}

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
        "  peak_in_flight {} / {WORKER_COUNT} workers",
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
        && ok_by_label.get("PY") == Some(&PER_LANGUAGE)
        && ok_by_label.get("NODEJS") == Some(&PER_LANGUAGE)
        && ok_by_label.get("CCPP") == Some(&PER_LANGUAGE)
    {
        println!("all {total_jobs} executions passed (parallel via NATS, {WORKER_COUNT} workers)");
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
