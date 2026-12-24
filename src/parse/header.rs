use crate::diagnostic::{Diagnostic, Severity, codes};
use crate::grid::SheetGrid;
use crate::model::{Date, DateRange, LineHeader};

pub(crate) fn parse_header(sheet: &SheetGrid, diags: &mut Vec<Diagnostic>) -> LineHeader {
    let mut header = LineHeader::default();

    if let Some(raw_title) = sheet.text(1, 1, diags) {
        header.raw_title = Some(raw_title.clone());
        let trimmed = raw_title.trim();
        if !trimmed.is_empty() {
            match parse_line_title(trimmed) {
                Some((number, variant)) => {
                    header.line_number = Some(number);
                    header.variant = variant;
                }
                None => diags.push(
                    Diagnostic::new(
                        Severity::Error,
                        codes::HEADER_LINE_TITLE,
                        format!("could not parse line title: {trimmed:?}"),
                    )
                    .at_sheet(&sheet.name)
                    .at_cell("A1")
                    .at_row(1),
                ),
            }
        } else {
            diags.push(
                Diagnostic::new(Severity::Error, codes::HEADER_LINE_TITLE, "A1 is empty")
                    .at_sheet(&sheet.name)
                    .at_cell("A1")
                    .at_row(1),
            );
        }
    } else {
        diags.push(
            Diagnostic::new(Severity::Error, codes::HEADER_LINE_TITLE, "A1 is missing")
                .at_sheet(&sheet.name)
                .at_cell("A1")
                .at_row(1),
        );
    }

    if let Some(raw_name) = sheet.text(1, 3, diags) {
        let trimmed = raw_name.trim();
        if !trimmed.is_empty() {
            header.route_name = Some(trimmed.to_owned());
        } else {
            diags.push(
                Diagnostic::new(Severity::Warning, codes::HEADER_ROUTE_NAME, "C1 is empty")
                    .at_sheet(&sheet.name)
                    .at_cell("C1")
                    .at_row(1),
            );
        }
    } else {
        diags.push(
            Diagnostic::new(Severity::Warning, codes::HEADER_ROUTE_NAME, "C1 is missing")
                .at_sheet(&sheet.name)
                .at_cell("C1")
                .at_row(1),
        );
    }

    if let Some(raw_validity) = sheet.text(2, 1, diags) {
        header.raw_validity = Some(raw_validity.clone());
        let trimmed = raw_validity.trim();
        if !trimmed.is_empty() {
            let parts: Vec<&str> = trimmed.split_whitespace().collect();
            if parts.len() == 5
                && parts[0] == "Platí"
                && parts[1] == "od"
                && parts[3] == "do"
                && looks_like_slovak_date(parts[2])
                && looks_like_slovak_date(parts[4])
            {
                let from = Date::parse_sk(parts[2]);
                let to = Date::parse_sk(parts[4]);
                match (from, to) {
                    (Some(from), Some(to)) => {
                        header.validity = Some(DateRange { from, to });
                    }
                    _ => diags.push(
                        Diagnostic::new(
                            Severity::Error,
                            codes::DATE_INVALID,
                            format!("invalid validity date in {trimmed:?}"),
                        )
                        .at_sheet(&sheet.name)
                        .at_cell("A2")
                        .at_row(2),
                    ),
                }
            } else {
                diags.push(
                    Diagnostic::new(
                        Severity::Error,
                        codes::HEADER_VALIDITY,
                        format!("could not parse validity line: {trimmed:?}"),
                    )
                    .at_sheet(&sheet.name)
                    .at_cell("A2")
                    .at_row(2),
                );
            }
        } else {
            diags.push(
                Diagnostic::new(Severity::Error, codes::HEADER_VALIDITY, "A2 is empty")
                    .at_sheet(&sheet.name)
                    .at_cell("A2")
                    .at_row(2),
            );
        }
    } else {
        diags.push(
            Diagnostic::new(Severity::Error, codes::HEADER_VALIDITY, "A2 is missing")
                .at_sheet(&sheet.name)
                .at_cell("A2")
                .at_row(2),
        );
    }

    header
}

fn parse_line_title(text: &str) -> Option<(String, Option<String>)> {
    let rest = strip_keyword(text, "Linka")?;
    let rest = strip_keyword(rest, "číslo")?;
    let digits_end = rest
        .find(|ch: char| !ch.is_ascii_digit())
        .unwrap_or(rest.len());
    if digits_end == 0 {
        return None;
    }
    let number = rest[..digits_end].to_owned();
    let tail = rest[digits_end..].trim();
    if tail.is_empty() {
        return Some((number, None));
    }
    let inner = tail.strip_prefix('(')?.strip_suffix(')')?.trim();
    if inner.is_empty() {
        return None;
    }
    Some((number, Some(inner.to_owned())))
}

fn strip_keyword<'a>(text: &'a str, keyword: &str) -> Option<&'a str> {
    let rest = text.strip_prefix(keyword)?;
    let first = rest.chars().next()?;
    if !first.is_whitespace() {
        return None;
    }
    Some(rest.trim_start())
}

fn looks_like_slovak_date(text: &str) -> bool {
    let parts: Vec<&str> = text.split('.').collect();
    parts.len() == 3
        && is_ascii_digits(parts[0], 1, 2)
        && is_ascii_digits(parts[1], 1, 2)
        && (parts[2].len() == 2 || parts[2].len() == 4)
        && parts[2].bytes().all(|byte| byte.is_ascii_digit())
}

fn is_ascii_digits(text: &str, min_len: usize, max_len: usize) -> bool {
    (min_len..=max_len).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit())
}
