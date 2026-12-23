# AU tax rates data

Key ATO rates and thresholds, one JSON file per figure in `data/`. Each record carries its source page, retrieval time and a verbatim quote from that page. `snapshots/` holds the visible text of each source page, so every quote can be checked offline.

## Record fields

| Field | Meaning |
| --- | --- |
| `id` | File name without `.json` |
| `label` | What the figure is |
| `value` | Number, ISO date or a list of brackets for `tax_scale` |
| `unit` | `AUD`, `percent`, `cents_per_km`, `factor` (a plain multiplier such as an FBT gross-up rate), `date` or `tax_scale` |
| `period` | Any of `income_year` (like `2026-27`), `effective_from`, `effective_to`, `as_at` (ISO dates). Where the page gives no year, the start comes from the law and `notes` cite it; `as_at`, the retrieval date, is used only when neither gives one |
| `source_url` | Public ato.gov.au page |
| `retrieved_at` | When the snapshot the quote was checked against was taken |
| `quote` | Verbatim page text containing the value |
| `period_quote` | Optional verbatim text naming the year, when the value quote does not |
| `pattern` | Optional Rust `regex` pattern with 1 capture group that re-reads the value from the page text (unsupported Python `_sre` constructs such as lookarounds, backreferences and conditional groups are reported as validation findings) |
| `legislation` | Optional list of the provisions the `notes` cite: `title_id` and `provision` as the legislation corpus keys them, and `application`, the amending Act's words from the `notes`, where they give one |
| `notes` | Caveats, including anything not verified |

Income years must name consecutive calendar years, including century rollover such as `2099-00`. When both effective dates are present, the end cannot precede the start. Open-ended periods remain valid. The retrieval marker `as_at` does not set an effective-period boundary.

Numeric values must be finite and non-negative, with percentages between 0 and 100. Tax-scale bounds are whole dollar amounts, starting at zero and continuing without gaps or overlaps. Only the final bracket has no upper limit. A scale taxed from the first dollar, such as the foreign resident rates, is checked against the page wording '30c for each $1'. Base tax and marginal rates follow the same numeric checks before the validator checks the arithmetic.

## How the data was built

1. Firecrawl search found each ATO page (24 September 2026).
2. Firecrawl JSON extraction pulled each value and a supporting quote.
3. `python rates.py snapshot` saved each page's visible text through the local Camofox browser.
4. Every value, quote and pattern was checked against those snapshots. Where Firecrawl's extraction and the page text disagreed, the page text won and the record's `notes` say so.
5. On 15 October 2026, 30 more figures were added. The figure list in [au-accounting](https://github.com/darrentmorgan/au-accounting) (MIT) suggested which figures to look for; no values were taken from it. Each page was saved with `fetch_text`, the same browser call `snapshot` uses, and each value and quote was read from that snapshot. Pages already in `snapshots/` were saved again, and their records' `retrieved_at` updated.
6. On 4 November 2026, 15 more figures were added. The 2026-27 study and training loan repayment thresholds and rates come from a new snapshot, saved by `rates snapshot` run from a copy of the package holding only that page's record, so no other snapshot changed. The 2026-27 Medicare levy surcharge tier thresholds, rates and dependent child increase come from the 15 October snapshot, which still matched the live page.
7. Also on 4 November 2026, 5 employment termination payment figures for 2026-27 were added from new snapshots of the ATO's ETP page and its Schedule 11 ETP tax table, saved the same way: the life and death benefit ETP caps, the genuine redundancy tax-free base limit and amount for each complete year of service, and the whole-of-income cap.
8. Also on 4 November 2026, periods were corrected against the law, with the Acts and regulations cited in each record's `notes`. Eight figures whose page names no year had used the retrieval date and now start when the law set them: the Medicare levy rate, the low income tax offset maximum and income limit, the Division 293 tax rate, the 2 GST registration thresholds, and the small business CGT concession and income tax offset turnover limits. The full company tax rate now starts in 2001-02 and the base rate entity threshold in 2018-19, where both had taken 2021-22 from the table row they quote. The FBT rate and both FBT gross-up rates now start on 1 April 2017, where they had taken the first FBT year the page lists. The total super balance limit for carrying forward unused concessional cap now starts in 2019-20, the first year its $500,000 test applies; the page's 1 July 2018 is when unused amounts begin. The PAYG instalment entry thresholds keep the retrieval date: Division 45 in Schedule 1 to the Taxation Administration Act 1953 does not state them, and no start date was found. The instant asset write-off record now ends on 30 June 2026, and a record for the permanent limit from 1 July 2026 was added from a new snapshot of the ATO's legislation update, saved with the same browser call `rates snapshot` makes. The small business CGT turnover limit and the 2025-26 Medicare levy low-income thresholds gained notes on enacted later changes.
9. On 5 November 2026, the 2 Division 296 thresholds for 2026-27 were added from a new snapshot of the ATO's Division 296 page, saved the same way. The page, last updated 3 November 2026, gives each threshold in millions of dollars, and each record's pattern reads the amount with that unit. The amounts and year were also read in ss 296-30 and 296-35 of the Income Tax Assessment Act 1997, inserted by the Treasury Laws Amendment (Building a Stronger and Fairer Super System) Act 2026. (The calculators' `division-296` worksheet later began reading these thresholds; see item 11.)
10. Also on 5 November 2026, 24 records whose `notes` cite an in-force provision gained `legislation`. The citations come from those `notes`; no record gained a legal reading it did not already state. `legislation-provisions.json` lists each cited provision with its compilation, its one corpus row and the digest of the corpus file it was read from, because CI has no corpus; `examples/build_provision_list.rs` (ported from `tools/build_provision_list.py`) writes it from a local build retrieved on 4 August 2026. A compilation made after that date is not in the list, so a recent amendment can postdate it. `lito-income-limit` has no citation because its `notes` cite a repealed section.
11. On 13 November 2026, the 2 Division 296 rates were added from the 5 November snapshot of the ATO's Division 296 page, whose live text read that day (still last updated 3 November 2026) gives the same sentences: 15% of taxable superannuation earnings and a further 10% of the very large superannuation balance earnings component. Both rates were also read in s 5 of the Superannuation (Building a Stronger and Fairer Super System) Imposition Act 2026, which `legislation-provisions.json` now lists with Income Tax (Transitional Provisions) Act 1997 s 296-1, which applies ITAA 1997 s 296-15 from 2026-27. The calculators' `division-296` worksheet holds the 2 thresholds and 2 rates, which the root tests keep equal to these records.
12. On 18 December 2026, 8 CPI-indexed and statutory-indexed records were added from 5 new ATO snapshots (FBT record-keeping exemption for FBT year 2027, 2026-27 luxury car tax fuel-efficient and other thresholds, 2025-26 and 2026-27 CGT improvement thresholds, the 2026-27 PAYG instalments GDP adjustment factor, the 1 June 2026 study and training loan indexation rate, and the Commonwealth penalty unit from 1 July 2026), bringing the dataset to 83 records.

Snapshots store the page's `innerText` with non-breaking and other Unicode spaces turned into plain spaces. Quote checks collapse all whitespace, so table cells compare as plain text.

## Commands

The validator is a Rust command, `rates`. Build it with `cargo build --locked --release`, then run `target/release/rates` (or `cargo run --release --`) with a subcommand:

```
cargo test --locked           # schema, units, tax-scale arithmetic and brackets, quotes and patterns against snapshots
rates validate                # the same record checks, printed per record
rates snapshot                # refresh snapshots (needs the local nodriver browser in C:\Tools\nodriver-browser)
rates check [--out DIR]       # weekly check, writes au-tax-rates-check-YYYY-MM-DD.md
rates ato-tables              # compare figures with the tables the ATO's own calculators read
cargo run --example build_provision_list -- <corpus folder>  # rebuild legislation-provisions.json from a local corpus
```

`rates` reads `data/` and `snapshots/` from the package folder it was built from, as `rates.py` read them from beside itself. If that folder cannot be read, every command exits 2 once the command line is read, instead of finding no records; `--help` and usage errors behave as before. A copy of the binary run beside another package still reads the folder it was built from, so build it again in a moved or copied package.

`check` re-fetches every source page and reports a finding for a changed value, a page that is missing or unreadable, or a quote or pattern that no longer matches. An invalid pattern or a captured value that cannot be parsed is also a finding; the report retains it and continues checking the remaining records. A record whose `effective_to` has passed or falls within 14 days is a finding unless a record with the same label starts the next day. The report also lists pages whose body changed since the committed snapshot, which is where a new year's figure usually first appears. Where present, the ATO site menu and QC reference mark the comparison boundaries. Header or footer text outside those boundaries is ignored; navigation and contents lists inside them can still produce wording alerts. It exits 1 when there are findings.

These are review prompts: a successful check does not establish that a value and its period come from the same table. Check the year, row and column against the source before relying on a figure. Links in `notes` provide supplementary context; `check` fetches only each record's `source_url`.

`ato-tables` downloads `TC2TAXRTE` and `TC9GENTAC`, the rate tables the ATO's online calculators read from `https://onlineservices.ato.gov.au/cdn/static-data/codes-tables/`. It compares each record those tables also hold, using the row in force on the first day of the record's period: the resident tax scales, the Medicare levy rate and low-income thresholds, the FBT rate, the general SG rate and the Division 7A benchmark rate. The other records have no counterpart there and are listed by id. A different figure, a missing or doubled row, or an unreadable table is a finding, and the command exits 1 when there are findings. The tables are undocumented and can change shape without notice, so check a finding against the record's source page before changing a figure.

After a real change, update the record, run `rates snapshot`, then `rates validate` and the tests, and commit.

GitHub Actions runs `cargo fmt --check`, clippy, the tests and `rates validate` on Ubuntu and Windows for pull requests, and on macOS too for pushes to `main` (the `au-tax-rates-data` job in `.github/workflows/ci.yml`). These checks use committed snapshots and do not fetch live ATO pages or tables, or refresh the data.

## The Rust port

`rates` replaced `rates.py` at australian-accounting 24fcf24. It keeps the 4 subcommands, their options, output, exit codes and written files, including what Python did with malformed records: the same problems where `rates.py` reported one, and the same exception, by class and message, where it stopped. `src/rates_tests.rs` holds each of the 4 Python test files' tests; `tests/BEHAVIOURS.md` maps them. A differential harness ran both on 40,000 generated cases on each of Windows and Linux, comparing exit codes, stdout, stderr and every file left behind.

Where it differs:

- `validate` refuses a record whose `id` differs from its file name without `.json`, including copied records with duplicate IDs and records whose IDs have been swapped. The Python validator did not check that relationship.
- Help names the command `rates`, and the description lists `rates <command>` rather than `python rates.py <command>`.
- A run Python would stop with an uncaught exception prints only the traceback's header and its last line, the exception, and exits 1.
- Record `pattern` fields use Rust `regex` syntax (`regex = "=1.13.2"`), not CPython `_sre`. Unsupported Python-only constructs (lookarounds, backreferences, conditional groups, atomic groups and `\N{name}` escapes) and lone-surrogate patterns are rejected at compile time with `regex::Error` diagnostics rather than CPython `re.PatternError` wording; each failure is reported as a `value pattern could not be read: ...` validation finding without stopping the rest of the run.
- With `source_url`s of mixed types, both refuse to sort them with a `TypeError`, but the 2 types it names can differ. Python's own choice varies between runs with string hash randomisation.
- Python stops decoding deeply nested JSON where its C stack runs low. The port reproduces the depths measured for CPython 3.15 on Windows. On Linux, Python's limit moves with the size of the environment and the stack's address layout (64,414 to 65,216 levels measured with the default 8 MiB stack), and the port stops at a fixed 65,220, so a record nested about that deep can become a `RecursionError` in one and not the other, and the stack figure in the message (`used 8156 kB`) can differ. The depth can also differ on macOS or with another stack size.
- `ato-tables` connects with rustls and the operating system's certificate store. Network, TLS and HTTP failures still print `cannot read the ATO tables: ...` and exit 1, but their wording can differ from Python's `ssl` and `http.client`. A malformed UTF-16 or UTF-32 response reports the codec, byte position and reason.
- Command-line arguments that are not valid Unicode are read with replacement characters.
- The package folder is fixed when `rates` is built, so a moved or copied package needs a rebuild, where `rates.py` read the folder beside itself (see above). A folder that cannot be read is refused, where `rates.py` found no records.
- JSON with lone surrogates is decoded by standing each in for a code point from U+40000 to U+DFFFF or U+F0000 to U+10FFFF that the text does not use. Text that leaves too few of those 786,432 code points free (at least 3 MB) fails to decode, where Python reads it.
- A figure whose fixed-point form would run past 100,000,000 digits stops with `MemoryError` instead of being built. A tax-scale bound of 5,000 or more digits shown by `ato-tables` stops with the same integer digit-limit `ValueError` as Python, without first building the integer.
- If the browser exits but leaves a process holding its output open, the 180-second timeout still ends the page with `TimeoutExpired`, as Python does on Linux; Python on Windows waits for that process instead.
- When stdout cannot be written, both report `Exception ignored while flushing sys.stdout:` with the error and exit 120. For output larger than Python's stdout buffer, Python first prints a traceback for the `print` that failed; the port does not.

The instant asset write-off has 2 records. The first retains the source table's temporary $20,000 limit from 1 July 2023 and ends on 30 June 2026. The second, from the [ATO legislation update](https://www.ato.gov.au/about-ato/new-legislation/in-detail/businesses/20000-dollars-instant-asset-write-off), is the permanent limit from 1 July 2026 under the Treasury Laws Amendment (Tax Reform No. 2) Act 2026. For the full-cost deduction, each eligible depreciating asset must cost less than $20,000. Separate rules cover later additions to an asset's cost; other conditions and exclusions apply.

## The copy in Aus Accounting MCP

`apps/aus-accounting-mcp/aus_accounting_mcp/rate_records/` is a copy of `data/`, which the MCP server's `get_reviewed_rate` tool reads, because no published engine carries these records. After changing `data/`, copy it there too: `tests/test_rate_records_copy.py` at the repository root fails until the 2 folders hold the same records.

## Known gaps

- The car cost limit record uses an ATO newsroom item; next year's figure may be published at a different URL.
- Medicare levy low-income thresholds for 2026-27 were not on the ATO page when it was checked on 15 October 2026.
- The ATO foreign resident rates page lists tables up to 2025-26 only, so there is no 2026-27 foreign resident record.
- Figures quoted in words or millions (`$2 million`, `$50m`, `2.1` in a `($m)` column) have no `pattern`. For those records `check` reports a change only when the quote no longer matches.
