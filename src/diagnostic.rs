use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Stable dotted diagnostic codes emitted by the parser.
pub mod codes {
    pub const SHEET_MISSING: &str = "sheet.missing";
    pub const SHEET_UNRECOGNIZED: &str = "sheet.unrecognized";
    pub const SHEET_NONCANONICAL: &str = "sheet.noncanonical";
    pub const HEADER_LINE_TITLE: &str = "header.line_title";
    pub const HEADER_ROUTE_NAME: &str = "header.route_name";
    pub const HEADER_VALIDITY: &str = "header.validity";
    pub const DATE_INVALID: &str = "date.invalid";
    pub const HEADER_MISMATCH: &str = "header.mismatch";
    pub const LAYOUT_NO_TRIPS: &str = "layout.no_trips";
    pub const LAYOUT_STOP_HEADER: &str = "layout.stop_header";
    pub const TRIP_DUPLICATE_NUMBER: &str = "trip.duplicate_number";
    pub const STOP_MISSING_NAME: &str = "stop.missing_name";
    pub const STOP_NOTE_UNKNOWN: &str = "stop.note_unknown";
    pub const CELL_UNEXPECTED_TYPE: &str = "cell.unexpected_type";
    pub const TIME_UNPARSED: &str = "time.unparsed";
    pub const TIME_INVALID_CLOCK: &str = "time.invalid_clock";
    pub const TIME_SIGN_UNKNOWN: &str = "time.sign_unknown";
    pub const TRIP_SIGN_UNKNOWN: &str = "trip.sign_unknown";
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Error,
    Warning,
    Info,
}

impl std::fmt::Display for Severity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let text = match self {
            Severity::Error => "error",
            Severity::Warning => "warning",
            Severity::Info => "info",
        };
        f.write_str(text)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub severity: Severity,
    pub code: String,
    pub message: String,
    pub sheet: Option<String>,
    pub cell: Option<String>,
    pub row: Option<u32>,
}

impl Diagnostic {
    pub fn new(severity: Severity, code: &str, message: impl Into<String>) -> Self {
        Self {
            severity,
            code: code.to_owned(),
            message: message.into(),
            sheet: None,
            cell: None,
            row: None,
        }
    }

    pub fn at_sheet(mut self, sheet: &str) -> Self {
        self.sheet = Some(sheet.to_owned());
        self
    }

    pub fn at_cell(mut self, cell: &str) -> Self {
        self.cell = Some(cell.to_owned());
        self
    }

    pub fn at_row(mut self, row: u32) -> Self {
        self.row = Some(row);
        self
    }
}

#[derive(Debug, Error)]
pub enum ParseError {
    #[error("failed to read xlsx workbook: {0}")]
    Xlsx(String),
    #[error("workbook has no recognised direction sheets")]
    NoDirections,
}
