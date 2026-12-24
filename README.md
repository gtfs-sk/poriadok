**poriadok-cis** is a Rust parser for Slovak CIS CP timetable XLSX files published on [portal.cp.sk](http://portal.cp.sk/). It takes a workbook and turns it into a typed, JSON-serialisable structure with raw source values and useful diagnostics.

Only the parser lives here — downloading files, matching stops and generating GTFS are not part of this repository.

### Quick start

```sh
cargo install --path .
poriadok-cis parse timetable.xlsx --pretty
```

Or run it straight from the repository:

```sh
cargo run -- parse timetable.xlsx --pretty
cargo run -- parse timetable.xlsx --output timetable.json
```

The timetable is printed as JSON to stdout (or written to `--output`). Diagnostics go to stderr as `SEVERITY CODE SHEET!CELL: message`, where severity is lowercase (`error`, `warning`, `info`) and the location is omitted when unknown.

Exit codes: `0` when there are no `error` diagnostics, `1` for error diagnostics / an unreadable workbook / I/O failure, `2` for CLI usage errors.

### How it works

```mermaid
flowchart LR
    XLSX["CIS CP XLSX"] --> GRID["grid<br/>sparse calamine reader<br/>known sheets only + limits"]
    GRID --> CLASS["sheets<br/>classify sheet names"]
    CLASS --> HEADER["header<br/>line number, variant, validity"]
    CLASS --> SIGNS["signs<br/>definitions + structured rules"]
    CLASS --> NOTES["notes<br/>Poznámky"]
    CLASS --> DIR["directions<br/>trips, stops, aux columns, footer"]
    SIGNS --> VOCAB["SignVocabulary"]
    VOCAB --> DIR
    DIR --> CELL["cell<br/>inline signs + time/marker"]
    HEADER --> IR["model::Timetable"]
    NOTES --> IR
    SIGNS --> IR
    DIR --> IR
    GRID -.-> DIAG["diagnostic::Diagnostic"]
    HEADER -.-> DIAG
    DIR -.-> DIAG
    CELL -.-> DIAG
    IR --> OUT["library API / JSON CLI"]
    DIAG --> OUT
```

The parser is deterministic and offline. It streams only recognised sheets with [calamine](https://github.com/tafia/calamine)'s sparse cell reader, keeps the original strings next to parsed values, and reports anything unexpected as a diagnostic instead of silently guessing or dropping it.

<details>
<summary>Data model</summary>

```mermaid
classDiagram
    class Timetable {
        line: LineHeader
        directions: Vec~Direction~
        signs: Vec~SignDefinition~
        notes: Option~Vec~NoteLine~~
        diagnostics: Vec~Diagnostic~
    }
    class LineHeader {
        raw_title, line_number, variant
        route_name, raw_validity, validity
    }
    class Direction {
        sheet_name, kind, subtitle
        stops, trips, aux_columns, trailing
    }
    class StopRow {
        row, stop_number, raw_stop, name
        signs, raw_note, note
    }
    class Trip {
        number, raw_header, column, signs, calls
    }
    class StopCall {
        Absent
        Present(TimeCell)
    }
    class TimeCell {
        raw, signs, value
    }
    class TimeValue {
        Time(ClockTime)
        PassedThrough
        Rerouted
        Unparsed(String)
    }
    class SignDefinition {
        row, key, description, rule
    }
    class SignRule {
        clauses
    }
    class AuxColumn {
        column, label, cells
    }
    class TrailingRow {
        row, cells
    }
    class NoteLine {
        row, column, raw
    }
    class Diagnostic {
        severity, code, message
        sheet, cell, row
    }
    Timetable *-- LineHeader
    Timetable *-- Direction
    Timetable *-- SignDefinition
    Timetable *-- NoteLine
    Timetable *-- Diagnostic
    Direction *-- StopRow
    Direction *-- Trip
    Direction *-- AuxColumn
    Direction *-- TrailingRow
    Trip *-- StopCall
    StopCall *-- TimeCell
    TimeCell *-- TimeValue
    SignDefinition *-- SignRule
```

</details>

### What it parses

A CIS CP workbook uses a fixed template:

| Sheet | Purpose |
| --- | --- |
| `Smer tam` / `Smer späť` | Forward and return directions: line header, trips, stops, times, signs |
| `Vysvetlenie značiek` | Sign key → explanation, including date and weekday rules |
| `Poznámky` (optional) | Free-text notes |

Direction sheets are anchored like this:

| Cell / row | Meaning |
| --- | --- |
| `A1` | `Linka číslo <number>` with optional `(variant)` suffix |
| `C1` | Route name |
| `A2` | `Platí od <date> do <date>` (Slovak `d.m.yy` / `d.m.yyyy` dates) |
| `C2` | Optional subtitle (e.g. `opačný smer`) |
| Row 3, from `D` | `Spoj <n>` trip headers; any other non-empty header (`km`, `TPZ`, …) becomes an auxiliary column |
| Row 4 | Per-trip sign tokens |
| Rows 5+ | Stop rows: `A` stop number (`Tč`), `B` `<name>[;<facility signs>]`, `C` optional `odjazd` / `príjazd`, trip cells in the trip columns |
| After stops | Footer rows (`Prepravu zabezpečuje: …`, `Dopravný prostriedok: …`) preserved as trailing rows |

Trip cells can be plain times, markers, inline signs or empty:

```text
17:35            plain departure/arrival time
24:05            hour may be >= 24
m 4:33           inline sign "m" + time
T( 14:20         attached inline signs "T" + "(" + time
10 5:30          numeric sign key "10" + time (10:05 is kept as a time)
( |              sign "(" + passes-through marker
M ~              sign "M" + rerouted marker
| / ~            passes-through / rerouted without signs
(absent)         the trip does not serve that stop row
```

Sign explanations are turned into structured rules when the wording matches known CIS CP forms:

```text
ide v pondelok                 → Weekday [Monday], Operates
ide v pracovných dňoch        → Weekday Mon–Fri, Operates
ide v nedeľu a štátom …       → Weekday Sunday + Holidays, Operates
ide od 23.12.26 do 7.1.27      → Date Range, Operates, Plain
ide tiež 28.12.26 29.12.26     → Date [Day, Day], Operates, Also
ide len 24.12.26               → Date [Day], Operates, Only
nejde 24.12.26 ide tiež 28.12.26 → two Date clauses
```

Free-text explanations (`spoj ide po inej trase`, facility descriptions, `spoj N Tč M: …`) stay as raw text with `rule: null`. Duplicate sign keys are normal in CIS CP (per-trip scoped notes); all definitions are kept and the first definition wins for tokenisation.

### Diagnostics

Issues are reported as diagnostics with a `severity`, a stable dotted `code`, a `message` and optional `sheet`, `cell`, `row`:

| Code | Severity | Trigger |
| --- | --- | --- |
| `sheet.missing` | Warning | Missing direction sheet or signs sheet |
| `sheet.unrecognized` | Info | Unknown sheet name in the workbook |
| `sheet.noncanonical` | Info | Known sheet matched only after trimming/case folding |
| `header.line_title` | Error | `A1` missing or not matching `Linka číslo …` |
| `header.route_name` | Warning | `C1` missing/empty |
| `header.validity` | Error | `A2` missing or not matching `Platí od … do …` |
| `date.invalid` | Error | Date shape matched but not a real calendar date |
| `header.mismatch` | Warning | Direction sheet header differs from the primary sheet |
| `layout.no_trips` | Warning | Row 3 has no `Spoj <n>` trip headers |
| `layout.stop_header` | Warning | `A3` is not `Tč` |
| `trip.duplicate_number` | Warning | Two trip columns share a trip number |
| `stop.missing_name` | Error | Stop cell has an empty name before `;` |
| `stop.note_unknown` | Warning | Column `C` is not `odjazd`/`príjazd` (kept as `Other`) |
| `cell.unexpected_type` | Warning | Non-text cell converted to text for a text field |
| `time.unparsed` | Warning | Trip cell value is not a time, `|` or `~` |
| `time.invalid_clock` | Error | Time matches `H:MM` but minute ≥ 60 |
| `time.sign_unknown` | Warning | Inline sign chunk matches no sign key (chunk kept) |
| `trip.sign_unknown` | Warning | Row-4 trip sign matches no sign key (token kept) |

Only unreadable/over-limit workbooks and workbooks without a recognised direction sheet are fatal `ParseError`s. Everything else is returned in `Timetable::diagnostics`.

Sheets are capped at 10 000 rows, 512 columns and 200 000 non-empty cells; a workbook over the limit fails with `ParseError::Xlsx` before large allocations can happen.

### Library

```rust
use poriadok_cis::parse;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = std::fs::read("timetable.xlsx")?;
    let timetable = parse(&bytes)?;

    for direction in &timetable.directions {
        println!(
            "{}: {} trips, {} stops",
            direction.sheet_name,
            direction.trips.len(),
            direction.stops.len()
        );
    }
    for diag in &timetable.diagnostics {
        eprintln!("{} {}: {}", diag.severity, diag.code, diag.message);
    }
    Ok(())
}
```

The public surface is `poriadok_cis::model` (the IR types), `poriadok_cis::diagnostic` (`Diagnostic`, `Severity`, `ParseError` and `codes`) and `poriadok_cis::parse`.

Want to see a summary of a file instead of raw JSON? There's an example for that:

```sh
cargo run --example inspect -- tests/fixtures/L709702_260604_114717.xlsx
```

<details>
<summary>Abridged JSON output</summary>

```json
{
  "line": {
    "raw_title": "Linka číslo 709702",
    "line_number": "709702",
    "variant": null,
    "route_name": "/000217 Plzeň-Praha-Poprad-Spišská Nová Ves-Levoča-Prešov-Vranov n.T.-Strážske-Michalovce-Humenné-Snina",
    "raw_validity": "Platí od 04.06.2026 do 31.08.2027",
    "validity": {
      "from": "2026-06-04",
      "to": "2027-08-31"
    }
  },
  "directions": [ ... ],
  "signs": [ ... ],
  "notes": [ ... ],
  "diagnostics": []
}
```

</details>

### Development

[rust](https://rust-lang.org) is required; the easiest way to get it is [rustup](https://rustup.rs).

```sh
cargo fmt --all
cargo clippy --all-targets -- -D warnings
cargo test
```

The tests cover unit-level parsing, synthetic edge cases, malformed input, resource limits, serde round-trips, CLI behaviour and golden JSON snapshots for six real CIS CP files.

<details>
<summary>Updating golden snapshots</summary>

Golden snapshots are refreshed deliberately after an intentional IR change:

```sh
UPDATE_GOLDEN=1 cargo test --test golden
```

</details>

### License

MIT (see [LICENSE](LICENSE)). Real CIS CP test fixtures and their source URLs are documented in [tests/fixtures/README.md](tests/fixtures/README.md).
