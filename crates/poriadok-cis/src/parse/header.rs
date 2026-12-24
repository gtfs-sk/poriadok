use crate::diagnostic::{Diagnostic, Severity};
use crate::grid::SheetGrid;
use crate::model::{Date, DateRange, LineHeader};

pub(crate) fn parse_header(sheet: &SheetGrid, diags: &mut Vec<Diagnostic>) -> LineHeader {
    let mut header = LineHeader::default();

    if let Some(raw_title) = sheet.text(1, 1, diags) {
        let trimmed = raw_title.trim();
        if !trimmed.is_empty() {
            header.raw_title = Some(raw_title.clone());
            match parse_line_title(trimmed) {
                Some((number, variant)) => {
                    header.line_number = Some(number);
                    header.variant = variant;
                }
                None => diags.push(
                    Diagnostic::new(
                        Severity::Error,
                        "header.line_title",
                        format!("could not parse line title: {trimmed:?}"),
                    )
                    .at_sheet(&sheet.name)
                    .at_cell("A1")
                    .at_row(1),
                ),
            }
        } else {
            diags.push(
                Diagnostic::new(Severity::Error, "header.line_title", "A1 is empty")
                    .at_sheet(&sheet.name)
                    .at_cell("A1")
                    .at_row(1),
            );
        }
    } else {
        diags.push(
            Diagnostic::new(Severity::Error, "header.line_title", "A1 is missing")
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
                Diagnostic::new(Severity::Warning, "header.route_name", "C1 is empty")
                    .at_sheet(&sheet.name)
                    .at_cell("C1")
                    .at_row(1),
            );
        }
    } else {
        diags.push(
            Diagnostic::new(Severity::Warning, "header.route_name", "C1 is missing")
                .at_sheet(&sheet.name)
                .at_cell("C1")
                .at_row(1),
        );
    }

    if let Some(raw_validity) = sheet.text(2, 1, diags) {
        let trimmed = raw_validity.trim();
        if !trimmed.is_empty() {
            header.raw_validity = Some(raw_validity.clone());
            let parts: Vec<&str> = trimmed.split_whitespace().collect();
            if parts.len() == 5 && parts[0] == "Platí" && parts[1] == "od" && parts[3] == "do" {
                let from = Date::parse_sk(parts[2]);
                let to = Date::parse_sk(parts[4]);
                match (from, to) {
                    (Some(from), Some(to)) => {
                        header.validity = Some(DateRange { from, to });
                    }
                    _ => diags.push(
                        Diagnostic::new(
                            Severity::Error,
                            "date.invalid",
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
                        "header.validity",
                        format!("could not parse validity line: {trimmed:?}"),
                    )
                    .at_sheet(&sheet.name)
                    .at_cell("A2")
                    .at_row(2),
                );
            }
        } else {
            diags.push(
                Diagnostic::new(Severity::Error, "header.validity", "A2 is empty")
                    .at_sheet(&sheet.name)
                    .at_cell("A2")
                    .at_row(2),
            );
        }
    } else {
        diags.push(
            Diagnostic::new(Severity::Error, "header.validity", "A2 is missing")
                .at_sheet(&sheet.name)
                .at_cell("A2")
                .at_row(2),
        );
    }

    header
}

fn parse_line_title(text: &str) -> Option<(String, Option<String>)> {
    let rest = text.strip_prefix("Linka")?.trim_start();
    let rest = rest.strip_prefix("číslo")?.trim_start();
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
