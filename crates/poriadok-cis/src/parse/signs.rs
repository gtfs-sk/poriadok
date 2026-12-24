use std::collections::HashSet;

use crate::diagnostic::{Diagnostic, Severity};
use crate::grid::SheetGrid;
use crate::model::{
    Date, DateEffect, DateModifier, DateSpec, RuleClause, SignDefinition, SignRule, Weekday,
};

pub(crate) fn parse_signs(sheet: &SheetGrid, diags: &mut Vec<Diagnostic>) -> Vec<SignDefinition> {
    let mut signs = Vec::new();
    let mut seen_keys = HashSet::new();
    let max_row = sheet.max_row();
    if max_row < 4 {
        return signs;
    }
    for row in 4..=max_row {
        let Some(key_raw) = sheet.text(row, 1, diags) else {
            continue;
        };
        let key = key_raw.trim();
        if key.is_empty() {
            continue;
        }
        let description = sheet
            .text(row, 2, diags)
            .map(|text| text.trim().to_owned())
            .unwrap_or_default();
        if !seen_keys.insert(key.to_owned()) {
            diags.push(
                Diagnostic::new(
                    Severity::Warning,
                    "sign.duplicate_key",
                    format!("duplicate sign key {key:?}; first definition wins for tokenisation"),
                )
                .at_sheet(&sheet.name)
                .at_cell(&format!("A{row}"))
                .at_row(row),
            );
        }
        let rule = parse_sign_rule(&description);
        signs.push(SignDefinition {
            row,
            key: key.to_owned(),
            description,
            rule,
        });
    }
    signs
}

#[allow(dead_code)]
pub(crate) fn sign_vocabulary(signs: &[SignDefinition]) -> Vec<String> {
    let mut keys: Vec<String> = signs
        .iter()
        .map(|sign| sign.key.clone())
        .filter(|key| !key.is_empty())
        .collect();
    keys.sort_by(|a, b| {
        b.chars()
            .count()
            .cmp(&a.chars().count())
            .then_with(|| a.cmp(b))
    });
    keys.dedup();
    keys
}

pub(crate) fn parse_sign_rule(text: &str) -> Option<SignRule> {
    let normalized = text.to_lowercase().replace(',', " ");
    let tokens: Vec<&str> = normalized.split_whitespace().collect();
    if tokens.is_empty() {
        return None;
    }
    let mut clauses = Vec::new();
    let mut pos = 0;
    while pos < tokens.len() {
        match tokens[pos] {
            "nejde" => {
                pos += 1;
                let dates = parse_date_specs(&tokens, &mut pos)?;
                clauses.push(RuleClause::Date {
                    effect: DateEffect::DoesNotOperate,
                    modifier: DateModifier::Plain,
                    dates,
                });
            }
            "ide" => {
                pos += 1;
                match tokens.get(pos).copied() {
                    Some("tiež") => {
                        pos += 1;
                        let dates = parse_date_specs(&tokens, &mut pos)?;
                        clauses.push(RuleClause::Date {
                            effect: DateEffect::Operates,
                            modifier: DateModifier::Also,
                            dates,
                        });
                    }
                    Some("len") => {
                        pos += 1;
                        let dates = parse_date_specs(&tokens, &mut pos)?;
                        clauses.push(RuleClause::Date {
                            effect: DateEffect::Operates,
                            modifier: DateModifier::Only,
                            dates,
                        });
                    }
                    Some("v" | "vo") => {
                        pos += 1;
                        clauses.extend(parse_weekday_clause(&tokens, &mut pos)?);
                    }
                    _ => {
                        let dates = parse_date_specs(&tokens, &mut pos)?;
                        clauses.push(RuleClause::Date {
                            effect: DateEffect::Operates,
                            modifier: DateModifier::Plain,
                            dates,
                        });
                    }
                }
            }
            _ => return None,
        }
    }
    if clauses.is_empty() {
        None
    } else {
        Some(SignRule { clauses })
    }
}

fn parse_date_specs(tokens: &[&str], pos: &mut usize) -> Option<Vec<DateSpec>> {
    let mut dates = Vec::new();
    while *pos < tokens.len() {
        let token = tokens[*pos];
        if token == "ide" || token == "nejde" {
            break;
        }
        if token == "od" {
            *pos += 1;
            let from = parse_date_token(tokens, pos)?;
            if tokens.get(*pos) != Some(&"do") {
                return None;
            }
            *pos += 1;
            let to = parse_date_token(tokens, pos)?;
            dates.push(DateSpec::Range { from, to });
        } else {
            let date = parse_date_token(tokens, pos)?;
            dates.push(DateSpec::Day(date));
        }
    }
    if dates.is_empty() { None } else { Some(dates) }
}

fn parse_date_token(tokens: &[&str], pos: &mut usize) -> Option<Date> {
    let token = *tokens.get(*pos)?;
    let date = Date::parse_sk(token)?;
    *pos += 1;
    Some(date)
}

fn parse_weekday_clause(tokens: &[&str], pos: &mut usize) -> Option<Vec<RuleClause>> {
    let token = *tokens.get(*pos)?;
    if token == "pracovných" {
        if tokens.get(*pos + 1) != Some(&"dňoch") {
            return None;
        }
        *pos += 2;
        return Some(vec![RuleClause::Weekday {
            effect: DateEffect::Operates,
            days: vec![
                Weekday::Monday,
                Weekday::Tuesday,
                Weekday::Wednesday,
                Weekday::Thursday,
                Weekday::Friday,
            ],
        }]);
    }
    let weekday = weekday_from(token)?;
    *pos += 1;
    let mut clauses = vec![RuleClause::Weekday {
        effect: DateEffect::Operates,
        days: vec![weekday],
    }];
    if tokens.get(*pos) == Some(&"a") {
        let next = *tokens.get(*pos + 1)?;
        if !next.starts_with("štát") {
            return None;
        }
        *pos += 2;
        while let Some(token) = tokens.get(*pos).copied() {
            if token == "uznané" || token == "sviatky" {
                *pos += 1;
            } else {
                break;
            }
        }
        clauses.push(RuleClause::Holidays {
            effect: DateEffect::Operates,
        });
    }
    Some(clauses)
}

fn weekday_from(token: &str) -> Option<Weekday> {
    match token {
        "pondelok" => Some(Weekday::Monday),
        "utorok" => Some(Weekday::Tuesday),
        "stredu" => Some(Weekday::Wednesday),
        "štvrtok" => Some(Weekday::Thursday),
        "piatok" => Some(Weekday::Friday),
        "sobotu" | "sobota" => Some(Weekday::Saturday),
        "nedeľu" | "nedeľa" => Some(Weekday::Sunday),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{parse_sign_rule, parse_signs, sign_vocabulary};
    use crate::diagnostic::Severity;
    use crate::grid::{Cell, CellKind, SheetGrid};
    use crate::model::{
        Date, DateEffect, DateModifier, DateSpec, RuleClause, SignRule, Weekday,
    };

    fn date(year: u16, month: u8, day: u8) -> Date {
        Date { year, month, day }
    }

    fn sheet(cells: &[(u32, u32, &str)]) -> SheetGrid {
        let mut map = BTreeMap::new();
        for (row, col, value) in cells {
            map.insert(
                (*row, *col),
                Cell {
                    address: format!("{}{}", col, row),
                    raw: (*value).to_owned(),
                    kind: CellKind::Text,
                },
            );
        }
        SheetGrid {
            name: "Vysvetlenie značiek".to_owned(),
            cells: map,
        }
    }

    #[test]
    fn static_description_has_no_rule() {
        assert_eq!(parse_sign_rule("možný prestup na vlak"), None);
    }

    #[test]
    fn parses_single_weekday_phrases() {
        assert_eq!(
            parse_sign_rule("ide v pondelok"),
            Some(SignRule {
                clauses: vec![RuleClause::Weekday {
                    effect: DateEffect::Operates,
                    days: vec![Weekday::Monday],
                }],
            })
        );
        assert_eq!(
            parse_sign_rule("ide vo štvrtok"),
            Some(SignRule {
                clauses: vec![RuleClause::Weekday {
                    effect: DateEffect::Operates,
                    days: vec![Weekday::Thursday],
                }],
            })
        );
    }

    #[test]
    fn parses_working_days_and_sunday_with_holidays() {
        assert_eq!(
            parse_sign_rule("ide v pracovných dňoch"),
            Some(SignRule {
                clauses: vec![RuleClause::Weekday {
                    effect: DateEffect::Operates,
                    days: vec![
                        Weekday::Monday,
                        Weekday::Tuesday,
                        Weekday::Wednesday,
                        Weekday::Thursday,
                        Weekday::Friday,
                    ],
                }],
            })
        );
        assert_eq!(
            parse_sign_rule("ide v nedeľu a štátom uznané sviatky"),
            Some(SignRule {
                clauses: vec![
                    RuleClause::Weekday {
                        effect: DateEffect::Operates,
                        days: vec![Weekday::Sunday],
                    },
                    RuleClause::Holidays {
                        effect: DateEffect::Operates,
                    },
                ],
            })
        );
    }

    #[test]
    fn parses_date_ranges_and_modifiers() {
        assert_eq!(
            parse_sign_rule("ide od 23.12.26 do 7.1.27"),
            Some(SignRule {
                clauses: vec![RuleClause::Date {
                    effect: DateEffect::Operates,
                    modifier: DateModifier::Plain,
                    dates: vec![DateSpec::Range {
                        from: date(2026, 12, 23),
                        to: date(2027, 1, 7),
                    }],
                }],
            })
        );
        assert_eq!(
            parse_sign_rule("ide len 24.12.26"),
            Some(SignRule {
                clauses: vec![RuleClause::Date {
                    effect: DateEffect::Operates,
                    modifier: DateModifier::Only,
                    dates: vec![DateSpec::Day(date(2026, 12, 24))],
                }],
            })
        );
        assert_eq!(
            parse_sign_rule("ide tiež 28.12.26 29.12.26"),
            Some(SignRule {
                clauses: vec![RuleClause::Date {
                    effect: DateEffect::Operates,
                    modifier: DateModifier::Also,
                    dates: vec![
                        DateSpec::Day(date(2026, 12, 28)),
                        DateSpec::Day(date(2026, 12, 29)),
                    ],
                }],
            })
        );
    }

    #[test]
    fn parses_multiple_date_clauses_and_lists() {
        assert_eq!(
            parse_sign_rule("nejde 24.12.26, 31.12.26"),
            Some(SignRule {
                clauses: vec![RuleClause::Date {
                    effect: DateEffect::DoesNotOperate,
                    modifier: DateModifier::Plain,
                    dates: vec![
                        DateSpec::Day(date(2026, 12, 24)),
                        DateSpec::Day(date(2026, 12, 31)),
                    ],
                }],
            })
        );
        assert_eq!(
            parse_sign_rule("nejde 24.12.26 ide tiež 28.12.26"),
            Some(SignRule {
                clauses: vec![
                    RuleClause::Date {
                        effect: DateEffect::DoesNotOperate,
                        modifier: DateModifier::Plain,
                        dates: vec![DateSpec::Day(date(2026, 12, 24))],
                    },
                    RuleClause::Date {
                        effect: DateEffect::Operates,
                        modifier: DateModifier::Also,
                        dates: vec![DateSpec::Day(date(2026, 12, 28))],
                    },
                ],
            })
        );
    }

    #[test]
    fn mixed_or_invalid_text_has_no_rule() {
        assert_eq!(parse_sign_rule("spoj ide po inej trase"), None);
        assert_eq!(parse_sign_rule("ide v pondelok a niečo iné"), None);
        assert_eq!(parse_sign_rule("ide 31.2.26"), None);
    }

    #[test]
    fn parses_sign_rows_and_warns_on_duplicates() {
        let grid = sheet(&[
            (3, 1, "title"),
            (4, 1, "1"),
            (4, 2, "ide v pondelok"),
            (5, 1, " 2 "),
            (5, 2, "možný prestup na vlak"),
            (6, 1, "1"),
            (6, 2, "ide v utorok"),
        ]);
        let mut diags = Vec::new();

        let signs = parse_signs(&grid, &mut diags);

        assert_eq!(signs.len(), 3);
        assert_eq!(signs[0].row, 4);
        assert_eq!(signs[0].key, "1");
        assert!(signs[0].rule.is_some());
        assert_eq!(signs[1].key, "2");
        assert_eq!(signs[1].description, "možný prestup na vlak");
        assert_eq!(signs[2].key, "1");
        assert_eq!(signs[2].description, "ide v utorok");
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "sign.duplicate_key");
        assert_eq!(diags[0].severity, Severity::Warning);
    }

    #[test]
    fn vocabulary_is_longest_first_then_lexicographic() {
        let grid = sheet(&[
            (4, 1, "("),
            (4, 2, "výstup"),
            (5, 1, "AB"),
            (5, 2, "zastávka"),
            (6, 1, "10"),
            (6, 2, "nejde"),
            (7, 1, "A"),
            (7, 2, "niečo"),
        ]);
        let mut diags = Vec::new();
        let signs = parse_signs(&grid, &mut diags);

        assert_eq!(
            sign_vocabulary(&signs),
            vec![
                "10".to_owned(),
                "AB".to_owned(),
                "(".to_owned(),
                "A".to_owned()
            ]
        );
    }
}
