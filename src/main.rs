mod config;
mod downloader;
mod parser;
mod scanner;
mod styles;
mod worker;

use anyhow::{Context, Result};
use async_channel::bounded;
use clap::Parser;
use indicatif::{MultiProgress, ProgressBar, ProgressStyle};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;

use config::Config;
use styles::Styles;
use worker::{format_result, worker, Stats, WorkItem, WorkResult};

fn num_cpus() -> usize {
    num_cpus::get()
}

#[derive(Parser, Debug)]
#[command(name = "TreasureHunter")]
#[command(author = "Tony")]
#[command(version = "0.1.0")]
#[command(about = "Scan markdown files for URLs and download files to source directory")]
#[command(after_help = r#"EXAMPLES:
  TreasureHunter -i file.md
  TreasureHunter -i "C:\docs" -r
  TreasureHunter -i "[dir1 dir2]" -r -w 4
  TreasureHunter -i "C:\path" -r -v
"#)]
struct Args {
    /// Input: file, directory, or bracketed list "[item1 item2 ...]"
    #[arg(short, long, required = true, value_parser = parse_bracket_input, num_args = 1..)]
    input: Vec<Vec<PathBuf>>,

    /// Recursive search (for directories)
    #[arg(short, long, default_value_t = false)]
    recursive: bool,

    /// Number of parallel workers (default: CPU cores)
    #[arg(short, long, default_value_t = num_cpus())]
    workers: usize,

    /// Verbose output
    #[arg(short, long, default_value_t = false)]
    verbose: bool,
}

fn parse_bracket_input(s: &str) -> Result<Vec<PathBuf>, String> {
    let trimmed = s.trim();

    if trimmed.starts_with('[') && trimmed.ends_with(']') {
        let inner = &trimmed[1..trimmed.len() - 1];
        let paths: Vec<PathBuf> = inner.split_whitespace().map(PathBuf::from).collect();

        if paths.is_empty() {
            return Err("Empty input list".to_string());
        }
        Ok(paths)
    } else {
        Ok(vec![PathBuf::from(trimmed)])
    }
}

fn create_progress_bars(
    total_items: usize,
    num_workers: usize,
    styles: &Styles,
) -> (MultiProgress, ProgressBar, Vec<ProgressBar>) {
    let multi = MultiProgress::new();

    // Main progress bar (magenta theme as per plan)
    let main_pb = multi.add(ProgressBar::new(total_items as u64));
    main_pb.set_style(
        ProgressStyle::with_template(
            "  {spinner:.magenta} [{elapsed_precise}] [{bar:40.magenta/blue}] {pos}/{len} ({eta})",
        )
        .unwrap()
        .progress_chars("█▓▒░"),
    );
    main_pb.enable_steady_tick(Duration::from_millis(100));

    // Worker spinners with rotating colors
    let worker_spinners: Vec<ProgressBar> = (0..num_workers)
        .map(|id| {
            let pb = multi.add(ProgressBar::new_spinner());
            let color = styles.worker_color(id);
            pb.set_style(
                ProgressStyle::with_template(&format!(
                    "  {{spinner:.{}}} Worker {}: {{msg}}",
                    color, id
                ))
                .unwrap(),
            );
            pb.set_message("idle");
            pb.enable_steady_tick(Duration::from_millis(80));
            pb
        })
        .collect();

    (multi, main_pb, worker_spinners)
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();
    let styles = Styles::new();

    // Load config
    let config = Config::load().unwrap_or_default();

    // ═══════════════════════════════════════════════════════════════
    // PHASE 1: Configuration Display
    // ═══════════════════════════════════════════════════════════════
    println!(
        "{}",
        styles.header.apply_to("TreasureHunter v0.1.0")
    );
    println!("{}", styles.dim.apply_to("═".repeat(50)));
    println!(
        "Workers:   {}",
        styles.info.apply_to(args.workers)
    );
    println!(
        "Recursive: {}",
        styles.info.apply_to(args.recursive)
    );
    println!(
        "Verbose:   {}",
        styles.info.apply_to(args.verbose)
    );
    println!();

    let start = std::time::Instant::now();
    let stats = Arc::new(Stats::new());

    // ═══════════════════════════════════════════════════════════════
    // PHASE 2: Discovery
    // ═══════════════════════════════════════════════════════════════
    println!(
        "{} Finding markdown files...",
        styles.dim.apply_to("[1/3]")
    );

    let input_paths: Vec<PathBuf> = args.input.into_iter().flatten().collect();
    let md_files = scanner::find_markdown_files(&input_paths, args.recursive)?;

    if md_files.is_empty() {
        println!(
            "  {} No markdown files found",
            styles.warning.apply_to("⚠")
        );
        return Ok(());
    }

    println!(
        "  Found {} markdown file(s)",
        styles.success.apply_to(md_files.len())
    );

    // Extract URLs from markdown files
    println!(
        "{} Extracting URLs from files...",
        styles.dim.apply_to("[2/3]")
    );

    let mut work_items: Vec<WorkItem> = Vec::new();

    for md_file in &md_files {
        stats.inc_files_scanned();

        match parser::extract_urls_from_file(md_file) {
            Ok(urls) => {
                if !urls.is_empty() {
                    stats.add_urls_found(urls.len());

                    // Target directory is the markdown file's directory
                    let target_dir = md_file
                        .parent()
                        .map(|p| p.to_path_buf())
                        .unwrap_or_else(|| PathBuf::from("."));

                    for url in urls {
                        work_items.push(WorkItem {
                            url,
                            target_dir: target_dir.clone(),
                            source_file: md_file.clone(),
                        });
                    }
                }
            }
            Err(e) => {
                if args.verbose {
                    eprintln!(
                        "  {} Failed to parse {}: {}",
                        styles.error.apply_to("✗"),
                        md_file.display(),
                        e
                    );
                }
            }
        }
    }

    println!(
        "  Found {} URL(s) in {} file(s)",
        styles.success.apply_to(stats.urls_found()),
        stats.files_scanned()
    );

    if work_items.is_empty() {
        println!(
            "  {} No URLs to download",
            styles.warning.apply_to("⚠")
        );
        config.play_completion_chime();
        return Ok(());
    }

    println!();

    // ═══════════════════════════════════════════════════════════════
    // PHASE 3: Processing
    // ═══════════════════════════════════════════════════════════════
    println!(
        "{} Downloading files...",
        styles.dim.apply_to("[3/3]")
    );

    let total_items = work_items.len();
    let num_workers = args.workers.min(total_items);

    // Create channels
    let (work_tx, work_rx) = bounded::<WorkItem>(total_items);
    let (result_tx, mut result_rx) = mpsc::channel::<WorkResult>(total_items);

    // Create progress bars
    let (multi, main_pb, worker_spinners) = create_progress_bars(total_items, num_workers, &styles);

    // Spawn workers
    let mut handles = Vec::with_capacity(num_workers);
    for i in 0..num_workers {
        let rx = work_rx.clone();
        let tx = result_tx.clone();
        let spinner = worker_spinners[i].clone();
        let stats_clone = Arc::clone(&stats);

        handles.push(tokio::spawn(async move {
            worker(i, rx, tx, spinner, stats_clone).await;
        }));
    }
    drop(result_tx); // Drop original sender

    // Enqueue work items
    for item in work_items {
        work_tx
            .send(item)
            .await
            .context("Failed to enqueue work item")?;
    }
    drop(work_tx); // Signal no more work

    // Collect results
    let verbose = args.verbose;
    let mut results = Vec::with_capacity(total_items);

    while let Some(result) = result_rx.recv().await {
        if let Some(msg) = format_result(&result, verbose) {
            multi.suspend(|| println!("{}", msg));
        }
        results.push(result);
        main_pb.inc(1);
    }

    // Wait for workers
    for handle in handles {
        handle.await?;
    }

    main_pb.finish_and_clear();

    // Clear worker spinners
    for spinner in worker_spinners {
        spinner.finish_and_clear();
    }

    // ═══════════════════════════════════════════════════════════════
    // PHASE 4: Summary
    // ═══════════════════════════════════════════════════════════════
    println!();
    println!("{}", styles.dim.apply_to("═".repeat(50)));
    println!("{}", styles.header.apply_to("Summary"));
    println!("{}", styles.dim.apply_to("═".repeat(50)));

    let succeeded = stats.succeeded();
    let skipped = stats.skipped();
    let failed = stats.failed();

    println!(
        "  Files scanned:  {}",
        styles.info.apply_to(stats.files_scanned())
    );
    println!(
        "  URLs found:     {}",
        styles.info.apply_to(stats.urls_found())
    );
    println!(
        "  {} {}",
        styles.success.apply_to("Succeeded:"),
        succeeded
    );
    if skipped > 0 {
        println!(
            "  {} {}",
            styles.warning.apply_to("Skipped:  "),
            skipped
        );
    }
    if failed > 0 {
        println!(
            "  {} {}",
            styles.error.apply_to("Failed:   "),
            failed
        );
    }
    println!("  Time:           {:.2?}", start.elapsed());

    // Play completion chime
    config.play_completion_chime();

    // Exit with error code if failures occurred
    if failed > 0 {
        std::process::exit(1);
    }

    Ok(())
}
