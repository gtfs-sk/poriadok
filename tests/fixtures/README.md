# Test fixtures

These are real CIS CP timetable XLSX files downloaded from the public portal
`portal.cp.sk` on 2026-12-24, used as regression fixtures for the parser.

| File | Line | Source | Why included |
| --- | --- | --- | --- |
| `L709702_260604_114717.xlsx` | 709702 | <http://portal.cp.sk/Down.aspx?f=xls/L709702_260604_114717.xlsx> | Simple two-trip file with `Poznámky`, border signs (`CLO`), inline `(`/`)` and date rules |
| `L050111_261213_115958.xlsx` | 050111 | <http://portal.cp.sk/Down.aspx?f=xls/L050111_261213_115958.xlsx> | 32 trips, trip columns past `Z`, `km` aux columns and `TPZ`, `X`/numeric signs, `~` and `|` |
| `L105806_260413_114228.xlsx` | 105806 | <http://portal.cp.sk/Down.aspx?f=xls/L105806_260413_114228.xlsx> | No `Poznámky`; inline `(`, `)`, `A`, `AB`, `BC`, `C`, `§` forms |
| `L102968_260529_114167.xlsx` | 102968 | <http://portal.cp.sk/Down.aspx?f=xls/L102968_260529_114167.xlsx> | Inline attached `T(`, `T)` signs |
| `L050421_261213_116006.xlsx` | 050421 | <http://portal.cp.sk/Down.aspx?f=xls/L050421_261213_116006.xlsx> | No `Poznámky`, `TPZ`, inline `M`/`m`/`x` |
| `L404418_261213_116283.xlsx` | 404418 | <http://portal.cp.sk/Down.aspx?f=xls/L404418_261213_116283.xlsx> | Larger route with notes, `TPZ` and mixed signs |
| `L050429_261213_116014.xlsx` | 050429 | <http://portal.cp.sk/Down.aspx?f=xls/L050429_261213_116014.xlsx> | One-way route: only `Smer tam`, no `Poznámky` |
| `L010251_261213_116440.xlsx` | 010251 | <http://portal.cp.sk/Down.aspx?f=xls/L010251_261213_116440.xlsx> | One-way route: only `Smer späť`, with `Poznámky` |

These files contain official public timetable data published by CIS CP; they
are kept small and only for parser tests. Provenance URLs are documented here
so they can be refreshed or replaced.
