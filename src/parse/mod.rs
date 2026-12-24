pub(crate) mod cell;
pub(crate) mod direction;
pub(crate) mod header;
pub(crate) mod signs;

use crate::diagnostic::{Diagnostic, ParseError, Severity, codes};
use crate::grid::{Grid, SheetGrid, col_name};
use crate::model::{DirectionKind, NoteLine, Timetable};
use crate::sheets::{SHEET_FORWARD, SHEET_RETURN, SHEET_SIGNS, SheetRole, classify};

struct ClassifiedSheet<'a> {
    sheet: &'a SheetGrid,
    role: SheetRole,
    canonical: bool,
}

/// Parse a CIS CP XLSX workbook into a [`Timetable`] intermediate representation.
///
/// # Errors
///
/// Returns [`ParseError::Xlsx`] when the bytes are not a readable XLSX workbook
/// or exceed parser limits, and [`ParseError::NoDirections`] when the workbook
/// has no recognised `Smer tam` / `Smer späť` sheet. All other input problems
/// are reported as diagnostics inside the returned timetable.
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
                        codes::SHEET_NONCANONICAL,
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
                    codes::SHEET_UNRECOGNIZED,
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
                Severity::Info,
                codes::SHEET_MISSING,
                format!("missing direction sheet {SHEET_FORWARD:?} (one-way line)"),
            )
            .at_sheet(SHEET_FORWARD),
        );
    }
    if return_sheet.is_none() {
        diagnostics.push(
            Diagnostic::new(
                Severity::Info,
                codes::SHEET_MISSING,
                format!("missing direction sheet {SHEET_RETURN:?} (one-way line)"),
            )
            .at_sheet(SHEET_RETURN),
        );
    }

    if pick_sheet(&classified, SheetRole::Signs).is_none() {
        diagnostics.push(
            Diagnostic::new(
                Severity::Warning,
                codes::SHEET_MISSING,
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
    let vocabulary = signs::SignVocabulary::from_signs(&signs);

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
        let right_raw = other.text(row, col, diagnostics).unwrap_or_default();
        let right = right_raw.trim();
        if !left.is_empty() && !right.is_empty() && left != right {
            diagnostics.push(
                Diagnostic::new(
                    Severity::Warning,
                    codes::HEADER_MISMATCH,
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
