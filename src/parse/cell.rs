use super::signs::SignVocabulary;
use crate::diagnostic::{Diagnostic, Severity, codes};
use crate::model::{ClockTime, TimeCell, TimeValue};

pub(crate) fn parse_time_cell(
    raw: &str,
    vocabulary: &SignVocabulary,
    diags: &mut Vec<Diagnostic>,
    sheet: &str,
    address: &str,
) -> TimeCell {
    let trimmed = raw.trim();
    let (prefix, last) = split_last_token(trimmed);

    if !looks_like_clock(last) && last != "|" && last != "~" {
        diags.push(cell_diagnostic(
            Severity::Warning,
            codes::TIME_UNPARSED,
            format!("trip cell value is not a time, '|' or '~': {trimmed:?}"),
            sheet,
            address,
        ));
        return TimeCell {
            raw: raw.to_owned(),
            signs: Vec::new(),
            value: TimeValue::Unparsed(raw.to_owned()),
        };
    }

    let signs = tokenize_signs(prefix, vocabulary, diags, sheet, address);
    let value = if last == "|" {
        TimeValue::PassedThrough
    } else if last == "~" {
        TimeValue::Rerouted
    } else {
        match ClockTime::parse(last) {
            Some(time) => TimeValue::Time(time),
            None => {
                diags.push(cell_diagnostic(
                    Severity::Error,
                    codes::TIME_INVALID_CLOCK,
                    format!("invalid clock time: {last:?}"),
                    sheet,
                    address,
                ));
                TimeValue::Unparsed(last.to_owned())
            }
        }
    };

    TimeCell {
        raw: raw.to_owned(),
        signs,
        value,
    }
}

pub(crate) fn parse_row4_signs(
    raw: &str,
    vocabulary: &SignVocabulary,
    diags: &mut Vec<Diagnostic>,
    sheet: &str,
    address: &str,
) -> Vec<String> {
    raw.split_whitespace()
        .map(|token| {
            if !vocabulary.contains(token) {
                diags.push(cell_diagnostic(
                    Severity::Warning,
                    codes::TRIP_SIGN_UNKNOWN,
                    format!("unknown trip sign token: {token:?}"),
                    sheet,
                    address,
                ));
            }
            token.to_owned()
        })
        .collect()
}

fn cell_diagnostic(
    severity: Severity,
    code: &str,
    message: String,
    sheet: &str,
    address: &str,
) -> Diagnostic {
    let mut diagnostic = Diagnostic::new(severity, code, message)
        .at_sheet(sheet)
        .at_cell(address);
    if let Ok(row) = address
        .chars()
        .skip_while(|ch| !ch.is_ascii_digit())
        .collect::<String>()
        .parse::<u32>()
    {
        diagnostic = diagnostic.at_row(row);
    }
    diagnostic
}

fn split_last_token(trimmed: &str) -> (&str, &str) {
    match trimmed
        .char_indices()
        .rev()
        .find(|(_, ch)| ch.is_whitespace())
    {
        Some((index, ch)) => {
            let prefix = trimmed[..index].trim_end();
            let last = trimmed[index + ch.len_utf8()..].trim_start();
            (prefix, last)
        }
        None => ("", trimmed),
    }
}

fn looks_like_clock(text: &str) -> bool {
    let Some((hour, minute)) = text.split_once(':') else {
        return false;
    };
    !hour.is_empty()
        && hour.len() <= 2
        && hour.bytes().all(|b| b.is_ascii_digit())
        && minute.len() == 2
        && minute.bytes().all(|b| b.is_ascii_digit())
}

fn tokenize_signs(
    prefix: &str,
    vocabulary: &SignVocabulary,
    diags: &mut Vec<Diagnostic>,
    sheet: &str,
    address: &str,
) -> Vec<String> {
    let keys = vocabulary.keys();

    let mut signs = Vec::new();
    let mut pos = 0;
    while pos < prefix.len() {
        let rest = &prefix[pos..];
        let Some(ch) = rest.chars().next() else {
            break;
        };
        if ch.is_whitespace() {
            pos += ch.len_utf8();
            continue;
        }
        if let Some(key) = keys.iter().find(|key| rest.starts_with(key.as_str())) {
            signs.push((*key).clone());
            pos += key.len();
            continue;
        }

        let start = pos;
        let mut end = pos;
        for (rel, c) in rest.char_indices() {
            if c.is_whitespace() {
                break;
            }
            if rel > 0 && keys.iter().any(|key| rest[rel..].starts_with(key.as_str())) {
                break;
            }
            end = pos + rel + c.len_utf8();
        }
        let chunk = &prefix[start..end];
        signs.push(chunk.to_owned());
        diags.push(cell_diagnostic(
            Severity::Warning,
            codes::TIME_SIGN_UNKNOWN,
            format!("unknown inline sign chunk: {chunk:?}"),
            sheet,
            address,
        ));
        pos = end;
    }
    signs
}

#[cfg(test)]
mod tests {
    use super::{parse_row4_signs, parse_time_cell};
    use crate::diagnostic::Severity;
    use crate::model::{ClockTime, TimeValue};
    use crate::parse::signs::SignVocabulary;

    fn vocab(keys: &[&str]) -> SignVocabulary {
        SignVocabulary::from_keys(keys.iter().map(|key| (*key).to_owned()))
    }

    #[test]
    fn parses_plain_clock_times() {
        let mut diags = Vec::new();
        let cell = parse_time_cell(
            "17:35",
            &SignVocabulary::default(),
            &mut diags,
            "Smer tam",
            "D5",
        );
        assert_eq!(cell.raw, "17:35");
        assert!(cell.signs.is_empty());
        assert_eq!(
            cell.value,
            TimeValue::Time(ClockTime {
                hour: 17,
                minute: 35
            })
        );
        assert!(diags.is_empty());
    }

    #[test]
    fn parses_attached_and_spaced_inline_signs() {
        let mut diags = Vec::new();
        let cell = parse_time_cell("m 4:33", &vocab(&["m"]), &mut diags, "S", "D5");
        assert_eq!(cell.signs, vec!["m"]);
        assert_eq!(
            cell.value,
            TimeValue::Time(ClockTime {
                hour: 4,
                minute: 33
            })
        );

        let cell = parse_time_cell("T( 14:20", &vocab(&["T", "("]), &mut diags, "S", "D5");
        assert_eq!(cell.signs, vec!["T", "("]);
        assert_eq!(
            cell.value,
            TimeValue::Time(ClockTime {
                hour: 14,
                minute: 20
            })
        );

        let cell = parse_time_cell("Mm 5:30", &vocab(&["M", "m"]), &mut diags, "S", "D5");
        assert_eq!(cell.signs, vec!["M", "m"]);

        let cell = parse_time_cell("§( 8:00", &vocab(&["§", "("]), &mut diags, "S", "D5");
        assert_eq!(cell.signs, vec!["§", "("]);

        assert!(diags.is_empty());
    }

    #[test]
    fn parses_markers_with_and_without_signs() {
        let mut diags = Vec::new();
        let cell = parse_time_cell("( |", &vocab(&["("]), &mut diags, "S", "D5");
        assert_eq!(cell.signs, vec!["("]);
        assert_eq!(cell.value, TimeValue::PassedThrough);

        let cell = parse_time_cell("M ~", &vocab(&["M"]), &mut diags, "S", "D5");
        assert_eq!(cell.signs, vec!["M"]);
        assert_eq!(cell.value, TimeValue::Rerouted);

        let cell = parse_time_cell("|", &SignVocabulary::default(), &mut diags, "S", "D5");
        assert!(cell.signs.is_empty());
        assert_eq!(cell.value, TimeValue::PassedThrough);

        let cell = parse_time_cell("~", &SignVocabulary::default(), &mut diags, "S", "D5");
        assert_eq!(cell.value, TimeValue::Rerouted);
        assert!(diags.is_empty());
    }

    #[test]
    fn numeric_sign_keys_do_not_swallow_clock_times() {
        let mut diags = Vec::new();
        let cell = parse_time_cell("10:05", &vocab(&["10"]), &mut diags, "S", "D5");
        assert!(cell.signs.is_empty());
        assert_eq!(
            cell.value,
            TimeValue::Time(ClockTime {
                hour: 10,
                minute: 5
            })
        );

        let cell = parse_time_cell("10 5:30", &vocab(&["10"]), &mut diags, "S", "D5");
        assert_eq!(cell.signs, vec!["10"]);
        assert_eq!(
            cell.value,
            TimeValue::Time(ClockTime {
                hour: 5,
                minute: 30
            })
        );
        assert!(diags.is_empty());
    }

    #[test]
    fn accepts_hours_over_24() {
        let mut diags = Vec::new();
        let cell = parse_time_cell("24:00", &SignVocabulary::default(), &mut diags, "S", "D5");
        assert_eq!(
            cell.value,
            TimeValue::Time(ClockTime {
                hour: 24,
                minute: 0
            })
        );
    }

    #[test]
    fn invalid_minute_is_an_unparsed_clock_time_error() {
        let mut diags = Vec::new();
        let cell = parse_time_cell("25:99", &SignVocabulary::default(), &mut diags, "S", "D5");
        assert_eq!(cell.value, TimeValue::Unparsed("25:99".to_owned()));
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "time.invalid_clock");
        assert_eq!(diags[0].severity, Severity::Error);
        assert_eq!(diags[0].cell.as_deref(), Some("D5"));
        assert_eq!(diags[0].row, Some(5));
    }

    #[test]
    fn unknown_sign_chunk_is_kept_and_warned_while_time_still_parses() {
        let mut diags = Vec::new();
        let cell = parse_time_cell(
            "foo 12:00",
            &SignVocabulary::default(),
            &mut diags,
            "S",
            "D5",
        );
        assert_eq!(cell.signs, vec!["foo"]);
        assert_eq!(
            cell.value,
            TimeValue::Time(ClockTime {
                hour: 12,
                minute: 0
            })
        );
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "time.sign_unknown");
        assert_eq!(diags[0].severity, Severity::Warning);
        assert_eq!(diags[0].row, Some(5));

        let mut diags = Vec::new();
        let cell = parse_time_cell("T( 14:20", &vocab(&["T"]), &mut diags, "S", "D5");
        assert_eq!(cell.signs, vec!["T", "("]);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "time.sign_unknown");
    }

    #[test]
    fn non_time_value_leaves_whole_cell_unparsed() {
        let mut diags = Vec::new();
        let cell = parse_time_cell("foo bar", &vocab(&["foo"]), &mut diags, "S", "D5");
        assert!(cell.signs.is_empty());
        assert_eq!(cell.value, TimeValue::Unparsed("foo bar".to_owned()));
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "time.unparsed");
        assert_eq!(diags[0].severity, Severity::Warning);
    }

    #[test]
    fn row4_signs_keep_unknown_tokens_and_warn() {
        let mut diags = Vec::new();
        let signs = parse_row4_signs("X 10 99", &vocab(&["X", "10"]), &mut diags, "S", "D4");
        assert_eq!(signs, vec!["X", "10", "99"]);
        assert_eq!(diags.len(), 1);
        assert_eq!(diags[0].code, "trip.sign_unknown");
        assert_eq!(diags[0].severity, Severity::Warning);

        let mut diags = Vec::new();
        let signs = parse_row4_signs("   ", &vocab(&["X"]), &mut diags, "S", "D4");
        assert!(signs.is_empty());
        assert!(diags.is_empty());
    }
}
