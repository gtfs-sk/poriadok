mod common;

use common::{CellInput, workbook_cells};
use poriadok_cis::diagnostic::Severity;
use poriadok_cis::parse;

fn header_cells() -> [(&'static str, CellInput); 3] {
    [
        ("A1", CellInput::from("Linka číslo 050111")),
        ("C1", CellInput::from("Žilina - Kysucké Nové Mesto")),
        ("A2", CellInput::from("Platí od 13.12.2026 do 11.12.2027")),
    ]
}

#[test]
fn numeric_subtitle_and_secondary_header_emit_unexpected_type() {
    let bytes = workbook_cells(&[
        ("Smer tam", &header_cells()),
        (
            "Smer späť",
            &[
                ("A1", CellInput::Number(709702.0)),
                ("C1", CellInput::from("Žilina - Kysucké Nové Mesto")),
                ("A2", CellInput::from("Platí od 13.12.2026 do 11.12.2027")),
                ("C2", CellInput::Number(42.0)),
            ],
        ),
        ("Vysvetlenie značiek", &[]),
    ]);

    let timetable = parse(&bytes).unwrap();

    assert_eq!(timetable.directions[1].subtitle.as_deref(), Some("42"));
    let unexpected: Vec<_> = timetable
        .diagnostics
        .iter()
        .filter(|diag| diag.code == "cell.unexpected_type")
        .collect();
    assert!(
        unexpected.iter().any(|diag| {
            diag.sheet.as_deref() == Some("Smer späť")
                && diag.cell.as_deref() == Some("C2")
                && diag.row == Some(2)
                && diag.severity == Severity::Warning
        }),
        "missing C2 diagnostic: {unexpected:?}"
    );
    assert!(
        unexpected.iter().any(|diag| {
            diag.sheet.as_deref() == Some("Smer späť")
                && diag.cell.as_deref() == Some("A1")
                && diag.row == Some(1)
                && diag.severity == Severity::Warning
        }),
        "missing secondary A1 diagnostic: {unexpected:?}"
    );
}

#[test]
fn numeric_stop_number_and_trip_cell_are_converted_with_warnings() {
    let bytes = workbook_cells(&[
        (
            "Smer tam",
            &[
                ("A1", CellInput::from("Linka číslo 050111")),
                ("C1", CellInput::from("Žilina - Kysucké Nové Mesto")),
                ("A2", CellInput::from("Platí od 13.12.2026 do 11.12.2027")),
                ("A3", CellInput::from("Tč")),
                ("D3", CellInput::from("Spoj 1")),
                ("A5", CellInput::Number(1.0)),
                ("B5", CellInput::from("Stop")),
                ("D5", CellInput::Number(7.0)),
            ],
        ),
        ("Vysvetlenie značiek", &[]),
    ]);

    let timetable = parse(&bytes).unwrap();

    let forward = &timetable.directions[0];
    assert_eq!(forward.stops[0].stop_number.as_deref(), Some("1"));
    assert!(
        timetable.diagnostics.iter().any(|diag| {
            diag.code == "cell.unexpected_type"
                && diag.sheet.as_deref() == Some("Smer tam")
                && diag.cell.as_deref() == Some("A5")
                && diag.row == Some(5)
        }),
        "missing A5 diagnostic: {:?}",
        timetable.diagnostics
    );
    assert!(
        timetable.diagnostics.iter().any(|diag| {
            diag.code == "cell.unexpected_type"
                && diag.sheet.as_deref() == Some("Smer tam")
                && diag.cell.as_deref() == Some("D5")
                && diag.row == Some(5)
        }),
        "missing D5 diagnostic: {:?}",
        timetable.diagnostics
    );
    assert!(
        timetable
            .diagnostics
            .iter()
            .any(|diag| diag.code == "time.unparsed")
    );
}
