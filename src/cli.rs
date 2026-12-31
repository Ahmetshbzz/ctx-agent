use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "ctx",
    version,
    about = "Live codebase intelligence for AI coding agents",
    long_about = "Index a repository once, then query symbols, dependencies, and blast radius from the CLI or MCP. Local-first, offline, no API key.",
    after_help = "Examples:\n  ctx init\n  ctx query Database --limit 10\n  ctx blast-radius src/db/mod.rs\n  ctx doctor\n  ctx mcp\n  ctx setup cursor"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,

    /// Project root directory (defaults to current directory)
    #[arg(short, long, global = true)]
    pub project: Option<PathBuf>,

    /// Output in JSON format (for agent consumption)
    #[arg(long, global = true)]
    pub json: bool,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum SetupTarget {
    Claude,
    Cursor,
    Codex,
    Gemini,
    Vscode,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Initialize ctx in the current project
    Init,

    /// Scan/re-scan the project
    Scan,

    /// Display codebase map with structure and stats
    Map,

    /// Show project status dashboard
    Status,

    /// Show machine-readable index health
    Health,

    /// Search symbols and files
    Query {
        /// Search term
        term: String,

        /// Maximum results to return
        #[arg(long, default_value_t = 20)]
        limit: usize,

        /// Skip this many ranked results
        #[arg(long, default_value_t = 0)]
        offset: usize,
    },

    /// Search raw text in repository files (ripgrep-like, built-in)
    Grep {
        /// Text or regex pattern
        pattern: String,

        /// Maximum results to return
        #[arg(short, long, default_value_t = 60)]
        max_results: usize,
    },

    /// Show blast radius of changing a file
    BlastRadius {
        /// File path (relative to project root)
        path: String,
    },

    /// Show recorded decisions
    Decisions,

    /// Add a knowledge note
    Learn {
        /// Note content
        note: String,

        /// Related file (optional)
        #[arg(short, long)]
        file: Option<String>,
    },

    /// Show warnings (fragile files, dead code)
    Warnings,

    /// Watch for file changes and re-analyze
    Watch,

    /// Ensure project is initialized and background watch is running
    EnsureWatch,

    /// Show background watcher health and last activity
    WatchStatus,

    /// Check install, index, git, and MCP readiness
    Doctor,

    /// Print shell completions
    Completions {
        /// Shell to generate completions for
        shell: clap_complete::Shell,
    },

    /// Print agent MCP configuration for a tool
    Setup {
        /// Agent or editor to configure
        target: SetupTarget,
    },

    /// Run the built-in MCP server over stdio
    Mcp,
}
