use anyhow::Result;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

pub fn find_markdown_files(input_paths: &[PathBuf], recursive: bool) -> Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    let mut seen = HashSet::new();

    for input_path in input_paths {
        if !input_path.exists() {
            eprintln!(
                "{} Path does not exist: {}",
                console::style("Warning:").yellow(),
                input_path.display()
            );
            continue;
        }

        if input_path.is_file() {
            if is_markdown_file(input_path) {
                let canonical = input_path
                    .canonicalize()
                    .unwrap_or_else(|_| input_path.clone());
                if seen.insert(canonical) {
                    files.push(input_path.clone());
                }
            }
        } else if input_path.is_dir() {
            let walker = if recursive {
                WalkDir::new(input_path).follow_links(true)
            } else {
                WalkDir::new(input_path).max_depth(1)
            };

            for entry in walker.into_iter().filter_map(|e| e.ok()) {
                let path = entry.path();
                if path.is_file() && is_markdown_file(path) {
                    let canonical = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
                    if seen.insert(canonical) {
                        files.push(path.to_path_buf());
                    }
                }
            }
        }
    }

    Ok(files)
}

fn is_markdown_file(path: &Path) -> bool {
    path.extension()
        .map_or(false, |ext| ext.eq_ignore_ascii_case("md"))
}
