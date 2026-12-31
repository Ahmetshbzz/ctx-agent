# Changelog

## 0.2.0 — 2026-12-31

### Fixed

- `ctx init` no longer fails on a git repository with no commits.
- Import resolution no longer maps stdlib names onto local files, and no
  longer falls back to a directory `mod.rs`.
- TypeScript relative imports, Python relative imports, and Rust `super::`
  imports resolve to project files.
- Symbol search ranks exact names first and includes line numbers.
- `ctx blast-radius` accepts absolute paths and exits non-zero when the file
  is missing.
- Piping CLI output into `head` no longer panics.

### Added

- `ctx doctor`, `ctx completions`, `ctx setup`, and built-in `ctx mcp`.
- Query `--limit` and `--offset`.
- TSX parsing, `.ctxignore`, file size caps, and binary detection.
- Apache-2.0 license.

## 0.1.0

Initial public CLI and TypeScript MCP server.
