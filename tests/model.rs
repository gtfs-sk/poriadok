use poriadok_cis::model::{ClockTime, Date};

#[test]
fn parses_slovak_dates_with_two_and_four_digit_years() {
    assert_eq!(
        Date::parse_sk("24.12.26"),
        Some(Date {
            year: 2026,
            month: 12,
            day: 24
        })
    );
    assert_eq!(
        Date::parse_sk("13.12.2026"),
        Some(Date {
            year: 2026,
            month: 12,
            day: 13
        })
    );
    assert_eq!(
        Date::parse_sk("1.5.27"),
        Some(Date {
            year: 2027,
            month: 5,
            day: 1
        })
    );
}

#[test]
fn rejects_invalid_calendar_dates() {
    assert_eq!(Date::parse_sk("29.2.2025"), None);
    assert_eq!(Date::parse_sk("31.4.2026"), None);
    assert_eq!(Date::parse_sk("0.1.2026"), None);
    assert_eq!(Date::parse_sk("not a date"), None);
    assert_eq!(
        Date::parse_sk("29.2.2024"),
        Some(Date {
            year: 2024,
            month: 2,
            day: 29
        })
    );
}

#[test]
fn rejects_malformed_date_components() {
    for bad in [
        "+1.+2.2026",
        "1.1.+2",
        "0001.01.2026",
        "1.1.0026",
        "1.1.202",
        "1.1.20260",
        " 1 .1.2026",
        "1.1.2026.1",
    ] {
        assert_eq!(Date::parse_sk(bad), None, "expected {bad:?} to be rejected");
    }
    assert_eq!(
        Date::parse_sk("01.05.2026"),
        Some(Date {
            year: 2026,
            month: 5,
            day: 1
        })
    );
}

#[test]
fn formats_dates_as_iso_8601() {
    let date = Date {
        year: 2026,
        month: 1,
        day: 5,
    };
    assert_eq!(date.to_string(), "2026-01-05");
}

#[test]
fn formats_clock_times_including_hours_over_24() {
    let time = ClockTime {
        hour: 24,
        minute: 5,
    };
    assert_eq!(time.to_string(), "24:05");
    let time = ClockTime {
        hour: 7,
        minute: 30,
    };
    assert_eq!(time.to_string(), "07:30");
}

#[test]
fn date_and_clock_time_serde_round_trip_as_strings() {
    let date = Date {
        year: 2026,
        month: 12,
        day: 24,
    };
    let json = serde_json::to_string(&date).unwrap();
    assert_eq!(json, "\"2026-12-24\"");
    assert_eq!(serde_json::from_str::<Date>(&json).unwrap(), date);

    let time = ClockTime {
        hour: 24,
        minute: 5,
    };
    let json = serde_json::to_string(&time).unwrap();
    assert_eq!(json, "\"24:05\"");
    assert_eq!(serde_json::from_str::<ClockTime>(&json).unwrap(), time);
}
