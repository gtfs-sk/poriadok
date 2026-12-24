pub(crate) const SHEET_FORWARD: &str = "Smer tam";
pub(crate) const SHEET_RETURN: &str = "Smer späť";
pub(crate) const SHEET_SIGNS: &str = "Vysvetlenie značiek";
pub(crate) const SHEET_NOTES: &str = "Poznámky";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SheetRole {
    Forward,
    Return,
    Signs,
    Notes,
}

pub(crate) fn classify(name: &str) -> Option<(SheetRole, bool)> {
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
