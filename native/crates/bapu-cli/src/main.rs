//! `bapu` — Headless pure-Rust CLI runner for Bapu Studio collections in CI/CD pipelines.
//!
//! Examples:
//!   bapu run ./api-collection/ --env ./staging.env --junit results.xml
//!   bapu run ./collection.json --env ./env.json --data ./users.csv --iterations 3
//!   bapu convert ./collection.json --to openapi --out openapi.json

use anyhow::{bail, Context, Result};
use bapu_core::collection_io::{
    export_to_markdown_docs, export_to_openapi, export_to_postman, import_from_openapi,
    import_from_postman, import_native_collection, import_postman_environment,
};
use bapu_core::collection_sync::read_collection_folder;
use bapu_core::cookies::CookieJar;
use bapu_core::developer_tools::{format_runner_junit_xml, parse_dotenv};
use bapu_core::runner::{parse_iteration_data, run_collection, RunnerOptions};
use bapu_core::types::{Collection, Environment};
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

fn print_usage() {
    eprintln!(
        r#"bapu {ver} — Bapu Studio Headless CLI Runner (100% Pure Rust, Zero Telemetry)

USAGE:
  bapu run <COLLECTION_PATH> [OPTIONS]
  bapu convert <COLLECTION_PATH> --to <postman|openapi|markdown> [--out <FILE>]
  bapu --version | --help

COLLECTION_PATH can be:
  - A Git-synced Bapu Studio collection directory (containing collection.json + requests/)
  - A Bapu Studio native collection JSON file
  - A Postman Collection v2.1 JSON file
  - An OpenAPI 3.0 / 3.1 JSON file

RUN OPTIONS:
  --env <PATH>          Environment file (.env, Bapu JSON, or Postman Environment JSON)
  --data <PATH>         CSV or JSON array data file for data-driven iterations
  --iterations <N>      Number of iterations to run (default: 1, or row count if --data set)
  --delay <MS>          Delay in milliseconds between requests (default: 0)
  --junit <PATH>        Write a JUnit XML report for GitHub Actions / GitLab CI / Jenkins
  --json <PATH>         Write a machine-readable JSON run summary report
  --timeout <SECS>      Default HTTP timeout in seconds (default: 30)
"#,
        ver = env!("CARGO_PKG_VERSION")
    );
}

fn load_collection(path: &Path) -> Result<Collection> {
    if path.is_dir() {
        return read_collection_folder(path)
            .with_context(|| format!("reading collection directory {}", path.display()));
    }
    let raw = std::fs::read_to_string(path)
        .with_context(|| format!("reading collection file {}", path.display()))?;

    if let Ok(col) = import_native_collection(&raw) {
        if !col.requests.is_empty() || !col.name.is_empty() {
            return Ok(col);
        }
    }
    if let Ok(col) = import_from_postman(&raw) {
        return Ok(col);
    }
    if let Ok(col) = import_from_openapi(&raw) {
        return Ok(col);
    }
    bail!(
        "Could not parse {} as a Bapu Studio, Postman v2.1, or OpenAPI 3.x collection",
        path.display()
    );
}

fn load_environment(path: &Path) -> Result<Environment> {
    let raw = std::fs::read_to_string(path)
        .with_context(|| format!("reading environment file {}", path.display()))?;
    let trimmed = raw.trim();
    if trimmed.starts_with('{') {
        if let Ok(env) = serde_json::from_str::<Environment>(trimmed) {
            if !env.name.is_empty() || !env.variables.is_empty() {
                return Ok(env);
            }
        }
        if let Ok(env) = import_postman_environment(trimmed) {
            return Ok(env);
        }
    }
    Ok(Environment {
        id: "cli-dotenv".into(),
        name: path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(".env")
            .to_string(),
        variables: parse_dotenv(&raw),
    })
}

async fn cmd_run(args: &[String]) -> Result<ExitCode> {
    let Some(target) = args.first() else {
        print_usage();
        bail!("missing <COLLECTION_PATH> argument for `bapu run`");
    };

    let mut env_path: Option<String> = None;
    let mut data_path: Option<String> = None;
    let mut iterations: Option<usize> = None;
    let mut delay_ms: u64 = 0;
    let mut junit_path: Option<String> = None;
    let mut json_path: Option<String> = None;
    let mut timeout_secs: u64 = 30;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--env" | "-e" => {
                i += 1;
                env_path = Some(args.get(i).context("--env requires a path")?.clone());
            }
            "--data" | "-d" => {
                i += 1;
                data_path = Some(args.get(i).context("--data requires a path")?.clone());
            }
            "--iterations" | "-n" => {
                i += 1;
                iterations = Some(
                    args.get(i)
                        .context("--iterations requires a number")?
                        .parse()
                        .context("invalid --iterations number")?,
                );
            }
            "--delay" => {
                i += 1;
                delay_ms = args
                    .get(i)
                    .context("--delay requires milliseconds")?
                    .parse()
                    .context("invalid --delay number")?;
            }
            "--junit" => {
                i += 1;
                junit_path = Some(args.get(i).context("--junit requires an output path")?.clone());
            }
            "--json" => {
                i += 1;
                json_path = Some(args.get(i).context("--json requires an output path")?.clone());
            }
            "--timeout" => {
                i += 1;
                timeout_secs = args
                    .get(i)
                    .context("--timeout requires seconds")?
                    .parse()
                    .context("invalid --timeout number")?;
            }
            "-h" | "--help" => {
                print_usage();
                return Ok(ExitCode::SUCCESS);
            }
            other => bail!("unknown flag `{other}` (run `bapu --help`)"),
        }
        i += 1;
    }

    let collection = load_collection(Path::new(target))?;
    let env = match env_path {
        Some(ref p) => load_environment(Path::new(p))?,
        None => Environment {
            id: "cli-default".into(),
            name: "Default".into(),
            variables: vec![],
        },
    };
    let data_rows = match data_path {
        Some(ref p) => {
            let raw = std::fs::read_to_string(p)
                .with_context(|| format!("reading data file {p}"))?;
            parse_iteration_data(&raw)?
        }
        None => vec![],
    };

    let iter_count = iterations.unwrap_or_else(|| data_rows.len().max(1));
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(timeout_secs))
        .build()?;
    let mut jar = CookieJar::default();
    let opts = RunnerOptions {
        iterations: iter_count,
        delay_ms,
        data_rows,
    };

    println!(
        "⚡ Bapu Studio CLI v{} — Running \"{}\" ({} requests × {} iteration(s))",
        env!("CARGO_PKG_VERSION"),
        collection.name,
        collection.requests.len(),
        iter_count
    );

    let report = run_collection(&client, &collection, &env, &[], &mut jar, &opts).await?;

    for step in &report.steps {
        let status_label = match (&step.error, step.status) {
            (Some(err), _) => format!("ERR ({err})"),
            (None, Some(code)) => format!("HTTP {code}"),
            (None, None) => "N/A".into(),
        };
        let failed_here = step.assertions.iter().filter(|a| !a.passed).count();
        let icon = if step.error.is_some() || failed_here > 0 {
            "✗"
        } else {
            "✓"
        };
        println!(
            "  {icon} [iter {}] {:<6} {} — {} ({}ms)",
            step.iteration,
            step.method.as_str(),
            step.request_name,
            status_label,
            step.time_ms
        );
        for a in &step.assertions {
            if a.passed {
                println!("      ✓ {}", a.name);
            } else {
                println!(
                    "      ✗ {} — {}",
                    a.name,
                    a.error.as_deref().unwrap_or("failed")
                );
            }
        }
    }

    println!(
        "\nSummary: {} request(s), {} passed / {} failed assertion(s), {} transport error(s) | avg {}ms, p95 {}ms, max {}ms",
        report.total_requests,
        report.passed_assertions,
        report.failed_assertions,
        report.failed_requests,
        report.avg_ms,
        report.p95_ms,
        report.max_ms
    );

    if let Some(ref jp) = junit_path {
        let xml = format_runner_junit_xml(&report);
        std::fs::write(jp, xml).with_context(|| format!("writing JUnit XML to {jp}"))?;
        println!("Wrote JUnit XML report to {jp}");
    }

    if let Some(ref sp) = json_path {
        let summary = serde_json::json!({
            "collection": report.collection_name,
            "iterations": report.iterations_ran,
            "totalRequests": report.total_requests,
            "passedAssertions": report.passed_assertions,
            "failedAssertions": report.failed_assertions,
            "failedRequests": report.failed_requests,
            "minMs": report.min_ms,
            "avgMs": report.avg_ms,
            "p95Ms": report.p95_ms,
            "maxMs": report.max_ms,
        });
        std::fs::write(sp, serde_json::to_string_pretty(&summary)?)
            .with_context(|| format!("writing JSON report to {sp}"))?;
        println!("Wrote JSON summary report to {sp}");
    }

    if report.failed_assertions > 0 || report.failed_requests > 0 {
        Ok(ExitCode::FAILURE)
    } else {
        Ok(ExitCode::SUCCESS)
    }
}

fn cmd_convert(args: &[String]) -> Result<ExitCode> {
    let Some(target) = args.first() else {
        print_usage();
        bail!("missing <COLLECTION_PATH> argument for `bapu convert`");
    };
    let mut fmt = String::from("openapi");
    let mut out_path: Option<String> = None;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--to" | "-t" => {
                i += 1;
                fmt = args.get(i).context("--to requires a format")?.clone();
            }
            "--out" | "-o" => {
                i += 1;
                out_path = Some(args.get(i).context("--out requires a path")?.clone());
            }
            other => bail!("unknown flag `{other}`"),
        }
        i += 1;
    }

    let col = load_collection(Path::new(target))?;
    let rendered = match fmt.to_ascii_lowercase().as_str() {
        "postman" => export_to_postman(&col)?,
        "openapi" => export_to_openapi(&col)?,
        "markdown" | "md" => export_to_markdown_docs(&col),
        other => bail!("unsupported --to format `{other}` (expected postman, openapi, or markdown)"),
    };

    match out_path {
        Some(p) => {
            std::fs::write(&p, rendered).with_context(|| format!("writing {p}"))?;
            println!("Converted \"{}\" -> {p}", col.name);
        }
        None => print!("{rendered}"),
    }
    Ok(ExitCode::SUCCESS)
}

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() || matches!(args[0].as_str(), "-h" | "--help") {
        print_usage();
        return ExitCode::SUCCESS;
    }
    if matches!(args[0].as_str(), "-V" | "--version") {
        println!("bapu {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }

    let result = match args[0].as_str() {
        "run" => cmd_run(&args[1..]).await,
        "convert" => cmd_convert(&args[1..]),
        other => Err(anyhow::anyhow!("unknown subcommand `{other}` (run `bapu --help`)")),
    };

    match result {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::FAILURE
        }
    }
}
