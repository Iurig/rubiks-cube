use std::{error::Error, io, process::Command};

use clap::{Parser, Subcommand};

/// Command helper for developing on rubiks-cube
#[derive(Parser, Debug)]
struct Args {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    Test,
    Install,
    Fmt,
    Check,
    Docs,
}

fn test(shell: &mut Command) -> Result<(), Box<dyn Error>> {
    shell.arg("cargo +stable test").status()?;
    Ok(())
}

fn install(shell: &mut Command) -> Result<(), Box<dyn Error>> {
    shell
        .arg(
            r"
            cargo binstall uv -y || cargo install uv
            cargo binstall cargo-hack -y || cargo install cargo-hack
            uv tool install pre-commit
            rustup toolchain install nightly-2026-11-16
            echo 'rustfmt-nightly installed'
            cargo binstall dprint -y || cargo install dprint
            echo 'dprint installed'
            cargo binstall ruff -y || cargo install ruff
            echo 'ruff installed'
            uv sync --all-extras --all-groups
            cargo binstall lychee -y || cargo install lychee
            ",
        )
        .status()?;
    Ok(())
}

fn fmt(shell: &mut Command) -> Result<(), Box<dyn Error>> {
    shell
        .arg(
            r"
            cargo +nightly-2026-11-16 fmt --all
            dprint fmt
            uv run ruff format
            ",
        )
        .status()?;
    Ok(())
}

fn docs(shell: &mut Command) -> Result<(), Box<dyn Error>> {
    shell
        .arg(
            r"
            cargo +stable doc -p rubiks-cube --no-deps --open
            uv run pdoc -t ./crates/twispy/pdoc-theme -o target/pdoc twispy
            open target/pdoc/twispy.html
            ",
        )
        .status()?;
    Ok(())
}

fn check(shell: &mut Command) -> Result<(), Box<dyn Error>> {
    shell
        .arg("pre-commit run --hook-stage manual --all-files")
        .status()?;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let args = Args::parse();
    let mut shell = if cfg!(target_os = "windows") {
        Command::new("cmd")
    } else {
        Command::new("sh")
    };
    if cfg!(target_os = "windows") {
        shell.arg("/C").stdout(io::stdout());
    } else {
        shell.arg("-c").stdout(io::stdout());
    }

    match args.command {
        Commands::Test => test(&mut shell),
        Commands::Install => install(&mut shell),
        Commands::Fmt => fmt(&mut shell),
        Commands::Check => check(&mut shell),
        Commands::Docs => docs(&mut shell),
    }
}
