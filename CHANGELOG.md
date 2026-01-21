# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2025-01-20

### Added
- Initial release
- CLI with `-i`, `-r`, `-w`, `-v` flags following Rust CLI template conventions
- Markdown file scanning (`.md` files only)
- URL extraction via regex (markdown links and plain URLs)
- Parallel download worker pool using async-channel and tokio
- GitHub repository URL detection and automatic zip download (tries main/master/HEAD branches)
- File existence checking with skip functionality
- Content-Disposition header parsing for filename extraction
- Filename sanitization for Windows compatibility
- Progress bars with worker status spinners (magenta theme)
- Optional completion chime via `config.json`
- Cross-platform audio playback (PowerShell/afplay/paplay/aplay)
- URL filtering (excludes example.com, localhost, 127.0.0.1)
- Exit code 1 on download failures for pipeline integration
- Bracket input syntax for multiple paths `"[path1 path2]"`
