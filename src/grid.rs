use std::collections::BTreeMap;
use std::io::Cursor;

use calamine::{DataRef, Reader, Xlsx};

use crate::diagnostic::{Diagnostic, ParseError, Severity, codes};
use crate::sheets::classify;

const MAX_ROW: u32 = 10_000;
const MAX_COL: u32 = 512;
const MAX_CELLS_PER_SHEET: usize = 200_000;

#[derive(Debug)]
pub(crate) struct Grid {
    pub sheets: Vec<SheetGrid>,
}

#[derive(Debug)]
pub(crate) struct SheetGrid {
    pub name: String,
    pub cells: BTreeMap<(u32, u32), Cell>,
}

#[derive(Debug, Clone)]
pub(crate) struct Cell {
    pub address: String,
    pub raw: String,
    pub kind: CellKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CellKind {
    Text,
    Number,
    Bool,
    Error,
    DateTime,
}

impl Grid {
    pub(crate) fn from_bytes(bytes: &[u8]) -> Result<Self, ParseError> {
        let mut workbook: Xlsx<_> =
            Xlsx::new(Cursor::new(bytes)).map_err(|err| ParseError::Xlsx(err.to_string()))?;
        let names = workbook.sheet_names();
        let mut sheets = Vec::with_capacity(names.len());
        for name in names {
            let mut cells = BTreeMap::new();
            if classify(&name).is_some() {
                let mut reader = workbook
                    .worksheet_cells_reader(&name)
                    .map_err(|err| ParseError::Xlsx(err.to_string()))?;
                let mut count = 0usize;
                while let Some(cell) = reader
                    .next_cell()
                    .map_err(|err| ParseError::Xlsx(err.to_string()))?
                {
                    let (row0, col0) = cell.get_position();
                    let row = row0
                        .checked_add(1)
                        .ok_or_else(|| ParseError::Xlsx("row index overflow".to_owned()))?;
                    let col = col0
                        .checked_add(1)
                        .ok_or_else(|| ParseError::Xlsx("column index overflow".to_owned()))?;
                    let Some((raw, kind)) = convert_value(cell.get_value()) else {
                        continue;
                    };
                    if row > MAX_ROW || col > MAX_COL {
                        return Err(ParseError::Xlsx(format!(
                            "sheet {name:?} cell at row {row}, column {col} exceeds parser limit (max row {MAX_ROW}, max col {MAX_COL})"
                        )));
                    }
                    count += 1;
                    if count > MAX_CELLS_PER_SHEET {
                        return Err(ParseError::Xlsx(format!(
                            "sheet {name:?} exceeds parser limit of {MAX_CELLS_PER_SHEET} cells"
                        )));
                    }
                    cells.insert(
                        (row, col),
                        Cell {
                            address: format!("{}{}", col_name(col), row),
                            raw,
                            kind,
                        },
                    );
                }
            }
            sheets.push(SheetGrid { name, cells });
        }
        Ok(Self { sheets })
    }
}

fn convert_value(value: &DataRef<'_>) -> Option<(String, CellKind)> {
    match value {
        DataRef::Empty => None,
        DataRef::String(text) => Some((text.clone(), CellKind::Text)),
        DataRef::SharedString(text) => Some(((*text).to_owned(), CellKind::Text)),
        DataRef::Int(number) => Some((number.to_string(), CellKind::Number)),
        DataRef::Float(number) => Some((number.to_string(), CellKind::Number)),
        DataRef::Bool(value) => Some((value.to_string(), CellKind::Bool)),
        DataRef::DateTime(value) => Some((value.to_string(), CellKind::DateTime)),
        DataRef::DateTimeIso(value) | DataRef::DurationIso(value) => {
            Some((value.clone(), CellKind::Number))
        }
        DataRef::Error(error) => Some((error.to_string(), CellKind::Error)),
    }
}

impl SheetGrid {
    pub(crate) fn cell(&self, row: u32, col: u32) -> Option<&Cell> {
        self.cells.get(&(row, col))
    }

    pub(crate) fn raw_text(&self, row: u32, col: u32) -> Option<&str> {
        self.cell(row, col).map(|cell| cell.raw.as_str())
    }

    pub(crate) fn max_row(&self) -> u32 {
        self.cells.keys().map(|(row, _)| *row).max().unwrap_or(0)
    }

    pub(crate) fn max_col(&self) -> u32 {
        self.cells.keys().map(|(_, col)| *col).max().unwrap_or(0)
    }

    pub(crate) fn text(&self, row: u32, col: u32, diags: &mut Vec<Diagnostic>) -> Option<String> {
        let cell = self.cell(row, col)?;
        if cell.kind != CellKind::Text {
            diags.push(
                Diagnostic::new(
                    Severity::Warning,
                    codes::CELL_UNEXPECTED_TYPE,
                    format!("expected text cell, got {:?}; using raw text", cell.kind),
                )
                .at_sheet(&self.name)
                .at_cell(&cell.address)
                .at_row(row),
            );
        }
        Some(cell.raw.clone())
    }
}

pub(crate) fn col_name(mut col: u32) -> String {
    let mut letters = Vec::new();
    while col > 0 {
        let rem = (col - 1) % 26;
        letters.push((b'A' + rem as u8) as char);
        col = (col - 1) / 26;
    }
    letters.iter().rev().collect()
}

pub(crate) fn col_index(letters: &str) -> u32 {
    let mut col = 0u32;
    for byte in letters.bytes() {
        if !byte.is_ascii_uppercase() {
            return 0;
        }
        col = col * 26 + u32::from(byte - b'A' + 1);
    }
    col
}

#[cfg(test)]
mod tests {
    use super::{Grid, col_index, col_name};
    use crate::diagnostic::ParseError;
    use rust_xlsxwriter::Workbook;

    #[test]
    fn skips_unrecognized_sheet_cells_and_rejects_out_of_limit_cells() {
        let mut workbook = Workbook::new();
        let known = workbook.add_worksheet();
        known.set_name("Smer tam").unwrap();
        known.write_string(0, 0, "known").unwrap();
        let extra = workbook.add_worksheet();
        extra.set_name("Extra").unwrap();
        extra.write_string(0, 0, "ignored").unwrap();
        let bytes = workbook.save_to_buffer().unwrap();

        let grid = Grid::from_bytes(&bytes).unwrap();
        let extra_grid = grid
            .sheets
            .iter()
            .find(|sheet| sheet.name == "Extra")
            .unwrap();
        assert!(extra_grid.cells.is_empty());

        let mut workbook = Workbook::new();
        let known = workbook.add_worksheet();
        known.set_name("Smer tam").unwrap();
        known.write_string(10_000, 0, "far away").unwrap();
        let bytes = workbook.save_to_buffer().unwrap();
        let err = Grid::from_bytes(&bytes).unwrap_err();
        assert!(matches!(err, ParseError::Xlsx(ref message) if message.contains("limit")));
    }

    #[test]
    fn converts_column_letters_to_indices() {
        assert_eq!(col_index("A"), 1);
        assert_eq!(col_index("Z"), 26);
        assert_eq!(col_index("AA"), 27);
        assert_eq!(col_index("BK"), 63);
    }

    #[test]
    fn converts_indices_to_column_letters() {
        assert_eq!(col_name(1), "A");
        assert_eq!(col_name(26), "Z");
        assert_eq!(col_name(27), "AA");
        assert_eq!(col_name(63), "BK");
    }
}
