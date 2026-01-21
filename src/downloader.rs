use anyhow::{Context, Result};
use lazy_static::lazy_static;
use regex::Regex;
use reqwest::Client;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::fs::File;
use tokio::io::AsyncWriteExt;

lazy_static! {
    // GitHub repo URL pattern: github.com/owner/repo
    static ref GITHUB_REPO_PATTERN: Regex =
        Regex::new(r"^https?://github\.com/([a-zA-Z0-9_-]+)/([a-zA-Z0-9_.-]+)").unwrap();
}

pub struct Downloader {
    client: Client,
}

pub struct DownloadResult {
    pub success: bool,
    pub skipped: bool,
    pub file_path: PathBuf,
    pub bytes_written: u64,
    pub error: Option<String>,
}

impl Downloader {
    pub fn new() -> Result<Self> {
        let client = Client::builder()
            .timeout(Duration::from_secs(300)) // 5 minutes
            .build()
            .context("Failed to create HTTP client")?;

        Ok(Self { client })
    }

    pub async fn download(&self, url: &str, target_dir: &Path) -> DownloadResult {
        // Check if this is a GitHub repo URL
        if is_github_repo_url(url) {
            return self.download_github_repo(url, target_dir).await;
        }

        // Normal download
        self.download_normal(url, target_dir).await
    }

    async fn download_github_repo(&self, url: &str, target_dir: &Path) -> DownloadResult {
        let (owner, repo) = match extract_github_info(url) {
            Some((o, r)) => (o, r),
            None => {
                return DownloadResult {
                    success: false,
                    skipped: false,
                    file_path: PathBuf::new(),
                    bytes_written: 0,
                    error: Some("Failed to parse GitHub URL".to_string()),
                }
            }
        };

        let filename = format!("{}-{}.zip", owner, repo);
        let file_path = target_dir.join(&filename);

        // Check if file already exists
        if file_path.exists() {
            return DownloadResult {
                success: false,
                skipped: true,
                file_path,
                bytes_written: 0,
                error: Some("file already exists".to_string()),
            };
        }

        // Try main, master, HEAD branches
        let branches = ["main", "master", "HEAD"];
        let mut last_error = String::new();

        for branch in branches {
            let archive_url = if branch == "HEAD" {
                format!("https://github.com/{}/{}/archive/HEAD.zip", owner, repo)
            } else {
                format!(
                    "https://github.com/{}/{}/archive/refs/heads/{}.zip",
                    owner, repo, branch
                )
            };

            match self.try_download(&archive_url, &file_path).await {
                Ok(bytes) => {
                    return DownloadResult {
                        success: true,
                        skipped: false,
                        file_path,
                        bytes_written: bytes,
                        error: None,
                    };
                }
                Err(e) => {
                    last_error = e.to_string();
                    continue;
                }
            }
        }

        DownloadResult {
            success: false,
            skipped: false,
            file_path,
            bytes_written: 0,
            error: Some(format!(
                "Failed to download GitHub repo from all branches: {}",
                last_error
            )),
        }
    }

    async fn download_normal(&self, url: &str, target_dir: &Path) -> DownloadResult {
        // Get filename from URL
        let filename = match get_filename_from_url(url) {
            Ok(f) => f,
            Err(e) => {
                return DownloadResult {
                    success: false,
                    skipped: false,
                    file_path: PathBuf::new(),
                    bytes_written: 0,
                    error: Some(format!("Failed to parse URL: {}", e)),
                }
            }
        };

        let mut file_path = target_dir.join(&filename);

        // Check if file already exists (before request)
        if file_path.exists() {
            return DownloadResult {
                success: false,
                skipped: true,
                file_path,
                bytes_written: 0,
                error: Some("file already exists".to_string()),
            };
        }

        // Make HTTP request
        let response = match self.client.get(url).send().await {
            Ok(r) => r,
            Err(e) => {
                return DownloadResult {
                    success: false,
                    skipped: false,
                    file_path,
                    bytes_written: 0,
                    error: Some(format!("HTTP request failed: {}", e)),
                }
            }
        };

        // Check status code
        if !response.status().is_success() {
            return DownloadResult {
                success: false,
                skipped: false,
                file_path,
                bytes_written: 0,
                error: Some(format!("HTTP {}", response.status())),
            };
        }

        // Try to get filename from Content-Disposition header
        if let Some(cd) = response.headers().get("content-disposition") {
            if let Ok(cd_str) = cd.to_str() {
                if let Some(cd_filename) = parse_content_disposition(cd_str) {
                    file_path = target_dir.join(&cd_filename);

                    // Check again if file exists with new filename
                    if file_path.exists() {
                        return DownloadResult {
                            success: false,
                            skipped: true,
                            file_path,
                            bytes_written: 0,
                            error: Some("file already exists".to_string()),
                        };
                    }
                }
            }
        }

        // Download to file
        match self.write_response_to_file(response, &file_path).await {
            Ok(bytes) => DownloadResult {
                success: true,
                skipped: false,
                file_path,
                bytes_written: bytes,
                error: None,
            },
            Err(e) => {
                // Clean up partial file
                let _ = tokio::fs::remove_file(&file_path).await;
                DownloadResult {
                    success: false,
                    skipped: false,
                    file_path,
                    bytes_written: 0,
                    error: Some(format!("Failed to write file: {}", e)),
                }
            }
        }
    }

    async fn try_download(&self, url: &str, file_path: &Path) -> Result<u64> {
        let response = self.client.get(url).send().await?;

        if !response.status().is_success() {
            anyhow::bail!("HTTP {}", response.status());
        }

        self.write_response_to_file(response, file_path).await
    }

    async fn write_response_to_file(
        &self,
        response: reqwest::Response,
        file_path: &Path,
    ) -> Result<u64> {
        let mut file = File::create(file_path).await?;
        let bytes = response.bytes().await?;
        let len = bytes.len() as u64;
        file.write_all(&bytes).await?;
        file.flush().await?;
        Ok(len)
    }
}

fn is_github_repo_url(url: &str) -> bool {
    // Skip if already an archive URL, releases, or raw content
    if url.contains("/archive/")
        || url.contains("/releases/")
        || url.contains("raw.githubusercontent.com")
    {
        return false;
    }

    GITHUB_REPO_PATTERN.is_match(url)
}

fn extract_github_info(url: &str) -> Option<(String, String)> {
    let caps = GITHUB_REPO_PATTERN.captures(url)?;
    let owner = caps.get(1)?.as_str().to_string();
    let mut repo = caps.get(2)?.as_str().to_string();

    // Clean up repo name
    repo = repo.trim_end_matches(".git").to_string();

    // Remove any path segments after repo name
    if let Some(idx) = repo.find(|c| c == '/' || c == '#' || c == '?') {
        repo = repo[..idx].to_string();
    }

    Some((owner, repo))
}

fn get_filename_from_url(url: &str) -> Result<String> {
    let parsed = url::Url::parse(url)?;
    let path = parsed.path();

    // Get the last segment of the path
    let filename = path.split('/').last().unwrap_or("");

    // If filename is empty or a directory, generate default name
    let filename = if filename.is_empty() || filename == "/" || filename == "." {
        let host = parsed.host_str().unwrap_or("download");
        sanitize_filename(&format!("download_{}", host))
    } else {
        sanitize_filename(filename)
    };

    // Add .bin extension if no extension present
    let filename = if !filename.contains('.') {
        format!("{}.bin", filename)
    } else {
        filename
    };

    Ok(filename)
}

fn parse_content_disposition(header: &str) -> Option<String> {
    for part in header.split(';') {
        let part = part.trim();

        // Handle filename*=UTF-8''filename format
        if let Some(value) = part.strip_prefix("filename*=") {
            let value = if let Some(idx) = value.find("''") {
                &value[idx + 2..]
            } else {
                value
            };
            let value = value.trim_matches(|c| c == '"' || c == '\'');
            if !value.is_empty() {
                return Some(sanitize_filename(value));
            }
        }

        // Handle filename="value" or filename=value format
        if let Some(value) = part.strip_prefix("filename=") {
            let value = value.trim_matches(|c| c == '"' || c == '\'');
            if !value.is_empty() {
                return Some(sanitize_filename(value));
            }
        }
    }

    None
}

fn sanitize_filename(filename: &str) -> String {
    // Replace invalid Windows filename characters
    let invalid_chars = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];
    let mut result: String = filename
        .chars()
        .map(|c| if invalid_chars.contains(&c) { '_' } else { c })
        .collect();

    // Remove leading/trailing spaces and dots
    result = result.trim().trim_matches('.').to_string();

    // Limit filename length (Windows has 260 char path limit)
    if result.len() > 200 {
        if let Some(dot_idx) = result.rfind('.') {
            let ext = &result[dot_idx..];
            let base = &result[..200 - ext.len()];
            result = format!("{}{}", base, ext);
        } else {
            result = result[..200].to_string();
        }
    }

    result
}

pub fn format_bytes(bytes: u64) -> String {
    const UNIT: u64 = 1024;

    if bytes < UNIT {
        return format!("{} B", bytes);
    }

    let mut div = UNIT;
    let mut exp = 0;
    let units = ['K', 'M', 'G', 'T', 'P', 'E'];

    while bytes / div >= UNIT && exp < units.len() - 1 {
        div *= UNIT;
        exp += 1;
    }

    format!("{:.1} {}B", bytes as f64 / div as f64, units[exp])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_github_repo_url() {
        assert!(is_github_repo_url("https://github.com/owner/repo"));
        assert!(is_github_repo_url("https://github.com/owner/repo-name"));
        assert!(!is_github_repo_url(
            "https://github.com/owner/repo/archive/main.zip"
        ));
        assert!(!is_github_repo_url(
            "https://github.com/owner/repo/releases/tag/v1.0"
        ));
        assert!(!is_github_repo_url(
            "https://raw.githubusercontent.com/owner/repo/main/file.txt"
        ));
    }

    #[test]
    fn test_extract_github_info() {
        assert_eq!(
            extract_github_info("https://github.com/owner/repo"),
            Some(("owner".to_string(), "repo".to_string()))
        );
        assert_eq!(
            extract_github_info("https://github.com/owner/repo.git"),
            Some(("owner".to_string(), "repo".to_string()))
        );
    }

    #[test]
    fn test_format_bytes() {
        assert_eq!(format_bytes(500), "500 B");
        assert_eq!(format_bytes(1024), "1.0 KB");
        assert_eq!(format_bytes(1536), "1.5 KB");
        assert_eq!(format_bytes(1048576), "1.0 MB");
    }

    #[test]
    fn test_sanitize_filename() {
        assert_eq!(sanitize_filename("file.txt"), "file.txt");
        assert_eq!(sanitize_filename("file:name.txt"), "file_name.txt");
        assert_eq!(sanitize_filename("  file.txt  "), "file.txt");
    }
}
