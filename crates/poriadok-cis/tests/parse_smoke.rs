mod common;

use common::workbook;
use poriadok_cis::diagnostic::{ParseError, Severity};
use poriadok_cis::model::{Date, DateRange, DirectionKind};
use poriadok_cis::parse;

fn standard_cells() -> [(&'static str, &'static str); 3] {
    [
        ("A1", "Linka číslo 050111"),
        ("C1", "Žilina - Kysucké Nové Mesto"),
        ("A2", "Platí od 13.12.2026 do 11.12.2027"),
    ]
}

#[test]
fn parses_line_header_and_both_directions() {
    let bytes = workbook(&[
        ("Smer tam", &standard_cells()),
        ("Smer späť", &standard_cells()),
        ("Vysvetlenie značiek", &[]),
    ]);

    let timetable = parse(&bytes).unwrap();

    assert_eq!(timetable.line.line_number.as_deref(), Some("050111"));
    assert_eq!(
        timetable.line.route_name.as_deref(),
        Some("Žilina - Kysucké Nové Mesto")
    );
    assert_eq!(
        timetable.line.validity,
        Some(DateRange {
            from: Date {
                year: 2026,
                month: 12,
                day: 13
            },
            to: Date {
                year: 2027,
                month: 12,
                day: 11
            }
        })
    );
    assert_eq!(timetable.directions.len(), 2);
    assert_eq!(timetable.directions[0].sheet_name, "Smer tam");
    assert_eq!(timetable.directions[0].kind, DirectionKind::Forward);
    assert_eq!(timetable.directions[1].sheet_name, "Smer späť");
    assert_eq!(timetable.directions[1].kind, DirectionKind::Return);
}

#[test]
fn parses_line_number_variant_suffix() {
    let bytes = workbook(&[(
        "Smer tam",
        &[
            ("A1", "Linka číslo 709702 (N)"),
            ("C1", "Plzeň - Snina"),
            ("A2", "Platí od 04.06.2026 do 31.08.2027"),
        ],
    )]);

    let timetable = parse(&bytes).unwrap();

    assert_eq!(timetable.line.line_number.as_deref(), Some("709702"));
    assert_eq!(timetable.line.variant.as_deref(), Some("N"));
}

#[test]
fn reports_missing_or_invalid_header_fields_without_failing() {
    let bytes = workbook(&[(
        "Smer tam",
        &[
            ("A1", "Nonsense"),
            ("A2", "Platí od 31.2.2026 do 1.1.2027"),
        ],
    )]);

    let timetable = parse(&bytes).unwrap();

    assert_eq!(timetable.line.line_number, None);
    assert_eq!(timetable.line.raw_title.as_deref(), Some("Nonsense"));
    assert_eq!(timetable.line.route_name, None);
    assert_eq!(timetable.line.validity, None);
    assert_eq!(
        timetable.line.raw_validity.as_deref(),
        Some("Platí od 31.2.2026 do 1.1.2027")
    );
    assert!(
        timetable
            .diagnostics
            .iter()
            .any(|d| d.code == "header.line_title" && d.severity == Severity::Error)
    );
    assert!(
        timetable
            .diagnostics
            .iter()
            .any(|d| d.code == "header.route_name" && d.severity == Severity::Warning)
    );
    assert!(
        timetable
            .diagnostics
            .iter()
            .any(|d| d.code == "date.invalid" && d.severity == Severity::Error)
    );
}

#[test]
fn garbage_bytes_are_a_fatal_xlsx_error() {
    assert!(matches!(parse(b"not an xlsx"), Err(ParseError::Xlsx(_))));
}

#[test]
fn workbook_without_directions_is_fatal() {
    let bytes = workbook(&[("Poznámky", &[("A4", "hello")])]);
    assert!(matches!(parse(&bytes), Err(ParseError::NoDirections)));
}

#[test]
fn missing_notes_sheet_is_normal_and_missing_signs_is_warned() {
    let bytes = workbook(&[("Smer tam", &standard_cells())]);

    let timetable = parse(&bytes).unwrap();

    assert_eq!(timetable.notes, None);
    assert_eq!(timetable.directions.len(), 1);
    assert!(
        timetable
            .diagnostics
            .iter()
            .any(|d| d.code == "sheet.missing" && d.severity == Severity::Warning)
    );
    assert!(
        !timetable
            .diagnostics
            .iter()
            .any(|d| d.code == "sheet.missing" && d.message.contains("Poznámky"))
    );
}

#[test]
fn noncanonical_sheet_name_is_found_with_info_diagnostic() {
    let bytes = workbook(&[(" smer TAM ", &standard_cells())]);

    let timetable = parse(&bytes).unwrap();

    assert_eq!(timetable.directions.len(), 1);
    assert_eq!(timetable.directions[0].sheet_name, " smer TAM ");
    assert_eq!(timetable.directions[0].kind, DirectionKind::Forward);
    assert!(
        timetable
            .diagnostics
            .iter()
            .any(|d| d.code == "sheet.noncanonical" && d.severity == Severity::Info)
    );
}

#[test]
fn differing_return_header_emits_warning_and_primary_wins() {
    let bytes = workbook(&[
        ("Smer tam", &standard_cells()),
        (
            "Smer späť",
            &[
                ("A1", "Linka číslo 999999"),
                ("C1", "Žilina - Kysucké Nové Mesto"),
                ("A2", "Platí od 13.12.2026 do 11.12.2027"),
            ],
        ),
    ]);

    let timetable = parse(&bytes).unwrap();

    assert_eq!(timetable.line.line_number.as_deref(), Some("050111"));
    assert!(
        timetable
            .diagnostics
            .iter()
            .any(|d| d.code == "header.mismatch" && d.severity == Severity::Warning)
    );
}

#[test]
fn unknown_sheet_is_reported_as_info() {
    let bytes = workbook(&[
        ("Smer tam", &standard_cells()),
        ("Extra", &[]),
    ]);

    let timetable = parse(&bytes).unwrap();

    assert!(
        timetable
            .diagnostics
            .iter()
            .any(|d| d.code == "sheet.unrecognized" && d.severity == Severity::Info)
    );
}
