mod common;

use common::workbook;
use poriadok_cis::model::{DirectionKind, StopCall, TimeValue, Weekday};
use poriadok_cis::parse;

fn header_cells() -> [(&'static str, &'static str); 3] {
    [
        ("A1", "Linka číslo 050111"),
        ("C1", "Žilina - Kysucké Nové Mesto"),
        ("A2", "Platí od 13.12.2026 do 11.12.2027"),
    ]
}

#[test]
fn assembles_full_timetable_in_documented_order() {
    let bytes = workbook(&[
        (
            "Smer späť",
            &[
                ("A1", "Linka číslo 050111"),
                ("C1", "Žilina - Kysucké Nové Mesto"),
                ("A2", "Platí od 13.12.2026 do 11.12.2027"),
                ("C2", "opačný smer"),
                ("A3", "Tč"),
                ("D3", "Spoj 2"),
                ("D4", "X"),
                ("A5", "2"),
                ("B5", "B stop"),
                ("C5", "odjazd"),
                ("D5", "8:00"),
            ],
        ),
        (
            "Smer tam",
            &[
                ("A1", "Linka číslo 050111"),
                ("C1", "Žilina - Kysucké Nové Mesto"),
                ("A2", "Platí od 13.12.2026 do 11.12.2027"),
                ("A3", "Tč"),
                ("D3", "Spoj 1"),
                ("D4", "1"),
                ("A5", "1"),
                ("B5", "A stop;MHD"),
                ("C5", "odjazd"),
                ("D5", "7:00"),
            ],
        ),
        (
            "Vysvetlenie značiek",
            &[
                ("A4", "1"),
                ("B4", "ide v pondelok"),
                ("A5", "X"),
                ("B5", "ide v pracovných dňoch"),
                ("A6", "MHD"),
                ("B6", "možný prestup na MHD"),
            ],
        ),
        (
            "Poznámky",
            &[("A3", "Poznámky:"), ("A4", "Note one"), ("B5", "Note two")],
        ),
    ]);

    let timetable = parse(&bytes).unwrap();

    assert!(
        !timetable
            .diagnostics
            .iter()
            .any(|d| d.severity == poriadok_cis::diagnostic::Severity::Error)
    );
    assert_eq!(timetable.directions.len(), 2);
    assert_eq!(timetable.directions[0].sheet_name, "Smer tam");
    assert_eq!(timetable.directions[0].kind, DirectionKind::Forward);
    assert_eq!(timetable.directions[1].sheet_name, "Smer späť");
    assert_eq!(timetable.directions[1].kind, DirectionKind::Return);
    assert_eq!(
        timetable.directions[1].subtitle.as_deref(),
        Some("opačný smer")
    );

    let forward = &timetable.directions[0];
    assert_eq!(forward.stops.len(), 1);
    assert_eq!(forward.trips.len(), 1);
    assert_eq!(forward.trips[0].column, "D");
    assert_eq!(forward.trips[0].signs, vec!["1"]);
    assert!(matches!(
        forward.trips[0].calls[0],
        StopCall::Present(ref cell)
            if matches!(cell.value, TimeValue::Time(time) if time.hour == 7 && time.minute == 0)
    ));

    assert_eq!(timetable.signs.len(), 3);
    assert_eq!(timetable.signs[0].key, "1");
    assert_eq!(
        timetable.signs[0].rule.as_ref().unwrap().clauses,
        vec![poriadok_cis::model::RuleClause::Weekday {
            effect: poriadok_cis::model::DateEffect::Operates,
            days: vec![Weekday::Monday],
        }]
    );
    assert_eq!(timetable.signs[1].key, "X");
    assert_eq!(timetable.signs[2].key, "MHD");
    assert!(timetable.signs[2].rule.is_none());

    let notes = timetable.notes.as_ref().unwrap();
    assert_eq!(notes.len(), 2);
    assert_eq!(notes[0].row, 4);
    assert_eq!(notes[0].column, "A");
    assert_eq!(notes[0].raw, "Note one");
    assert_eq!(notes[1].row, 5);
    assert_eq!(notes[1].column, "B");
    assert_eq!(notes[1].raw, "Note two");
}

#[test]
fn notes_sheet_with_only_title_is_some_empty() {
    let bytes = workbook(&[
        ("Smer tam", &header_cells()),
        ("Smer späť", &header_cells()),
        ("Vysvetlenie značiek", &[]),
        ("Poznámky", &[("A3", "Poznámky:")]),
    ]);

    let timetable = parse(&bytes).unwrap();

    assert_eq!(timetable.notes, Some(Vec::new()));
}
