#![allow(dead_code)]

use rust_xlsxwriter::Workbook;

#[derive(Clone)]
pub enum CellInput {
    Text(String),
    Number(f64),
}

impl From<&str> for CellInput {
    fn from(value: &str) -> Self {
        Self::Text(value.to_owned())
    }
}

pub fn workbook(sheets: &[(&str, &[(&str, &str)])]) -> Vec<u8> {
    let converted: Vec<(&str, Vec<(&str, CellInput)>)> = sheets
        .iter()
        .map(|(name, cells)| {
            (
                *name,
                cells
                    .iter()
                    .map(|(addr, value)| (*addr, CellInput::from(*value)))
                    .collect(),
            )
        })
        .collect();
    let refs: Vec<(&str, &[(&str, CellInput)])> = converted
        .iter()
        .map(|(name, cells)| (*name, cells.as_slice()))
        .collect();
    workbook_cells(&refs)
}

pub fn workbook_cells(sheets: &[(&str, &[(&str, CellInput)])]) -> Vec<u8> {
    let mut workbook = Workbook::new();
    for (name, cells) in sheets {
        let worksheet = workbook.add_worksheet();
        worksheet.set_name(*name).unwrap();
        for (address, value) in *cells {
            let (row, col) = address_to_rc(address);
            match value {
                CellInput::Text(text) => {
                    worksheet.write_string(row, col, text).unwrap();
                }
                CellInput::Number(number) => {
                    worksheet.write_number(row, col, *number).unwrap();
                }
            }
        }
    }
    workbook.save_to_buffer().unwrap()
}

pub fn address_to_rc(address: &str) -> (u32, u16) {
    let letters: String = address
        .chars()
        .take_while(|ch| ch.is_ascii_alphabetic())
        .collect();
    let digits: String = address
        .chars()
        .skip_while(|ch| ch.is_ascii_alphabetic())
        .collect();
    let mut col: u32 = 0;
    for ch in letters.bytes() {
        col = col * 26 + u32::from(ch - b'A' + 1);
    }
    let row: u32 = digits.parse().unwrap();
    (row - 1, (col - 1) as u16)
}
