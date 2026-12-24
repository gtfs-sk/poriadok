use std::fs;
use std::path::PathBuf;

use poriadok_cis::diagnostic::Severity;
use poriadok_cis::parse;

const FIXTURES: &[&str] = &[
    "L709702_260604_114717.xlsx",
    "L050111_261213_115958.xlsx",
    "L105806_260413_114228.xlsx",
    "L102968_260529_114167.xlsx",
    "L050421_261213_116006.xlsx",
    "L404418_261213_116283.xlsx",
    "L050429_261213_116014.xlsx",
    "L010251_261213_116440.xlsx",
];

fn tests_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests")
}

#[test]
fn real_fixtures_parse_without_errors_and_match_golden_json() {
    let fixtures_dir = tests_dir().join("fixtures");
    let golden_dir = tests_dir().join("golden");
    let update = std::env::var_os("UPDATE_GOLDEN").is_some();
    if update {
        fs::create_dir_all(&golden_dir).unwrap();
    }

    for fixture in FIXTURES {
        let bytes = fs::read(fixtures_dir.join(fixture))
            .unwrap_or_else(|err| panic!("failed to read {fixture}: {err}"));
        let timetable =
            parse(&bytes).unwrap_or_else(|err| panic!("failed to parse {fixture}: {err}"));
        let errors: Vec<_> = timetable
            .diagnostics
            .iter()
            .filter(|diag| diag.severity == Severity::Error)
            .collect();
        assert!(
            errors.is_empty(),
            "{fixture} produced Error diagnostics: {errors:?}"
        );

        let pretty = serde_json::to_string_pretty(&timetable).unwrap();
        let golden_path = golden_dir.join(format!("{}.json", fixture.trim_end_matches(".xlsx")));
        if update {
            fs::write(&golden_path, format!("{pretty}\n")).unwrap();
        } else {
            let expected = fs::read_to_string(&golden_path).unwrap_or_else(|err| {
                panic!(
                    "missing golden snapshot {} ({err}); run UPDATE_GOLDEN=1 cargo test -p poriadok-cis --test golden",
                    golden_path.display()
                )
            });
            assert_eq!(
                pretty,
                expected.trim_end_matches('\n'),
                "golden mismatch for {fixture}"
            );
        }
    }
}

#[test]
fn golden_fixtures_round_trip_through_serde() {
    let fixtures_dir = tests_dir().join("fixtures");
    for fixture in FIXTURES {
        let bytes = fs::read(fixtures_dir.join(fixture)).unwrap();
        let timetable = parse(&bytes).unwrap();
        let json = serde_json::to_string(&timetable).unwrap();
        let round_tripped: poriadok_cis::model::Timetable = serde_json::from_str(&json).unwrap();
        assert_eq!(round_tripped, timetable, "serde round-trip for {fixture}");
    }
}

#[test]
fn fixture_invariants_cover_the_hard_case_shapes() {
    let fixtures_dir = tests_dir().join("fixtures");

    let complex =
        parse(&fs::read(fixtures_dir.join("L050111_261213_115958.xlsx")).unwrap()).unwrap();
    let forward = complex
        .directions
        .iter()
        .find(|direction| direction.sheet_name == "Smer tam")
        .unwrap();
    assert_eq!(forward.trips.len(), 32);
    assert!(forward.trips.iter().any(|trip| trip.column == "AA"));
    assert!(forward.aux_columns.iter().any(|aux| aux.label == "TPZ"));
    assert!(forward.aux_columns.iter().any(|aux| aux.label == "km"));
    assert!(complex.notes.is_some());
    assert!(complex.signs.iter().any(|sign| sign.key == "X"));

    let no_notes =
        parse(&fs::read(fixtures_dir.join("L105806_260413_114228.xlsx")).unwrap()).unwrap();
    assert_eq!(no_notes.notes, None);
    let mut has_section_sign = false;
    let mut has_composite_section_sign = false;
    for direction in &no_notes.directions {
        for trip in &direction.trips {
            for call in &trip.calls {
                if let poriadok_cis::model::StopCall::Present(cell) = call {
                    if cell.signs.iter().any(|sign| sign == "§") {
                        has_section_sign = true;
                    }
                    if cell
                        .signs
                        .windows(2)
                        .any(|pair| pair == ["A", "B"] || pair == ["B", "C"])
                    {
                        has_composite_section_sign = true;
                    }
                }
            }
        }
    }
    assert!(has_section_sign, "expected inline § in L105806");
    assert!(
        has_composite_section_sign,
        "expected greedy A+B / B+C tokenisation in L105806"
    );

    let simple =
        parse(&fs::read(fixtures_dir.join("L709702_260604_114717.xlsx")).unwrap()).unwrap();
    assert_eq!(simple.directions[0].trips.len(), 2);
    assert!(simple.notes.is_some());
    assert!(simple.signs.iter().any(|sign| sign.rule.is_some()));

    let t_attached =
        parse(&fs::read(fixtures_dir.join("L102968_260529_114167.xlsx")).unwrap()).unwrap();
    let has_attached_t = t_attached.directions.iter().any(|direction| {
        direction.trips.iter().any(|trip| {
            trip.calls.iter().any(|call| match call {
                poriadok_cis::model::StopCall::Present(cell) => {
                    cell.signs.iter().any(|sign| sign == "T")
                        && cell.signs.iter().any(|sign| sign == "(" || sign == ")")
                }
                poriadok_cis::model::StopCall::Absent => false,
            })
        })
    });
    assert!(has_attached_t, "expected attached T( / T) signs in L102968");
}
