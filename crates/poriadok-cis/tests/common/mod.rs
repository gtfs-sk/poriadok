use rust_xlsxwriter::Workbook;

pub fn workbook(sheets: &[(&str, &[(&str, &str)])]) -> Vec<u8> {
    let mut workbook = Workbook::new();
    for (name, cells) in sheets {
        let worksheet = workbook.add_worksheet();
        worksheet.set_name(*name).unwrap();
        for (address, value) in *cells {
            let (row, col) = address_to_rc(address);
            worksheet.write_string(row, col, *value).unwrap();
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
