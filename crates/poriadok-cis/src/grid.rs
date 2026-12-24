use std::collections::BTreeMap;
use std::io::Cursor;

use calamine::{Data, Reader, Xlsx};

use crate::diagnostic::{Diagnostic, ParseError, Severity};

pub(crate) struct Grid {
    pub sheets: Vec<SheetGrid>,
}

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
            let range = workbook
                .worksheet_range(&name)
                .map_err(|err| ParseError::Xlsx(err.to_string()))?;
            let mut cells = BTreeMap::new();
            if let Some((start_row, start_col)) = range.start() {
                for (row_offset, row) in range.rows().enumerate() {
                    for (col_offset, data) in row.iter().enumerate() {
                        if matches!(data, Data::Empty) {
                            continue;
                        }
                        let row = start_row + row_offset as u32 + 1;
                        let col = start_col + col_offset as u32 + 1;
                        let (raw, kind) = match data {
                            Data::String(value) => (value.clone(), CellKind::Text),
                            Data::Int(_)
                            | Data::Float(_)
                            | Data::DurationIso(_)
                            | Data::DateTimeIso(_) => (data.to_string(), CellKind::Number),
                            Data::Bool(_) => (data.to_string(), CellKind::Bool),
                            Data::DateTime(_) => (data.to_string(), CellKind::DateTime),
                            Data::Error(_) => (data.to_string(), CellKind::Error),
                            Data::Empty => continue,
                        };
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
            }
            sheets.push(SheetGrid { name, cells });
        }
        Ok(Self { sheets })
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

    pub(crate) fn text(
        &self,
        row: u32,
        col: u32,
        diags: &mut Vec<Diagnostic>,
    ) -> Option<String> {
        let cell = self.cell(row, col)?;
        if cell.kind != CellKind::Text {
            diags.push(
                Diagnostic::new(
                    Severity::Warning,
                    "cell.unexpected_type",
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
    use super::{col_index, col_name};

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
