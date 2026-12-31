use super::*;
use clap::CommandFactory;
use clap_complete::{generate, Shell};

use crate::cli::Cli;

pub(super) fn cmd_completions(shell: Shell) -> Result<()> {
    let mut command = Cli::command();
    generate(shell, &mut command, "ctx", &mut std::io::stdout());
    Ok(())
}
