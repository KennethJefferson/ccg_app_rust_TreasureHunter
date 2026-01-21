# TreasureHunter

A Rust CLI tool that scans markdown files for URLs and downloads referenced files to the source file's directory.

## Features

- Scans `.md` files for URLs (markdown links and plain URLs)
- Downloads files to the same directory as the source markdown
- Special GitHub repository handling (downloads as `owner-repo.zip`)
- Parallel downloads with configurable worker count
- Skips existing files
- Progress bars with worker status spinners
- Optional completion chime
- Filters out example.com, localhost URLs

## Installation

```bash
cargo build --release
```

Binary will be at `target/release/TreasureHunter.exe`

## Quick Start

```bash
# Scan a single file
TreasureHunter -i document.md

# Scan a directory recursively
TreasureHunter -i "C:\docs" -r

# Scan multiple paths with 8 workers
TreasureHunter -i "[dir1 dir2 file.md]" -r -w 8

# Verbose output
TreasureHunter -i "C:\path" -r -v
```

## Configuration

Create `config.json` in the executable's directory or current working directory:

```json
{
  "completion_chime": "C:\\path\\to\\notification.wav"
}
```

## Exit Codes

| Code | Meaning |
|------|---------|
| 0 | Success (all downloads completed or skipped) |
| 1 | One or more downloads failed |

## License

MIT
