# ctx

Live codebase context for AI coding agents. Index a repository once, then ask
which symbols exist, what a file imports, and what else breaks if you edit it.

[![Rust](https://img.shields.io/badge/rust-stable-orange)](https://www.rust-lang.org/)
[![License](https://img.shields.io/badge/license-Apache--2.0-blue)](LICENSE)
[![MCP](https://img.shields.io/badge/MCP-stdio-green)](https://modelcontextprotocol.io/)

ctx is a local CLI and MCP server. It does not call an LLM, does not need an
API key, and keeps the index in a SQLite file on your machine.

## Why it exists

Coding agents waste turns opening files to answer "where is this defined?"
and "who imports this?". ctags lists symbols. ripgrep finds text. An LSP
needs a language server per language. ctx stores a project-wide map that an
agent can query in a few milliseconds.

It is structural analysis, not a compiler and not a substitute for tests.

## 60-second quickstart

```bash
git clone https://github.com/Ahmetshbzz/ctx-agent.git
cd ctx-agent
cargo build --release
install -m 0755 target/release/ctx ~/.local/bin/ctx

cd /path/to/your/project
ctx init
ctx query Database --limit 5
ctx blast-radius src/db/core.rs
ctx doctor
```

Or install with the helper script:

```bash
curl -fsSL https://raw.githubusercontent.com/Ahmetshbzz/ctx-agent/main/scripts/install.sh | bash
```

The script downloads a release binary when one exists, otherwise it builds
from source with Cargo.

## What a session looks like

Output below is from this repository after `ctx init`:

```
$ ctx query Database --limit 5

  5 results for "Database":

  S struct Database src/db/core.rs:9
  ƒ fn ensure_initialized(root: &Path) -> Result<Database> src/commands/mod.rs:81
  ƒ impl Database :: fn exists(project_root: &Path) -> bool src/db/core.rs:48
  ƒ impl Database :: fn resolve_dependencies(&self) -> Result<()> src/db/dependencies.rs:31
  ƒ impl Database :: fn open(project_root: &Path) -> Result<Self> src/db/core.rs:17
```

```
$ ctx blast-radius src/db/core.rs

  Blast Radius: src/db/core.rs

  ← 5 dependencies (this file imports):
    ← anyhow::{bail, Context, Result}
    ← rusqlite::{Connection, OptionalExtension}
    ← std::path::{Path, PathBuf}
    ← std::time::Duration
    ← super::schema

  → 8 direct dependents (files that import this):
    → src/db/decisions.rs
    → src/db/dependencies.rs
    → src/db/files.rs
    → src/db/knowledge.rs
    → src/db/mod.rs
    → src/db/search.rs
    → src/db/stats.rs
    → src/db/symbols.rs
```

`--json` is available on the query commands agents actually call.

## Agent setup

The binary speaks MCP on stdio. No Node.js process is required.

```bash
ctx setup claude
ctx setup cursor
ctx setup codex
ctx setup gemini
ctx setup vscode
```

Each command prints a config snippet that runs `ctx mcp`. Example:

```json
{
  "mcpServers": {
    "ctx": {
      "command": "ctx",
      "args": ["mcp"]
    }
  }
}
```

Built-in tools: `ctx_init`, `ctx_status`, `ctx_scan`, `ctx_query`,
`ctx_blast_radius`, `ctx_map`, `ctx_warnings`, `ctx_doctor`, `ctx_grep`.

`ctx_query` ranks exact symbol names first and returns `file` plus `line`.
`ctx_blast_radius` is the check to run before an edit.

An optional TypeScript MCP server still lives in `mcp-server/` for older
setups. Prefer `ctx mcp`.

## Commands

| Command | Purpose |
| --- | --- |
| `ctx init` | Create the index |
| `ctx scan` | Re-index changed files |
| `ctx status` | File, symbol, and language counts |
| `ctx map` | Directory map |
| `ctx query TERM` | Ranked symbol search |
| `ctx grep PATTERN` | Built-in text search |
| `ctx blast-radius PATH` | Dependents and risk |
| `ctx warnings` | Large, fragile, or unused files |
| `ctx decisions` | Decisions extracted from commits |
| `ctx learn NOTE` | Store a project note |
| `ctx doctor` | Check install and index health |
| `ctx watch` | Re-index on file changes |
| `ctx mcp` | MCP server over stdio |

Shell completions: `ctx completions bash` (also `zsh`, `fish`).

## Language support

| Language | Symbols | Imports |
| --- | --- | --- |
| Rust, Go, Python, TypeScript, TSX, JavaScript | Yes | Yes, project files only |
| C, C++, Java, C#, PHP, Ruby, Shell | Basic | Relative / local includes |
| Swift, Kotlin | File tracking only | No |
| Markdown, JSON, YAML, TOML | Tracked, not parsed | No |

External packages and the standard library stay unresolved on purpose. A
local `errors.go` is not treated as Go's `errors` package.

## Benchmarks

Measured with hyperfine on the machine described in
[docs/benchmarks.md](docs/benchmarks.md). Cold `ctx init` after this release:

| Repo | Files | Init mean |
| --- | ---: | ---: |
| gin | 115 | 125.2 ms |
| flask | 116 | 91.3 ms |
| clap | 460 | 250.5 ms |
| trpc | 1611 | 557.1 ms |
| django | 3463 | 2116.8 ms |

Query latency stayed in the few-millisecond range. The useful change is
ranking and import resolution, not a claim that search became free.

## Compared with nearby tools

| Tool | What it is good at | What ctx adds |
| --- | --- | --- |
| ripgrep | Fast text search | Symbol kinds, signatures, import graph |
| ctags / tree-sitter CLI | Symbol lists | Persistent index, blast radius, MCP |
| Language server | Precise go-to-definition | One index across languages, no editor session |
| Sourcegraph | Hosted code search | Local, offline, no server to run |

Use an LSP when you need type-accurate navigation. Use ctx when an agent
needs a cheap project map before it edits.

## Install options

```bash
# From a clone
cargo build --release

# From Git
cargo install --git https://github.com/Ahmetshbzz/ctx-agent.git --locked

# Helper script
./scripts/install.sh
```

A Homebrew formula is in `Formula/ctx.rb`. The checked-in `sha256` is a
placeholder until a `v0.2.0` tarball is published; `brew install --HEAD`
builds from `main`.

Prebuilt binaries belong on GitHub Releases as `ctx-<target>`. Until a
release exists, build from source.

## Data location

Each project gets its own SQLite file under `~/.ctx-agent/projects/`.
Override with `CTX_AGENT_DATA_DIR`. Disable auto-watch with
`CTX_AGENT_NO_WATCH=1`.

## Limits

- No type checker and no runtime tracing.
- Blast radius follows resolved imports. Dynamic imports and runtime
  reflection are invisible.
- Git history analysis reads at most 1,000 commits.
- `ctx map --json` truncates very large trees.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Security reports:
[SECURITY.md](SECURITY.md).

## License

Apache License 2.0. Copyright 2026 Ahmet Şahbazoğlu. See [LICENSE](LICENSE)
and [NOTICE](NOTICE).
