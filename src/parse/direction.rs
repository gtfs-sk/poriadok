use std::collections::HashSet;

use super::cell::{parse_row4_signs, parse_time_cell};
use super::signs::SignVocabulary;
use crate::diagnostic::{Diagnostic, Severity, codes};
use crate::grid::{SheetGrid, col_index, col_name};
use crate::model::{
    AuxCell, AuxColumn, Direction, DirectionKind, StopCall, StopNote, StopRow, TextCell,
    TrailingRow, Trip,
};

struct TripColumn {
    number: u32,
    raw_header: String,
    col: u32,
}

pub(crate) fn parse_direction(
    sheet: &SheetGrid,
    kind: DirectionKind,
    vocabulary: &SignVocabulary,
    diags: &mut Vec<Diagnostic>,
) -> Direction {
    let first_col = col_index("D");
    let max_row = sheet.max_row();
    let max_col = sheet.max_col();

    let stop_header = sheet.text(3, 1, diags).unwrap_or_default();
    if stop_header.trim() != "Tč" {
        diags.push(
            Diagnostic::new(
                Severity::Warning,
                codes::LAYOUT_STOP_HEADER,
                format!("A3 is {:?}, expected \"Tč\"", stop_header.trim()),
            )
            .at_sheet(&sheet.name)
            .at_cell("A3")
            .at_row(3),
        );
    }

    let mut trip_columns = Vec::new();
    let mut aux_specs = Vec::new();
    let mut seen_numbers = HashSet::new();
    for col in first_col..=max_col {
        let Some(cell) = sheet.cell(3, col) else {
            continue;
        };
        let address = cell.address.clone();
        let text = sheet.text(3, col, diags).unwrap_or_default();
        let trimmed = text.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(number) = parse_trip_header(trimmed) {
            if !seen_numbers.insert(number) {
                diags.push(
                    Diagnostic::new(
                        Severity::Warning,
                        codes::TRIP_DUPLICATE_NUMBER,
                        format!("duplicate trip number {number} in row 3"),
                    )
                    .at_sheet(&sheet.name)
                    .at_cell(&address)
                    .at_row(3),
                );
            }
            trip_columns.push(TripColumn {
                number,
                raw_header: text,
                col,
            });
        } else {
            aux_specs.push((col, trimmed.to_owned()));
        }
    }
    if trip_columns.is_empty() {
        diags.push(
            Diagnostic::new(
                Severity::Warning,
                codes::LAYOUT_NO_TRIPS,
                "row 3 contains no \"Spoj <n>\" trip headers",
            )
            .at_sheet(&sheet.name)
            .at_row(3),
        );
    }

    let mut stops = Vec::new();
    let mut stop_rows = Vec::new();
    let mut row = 5u32;
    while let Some(b_cell) = sheet.cell(row, 2) {
        if b_cell.raw.trim().is_empty() {
            break;
        }
        let raw_stop = sheet.text(row, 2, diags).unwrap_or_default();
        if raw_stop.trim().is_empty() {
            break;
        }
        let (name, signs) = parse_stop_stem(&raw_stop);
        let stop_number = sheet
            .text(row, 1, diags)
            .map(|text| text.trim().to_owned())
            .filter(|text| !text.is_empty());
        let raw_note = sheet.text(row, 3, diags);
        let note = match raw_note.as_deref().map(str::trim) {
            None | Some("") => None,
            Some("odjazd") => Some(StopNote::Departure),
            Some("príjazd") => Some(StopNote::Arrival),
            Some(other) => {
                diags.push(
                    Diagnostic::new(
                        Severity::Warning,
                        codes::STOP_NOTE_UNKNOWN,
                        format!("unknown stop note: {other:?}"),
                    )
                    .at_sheet(&sheet.name)
                    .at_cell(&format!("C{row}"))
                    .at_row(row),
                );
                Some(StopNote::Other(other.to_owned()))
            }
        };
        if name.is_empty() {
            diags.push(
                Diagnostic::new(
                    Severity::Error,
                    codes::STOP_MISSING_NAME,
                    "stop row has no name before ';'",
                )
                .at_sheet(&sheet.name)
                .at_cell(&format!("B{row}"))
                .at_row(row),
            );
        }
        stops.push(StopRow {
            row,
            stop_number,
            raw_stop,
            name,
            signs,
            raw_note,
            note,
        });
        stop_rows.push(row);
        row += 1;
    }

    let mut aux_columns = Vec::new();
    for (col, label) in aux_specs {
        let mut cells = Vec::new();
        for &stop_row in &stop_rows {
            if let Some(raw) = sheet.text(stop_row, col, diags)
                && !raw.trim().is_empty()
            {
                cells.push(AuxCell { row: stop_row, raw });
            }
        }
        aux_columns.push(AuxColumn {
            column: col_name(col),
            label,
            cells,
        });
    }

    let mut trailing = Vec::new();
    for current_row in row..=max_row {
        let columns: Vec<u32> = sheet
            .cells
            .range((current_row, 0)..=(current_row, u32::MAX))
            .map(|((_, col), _)| *col)
            .collect();
        if columns.is_empty() {
            continue;
        }
        let mut cells = Vec::new();
        for col in columns {
            if let Some(raw) = sheet.text(current_row, col, diags)
                && !raw.trim().is_empty()
            {
                cells.push(TextCell {
                    column: col_name(col),
                    raw,
                });
            }
        }
        if !cells.is_empty() {
            trailing.push(TrailingRow {
                row: current_row,
                cells,
            });
        }
    }

    let mut trips = Vec::new();
    for spec in trip_columns {
        let column = col_name(spec.col);
        let signs = if let Some(cell) = sheet.cell(4, spec.col) {
            let address = cell.address.clone();
            let raw = sheet.text(4, spec.col, diags).unwrap_or_default();
            parse_row4_signs(&raw, vocabulary, diags, &sheet.name, &address)
        } else {
            Vec::new()
        };
        let mut calls = Vec::with_capacity(stops.len());
        for stop in &stops {
            let Some(cell) = sheet.cell(stop.row, spec.col) else {
                calls.push(StopCall::Absent);
                continue;
            };
            let address = cell.address.clone();
            let raw = sheet.text(stop.row, spec.col, diags).unwrap_or_default();
            if raw.trim().is_empty() {
                calls.push(StopCall::Absent);
                continue;
            }
            let parsed = parse_time_cell(&raw, vocabulary, diags, &sheet.name, &address);
            calls.push(StopCall::Present(parsed));
        }
        trips.push(Trip {
            number: spec.number,
            raw_header: spec.raw_header,
            column,
            signs,
            calls,
        });
    }

    let subtitle = sheet
        .text(2, 3, diags)
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty());

    Direction {
        sheet_name: sheet.name.clone(),
        kind,
        subtitle,
        stops,
        trips,
        aux_columns,
        trailing,
    }
}

pub(crate) fn parse_stop_stem(raw: &str) -> (String, Vec<String>) {
    match raw.split_once(';') {
        Some((name, signs)) => (
            name.trim().to_owned(),
            signs.split_whitespace().map(str::to_owned).collect(),
        ),
        None => (raw.trim().to_owned(), Vec::new()),
    }
}

fn parse_trip_header(text: &str) -> Option<u32> {
    let rest = text.strip_prefix("Spoj")?;
    let first = rest.chars().next()?;
    if !first.is_whitespace() {
        return None;
    }
    let rest = rest.trim();
    if rest.is_empty() || !rest.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    rest.parse().ok()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::parse_direction;
    use crate::diagnostic::Severity;
    use crate::grid::{Cell, CellKind, SheetGrid};
    use crate::model::{DirectionKind, StopCall, StopNote, TimeValue};
    use crate::parse::signs::SignVocabulary;

    fn col_name(mut col: u32) -> String {
        let mut letters = Vec::new();
        while col > 0 {
            let rem = (col - 1) % 26;
            letters.push((b'A' + rem as u8) as char);
            col = (col - 1) / 26;
        }
        letters.iter().rev().collect()
    }

    fn sheet(name: &str, cells: &[(u32, u32, &str)]) -> SheetGrid {
        let mut map = BTreeMap::new();
        for (row, col, value) in cells {
            map.insert(
                (*row, *col),
                Cell {
                    address: format!("{}{}", col_name(*col), row),
                    raw: (*value).to_owned(),
                    kind: CellKind::Text,
                },
            );
        }
        SheetGrid {
            name: name.to_owned(),
            cells: map,
        }
    }

    fn vocab(keys: &[&str]) -> SignVocabulary {
        SignVocabulary::from_keys(keys.iter().map(|key| (*key).to_owned()))
    }

    #[test]
    fn discovers_trips_beyond_column_z_and_keeps_calls_parallel_to_stops() {
        let grid = sheet(
            "Smer tam",
            &[
                (2, 3, "opačný smer"),
                (3, 1, "Tč"),
                (3, 4, "Spoj 1"),
                (3, 27, "Spoj 2"),
                (3, 63, "Spoj 3"),
                (4, 4, "X"),
                (5, 1, "1"),
                (5, 2, "A,,stop;MHD"),
                (5, 3, "odjazd"),
                (5, 4, "7:00"),
                (5, 27, "8:00"),
                (5, 63, "9:00"),
            ],
        );
        let mut diags = Vec::new();

        let direction = parse_direction(
            &grid,
            DirectionKind::Forward,
            &vocab(&["X", "MHD"]),
            &mut diags,
        );

        assert_eq!(direction.sheet_name, "Smer tam");
        assert_eq!(direction.subtitle.as_deref(), Some("opačný smer"));
        assert_eq!(
            direction
                .trips
                .iter()
                .map(|trip| (trip.number, trip.column.as_str()))
                .collect::<Vec<_>>(),
            vec![(1, "D"), (2, "AA"), (3, "BK")]
        );
        assert_eq!(direction.stops.len(), 1);
        assert_eq!(direction.trips[0].signs, vec!["X"]);
        for trip in &direction.trips {
            assert_eq!(trip.calls.len(), direction.stops.len());
        }
        assert!(diags.is_empty());
    }

    #[test]
    fn duplicate_trip_number_is_warned() {
        let grid = sheet(
            "Smer tam",
            &[
                (3, 1, "Tč"),
                (3, 4, "Spoj 1"),
                (3, 5, "Spoj 1"),
                (5, 2, "stop"),
                (5, 4, "7:00"),
                (5, 5, "7:05"),
            ],
        );
        let mut diags = Vec::new();

        let direction = parse_direction(
            &grid,
            DirectionKind::Forward,
            &SignVocabulary::default(),
            &mut diags,
        );

        assert_eq!(direction.trips.len(), 2);
        assert!(
            diags
                .iter()
                .any(|d| d.code == "trip.duplicate_number" && d.severity == Severity::Warning)
        );
    }

    #[test]
    fn aux_columns_only_hold_stop_row_cells_and_footer_is_trailing() {
        let grid = sheet(
            "Smer tam",
            &[
                (3, 1, "Tč"),
                (3, 4, "Spoj 1"),
                (3, 5, "km"),
                (3, 6, "TPZ"),
                (5, 1, "1"),
                (5, 2, "stop 1"),
                (5, 4, "7:00"),
                (5, 5, "0"),
                (5, 6, "100"),
                (6, 1, "2"),
                (6, 2, "stop 2"),
                (6, 4, "7:10"),
                (6, 5, "5"),
                (6, 6, "100,101"),
                (8, 1, "footer in A"),
                (8, 6, "footer in TPZ"),
            ],
        );
        let mut diags = Vec::new();

        let direction = parse_direction(
            &grid,
            DirectionKind::Forward,
            &SignVocabulary::default(),
            &mut diags,
        );

        assert_eq!(direction.stops.len(), 2);
        assert_eq!(direction.aux_columns.len(), 2);
        assert_eq!(direction.aux_columns[0].column, "E");
        assert_eq!(direction.aux_columns[0].label, "km");
        assert_eq!(
            direction.aux_columns[0]
                .cells
                .iter()
                .map(|c| (c.row, c.raw.as_str()))
                .collect::<Vec<_>>(),
            vec![(5, "0"), (6, "5")]
        );
        assert_eq!(
            direction.aux_columns[1]
                .cells
                .iter()
                .map(|c| (c.row, c.raw.as_str()))
                .collect::<Vec<_>>(),
            vec![(5, "100"), (6, "100,101")]
        );
        assert_eq!(direction.trailing.len(), 1);
        assert_eq!(direction.trailing[0].row, 8);
        assert_eq!(direction.trailing[0].cells.len(), 2);
        assert_eq!(direction.trailing[0].cells[0].column, "A");
        assert_eq!(direction.trailing[0].cells[0].raw, "footer in A");
    }

    #[test]
    fn trailing_rows_skip_whitespace_only_cells() {
        let grid = sheet(
            "Smer tam",
            &[
                (3, 1, "Tč"),
                (3, 4, "Spoj 1"),
                (5, 1, "1"),
                (5, 2, "stop 1"),
                (5, 4, "7:00"),
                (7, 1, "footer in A"),
                (7, 2, "   "),
                (8, 3, "   "),
            ],
        );
        let mut diags = Vec::new();

        let direction = parse_direction(
            &grid,
            DirectionKind::Forward,
            &SignVocabulary::default(),
            &mut diags,
        );

        assert_eq!(direction.trailing.len(), 1);
        assert_eq!(direction.trailing[0].row, 7);
        assert_eq!(direction.trailing[0].cells.len(), 1);
        assert_eq!(direction.trailing[0].cells[0].column, "A");
        assert_eq!(direction.trailing[0].cells[0].raw, "footer in A");
    }

    #[test]
    fn stop_block_ends_at_first_empty_stop_name() {
        let grid = sheet(
            "Smer tam",
            &[
                (3, 1, "Tč"),
                (3, 4, "Spoj 1"),
                (5, 1, "1"),
                (5, 2, "stop 1"),
                (5, 4, "7:00"),
                (6, 1, "2"),
                (6, 2, "stop 2"),
                (6, 4, "7:10"),
                (7, 1, "orphan A"),
                (8, 1, "footer"),
            ],
        );
        let mut diags = Vec::new();

        let direction = parse_direction(
            &grid,
            DirectionKind::Forward,
            &SignVocabulary::default(),
            &mut diags,
        );

        assert_eq!(direction.stops.len(), 2);
        assert_eq!(
            direction
                .trailing
                .iter()
                .map(|row| row.row)
                .collect::<Vec<_>>(),
            vec![7, 8]
        );
    }

    #[test]
    fn parses_stop_stems_and_notes() {
        let grid = sheet(
            "Smer tam",
            &[
                (3, 1, "Tč"),
                (3, 4, "Spoj 1"),
                (5, 1, "54"),
                (5, 2, "Žilina,,AS;v MHD"),
                (5, 3, "odjazd"),
                (5, 4, "7:00"),
                (6, 1, "53"),
                (6, 2, "Kysucké N.Mesto,,ZŠ"),
                (6, 3, "príjazd"),
                (6, 4, "7:10"),
                (7, 1, "52"),
                (7, 2, "Nová Bystrica,,ZŠ;<bad"),
                (7, 3, "odchod"),
                (7, 4, "7:20"),
                (8, 1, "51"),
                (8, 2, ";only-signs"),
                (8, 4, "7:30"),
            ],
        );
        let mut diags = Vec::new();

        let direction = parse_direction(
            &grid,
            DirectionKind::Forward,
            &vocab(&["v", "MHD", "<bad"]),
            &mut diags,
        );

        assert_eq!(direction.stops.len(), 4);
        assert_eq!(direction.stops[0].stop_number.as_deref(), Some("54"));
        assert_eq!(direction.stops[0].name, "Žilina,,AS");
        assert_eq!(direction.stops[0].signs, vec!["v", "MHD"]);
        assert_eq!(direction.stops[0].note, Some(StopNote::Departure));
        assert_eq!(direction.stops[0].raw_note.as_deref(), Some("odjazd"));
        assert_eq!(direction.stops[1].note, Some(StopNote::Arrival));
        assert_eq!(
            direction.stops[2].note,
            Some(StopNote::Other("odchod".to_owned()))
        );
        assert!(direction.stops[2].signs.contains(&"<bad".to_owned()));
        assert_eq!(direction.stops[3].name, "");
        assert!(
            diags
                .iter()
                .any(|d| d.code == "stop.note_unknown" && d.severity == Severity::Warning)
        );
        assert!(
            diags
                .iter()
                .any(|d| d.code == "stop.missing_name" && d.severity == Severity::Error)
        );
    }

    #[test]
    fn distinguishes_absent_blank_markers_and_times() {
        let grid = sheet(
            "Smer tam",
            &[
                (3, 1, "Tč"),
                (3, 4, "Spoj 1"),
                (3, 5, "Spoj 2"),
                (5, 1, "1"),
                (5, 2, "stop 1"),
                (5, 4, "17:30"),
                (5, 5, "~"),
                (6, 1, "2"),
                (6, 2, "stop 2"),
                (6, 4, "|"),
                (6, 5, "   "),
                (7, 1, "3"),
                (7, 2, "stop 3"),
                (7, 5, "18:00"),
            ],
        );
        let mut diags = Vec::new();

        let direction = parse_direction(
            &grid,
            DirectionKind::Forward,
            &SignVocabulary::default(),
            &mut diags,
        );

        let trip1 = &direction.trips[0];
        assert!(
            matches!(trip1.calls[0], StopCall::Present(ref c) if matches!(c.value, TimeValue::Time(_)))
        );
        assert!(
            matches!(trip1.calls[1], StopCall::Present(ref c) if c.value == TimeValue::PassedThrough)
        );
        assert_eq!(trip1.calls[2], StopCall::Absent);

        let trip2 = &direction.trips[1];
        assert!(
            matches!(trip2.calls[0], StopCall::Present(ref c) if c.value == TimeValue::Rerouted)
        );
        assert_eq!(trip2.calls[1], StopCall::Absent);
        assert!(
            matches!(trip2.calls[2], StopCall::Present(ref c) if matches!(c.value, TimeValue::Time(_)))
        );
    }

    #[test]
    fn warns_when_there_are_no_trips_or_bad_stop_header() {
        let grid = sheet("Smer tam", &[(3, 1, "Other")]);
        let mut diags = Vec::new();

        let direction = parse_direction(
            &grid,
            DirectionKind::Forward,
            &SignVocabulary::default(),
            &mut diags,
        );

        assert!(direction.trips.is_empty());
        assert!(
            diags
                .iter()
                .any(|d| d.code == "layout.no_trips" && d.severity == Severity::Warning)
        );
        assert!(
            diags
                .iter()
                .any(|d| d.code == "layout.stop_header" && d.severity == Severity::Warning)
        );
    }
}
