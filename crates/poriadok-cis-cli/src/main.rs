use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use poriadok_cis::diagnostic::Severity;
use poriadok_cis::parse;

#[derive(Parser)]
#[command(
    name = "poriadok-cis",
    version,
    about = "Typed parser for Slovak CIS CP XLSX timetables"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Parse a CIS CP XLSX timetable and print its IR as JSON
    Parse {
        /// Path to the CIS CP XLSX file
        file: PathBuf,
        /// Pretty-print the JSON output
        #[arg(long)]
        pretty: bool,
        /// Write the JSON IR to this file instead of stdout
        #[arg(long, value_name = "PATH")]
        output: Option<PathBuf>,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Command::Parse {
            file,
            pretty,
            output,
        } => run_parse(&file, pretty, output.as_deref()),
    }
}

fn run_parse(file: &Path, pretty: bool, output: Option<&Path>) -> ExitCode {
    let bytes = match fs::read(file) {
        Ok(bytes) => bytes,
        Err(err) => {
            eprintln!("error reading {}: {err}", file.display());
            return ExitCode::FAILURE;
        }
    };
    let timetable = match parse(&bytes) {
        Ok(timetable) => timetable,
        Err(err) => {
            eprintln!("error: {err}");
            return ExitCode::FAILURE;
        }
    };

    for diagnostic in &timetable.diagnostics {
        let location = match (&diagnostic.sheet, &diagnostic.cell) {
            (Some(sheet), Some(cell)) => format!("{sheet}!{cell}"),
            (Some(sheet), None) => sheet.clone(),
            (None, Some(cell)) => cell.clone(),
            (None, None) => String::new(),
        };
        if location.is_empty() {
            eprintln!(
                "{} {}: {}",
                diagnostic.severity, diagnostic.code, diagnostic.message
            );
        } else {
            eprintln!(
                "{} {} {}: {}",
                diagnostic.severity, diagnostic.code, location, diagnostic.message
            );
        }
    }

    let json = if pretty {
        serde_json::to_string_pretty(&timetable)
    } else {
        serde_json::to_string(&timetable)
    };
    let json = match json {
        Ok(json) => json,
        Err(err) => {
            eprintln!("error serialising timetable: {err}");
            return ExitCode::FAILURE;
        }
    };

    match output {
        Some(path) => {
            if let Err(err) = fs::write(path, format!("{json}\n")) {
                eprintln!("error writing {}: {err}", path.display());
                return ExitCode::FAILURE;
            }
        }
        None => {
            if let Err(err) = std::io::stdout().write_all(format!("{json}\n").as_bytes()) {
                eprintln!("error writing stdout: {err}");
                return ExitCode::FAILURE;
            }
        }
    }

    if timetable
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.severity == Severity::Error)
    {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
