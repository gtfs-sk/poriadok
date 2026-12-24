use std::env;
use std::fs;
use std::process::ExitCode;

use poriadok_cis::diagnostic::Severity;
use poriadok_cis::parse;

fn main() -> ExitCode {
    let Some(path) = env::args_os().nth(1) else {
        eprintln!("usage: inspect <FILE.xlsx>");
        return ExitCode::from(2);
    };
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(err) => {
            eprintln!("error reading {}: {err}", path.to_string_lossy());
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

    println!(
        "line: {}",
        timetable.line.line_number.as_deref().unwrap_or("?")
    );
    if let Some(name) = &timetable.line.route_name {
        println!("route: {name}");
    }
    if let Some(validity) = &timetable.line.validity {
        println!("validity: {} .. {}", validity.from, validity.to);
    }
    for direction in &timetable.directions {
        println!(
            "{}: {} trips, {} stops, {} aux columns, {} trailing rows",
            direction.sheet_name,
            direction.trips.len(),
            direction.stops.len(),
            direction.aux_columns.len(),
            direction.trailing.len()
        );
    }
    let rules = timetable
        .signs
        .iter()
        .filter(|sign| sign.rule.is_some())
        .count();
    println!(
        "signs: {} ({} with structured rules), notes: {}",
        timetable.signs.len(),
        rules,
        timetable.notes.as_ref().map_or(0, Vec::len)
    );
    let errors = timetable
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.severity == Severity::Error)
        .count();
    println!(
        "diagnostics: {} errors, {} others",
        errors,
        timetable.diagnostics.len() - errors
    );
    for diagnostic in &timetable.diagnostics {
        println!(
            "  {} {}: {}",
            diagnostic.severity, diagnostic.code, diagnostic.message
        );
    }
    if errors > 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
