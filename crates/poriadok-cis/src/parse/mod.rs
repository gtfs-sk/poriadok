pub(crate) mod cell;
pub(crate) mod direction;
pub(crate) mod header;
pub(crate) mod signs;

use crate::diagnostic::{Diagnostic, ParseError, Severity};
use crate::grid::{Grid, SheetGrid, col_name};
use crate::model::{DirectionKind, NoteLine, Timetable};

const SHEET_FORWARD: &str = "Smer tam";
const SHEET_RETURN: &str = "Smer späť";
const SHEET_SIGNS: &str = "Vysvetlenie značiek";
const SHEET_NOTES: &str = "Poznámky";

#[derive(Clone, Copy, PartialEq, Eq)]
enum SheetRole {
    Forward,
    Return,
    Signs,
    Notes,
}

struct ClassifiedSheet<'a> {
    sheet: &'a SheetGrid,
    role: SheetRole,
    canonical: bool,
}

pub fn parse(bytes: &[u8]) -> Result<Timetable, ParseError> {
    let grid = Grid::from_bytes(bytes)?;
    let mut diagnostics = Vec::new();

    let mut classified = Vec::new();
    for sheet in &grid.sheets {
        if let Some((role, canonical)) = classify(&sheet.name) {
            if !canonical {
                diagnostics.push(
                    Diagnostic::new(
                        Severity::Info,
                        "sheet.noncanonical",
                        format!(
                            "sheet name {:?} matched after trimming/case folding",
                            sheet.name
                        ),
                    )
                    .at_sheet(&sheet.name),
                );
            }
            classified.push(ClassifiedSheet {
                sheet,
                role,
                canonical,
            });
        } else {
            diagnostics.push(
                Diagnostic::new(
                    Severity::Info,
                    "sheet.unrecognized",
                    format!("unrecognized sheet {:?}", sheet.name),
                )
                .at_sheet(&sheet.name),
            );
        }
    }

    let forward = pick_sheet(&classified, SheetRole::Forward);
    let return_sheet = pick_sheet(&classified, SheetRole::Return);
    if forward.is_none() && return_sheet.is_none() {
        return Err(ParseError::NoDirections);
    }

    if forward.is_none() {
        diagnostics.push(
            Diagnostic::new(
                Severity::Warning,
                "sheet.missing",
                format!("missing direction sheet {SHEET_FORWARD:?}"),
            )
            .at_sheet(SHEET_FORWARD),
        );
    }
    if return_sheet.is_none() {
        diagnostics.push(
            Diagnostic::new(
                Severity::Warning,
                "sheet.missing",
                format!("missing direction sheet {SHEET_RETURN:?}"),
            )
            .at_sheet(SHEET_RETURN),
        );
    }

    if pick_sheet(&classified, SheetRole::Signs).is_none() {
        diagnostics.push(
            Diagnostic::new(
                Severity::Warning,
                "sheet.missing",
                format!("missing signs sheet {SHEET_SIGNS:?}"),
            )
            .at_sheet(SHEET_SIGNS),
        );
    }

    let primary = forward.or(return_sheet).expect("checked above");
    let line = header::parse_header(primary, &mut diagnostics);

    for other in [forward, return_sheet].into_iter().flatten() {
        if std::ptr::eq(other, primary) {
            continue;
        }
        compare_headers(primary, other, &mut diagnostics);
    }

    let signs = pick_sheet(&classified, SheetRole::Signs)
        .map(|sheet| signs::parse_signs(sheet, &mut diagnostics))
        .unwrap_or_default();
    let notes =
        pick_sheet(&classified, SheetRole::Notes).map(|sheet| parse_notes(sheet, &mut diagnostics));
    let vocabulary = signs::sign_vocabulary(&signs);

    let mut directions = Vec::new();
    for (sheet, kind) in [
        (forward, DirectionKind::Forward),
        (return_sheet, DirectionKind::Return),
    ] {
        if let Some(sheet) = sheet {
            directions.push(direction::parse_direction(
                sheet,
                kind,
                &vocabulary,
                &mut diagnostics,
            ));
        }
    }

    Ok(Timetable {
        line,
        directions,
        signs,
        notes,
        diagnostics,
    })
}

fn parse_notes(sheet: &SheetGrid, diags: &mut Vec<Diagnostic>) -> Vec<NoteLine> {
    let mut notes = Vec::new();
    for (&(row, col), _) in sheet.cells.range((4, 0)..) {
        if let Some(raw) = sheet.text(row, col, diags)
            && !raw.trim().is_empty()
        {
            notes.push(NoteLine {
                row,
                column: col_name(col),
                raw,
            });
        }
    }
    notes
}

fn classify(name: &str) -> Option<(SheetRole, bool)> {
    let trimmed = name.trim();
    let exact = match trimmed {
        SHEET_FORWARD => Some(SheetRole::Forward),
        SHEET_RETURN => Some(SheetRole::Return),
        SHEET_SIGNS => Some(SheetRole::Signs),
        SHEET_NOTES => Some(SheetRole::Notes),
        _ => None,
    };
    if let Some(role) = exact {
        return Some((role, name == trimmed));
    }
    let folded = trimmed.to_lowercase();
    let role = if folded == SHEET_FORWARD.to_lowercase() {
        SheetRole::Forward
    } else if folded == SHEET_RETURN.to_lowercase() {
        SheetRole::Return
    } else if folded == SHEET_SIGNS.to_lowercase() {
        SheetRole::Signs
    } else if folded == SHEET_NOTES.to_lowercase() {
        SheetRole::Notes
    } else {
        return None;
    };
    Some((role, false))
}

fn pick_sheet<'a>(classified: &'a [ClassifiedSheet<'a>], role: SheetRole) -> Option<&'a SheetGrid> {
    classified
        .iter()
        .find(|item| item.role == role && item.canonical)
        .or_else(|| classified.iter().find(|item| item.role == role))
        .map(|item| item.sheet)
}

fn compare_headers(primary: &SheetGrid, other: &SheetGrid, diagnostics: &mut Vec<Diagnostic>) {
    for (label, row, col) in [("A1", 1, 1), ("C1", 1, 3), ("A2", 2, 1)] {
        let left = primary.raw_text(row, col).map(str::trim).unwrap_or("");
        let right = other.raw_text(row, col).map(str::trim).unwrap_or("");
        if !left.is_empty() && !right.is_empty() && left != right {
            diagnostics.push(
                Diagnostic::new(
                    Severity::Warning,
                    "header.mismatch",
                    format!(
                        "header {label} differs from primary sheet: {:?} vs {:?}",
                        left, right
                    ),
                )
                .at_sheet(&other.name)
                .at_cell(label)
                .at_row(row),
            );
        }
    }
}
