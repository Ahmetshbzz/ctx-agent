use anyhow::{Context, Result};
use clap::Parser;
use std::path::PathBuf;

mod cli;
mod commands;
mod mcp;

use cli::Cli;

fn get_project_root(cli: &Cli) -> Result<PathBuf> {
    match &cli.project {
        Some(p) => Ok(p.clone()),
        None => std::env::current_dir().context("Failed to get current directory"),
    }
}

fn main() {
    reset_sigpipe();
    if let Err(error) = real_main() {
        if is_broken_pipe(&error) {
            std::process::exit(0);
        }
        eprintln!("Error: {error:#}");
        std::process::exit(1);
    }
}

fn real_main() -> Result<()> {
    let cli = Cli::parse();
    let root = get_project_root(&cli)?;
    commands::run(cli.command, &root, cli.json)
}

fn is_broken_pipe(error: &anyhow::Error) -> bool {
    error.chain().any(|cause| {
        cause
            .downcast_ref::<std::io::Error>()
            .is_some_and(|io| io.kind() == std::io::ErrorKind::BrokenPipe)
    })
}

/// Unix'te boru kapanınca panik yerine süreci sessizce sonlandır.
fn reset_sigpipe() {
    #[cfg(unix)]
    {
        // SAFETY: SIGPIPE için varsayılan işleyici süreç genelinde geçerlidir;
        // sinyal işleyicisi başka bir iş parçacığı durumu paylaşmaz.
        unsafe {
            libc::signal(libc::SIGPIPE, libc::SIG_DFL);
        }
    }
}
