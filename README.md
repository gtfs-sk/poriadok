# poriadok

Rust workspace for Slovak public transport timetable tooling, starting with
**`poriadok-cis`** — a typed parser for CIS CP XLSX timetables published on
[`portal.cp.sk`](http://portal.cp.sk/).

## Status and roadmap

Stage 1 (this repository): a pure, deterministic parser crate + CLI.
`poriadok-cis` reads a CIS CP XLSX workbook and produces a typed JSON IR with
diagnostics. It does not download files, match stops, or generate GTFS.

Later stages (separate crates or projects) will build on this IR:

- crawler / discovery from `portal.cp.sk`
- stop matching against [`gtfs-sk/stops`](https://github.com/gtfs-sk/stops) (ISCP registry)
- GTFS generation (calendars, holidays, stop times)

## What it parses

A CIS CP XLSX workbook contains four template sheets:

| Sheet | Contents |
| --- | --- |
| `Smer tam` / `Smer späť` | Line header (`Linka číslo …`, validity `Platí od … do …`), trips (`Spoj N` headers in row 3), per-trip signs (row 4), stops (rows 5+), times and inline signs, optional `km` / `TPZ` auxiliary columns, footer lines |
| `Vysvetlenie značiek` | Sign key → free-text explanation, with structured date/weekday rules parsed when the description matches known CIS CP wording |
| `Poznámky` (optional) | Free-text notes |

The parser preserves raw source strings next to parsed values and reports
unexpected input as typed diagnostics (`severity`, `code`, `sheet`, `cell`,
`row`, `message`) instead of silently guessing or dropping data.

## CLI

```sh
cargo run -p poriadok-cis -- parse timetable.xlsx --pretty
cargo run -p poriadok-cis -- parse timetable.xlsx --output timetable.json
```

- The timetable IR is printed as JSON to stdout (or `--output`).
- Diagnostics are printed to stderr as `SEVERITY code SHEET!CELL: message`.
- Exit codes: `0` no `error` diagnostics, `1` error diagnostics or unreadable
  workbook, `2` CLI usage error.

## Library

```rust
let bytes = std::fs::read("timetable.xlsx")?;
let timetable = poriadok_cis::parse(&bytes)?;
for direction in &timetable.directions {
    println!("{}: {} trips, {} stops", direction.sheet_name, direction.trips.len(), direction.stops.len());
}
```

Public types live in `poriadok_cis::model`; `poriadok_cis::diagnostic` holds
`Diagnostic`, `Severity` and `ParseError`. Only unreadable workbooks and
workbooks without a recognised direction sheet are fatal errors.

## Layout

```text
crates/poriadok-cis/
├── src/
│   ├── model.rs          # typed IR (serde)
│   ├── diagnostic.rs     # diagnostics + fatal errors
│   ├── grid.rs           # calamine-based sparse sheet adapter
│   ├── parse/            # header, signs, time cells, directions
│   └── bin/poriadok-cis.rs
└── tests/
    ├── fixtures/         # real CIS CP XLSX samples + provenance README
    ├── golden/           # committed JSON snapshots
    ├── golden.rs
    ├── cli.rs
    ├── full_parse.rs
    ├── parse_smoke.rs
    └── model.rs
```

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

## License

MIT. Test fixture provenance is documented in
[`crates/poriadok-cis/tests/fixtures/README.md`](crates/poriadok-cis/tests/fixtures/README.md).
