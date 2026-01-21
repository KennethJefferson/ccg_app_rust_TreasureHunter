use anyhow::Result;
use lazy_static::lazy_static;
use regex::Regex;
use std::collections::HashSet;
use std::path::Path;

lazy_static! {
    // Match markdown links: [text](url)
    static ref MARKDOWN_LINK_PATTERN: Regex =
        Regex::new(r"\[([^\]]+)\]\(([^)]+)\)").unwrap();

    // Match plain URLs (http:// and https://)
    // Matches URLs until whitespace or common delimiters
    static ref URL_PATTERN: Regex =
        Regex::new(r#"https?://[^\s<>"'`\[\]{}|\\^()]+"#).unwrap();
}

pub fn extract_urls_from_file(path: &Path) -> Result<Vec<String>> {
    let content = std::fs::read_to_string(path)?;
    let mut url_set: HashSet<String> = HashSet::new();

    // Extract markdown links [text](url)
    for cap in MARKDOWN_LINK_PATTERN.captures_iter(&content) {
        if let Some(url_match) = cap.get(2) {
            let url = url_match.as_str().trim();
            if is_valid_url(url) {
                url_set.insert(url.to_string());
            }
        }
    }

    // Extract plain URLs
    for url_match in URL_PATTERN.find_iter(&content) {
        let url = url_match.as_str().trim();
        if is_valid_url(url) {
            url_set.insert(url.to_string());
        }
    }

    Ok(url_set.into_iter().collect())
}

fn is_valid_url(url: &str) -> bool {
    // Must start with http:// or https://
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return false;
    }

    // Must have more than just the protocol
    if url.len() < 10 {
        return false;
    }

    // Filter out common false positives
    let lower_url = url.to_lowercase();
    if lower_url.contains("example.com")
        || lower_url.contains("example.org")
        || lower_url.contains("localhost")
        || lower_url.contains("127.0.0.1")
    {
        return false;
    }

    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_valid_url() {
        assert!(is_valid_url("https://github.com/owner/repo"));
        assert!(is_valid_url("http://example.net/file.zip"));
        assert!(!is_valid_url("https://example.com/test"));
        assert!(!is_valid_url("https://localhost:8080"));
        assert!(!is_valid_url("ftp://server.com/file"));
        assert!(!is_valid_url("http://"));
    }
}
