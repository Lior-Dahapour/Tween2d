//! `tween2d`: makes project files and exports them for games. One file per command.

mod export;
mod new;
mod project;

use std::process::ExitCode;

use clap::Parser;

/// Makes Tween2d project files and exports them for games.
#[derive(Debug, Parser)]
#[command(name = "tween2d", version)]
enum Command {
    New(new::New),
    Export(export::Export),
}

fn main() -> ExitCode {
    let done = match Command::parse() {
        Command::New(new) => new.run(),
        Command::Export(export) => export.run(),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
