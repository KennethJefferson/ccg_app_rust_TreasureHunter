# TreasureHunter - Claude Code Guidelines

## Project Overview

TreasureHunter is a Rust CLI application that scans markdown files for URLs and downloads referenced files to the source file's directory.

## Architecture

```
src/
├── main.rs        # CLI args (clap), three-phase orchestration
├── scanner.rs     # Directory traversal (walkdir), finds .md files
├── parser.rs      # URL extraction via regex (markdown links + plain URLs)
├── downloader.rs  # HTTP client (reqwest), GitHub repo handling
├── worker.rs      # WorkItem, WorkResult, Stats, async worker pool
├── config.rs      # config.json loading, completion chime playback
└── styles.rs      # Console styling (indicatif/console)
```

## Key Design Decisions

- **Async worker pool**: Uses `async-channel` for work distribution, `tokio::sync::mpsc` for results
- **GitHub special handling**: Repo URLs (not /archive/, /releases/, /raw/) download as `owner-repo.zip` trying main/master/HEAD branches
- **No output flag**: Downloads always go to the source markdown file's directory
- **Deduplication**: URLs deduplicated per file via HashSet

## Build & Test

```bash
cargo build --release
./target/release/TreasureHunter -i <path> [-r] [-w N] [-v]
```

## Config File

Optional `config.json` in exe directory or current directory:
```json
{
  "completion_chime": "C:\\path\\to\\sound.wav"
}
```

## Dependencies

Core: clap, tokio, reqwest, async-channel, indicatif, walkdir, regex, anyhow
