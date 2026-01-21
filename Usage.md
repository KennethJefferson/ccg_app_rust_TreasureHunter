# TreasureHunter Usage Guide

## Command Line Interface

```
TreasureHunter -i <INPUT> [-r] [-w <WORKERS>] [-v]
```

### Required Arguments

| Argument | Description |
|----------|-------------|
| `-i, --input <INPUT>` | Input file, directory, or bracketed list |

### Optional Arguments

| Argument | Default | Description |
|----------|---------|-------------|
| `-r, --recursive` | false | Scan subdirectories recursively |
| `-w, --workers <N>` | CPU cores | Number of parallel download workers |
| `-v, --verbose` | false | Show detailed output for each download |
| `-h, --help` | - | Print help information |
| `-V, --version` | - | Print version |

## Input Formats

### Single File
```bash
TreasureHunter -i document.md
```

### Single Directory
```bash
TreasureHunter -i "C:\Documents"
```

### Multiple Inputs (Bracket Syntax)
```bash
TreasureHunter -i "[file1.md file2.md C:\docs]"
```

## Examples

### Basic Usage
```bash
# Scan current directory for markdown files (non-recursive)
TreasureHunter -i .

# Scan with verbose output
TreasureHunter -i . -v
```

### Recursive Scanning
```bash
# Scan all markdown files in a directory tree
TreasureHunter -i "C:\Projects" -r
```

### Performance Tuning
```bash
# Use 4 workers for slower connections
TreasureHunter -i "C:\docs" -r -w 4

# Use 16 workers for fast connections
TreasureHunter -i "C:\docs" -r -w 16
```

### Multiple Directories
```bash
# Scan multiple directories recursively
TreasureHunter -i "[C:\docs D:\archives E:\notes]" -r
```

## URL Handling

### Supported URL Patterns

1. **Markdown Links**: `[link text](https://example.net/file.zip)`
2. **Plain URLs**: `https://example.net/file.zip`

### Filtered URLs (Not Downloaded)
- `example.com` / `example.org`
- `localhost`
- `127.0.0.1`

### GitHub Repository URLs
URLs matching `github.com/owner/repo` (not /archive/, /releases/, /raw/) are treated specially:
- Downloaded as `owner-repo.zip`
- Tries branches: main, master, HEAD

## Output Behavior

- Files download to the **same directory as the source markdown file**
- Existing files are **skipped** (not overwritten)
- Partial downloads are **cleaned up** on failure

## Verbose Output Symbols

| Symbol | Meaning |
|--------|---------|
| `✓` | Download succeeded |
| `○` | Download skipped (file exists) |
| `✗` | Download failed |

## Completion Chime

To play a sound when processing completes, create `config.json`:

```json
{
  "completion_chime": "C:\\Windows\\Media\\notify.wav"
}
```

Place in:
- Same directory as `TreasureHunter.exe`, OR
- Current working directory
