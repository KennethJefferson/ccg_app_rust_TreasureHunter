use crate::downloader::{format_bytes, Downloader};
use indicatif::ProgressBar;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct WorkItem {
    pub url: String,
    pub target_dir: PathBuf,
    pub source_file: PathBuf,
}

#[derive(Debug)]
pub enum WorkResult {
    Success {
        url: String,
        file_path: PathBuf,
        bytes: u64,
    },
    Skipped {
        url: String,
        file_path: PathBuf,
        reason: String,
    },
    Failed {
        url: String,
        error: String,
    },
}

pub struct Stats {
    pub files_scanned: AtomicUsize,
    pub urls_found: AtomicUsize,
    pub downloads_succeeded: AtomicUsize,
    pub downloads_skipped: AtomicUsize,
    pub downloads_failed: AtomicUsize,
}

impl Stats {
    pub fn new() -> Self {
        Self {
            files_scanned: AtomicUsize::new(0),
            urls_found: AtomicUsize::new(0),
            downloads_succeeded: AtomicUsize::new(0),
            downloads_skipped: AtomicUsize::new(0),
            downloads_failed: AtomicUsize::new(0),
        }
    }

    pub fn inc_files_scanned(&self) {
        self.files_scanned.fetch_add(1, Ordering::Relaxed);
    }

    pub fn add_urls_found(&self, count: usize) {
        self.urls_found.fetch_add(count, Ordering::Relaxed);
    }

    pub fn inc_succeeded(&self) {
        self.downloads_succeeded.fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_skipped(&self) {
        self.downloads_skipped.fetch_add(1, Ordering::Relaxed);
    }

    pub fn inc_failed(&self) {
        self.downloads_failed.fetch_add(1, Ordering::Relaxed);
    }

    pub fn files_scanned(&self) -> usize {
        self.files_scanned.load(Ordering::Relaxed)
    }

    pub fn urls_found(&self) -> usize {
        self.urls_found.load(Ordering::Relaxed)
    }

    pub fn succeeded(&self) -> usize {
        self.downloads_succeeded.load(Ordering::Relaxed)
    }

    pub fn skipped(&self) -> usize {
        self.downloads_skipped.load(Ordering::Relaxed)
    }

    pub fn failed(&self) -> usize {
        self.downloads_failed.load(Ordering::Relaxed)
    }
}

impl Default for Stats {
    fn default() -> Self {
        Self::new()
    }
}

pub async fn worker(
    _id: usize,
    work_rx: async_channel::Receiver<WorkItem>,
    result_tx: tokio::sync::mpsc::Sender<WorkResult>,
    spinner: ProgressBar,
    stats: Arc<Stats>,
) {
    let downloader = match Downloader::new() {
        Ok(d) => d,
        Err(e) => {
            spinner.set_message(format!("Error: {}", e));
            return;
        }
    };

    while let Ok(item) = work_rx.recv().await {
        // Truncate URL for display (show last 50 chars)
        let display_url = if item.url.len() > 50 {
            format!("...{}", &item.url[item.url.len() - 47..])
        } else {
            item.url.clone()
        };
        spinner.set_message(display_url);

        let download_result = downloader.download(&item.url, &item.target_dir).await;

        let result = if download_result.success {
            stats.inc_succeeded();
            WorkResult::Success {
                url: item.url,
                file_path: download_result.file_path,
                bytes: download_result.bytes_written,
            }
        } else if download_result.skipped {
            stats.inc_skipped();
            WorkResult::Skipped {
                url: item.url,
                file_path: download_result.file_path,
                reason: download_result.error.unwrap_or_default(),
            }
        } else {
            stats.inc_failed();
            WorkResult::Failed {
                url: item.url,
                error: download_result.error.unwrap_or_else(|| "Unknown error".to_string()),
            }
        };

        spinner.set_message("idle");
        let _ = result_tx.send(result).await;
    }

    spinner.finish_and_clear();
}

pub fn format_result(result: &WorkResult, verbose: bool) -> Option<String> {
    match result {
        WorkResult::Success {
            file_path, bytes, ..
        } => {
            if verbose {
                Some(format!(
                    "  {} {} ({})",
                    console::style("✓").green(),
                    file_path.display(),
                    format_bytes(*bytes)
                ))
            } else {
                None
            }
        }
        WorkResult::Skipped {
            file_path, reason, ..
        } => {
            if verbose {
                Some(format!(
                    "  {} {} ({})",
                    console::style("○").yellow(),
                    file_path.display(),
                    reason
                ))
            } else {
                None
            }
        }
        WorkResult::Failed { url, error } => Some(format!(
            "  {} {} - {}",
            console::style("✗").red(),
            url,
            error
        )),
    }
}
