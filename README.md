# poriadok-cis

A typed Rust parser for Slovak **CIS CP** timetable XLSX workbooks published on
[`portal.cp.sk`](http://portal.cp.sk/).

The repository contains the parser library and its command-line interface. It
is intentionally scoped to parsing only: downloading files, stop matching and
GTFS generation live elsewhere.

## Workspace layout

```text
crates/
├── poriadok-cis/       # library crate (calamine, serde, thiserror)
│   ├── src/
│   │   ├── lib.rs          # public API + crate docs
│   │   ├── model.rs        # typed IR (serde)
│   │   ├── diagnostic.rs   # diagnostics + fatal ParseError
│   │   ├── grid.rs         # sparse calamine adapter + limits
│   │   ├── sheets.rs       # sheet-name classification
│   │   └── parse/          # header, signs, time cells, directions
│   └── tests/
│       ├── fixtures/       # real CIS CP XLSX samples + provenance README
│       ├── golden/         # committed JSON snapshots
│       ├── golden.rs       # snapshot + fixture invariant tests
│       ├── full_parse.rs
│       ├── parse_smoke.rs
│       ├── unexpected_types.rs
│       └── model.rs
└── poriadok-cis-cli/   # binary crate, binary name `poriadok-cis`
    ├── src/main.rs
    └── tests/cli.rs
```

The parser internals stay together in one library crate; the CLI is separate so
library consumers do not pull in `clap`.

## What it parses

A CIS CP XLSX workbook uses a fixed template:

| Sheet | Contents |
| --- | --- |
| `Smer tam` / `Smer späť` | Line header (`Linka číslo …`, validity `Platí od … do …`), trips (`Spoj N` headers in row 3), per-trip signs (row 4), stops (rows 5+), times and inline signs, optional `km` / `TPZ` auxiliary columns, footer lines |
| `Vysvetlenie značiek` | Sign key → free-text explanation; date/weekday rules are parsed into structured clauses when the wording matches known CIS CP forms |
| `Poznámky` (optional) | Free-text notes |

The parser returns a typed, serde-serialisable IR (`poriadok_cis::model`) that
preserves raw source strings next to parsed values:

- line header, variant and validity range
- directions, trips, stops, stop numbers/notes and facility signs
- stop calls: `Absent`, clock time, `PassedThrough` (`|`), `Rerouted` (`~`)
- inline signs and trip row-4 signs
- sign definitions with optional structured `SignRule` clauses
- auxiliary columns (`km`, `TPZ`, …), footer rows and notes
- diagnostics with `severity`, stable dotted `code`, `sheet`, `cell`, `row`
  and `message`

Unrecognised or malformed input is reported through diagnostics instead of
being silently guessed or dropped. Only an unreadable workbook (including a
workbook exceeding parser limits) or a workbook with no recognised direction
sheet is a fatal error.

## CLI

```sh
cargo run -p poriadok-cis-cli -- parse timetable.xlsx --pretty
cargo run -p poriadok-cis-cli -- parse timetable.xlsx --output timetable.json
```

Or install the binary:

```sh
cargo install --path crates/poriadok-cis-cli
poriadok-cis parse timetable.xlsx --pretty
```

- The timetable IR is written as JSON to stdout (or to `--output PATH`).
- Diagnostics are written to stderr as
  `SEVERITY CODE SHEET!CELL: message`, where `SEVERITY` is lowercase
  (`error`, `warning`, `info`) and the location part is omitted when neither
  sheet nor cell is known (`SEVERITY CODE: message`).
- Exit codes: `0` = no `error` diagnostics, `1` = error diagnostics, fatal
  `ParseError` or I/O failure, `2` = CLI usage error.

Example abridged output:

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

## Library

```rust
use poriadok_cis::parse;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bytes = std::fs::read("timetable.xlsx")?;
    let timetable = parse(&bytes)?;

    println!(
        "line {}: {} trips in forward direction",
        timetable.line.line_number.as_deref().unwrap_or("?"),
        timetable.directions[0].trips.len()
    );
    for diag in &timetable.diagnostics {
        eprintln!("{} {}: {}", diag.severity, diag.code, diag.message);
    }
    Ok(())
}
```

Public modules:

- `poriadok_cis::model` — IR types (`Timetable`, `Direction`, `Trip`, `StopRow`,
  `StopCall`, `TimeCell`, `SignDefinition`, `SignRule`, …)
- `poriadok_cis::diagnostic` — `Diagnostic`, `Severity`, `ParseError`
- `poriadok_cis::parse(bytes: &[u8]) -> Result<Timetable, ParseError>`

## Development

```sh
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Golden snapshots are refreshed deliberately after an intentional IR change:

```sh
UPDATE_GOLDEN=1 cargo test -p poriadok-cis --test golden
```

CI runs formatting, clippy and the full workspace test suite on pushes to
`main` and on pull requests.

## License and fixtures

Code is MIT-licensed (see [`LICENSE`](LICENSE)). The real CIS CP XLSX test
fixtures and their source URLs are documented in
[`crates/poriadok-cis/tests/fixtures/README.md`](crates/poriadok-cis/tests/fixtures/README.md).
