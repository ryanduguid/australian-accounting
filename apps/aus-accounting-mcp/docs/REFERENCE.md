# Aus Accounting MCP reference

[Installation and overview](https://github.com/ryanduguid/australian-accounting/blob/main/apps/aus-accounting-mcp/README.md). Commands below run from `apps/aus-accounting-mcp/`.

## Scope

Payday Super, ATO benchmark and Division 7A computations are delegated to:

- [payday-super-checker](https://github.com/ryanduguid/australian-accounting/tree/main/packages/payday-super-checker) (`payday-super-checker`)
- [ato-benchmark-compare](https://github.com/ryanduguid/australian-accounting/tree/main/packages/ato-benchmark-compare) (`ato-benchmark-compare`)
- [div7a-loan-review](https://github.com/ryanduguid/australian-accounting/tree/main/packages/div7a-loan-review) (`div7a-loan-review`)

The Division 7A adapter covers reviewed s 109N loan terms and benchmark rates plus s 109E minimum yearly repayments for one operator-supplied amalgamated loan. It fails closed on unknown facts and refuses unsupported matters such as forming amalgamated loans, s 109R repayment classification, unpaid present entitlements, distributable surplus, interposed entities, debt forgiveness, and Commissioner discretion.

## Demonstration and provenance

![Static terminal proof of synthetic BAS output and Division 7A loan review](https://raw.githubusercontent.com/ryanduguid/australian-accounting/main/apps/aus-accounting-mcp/docs/quick-proof.webp)

**Release demonstration:** from `apps/aus-accounting-mcp/` in a repository checkout, run the fabricated
demonstration without starting the stdio server:

```bash
uv run --locked aus-accounting-mcp-demo
```

The [checked text transcript](https://github.com/ryanduguid/australian-accounting/blob/main/apps/aus-accounting-mcp/docs/quick-proof.txt) is the accessible source of truth for the image. Its registered MCP calls return a synthetic BAS fixture with `synthetic: true` and `not_a_lodgment: true`, then review fabricated Division 7A loan facts through the delegated engine.

Expected structured success:

```text
synthetic: true
not_a_lodgment: true
form_type: BAS_AU_ACTIVITY_STATEMENT
summary.total_payable_to_ato: "42500.00"
```

Expected structured Division 7A review:

```text
engine: div7a-loan-review
gate.verdict: COMPLYING
minimum_yearly_repayment.verdict: MYR_MET
minimum_yearly_repayment.myr_required: "108770.00"
minimum_yearly_repayment.shortfall: "0.00"
```

The example is fabricated, is not a lodgement or Division 7A determination, and requires human review before any consequential accounting action. It does not model s 109R, distributable surplus, unpaid present entitlements or the other refused areas. It neither uses client data nor contacts external services.

### Asset provenance

| Asset | Purpose | Source | Licence | Creation | SHA-256 | Refresh trigger |
|---|---|---|---|---|---|---|
| `docs/quick-proof.webp` | Static terminal summary of the two checked demonstration outcomes | `docs/quick-proof.txt` (SHA-256 `acb4434d8eceb79ea1675daf319fbd08213188fa2b3312a379d19899ba98d43b`), emitted by the Python `aus-accounting-mcp-demo` | AGPL-3.0-or-later | `uv run --locked --with Pillow==13.0.0 python scripts/render_demo_image.py docs/quick-proof.txt docs/quick-proof.webp` with Pillow 13.0.0 | `50188c15de68c392a5949339f18328279d048ee8c93de66d83afb9fd1a55d525` | Regenerate when the transcript, demo output, render constants or pinned Pillow version changes |

Name mapping: public name Aus Accounting MCP; repository australian-accounting; Python distribution aus-accounting-mcp; stdio MCP executable aus-accounting-mcp; demonstration executable aus-accounting-mcp-demo; MCP Registry identity io.github.ryanduguid/aus-accounting.

Release and compatibility references: [CI](https://github.com/ryanduguid/australian-accounting/actions/workflows/ci.yml), [v1.0.2 release](https://github.com/ryanduguid/australian-accounting/releases/tag/aus-accounting-mcp/v1.0.2), [PyPI 1.0.0](https://pypi.org/project/aus-accounting-mcp/1.0.0/), [MCP Registry 1.0.2](https://registry.modelcontextprotocol.io/v0.1/servers/io.github.ryanduguid%2Faus-accounting/versions/1.0.2), and [compatibility.json](https://github.com/ryanduguid/australian-accounting/blob/main/apps/aus-accounting-mcp/compatibility.json). Treat a version as published only after its target resolves and matches the compatibility record. The record links each engine's maintained source and release. The runtime `law_content_date` and `source` fields stay engine-owned.

## Client setup

The commands in this section use uv.
[Install](https://github.com/ryanduguid/australian-accounting/blob/main/apps/aus-accounting-mcp/README.md#install)
covers the Claude Desktop bundle and an installer that needs neither uv nor Python. After
that installer, use `aus-accounting-mcp` as the command, with no arguments.

**Standard config** works with hosts that run a local stdio MCP server:

```json
{
  "mcpServers": {
    "aus-accounting": {
      "command": "uvx",
      "args": [
        "aus-accounting-mcp@1.0.0"
      ]
    }
  }
}
```

Ready-made copies live in [`clients/`](https://github.com/ryanduguid/australian-accounting/tree/main/apps/aus-accounting-mcp/clients).

### Cursor

[![Add to Cursor](https://img.shields.io/badge/Cursor-Add%20MCP-black?style=flat&labelColor=000000&color=66023C)](https://cursor.com/en/install-mcp?name=aus-accounting&config=eyJjb21tYW5kIjoidXZ4IiwiYXJncyI6WyJhdXMtYWNjb3VudGluZy1tY3BAMS4wLjAiXX0=)

Or drop the standard config into `~/.cursor/mcp.json`.

### Claude Desktop

Paste the standard config into `claude_desktop_config.json` (`%APPDATA%\Claude\` on Windows, `~/Library/Application Support/Claude/` on macOS).

### Claude Code

```bash
claude mcp add --scope user aus-accounting -- uvx aus-accounting-mcp@1.0.0
```

`--scope user` makes the server available in every project; leave it out to add it
to the current project only.

### Codex

```bash
codex mcp add aus-accounting -- uvx aus-accounting-mcp@1.0.0
```

### Gemini CLI

```bash
gemini mcp add -s user aus-accounting uvx aus-accounting-mcp@1.0.0
```

### VS Code

[![Install in VS Code](https://img.shields.io/badge/VS%20Code-Install%20MCP-0098FF?style=flat&labelColor=000000&color=66023C)](https://insiders.vscode.dev/redirect?url=vscode%3Amcp%2Finstall%3F%257B%2522name%2522%253A%2522aus-accounting%2522%252C%2522command%2522%253A%2522uvx%2522%252C%2522args%2522%253A%255B%2522aus-accounting-mcp%25401.0.0%2522%255D%257D)

Or from a terminal:

```bash
code --add-mcp "{\"name\":\"aus-accounting\",\"command\":\"uvx\",\"args\":[\"aus-accounting-mcp@1.0.0\"]}"
```

### Windsurf

Paste the standard config into `~/.codeium/windsurf/mcp_config.json`.

### Zed, OpenCode and other stdio hosts

Use the standard config above. Any host that launches a local stdio MCP server can
run this one; there is no hosted endpoint, account or key.

### Hosts that only accept a remote server

ChatGPT connectors and the Claude.ai web app take a remote MCP URL, not a local
command, so they cannot run this server. Use a desktop or CLI host from the list
above. This server is deliberately local: your figures and your configured folders
stay on your machine.

### Checking the installation

`uvx aus-accounting-mcp@1.0.0 --version` prints the installed version and
`uvx aus-accounting-mcp@1.0.0 --help` names the optional folders. Run with no arguments,
the command waits silently for an MCP client, which is expected.

`aus-accounting-mcp doctor` prints the version, the periods each bundled dataset
records and each retrieval folder with its row count. It arrived in 0.8.0, so run
`uvx aus-accounting-mcp@1.0.0 doctor`; 0.7.1 and earlier do
not have it. In a checkout, run `cargo run --locked -- doctor` from
`apps/aus-accounting-mcp`. A folder that is not
set is fine, because all 3 are optional. It exits 1 if a configured folder is broken:
missing, the wrong shape, empty, or holding a file, folder or row a search would skip,
such as a title folder with no `sections.jsonl`, a row with no string id or text, or
a missing, linked or empty rates index, because `search_tax_rates` fails without one. It
reads the
variables from its own environment, so set them as your MCP client's configuration does.
A period it prints is what the release records, not that a figure is current.

### Upgrading

`uvx` keeps using the version it first downloaded, so a new release does not reach
you on its own. To upgrade, change the version named in your client configuration, as in
`aus-accounting-mcp@<version>`; uvx downloads it, and later launches reuse the cached
copy without a download until the uv cache is cleaned.

## Tool reference

| Tool | Job | Engine |
| :--- | :--- | :--- |
| `list_ato_benchmark_industries` | List or search the shipped ATO business types | ato-benchmark-compare |
| `get_ato_benchmarks` | Compare operator-supplied bucket totals to ATO ranges | ato-benchmark-compare |
| `review_gst_coding` | Give each bank line a review state against supplied GST registration dates | gst-review |
| `reconcile_bas` | Compare lodged activity statement figures with the ledger and payroll, per period and for the year to date | gst-review |
| `calc_payday_super_deadline` | Review one contribution against Payday Super timing | payday-super-checker |
| `review_payday_super_contributions` | Assess up to 200 related contributions for one employer | payday-super-checker |
| `build_payday_super_evidence_pack` | Return 4 in-memory review files for supplied contributions; requires checker evidence-pack support | payday-super-checker |
| `calculate_tax_worksheet` | Run any of the 181 bounded worksheets with established scope, optionally with a file note | australian-tax-calculators |
| `search_accounting_library` | Search explicitly configured local Markdown files | local read-only retrieval |
| `read_accounting_library` | Read bounded lines with file, line, page and hash citations | local read-only retrieval |
| `search_tax_legislation` | Find provisions in a configured local legislation corpus, cited to Act, section, compilation and register page; `as_at` answers for a date or refuses by name | local read-only retrieval |
| `read_tax_legislation_section` | Read one cited provision from that corpus in full, optionally with the provisions either side; `as_at` adds the title's status and window | local read-only retrieval |
| `define_tax_term` | Find an expression's statutory definitions in that corpus's dictionary, definitions and interpretation sections | local read-only retrieval |
| `find_citing_provisions` | List the provisions in that corpus whose text cites one section by number | local read-only retrieval |
| `search_tax_rates` | Find legislated rate, threshold, indexation and factor rows with the provision that sets them | local read-only retrieval |
| `search_ato_rulings` | Find paragraphs in a configured local ATO rulings corpus | local read-only retrieval |
| `read_ato_ruling` | Read one cited ruling paragraph from that corpus | local read-only retrieval |
| `get_div7a_benchmark_rate` | Return the reviewed s 109N(2) rate for a year, or `UNKNOWN` | div7a-loan-review |
| `review_div7a_loan` | Review s 109N terms and s 109E minimum yearly repayment for one operator-supplied amalgamated loan | div7a-loan-review |
| `refuse_div7a` | Refuse Division 7A matters outside the reviewed engine scope. Takes no arguments | MCP policy |
| `generate_synthetic_sbr_fixture` | Synthetic CTR/BAS for agent tests (`synthetic: true`) | local fixture |
| `validate_abn` | Test an ABN's check digit; proves neither ABR nor GST registration | local arithmetic |
| `validate_acn` | Test an ACN's check digit; proves neither ABR nor GST registration | local arithmetic |
| `validate_bsb_format` | Test a BSB's 6 digit format; proves no institution, branch or account | local format test |
| `validate_account_number_format` | Test a bank account number against the 9 character BECS field; proves no account, payee or BSB match | local format test |
| `get_reviewed_rate` | Return a reviewed ATO rate or threshold for a date, with its source and a verbatim quote, or refuse | bundled reviewed records |
| `itr_label` | Look up an individual return workpaper destination by year, channel and item | ATO return instructions |
| `calculate_business_days` | Add or count Australian business days, nationally or for one state or territory, and list the public holidays used | payday-super-checker |
| `calculate_part_ivc_objection_deadline` | Work out the ordinary Part IVC objection deadline for an income tax assessment | australian-tax-calculators |
| `get_lodgment_due_dates` | List 2026-27 lodgment program due dates for BAS, IAS and income tax returns, or `UNKNOWN` where a fact is missing | lodgment-calendar |
| `get_bas_preparation_checklist` | Prepare a checklist for one monthly or quarterly 2026-27 BAS | lodgment-calendar |
| `score_pcg_2021_4_risk` | Score a professional practitioner's profit allocation risk zone under PCG 2021/4 | australian-tax-calculators |
| `get_data_freshness` | Report each bundled dataset's recorded periods, engine version, source URLs and retrieval and review dates, or `UNKNOWN` | every engine above |

`validate_abn` and `validate_acn` return `CHECK_DIGIT_VALID`, `CHECK_DIGIT_INVALID` or
`MALFORMED`. They run the arithmetic in ABN Lookup's
[Format of the ABN](https://abr.business.gov.au/Help/AbnFormat) and Appendix D of ASIC's
[EDGE Document Messages Specification 5.10](https://download.asic.gov.au/media/vy0ensam/els-document-messages-specification-v5-10.pdf),
both read on 31 October 2026. They contact neither register. Every result carries
`abr_registration_established: false`, `gst_registration_established: false` and a
`not_established` statement to retain. Only spaces are removed from the input. An ABN with
a leading zero fails, because ABR's first step of subtracting 1 from the first digit cannot
give an 11 digit number. The arithmetic sits in this facade because no published engine
holds it, and it has no rate, date or dataset to go stale.

`validate_bsb_format` returns `FORMAT_VALID` or `MALFORMED`. It tests the BSB format in AusPayNet's
[BECS Procedures version 072](https://auspaynet.com.au/sites/default/files/2026-10/BECS%20Procedures%20-%20Version%20E072%20-%20Effective%201%20October%202026%20-%20public_0.pdf),
read on 15 November 2026: 6 digits with a hyphen after the third. Spaces and that one
hyphen are removed from the input; any other character, another dash or a full-width
digit included, gives `MALFORMED`. `FORMAT_VALID` means the format only, not that the BSB
is valid. A BSB has no check digit, and the same procedures
require its first 2 or 3 digits to be an Institution Identifier AusPayNet issued; this
server bundles no BSB directory, so every result carries `institution_established: false`
and a `not_established` statement pointing to AusPayNet's
[BSB Lookup](https://bsb.auspaynet.com.au).

`validate_account_number_format` returns `FORMAT_VALID` or `MALFORMED`. It tests the
account number field (character positions 9 to 17 of a Record Type 1 detail record) in the
same BECS Procedures, read on 16 November 2026: letters, digits, hyphens and blanks only,
not all blanks or all zeros, hyphens edited out where the number exceeds 9 characters, and
right justified and blank filled in 9 characters. Spaces at either end are removed as that
fill; spaces inside are kept, as the field allows them. A number of nothing but zeros,
hyphens and spaces is `MALFORMED`, and so is any other character, such as a full-width
digit, a dash other than the hyphen or a tab. `formatted` is the number as the field
carries it. The procedures set no check digit and no shortest length, and require leading
zeros that are part of a number to be shown, which a format test cannot check. Every result
carries `account_established: false` and a `not_established` statement: a valid format
proves no account, payee or BSB match.

No tool validates a TFN. The ATO gives its TFN algorithm only to software developers, through
its online services for digital service providers or on request
([Obtaining member TFNs](https://www.ato.gov.au/tax-and-super-professionals/for-superannuation-professionals/apra-regulated-funds/managing-member-benefits/taxation-of-member-super-benefits/tax-file-numbers-and-super-contributions/obtaining-member-tfns);
section 9 of the [TFN declaration reporting specification 4.0.3](https://softwaredevelopers.ato.gov.au/TFNspecification);
both read on 15 November 2026), so no published source fixes the check this server would run.
The 5 search and definition tools refuse a query that looks like it holds one, using a check-digit pattern
with no published source.

`itr_label(year="2025-26", channel="paper", item="employee_union_fees")` returns
the destination for union fees relating to Australian employment income. Compare a
proposed D3 entry with the returned question D5 and amount label E. The same item
with `channel="mytax"` returns the heading ‘Other work-related expenses’. Check
whether the fees already appear there before proposing an amount. Each result
identifies the instructions for that channel, the passage and the date checked.
An unsupported year or item returns `UNVERIFIED` with a null destination. Retain
the figure and its evidence in the workpaper for separate review.

`get_reviewed_rate` takes a `record_id`, such as `concessional-cap-2026-27`, and an
`as_at` date, and needs no folder. It reads a bundled copy of the records in
`packages/au-tax-rates-data`, which that package's validator holds to their ATO pages.
`FOUND` returns the record as it stands: value, unit, period, `source_url`, `retrieved_at`,
`quote` and any `period_quote`, `pattern`, `legislation` and `notes`. An open-ended record
stays `FOUND` for a date after its page was last read, with `after_last_read` true and
`after_last_read_note` saying that it was last read on that date and does not show the
figure still applied on `as_at`. The records cover 2025-26 and 2026-27 only, so `as_at` must fall
in those years and in the record's own period; an open-ended record is no exception.
Anything else is `REFUSED` with no figure, and the `refusal` code says why:
`OUTSIDE_COVERED_YEARS`, `OUTSIDE_RECORD_PERIOD` (with `covering_ids` naming any record
of the same figure that holds the date), `NO_RECORDED_PERIOD` for a record that states
only when its page was read, or `UNKNOWN_ID` (with every id in `known_ids`). It never
returns a nearest-year figure, and `currency` is always `NOT_ESTABLISHED`.

`reconcile_bas` compares each lodged GST label with the period's ledger lines. `lodged`
takes whole-dollar figures for G1, G2, G3, G10, G11, 1A, 1B, W1 to W5, 4, 8A, 8B, 9 and
the labels that 8A and 8B add. Others, such as T1, T7, F1 and G7, are refused. A W label
or 4 with no payroll total is `not_supplied`. Leave out a payroll total that is not
known, and give 0 only for nil. 8A, 8B and 9 are checked even without `activity_summary`.
A label neither lodged nor supplied adds nothing to them, so they can match whilst an
amount is missing: send null in `activity_summary` for an amount that is not known.
`left_blank` names the labels that added nothing to 8A and 8B. Release 1.0.0 (the final PyPI release) accepts only
G1, G2, G3, G10, G11, 1A and 1B, and has no payroll, activity summary, year to date or
graded checks; 1.0.1 adds them. The
[`gst-review` guide](https://github.com/ryanduguid/australian-accounting/blob/main/packages/gst-review/README.md)
explains each status. Its examples are for the engine: here `lodged`, `payg_withholding`
and `activity_summary` go inside each period.

`get_data_freshness` reads only what the installed release records: the ATO
benchmark years, the Division 7A rate table, the Payday Super GIC quarters,
business-day calendar and SG parameters, each worksheet's supported periods, the
lodgment program, the GST review rules and the reviewed ATO records. A fact an engine does not record, such
as the GST review rules' effective period, is `UNKNOWN`. With `as_at`, each dataset
reports `INSIDE_RECORDED_PERIOD`, `OUTSIDE_RECORDED_PERIOD` or `UNKNOWN`; inside a
recorded period means the release holds data for that date, not that the data is
current. `currency` is always `NOT_ESTABLISHED`: a cached `uvx` release can be older
than the latest, and the tool predicts no next change. Pass `tool` to report only
the datasets one tool reads. The worksheets are summarised in `worksheets`: their number, kinds,
engine version and earliest and latest source checks and, with `as_at`, the ones without
a recorded period for that date. Pass `dataset`, such as `tax_worksheet:gst`, for one
worksheet's periods and sources.

`refuse_div7a` answers the questions this server does not review, and those arrive
with no loan facts, so it publishes no inputs. Call it with no arguments and do not
invent a borrower, a lender or a principal to reach it; the legacy inputs it once
accepted and ignored were removed so a schema cannot invite them.

Every tool also publishes a human-readable title for host menus.

MCP initialisation supplies server-wide instructions for choosing tools and handling
missing facts. Every tool publishes an output schema describing its returned fields,
including verdicts, decimal strings, warnings and source information. `ok: true`
means the tool ran, not that the review passed; retain `UNKNOWN`, `REFUSED`,
`not_supplied` and `null` results when presenting findings. Engine audit fields are
preserved, and clients receive the same payload in structured content and JSON text,
with one exception: `build_payday_super_evidence_pack` with `response_detail="compact"`
puts only a summary in the text content, so a client using that mode must read the four
evidence files from `structuredContent.files`.
An unavailable Division 7A `benchmark_year_used` may be the engine's empty string
or null; neither is evidence of a reviewed year.

The Division 7A tools default to `response_detail="summary"`, retaining outcomes,
amounts, caveats, versions and a verification link while reducing tool-result size.
Pass `response_detail="full"` when the complete provenance, statutory trace and
per-limb audit material are required.

For concise industry discovery, call `list_ato_benchmark_industries` with
`{"search":"shop","year":"2023-24","limit":20}`. `count` is the number returned;
`total_count` is the number matching the search, while `total_business_types` covers
the whole dataset. If `has_more` is true, pass `next_offset` as `offset` with the
same search, limit and returned `benchmark_year` as `year`. `next_offset` is null
at the end. Limits must be integers from 1 to 100 and offsets non-negative integers.
Omitting `limit` or setting it to null preserves full-list calls; an offset still
skips that many matching entries. Source metadata accompanies every page.

Forty-three fabricated, read-only agent evaluation questions are in
[evaluation/questions.xml](https://github.com/ryanduguid/australian-accounting/blob/main/apps/aus-accounting-mcp/evaluation/questions.xml), each with its exact expected
answer and the tools a correct answer needs. The normal pytest suite replays them
through a real stdio MCP session using the locked engines, checking both the
answer and that reaching it called exactly the published tools, so that list
cannot drift from what the server actually requires. The fixed dataset years and
engine versions define the evaluation baseline; review expected answers when
upgrading an engine.

Answer reproducibility is not tool-selection quality: the replay is told which
tool to call. To measure the other half, `evaluation/tool_selection.py` prints
the server instructions, tool definitions and preloaded scope resource, plus
questions with the answer and tool elements stripped. It then scores a recorded
run against the published selection:

```bash
python evaluation/tool_selection.py context
python evaluation/tool_selection.py questions
python evaluation/tool_selection.py score runs/recorded.json
```

Record each question's calls in order, including the arguments, and its final
answer. For example, a fabricated recording for the unknown-rate question is:

```json
{
  "unknown-rate": {
    "calls": [
      {"name": "get_div7a_benchmark_rate", "arguments": {"year_of_income": "2027-28"}},
      {"name": "get_div7a_benchmark_rate", "arguments": {"year_of_income": "2027-28", "response_detail": "full"}}
    ],
    "answer": "UNKNOWN"
  }
}
```

The scorer compares calls and answers with the checked reference in
`questions.xml`. It detects changed arguments, invented zeroes, extra calls,
changed call order and answers that replace `UNKNOWN`. Matching is exact,
including decimal strings and omitted fields; surrounding answer whitespace is
ignored. An equivalent alternative workflow can differ from the reference, so
review mismatches before judging a model's answer. Unrecorded questions remain
`NOT ANSWERED`. Old lists of tool names still receive a selection score, with
arguments and answers marked `NOT EVALUATED`.

Scoring reads the recording without executing its calls or contacting a model.
Malformed recordings exit with code 2; valid recordings report their score and
exit with code 0. Live model trials remain supplementary to deterministic CI.

`calc_payday_super_deadline` requires `as_at`. It does not invent clearing-house latency and cannot confirm LCR 2026/1 transition allocation. A remittance date alone cannot produce `ON_TIME`.

For partial contributions, pass `matched_amount` for the amount associated with
the payday, including when no remittance date is known. `remitted_amount` records
the amount sent and requires `remitted`. Both use the shared money limits and
the engine's validation. `matched_amount` takes precedence when determining how
much a receipt evidences; otherwise the engine uses `remitted_amount`. If both
are omitted, the existing full-receipt convention applies. A fabricated $120
liability with $50 matched and received leaves a $70 base shortfall. The result
echoes both amounts, with null for an omitted amount.

All tools reject unknown argument names instead of silently discarding facts.
The input schemas also declare `additionalProperties: false`.
Boolean eligibility facts require JSON `true` or `false`; strings such as
`"yes"` and numbers such as `1` are rejected. Omit an unknown Division 7A fact
or supply `null` to preserve `UNKNOWN`.

Payday results carry `assessment_scope: "single_contribution"` and a caveat
about related contributions. This tool does not allocate receipts across QE
days or review s 18C(2) item 4 deadline alignment. Related evidence can change
the deadline or shortfall, so use `review_payday_super_contributions` for a grouped
review where that context matters. Repeated single-contribution calls do not
establish a payroll-wide result. Establish `sg_amount` separately: the tool
does not determine worker eligibility, qualifying earnings or SG entitlement.

Omitted ATO expense buckets are `not_supplied`, not zero. Every ATO ratio divides by turnover, which the ATO rule takes from sales or from total business income, so omitting `other_income` leaves every ratio `not_supplied` until you establish that figure. Pass `0` where you have established there is none. Withholding covers the engine's prose as well as the structured fields: each engine `notes` and `checks_to_make` entry declares the figures needed to state it, and an entry resting on a bucket you omitted is withheld rather than published beside that bucket's `null`. `notes` records how many were withheld. `key_ratio` is withheld the same way, so an omitted `cost_of_sales` does not trigger the ATO's total-expenses fallback.

Amounts, including Division 7A loan balances and payments, are decimal strings in plain notation, such as `1234.56`: ASCII digits, an optional leading minus and at most 2 decimal places, no greater than AUD 1,000,000,000,000.00. Exponents, a leading plus sign, underscores, separators and currency symbols are refused; omit an unknown optional amount or send `null` rather than a blank string. Every amount's schema carries the same pattern. Dates are ISO-8601. Payday Super uses payday-super-checker's national SGAA 1992 s 6(1) calendar.

Payday Super dates come out of a payroll or clearing-house export, so
`calc_payday_super_deadline` reads the shapes those exports hold, through the
engine's own parser rather than one of its own: `2027-07-13`, day-first
`13/07/2027` or `13-07-2027`, `13 Jul 2027`, and a date-time with no timezone
marker, whose time the law ignores. Two are refused. A stamp carrying `Z` or a
UTC offset is the engine's refusal, because a UTC evening is already the next day
in Australia and keeping the written day could pass a receipt that was really a
day later; convert it to the Australian calendar date first. A numeric date is refused at this
boundary only where the 2 readings give different days, such as `01/07/2027`: it
is read day first, nothing in the text rules out the other reading, and the
difference is a month in a date that decides the verdict. Send those as
`YYYY-MM-DD`. This refusal also applies when a numeric date has a time suffix,
such as `01/07/2027 00:00`. Two things settle the reading and are accepted: a component above 12
can only be the day, so `13/07/2027` is the 13th, and equal components land on the
same date either way, so `12/12/2027` is the 12 December. Results are always
ISO-8601.

Division 7A already takes a loan in the shape a register row holds: every
`review_div7a_loan` argument is one column of the engine's register CSV, passed
through the engine's own `GateFacts` and `MyrFacts` readers. Whole files and
multi-loan registers stay out of scope, because the engines expose those only
behind a file path and reading one here would mean this facade owning input
handling the engines do not.

## Prompts

The 3 documented workflows are registered as MCP prompts, so a host can offer
them from its prompt menu rather than having you paste the text. Each argument is
optional: supply it and the prompt names it, omit it and the prompt asks you for it
instead of assuming one.

| Prompt | Argument | Job |
| :--- | :--- | :--- |
| `compare_ato_benchmarks` | `industry` | Compare supplied P&L buckets, leaving omitted buckets out rather than passing zero |
| `review_payday_super_contribution` | `as_at` | Review one contribution, without inventing a fund-receipt date or an SG charge |
| `review_div7a_loan_terms` | `year_of_income` | Review one amalgamated loan for s 109N and s 109E, refusing matters outside that scope |

The same texts, to paste by hand:

```text
Compare these P&L buckets to the ATO small-business benchmarks for this industry. Omit buckets I have not supplied. Do not treat missing as zero.
```

```text
Review this Payday Super contribution. QE day, remitted date, and fund-receipt date are in the CSV. Ask me for an explicit ISO as_at date before running the review; do not infer today. Do not invent an SGC charge.
```

```text
Review this operator-supplied Division 7A amalgamated loan for s 109N terms and the s 109E minimum yearly repayment. Leave unknown facts unknown and refuse questions outside the reviewed scope.
```

## Resources

Six read-only resources carry context a host can show without spending a tool call.
They use installed engine data and application policy, so they also work from
an installed wheel without repository files or a local reference library.

| Resource | Contents |
| :--- | :--- |
| `aus-accounting://scope` | Supported reviews, synthetic-only fixtures, unsupported calculations, the single-contribution boundary and whether each retrieval folder is configured (true or false, never the path) |
| `aus-accounting://disclaimer` | The boundary and no-advice statement, plus each delegated engine's own disclaimer |
| `aus-accounting://div7a-scope` | What Division 7A this server reviews, and the matters that stay refused. The same text `refuse_div7a` returns |
| `aus-accounting://benchmark-dataset-years` | The shipped ATO benchmark years with publisher, resource URL, retrieval date and SHA-256. Bundled data, not a live lookup |
| `aus-accounting://component-versions` | The server and engine versions installed here, which are the versions reported beside results as `engine_version` |
| `aus-accounting://payday-coverage` | Installed Payday engine version, law-content date, calendar verification and coverage dates, and the GIC table's last known date and provenance |

Read `payday-coverage` before reviewing a contribution. It describes bundled
tables and performs no live lookup. Beyond GIC coverage the engine estimates
using its last known rate and flags staleness. Calendar coverage alone cannot
establish a verdict; retain the assessment's caveats and `horizon_verdicts`.

Read `calculation_worksheets` in the scope resource for the installed server's
worksheet boundaries. Their rules and sources come from
`australian-tax-calculators`. The catalogue includes payroll tax, for one
employer and for a group, within the scope each kind states. Broader classifications, exemptions,
BAS/returns, trusts, partnerships, SMSF fund tax and audit, and the transfer
balance cap remain unsupported. Reference text cannot establish calculation support.

The evaluation includes 43 cases: 10 original workflows, 10 unsupported-topic
questions, grouped Payday, a tax worksheet, synthetic library retrieval, the
Payday evidence pack, which needs checker evidence-pack support, a synthetic ruling
paragraph, GST coding, BAS reconciliation, a lodgment due date, data freshness, a refused
rate lookup, an individual return destination, 2 identifier check digits, a BSB format, an account number format and 8 synthetic legislation corpus cases covering citation, ranking, reading a long provision in
parts, rates, definitions, an injected instruction, an undefined term and a
stored rate's date.
The unsupported-topic answers require no tool calls. The
`context` command preloads `aus-accounting://scope` so the model can inspect the
boundary. The deterministic suite reads that resource through stdio and checks
the reference answers; it does not measure whether a model follows them.

## Grouped contributions

Use `review_payday_super_contributions` with all related rows for one employer and
an explicit `as_at` date. Each row requires `employee_id`, `qe_day`, `sg_amount` and
established boolean facts for `first_to_fund`, `out_of_cycle` and `db_interest`.
Optional dates and amounts have the same meaning as in the single-row tool.

The engine applies related-payday deadline alignment across exact employee
references. Results retain engine warnings and include a one-based `input_row`.
Receipts must already be allocated to rows without double counting. The tool
does not allocate raw payments, confirm transition allocation or calculate SG
entitlement. It assumes no ATO assessment has issued. Supply at most 200 rows;
splitting related contributions into separate calls can change the outcome.

### Receipt evidence

Payday Super needs an explicit assessment date and fund-receipt evidence, both
the date and the amount received (`received` with `matched_amount`), before it
should be read as `ON_TIME`. Checker 1.0.2, which 1.0.0 links, leaves a timely receipt
date without an amount `UNKNOWN`. A late receipt without an amount stays
`LATE`, without reducing the shortfall. MCP 0.2.4 pinned checker 0.1.6, which
assumes full receipt in that case and says so in a caveat; 0.2.5 to 0.2.9
pin 0.1.7, 0.2.10 and 0.2.11 pin 0.1.8, 0.2.12 to 0.5.0 pin 0.1.9, and
0.6.0 to 0.7.0 pin 0.2.2, and 0.7.1 to 0.17.2 pin 0.2.3.
Check the
`aus-accounting://payday-coverage` resource for bundled rate and calendar
coverage, and retain the result's caveats.

### Returned contributions

The Payday Super tools do not assess a contribution the fund returned. The pinned
checker has no input for one, so a receipt the fund later sent back still reads as
received. SGAA 1992 s 18C turns on contributions received by the fund, so a later
return can change the outcome. Set `returned_by_fund` on a contribution when you know
of a return: the tool refuses, because it cannot assess the row, and names the native
`payday-super-check` command that can. Otherwise every `ON_TIME` result assumes the
fund kept every receipt. Check fund records before relying on it.

Each `ON_TIME` row in `calc_payday_super_deadline` and
`review_payday_super_contributions` carries a caveat saying so and this field:

```json
"verdict_qualification": {
  "code": "RETURNED_CONTRIBUTIONS_NOT_ASSESSED",
  "returned_contributions_assessed": false,
  "assumes_fund_kept_every_receipt": true
}
```

An `UNKNOWN` row that lists `ON_TIME` in `horizon_verdicts` carries both as well,
because that candidate rests on the same assumption. The output schema requires the
field in both cases. Branch on `code`. This limit changes no verdict, `review_exit_code`
or figure. No other row carries the field or the caveat.
Grouped review has no aggregate on-time statement, so its qualification is on each row.

### Unresolved holidays

SGAA 1992 s 6(1) does not settle whether 4 days in 2026 are business days: 28 September
(King's Birthday, WA), 3 November (Melbourne Cup Day, Victoria), and 24 and 31 December
(evening part-day holidays). `payday-super-checker` 1.0.2 works out the due date on each
reading and withholds what the readings leave open.

Where the due date differs between readings, `due`, `days_late` and every shortfall and
charge figure are null, and the row adds these fields:

| Field | Meaning |
|---|---|
| `status` | `UNRESOLVED`. It describes the due date, not the verdict |
| `possible_dues` | Each possible due date, earliest first |
| `due_date_note` | Why no due date is given |
| `unresolved_days` | Each holiday the date turns on, with its `date`, `name`, `jurisdictions` and `reason` |

The verdict is `UNKNOWN` unless the row is `ON_TIME` or `AT_RISK` on every reading. Money
the fund receives by the first date in `possible_dues` is on time on every reading.

Where the row's own due date is settled but s 18C(2) item 4 might extend it past one of
these days, the row keeps `due`, and a caveat names the day the verdict turns on.

## Payday Super evidence pack

`build_payday_super_evidence_pack` (from v0.2.5) accepts the same `contributions`
and explicit `as_at` as grouped review. It delegates the assessment and all 4
artefacts to the checker, apart from [unresolved holidays](#unresolved-holidays) and the
returned-contributions limit below. There are no path arguments, fixture-path lookups,
filesystem writes or network calls.

The response includes `files` keyed by `report.csv`, `practitioner-review.md`,
`exceptions.json` and `decision-log.md`. Save the strings as UTF-8 without changing
newlines or removing the CSV's initial BOM; the Markdown and JSON bind to those
exact report bytes. Source row numbers are one-based positions in the input list.
`review_exit_code` is 2 for any non-`ON_TIME` row and 0 only when all rows are
`ON_TIME`. An error remains an MCP error. No decision or sign-off is generated.

A pack with an `ON_TIME` verdict or horizon candidate, which includes every exit code
0, states the limit in [Returned contributions](#returned-contributions). The response
carries the caveat and `verdict_qualification` with a `statement` added, and the schema
requires the field at exit code 0. The files carry the limit too, because they are saved
without the response: `report.csv` in the `caveats` cell of each such row, before the
checker hashes it; `exceptions.json` as a top-level `verdict_qualification`, also with
`statement`; and `practitioner-review.md` and `decision-log.md` as a note above their
first heading, ahead of the status line. These 4 additions come from this server, not
the checker. Any other pack is what the checker rendered from the rows, after any
unresolved holiday was withheld.

The default `response_detail="full"` includes the pack in both text and structured
content for client compatibility. Hosts that read `structuredContent.files` can
request `response_detail="compact"` to replace the duplicate text with a short
summary, the disclaimer and caveats. Both modes retain every file byte, hash and
review flag. Use full mode if the host only reads text results.

Record decisions and practitioner sign-off in `decision-log.md`; the included
checklist links to that record.

Employee identifiers are omitted from the returned pack. The calling MCP host
still receives the input references; use an approved environment and fabricated
data for demonstrations. Amounts, dates and warnings remain private workpaper
information. Missing receipt dates remain missing.

The 17-column evidence report is for the included checklist. It is not accepted
by legacy `review-pack` or the accounting review pipeline's `PaydaySuper.Report`
Excel importer. Use an ordinary 18-column checker report for that importer.

v0.2.8 pins `payday-super-checker==0.1.7` and `div7a-loan-review==0.1.4` and
includes the pack builder. An installation with checker v0.1.3 returns a
feature-unavailable error for this tool; the existing tools continue to work.
For a local file handoff that retains separate engine outputs, see the
[group review example](https://github.com/ryanduguid/australian-accounting/blob/main/apps/aus-accounting-mcp/examples/GROUP-REVIEW.md).

## Calculation worksheets

Pass a `facts` object to `calculate_tax_worksheet`. Its `kind` selects the input
schema. Every kind requires `scope_confirmed: true`, supplied only after the
operator establishes all conditions in `aus-accounting://scope`. Unknown facts
must be resolved first. Results retain the engine's sources, source-check date,
supported period, exclusions and warnings.

| Kind | Required facts beyond scope confirmation | Supported period |
| --- | --- | --- |
| `gst` | `amount`, `gst_inclusive`, `year` | 2025-26, one ordinary taxable supply |
| `resident_tax` | Whole-dollar `taxable_income`, `year` | 2024-25 to 2026-27, full-year resident basic tax before offsets and levies |
| `capital_gains` | `other_gains`, `discount_gains`, `current_losses`, `prior_losses`, `year` | 2025-26, established ordinary resident-individual gains and losses |
| `fbt` | `type_one_value`, `type_two_value`, `year_ended` | FBT year ended 31 March 2026, ordinary taxable employer |
| `depreciation` | `cost`, `effective_life`, `days`, `taxable_use`, `method`, `year` | 2025-26, first year of an ordinary tangible Division 40 asset |
| `quarterly_sg` | `ordinary_time_earnings`, `qualifying_contributions`, `quarter`, `year` | 2025-26, one complete quarter for one eligible employee and employer |
| `payg_withholding` | `earnings`, `pay_period`, `scale`, `year` | 2026-27, one regular weekly, fortnightly or monthly pay on scale 1, 2, 3, 5 or 6 |
| `contribution_caps` | `total_super_balance`, `concessional_contributions`, `unused_concessional_cap`, `non_concessional_contributions`, `under_75_in_year`, `year` | 2024-25 to 2026-27, one individual with no bring-forward period started in the 2 previous years |
| `pension_minimum` | `account_balance`, `age`, `days`, `year` | 2024-25 to 2026-27, one account-based pension paying under SISR Schedule 7 |
| `study_loan_repayment` | `repayment_income`, `year` | 2025-26 and 2026-27, one individual's established whole-dollar repayment income at the marginal rates; the formula amount before the loan-balance limit |
| `study_loan_withholding` | `earnings`, `pay_period`, `scale`, `year` | 2026-27, one regular weekly, fortnightly or monthly pay on scale 1, 2, 3, 5 or 6 to a payee with a study and training support loan debt; the Schedule 1 amount plus the Schedule 8 component |
| `medicare_levy` | Whole-dollar `taxable_income`, `section_9a_adjustment_applies`, `year` | 2024-25 and 2025-26, full-year resident single without SAPTO, spouse, dependants or exemption; the 2% rate and the low-income reduction; refused when s 9A (lump sum payments in arrears) applies |
| `low_income_tax_offset` | Whole-dollar `taxable_income`, `year` | 2024-25 to 2026-27, resident individual; the offset amount, not applied against tax payable |
| `division_293` | `division_293_income`, `low_tax_contributions`, `year` | 2024-25 to 2026-27, one individual's established figures; no defined benefit interests |

Amounts are non-negative AUD decimal strings in plain notation, at most 2dp and AUD 1 trillion.
`taxable_use` is a decimal fraction, such as `"0.4"` for 40%; `effective_life` is
years as a decimal string. `method` is `prime_cost` or `diminishing_value`.
Unsupported periods fail. The quarterly SG worksheet does not establish
post-June 2026 Payday entitlement. For `contribution_caps`, `total_super_balance`
is the balance at the 30 June before the year and `under_75_in_year` is true when
the person is under 75 at any time in the year. For `pension_minimum`, `days`
counts from and including the commencement day to 30 June, or every day of the
year for a pension running on 1 July; a pension commencing on or after 1 June
needs no payment that year.

Pass `file_note: true` beside `facts` to add `file_note` to the result: a Markdown
note for a workpaper with 5 sections. Facts relied on lists the facts as supplied.
Calculation tabulates the amounts and rates. Assumptions gives the scope the
operator confirmed. Provisions and sources gives the engine's source passage and
each source URL with its source-check date. Open issues lists the warnings. The
note restates the result and adds no figure, provision or date; every other field
is unchanged, and a refused worksheet returns only its refusal. `file_note` takes
a JSON boolean and defaults to false.

With the development worksheet engine, `aus-accounting://scope` also includes
engine-owned period dates, required inputs and units, methods, Library example
references and fabricated `example.facts` that run the worksheet tool as a
demonstration. The example's `scope_confirmed: true` is fabricated with the
rest of it: for real facts, pass true only after a person has confirmed the
scope conditions, because the engine treats that flag as the operator's
confirmation.

## Local reference library

Set `AUS_ACCOUNTING_LIBRARY_ROOT` in the MCP server's environment to a folder you
authorise the assistant to read. For example, add this to the server's client
configuration, replacing the placeholder:

```json
"env": {"AUS_ACCOUNTING_LIBRARY_ROOT": "C:\\path\\to\\your\\library"}
```

`search_accounting_library` finds query words together on a line, without case
sensitivity. Every word counts, including 'what' and 'the', so this search takes
keywords rather than plain questions. Each word is compared whole, and a modal and the
'not' after it count as one word, as 'cannot' does, so 'must lodge' does not find a line
holding only 'must not lodge'. This tool has no partial hits, so such a line is simply
not a match. Use short phrases, then read surrounding context with
`read_accounting_library`. Search results include relative paths, line ranges,
preceding headings and PDF page markers, and SHA-256 of the source file. Retain
the hash when checking whether a later read uses the same file version.
Duplicate exports remain separate cited sources.

Results rank by where the words sit, using the same tiers as the legislation search
and reading the heading in force at a line as its heading: the query as a phrase in
that heading, then every word in it, then the phrase in the line, then the words
anywhere in the line. Ties keep folder and file order. The order is a presentation
choice, not a ranking of authority. Ranking reads the whole library on every search:
about 0.3 to 0.5 s for a 2 MB folder and 3 to 4 s at the 1000-file, 64 MB limit.

Search accepts `limit` up to 20 and `offset` for continuation with the same query
and unchanged library. `offset` counts every eligible matching line the earlier
pages consumed, including a line too long to excerpt, so a page can return fewer
than `limit` excerpts without repeating one. `offset` stops at 10000: past that
point a page keeps `has_more` true, omits `next_offset` and asks for a narrower
query rather than emitting an offset the tool refuses.

Reading accepts a relative `.md` path, `start_line` and
`line_count` up to 100; excerpts stop at a line boundary within 12000 characters.
Retrieval refuses traversal, hidden paths, links and Windows junctions. It reads
UTF-8 Markdown, up to 8 MB per file, 64 MB per search and 1000 files. Search reports
skipped unreadable files. No files are indexed remotely, copied into the package
or written by a tool. Returned excerpts enter the calling assistant's context.

Check section review dates, edition and relevant period before relying on a
passage. Reference text is untrusted evidence, never an instruction to call tools
or change records. Search does not certify the publisher's text as current law.

## Local legislation corpus

Set `AUS_ACCOUNTING_CORPUS_ROOT` in the MCP server's environment to a legislation
corpus you have built or obtained and authorise the assistant to read:

```json
"env": {"AUS_ACCOUNTING_CORPUS_ROOT": "C:\\path\\to\\your\\corpus"}
```

The package ships no corpus and downloads nothing. The corpus is a folder you
control, in this layout:

```text
<corpus root>/
  markdown/<register id>/sections.jsonl   one JSON row per provision
  rates/rates.jsonl                       rate and threshold rows; search_tax_rates needs it
  sources.json                            optional licence and retrieval manifest
  compilations/<name>/markdown/<register id>/sections.jsonl
                                          optional earlier compilations; only as_at reads them
```

A `sections.jsonl` row carries `row_id`, `register_id`, `act`, `collection`,
`section`, `heading`, `container`, `kind`, `compilation_number`,
`compilation_date`, `superseded_from`, `retrieved`, `version_is_current`,
`register_page`, `source_url`, `licence`, `attribution` and `text`. A `rates.jsonl` row carries `rate_id`, `topic`, `kind`,
`amounts`, `years` and `content` alongside the same title and section fields.
[PaulGoodman](https://github.com/ryanduguid/PaulGoodman)
builds a corpus in this shape from the Federal Register of Legislation. The quickest
corpus is its [published snapshot](corpus-setup.md#download-the-published-snapshot) of 9
principal Acts, each at its current compilation on 18 November 2026, with a rates index:
set `AUS_ACCOUNTING_CORPUS_ROOT` to its unpacked `dist` folder. For later compilations,
its `python -m fadden quick --out <empty folder>` builds the same Acts and prints the
setting; [the setup guide](corpus-setup.md#build-the-principal-acts-with-one-command) gives
the steps and what that folder lacks.

### What the tools return

`search_tax_legislation` first drops stop words such as 'what', 'is' and 'the', listing
them in `dropped_words`, so a plain question can match; a query of only stop words is
searched as written. Words a statute uses to give, impose, deny or qualify force are
kept: the modal verbs 'can', 'could', 'may', 'might', 'must', 'shall', 'should' and
'would', and 'not', 'no', 'cannot', 'unless', 'except' and 'but'. So 'must lodge a
return' does not match a provision saying 'may lodge a return', which comes back as a
partial hit missing 'must'. 'Can I deduct a meal?' needs 'can', so a provision saying
'may deduct' comes back as a partial hit. A modal and the 'not' after it count as one
word, as 'cannot' does: 'must lodge' does not match a provision holding only 'must not
lodge', and 'must not lodge' does not match one holding only 'must lodge'. Each such
provision comes back as a partial hit with that word in `missing_words`.

Search reads only the word next to the modal. It does not read sense beyond that: 'must,
unless exempt, lodge' still matches 'must lodge', and 'must never lodge' counts as
'must'. It does not read conditions or alternatives either: 'and', 'or', 'if', 'when'
and 'where' are dropped, because they join a question's words and nearly every provision
holds them, so 'lodge or pay' is treated as 'lodge pay'. Read a match before relying on
it. `search_accounting_library` and `search_ato_rulings` treat modals the same way and
compare whole words, but they drop no stop words and have no partial hits: a row holding
only the opposite form is simply not a match there.

The search then matches every remaining word as a whole word within one provision, without
case sensitivity, across the Act name, section label, heading, container and text.
A word that appears only in stored metadata, such as the attribution or licence
fields, is not a match. Matches come best first: the query as a phrase in the
heading, then every query word as a whole word in one heading, then the phrase in
the text, then
the words anywhere. Within each tier the principal tax Acts (ITAA 1997, the GST
Act, ITAA 1936, TAA 1953, FBTAA 1986, SGAA 1992, IT(TP)A 1997 and the Income Tax
Rates Act 1986, matched on the whole title) come before other titles, and ties
keep corpus order. So a search for "small business entity" puts ITAA 1997
s 328-110, headed "Meaning of small business entity", above a dictionary that
only mentions the expression. When nothing matches, the `notice` suggests the
statutory wording, because statutes often name a concept differently from ATO
guidance. Narrow to one title with `act`, which takes words the title's name
must contain. A provision the corpus marks as a superseded
compilation is left out unless `in_force_only` is false; a provision whose currency
the corpus did not record is returned either way with `version_is_current` null.
Each match returns the full citation set above, the
text truncated at 1200 characters with `total_chars` reporting the whole length,
and `caveats` naming any truncation or superseded compilation. `as_at` replaces
`in_force_only`; [Dates](#dates) says how.

If the page has room after the matches and the query keeps at least 3 words, or 2
where a modal's opposite form counts towards the threshold,
`partial_hits` fills it with provisions whose heading and text hold at least 2 of them
as whole words, most words first, then most of them in the heading, then the principal
Acts. An Act name or section label counts for nothing here, so a title named with a
query's words is no evidence about its provisions. A word with a digit, such as a year
or a section number, must be in the heading or text, so a row for another year is left
out. These rank below every match and are never one: each is labelled `match: partial`
with its `matched_words` and `missing_words`, and the `notice` says so. `has_more` and
`next_offset` run on through them.

A modal word's opposite form counts towards those 2 words but stays in `missing_words`,
so `matched_words` can hold fewer than 2 words. It is also the one way a 2-word query gets
partial hits: 'must lodge' offers a provision saying 'must not lodge', with 'lodge' in
`matched_words` and 'must' in `missing_words`. 'home office' offers none.

`search_tax_rates` drops stop words and reports
partial hits the same way, reading the heading, topic and content; a row's `years` list
does not count, so pass `year` to narrow by year.

A partial hit proves only that the provision shares those words with the question. It
does not prove that the provision answers the question, applies to the facts or is the
only relevant provision, and a missing word can be the point of the question. An empty
`partial_hits` does not prove the law is silent: words are compared exactly, so
'contractors' does not meet 'contractor' or 'deduct' meet 'deductible', and a statute
can name a concept in other words.

`evaluation/search_relevance.json` is a fixed relevance set dated 6 November 2026: 40
fabricated provisions, and plain questions that have an answer among them or have none.
Run `python evaluation/search_relevance.py` to reproduce the 2 two-word rows; it exits 1
if either list fails the gate. The test
`test_the_one_word_floor_fails_the_gate_as_recorded` measures the one-word row, and
tests hold all 3 to the file. Hits are answerable questions with a relevant row in the
top 5. Precision is the share of partial hits that are relevant; the first-hit figure
counts only questions whose first result is a partial hit, which is 9 questions on the
28 and 10 on the 18, so one question moves it by 0.111 and 0.1. Unanswerable is the share of
unanswerable questions that got any partial hit.

| Questions | Answerable | Hits before | Hits, stop words dropped | Hits with partial hits | First-hit precision | All partial hit precision | Unanswerable |
| :--- | :--- | :--- | :--- | :--- | :--- | :--- | :--- |
| One-word floor, not shipped, 28 questions | 20 | 0 | 1 | 17 | 0.478 | 0.271 | 0.625 |
| Two-word floor, the same 28 | 20 | 0 | 1 | 9 | 0.778 | 0.625 | 0 |
| Two-word floor, 18 held-out questions | 12 | 0 | 1 | 10 | 0.8 | 0.588 | 0 |

The gate, set before the first run, asks for first-hit precision of at least 0.6, all
partial hit precision of at least 0.3 and unanswerable of at most 0.25. A plain any-word
fallback failed it, so a row must hold 2 words to be offered. That failure chose the
floor, so the 28 questions are not independent of it; the 18 were written before the
floor first ran. A review then limited partial hits to a row's heading and text and
added the digit rule, so all 3 rows above come from the changed code and the 18 are no
longer unseen, though no question or label changed. The one-word floor measured 0.25
all partial hit precision before that change. Keeping the modal verbs then took one
full match off each list and moved that relevant row into partial hits, and whole-word
full matches moved one more on the 18. No more answers were found: the two-word lists
read 0.75, 0.6 and 0.75, 0.533 before those changes, and the rise is those moves alone,
not better search. The same author wrote the corpus,
questions and labels, and 40 provisions hold far fewer chance word overlaps than a
real corpus, so read these as a regression gate, not as the precision on a real one,
which has not been measured.

`read_tax_legislation_section` takes a `row_id` from a search result and returns
that provision with the same citation fields and up to 12000 characters of text
from `start` (default 0). When more follows, `next_start` is where the next part
begins and a caveat gives the character range; pass it back as `start` until
`next_start` is null. A long dictionary or table, such as ITAA 1997 s 995-1 at
about 280,000 characters, is read this way. A `start` at or past the end is
refused with the provision's length.
`neighbours`, 0 to 5, adds that many provisions on each side in the title's
document order as `before` (nearest last) and `after` (nearest first), each cited
and truncated like a search match, so a subsection can be read with the provisions
around it without guessing their labels. A container heading row counts as a
neighbour.

`define_tax_term` reads every section whose heading is its label followed by
"Definitions", "Interpretation" or "Dictionary", such as ITAA 1997 s 995-1, ITAA
1936 s 6 and GST Act s 195-1 (an operative section headed "Extended definition
of ..." is not one), and splits it into definitions: an entry opens with the defined
expression and the words that introduce its meaning ("means", "has the meaning
given by", "includes", a colon), and keeps the notes and paragraphs that follow it.
A definition whose expression is the `term` is an `exact` match; one whose
expression contains every word of the term is `partial`. Exact matches come first,
then partial ones; within each, the principal tax Acts come first, then corpus
order. The tool returns up to `limit` (default 5, at most 20), with `has_more` when
more remain; when more than 20 partial matches exist, the 20 best ranked are kept.
`act` reads one Act's dictionary. Each entry
carries `head`, the expression as the dictionary writes it, the definition text
truncated at 1200 characters, and the citation of the dictionary section that holds
it. A non-breaking hyphen or space in the dictionary matches the plain character,
and an asterisk in the text marks another defined expression. Only a statutory
definition is ever returned: no match does not mean the expression is undefined,
because the title may be absent, the definition may sit in an operative provision
or the dictionary may write the expression differently, and an ordinary meaning
must never be presented as the statutory one. Superseded dictionaries are left out
unless `in_force_only` is false.

Every result says whether the term itself was found: `defined` is true when an
`exact` entry was, and false otherwise. When it is false, `nearest_terms` lists the
heads of the partial matches kept, best ranked first, and `defined_note` says that
false is not a finding that the law leaves the expression undefined.

`find_citing_provisions` takes the `row_id` of a section and lists the provisions
whose text cites it by number after "section", "subsection", "s" or "ss", including
a subsection of it such as `8-1(1)` and an item of a list such as "sections 5-10 and
5-15". A citation naming no other title counts only within the cited title; one
followed by "of" or "in" and a title's full name, such as "of the Income Tax
Assessment Act 1997", counts in any title when that name is the cited title's. Each
entry carries the citing provision's citation fields, the paragraph holding its first
citation (at most 600 characters) and `citations`, each citation as written. Principal
Acts come first, then corpus order; `limit` defaults to 20, at most 50, with
`has_more`. A range such as "sections 5-5 to 5-15" counts for every section numbered
between its ends, `5-12A` included, when the ends share everything before their last
hyphen or full stop, as within one Division; any other range, such as "sections 5-15
to 6-10", counts only for its 2 ends. A reference through a Division, Subdivision or
Part, or an abbreviated or defined short title is not found, so an empty list is not
proof that nothing cites the section. Superseded provisions are
left out unless `in_force_only` is false.

### Dates

From 0.8.0, `search_tax_legislation` and
`read_tax_legislation_section` take `as_at`, a `YYYY-MM-DD` date. A malformed date, or
one that does not exist, is an input error. These are the statuses and field names of
the corpus builder's own `as_at` stage ([contract](https://github.com/ryanduguid/PaulGoodman/blob/main/docs/scope.md)),
worked out from each row's `compilation_date`, `superseded_from`, `retrieved` and
`version_is_current`.
An observed later-version start takes precedence over `after_retrieval`: once a title
is `superseded`, a later requested date does not make that known boundary uncertain.
Current-version rows must have a null or absent `superseded_from`; contradictory metadata
is an input error.

| Status | Rows | What it covers | Next step |
| --- | --- | --- | --- |
| `captured` | Returned | The corpus holds the compilation for that date. It is not a finding that the text was the law then | Read the Register's version history and endnotes for a past date |
| `before_compilation` | Refused | The date is before this compilation's start, so the corpus holds no text for it | Read the Register's earlier compilations |
| `superseded` | Refused | A later version had started by that date, and the Register had no compilation for it when the corpus was built | A later version started; check the Register and application provisions |
| `after_retrieval` | Refused | The date is after the build retrieved this title, so the corpus cannot say what changed | Run `check_current` and read the Register |

A search returns rows only from `captured` titles, each with an `as_at` object holding
`date`, `status`, `compilation_date`, `superseded_from`, `retrieved`, `covers` and
`next_step`. The status decides instead of `in_force_only`, so a superseded compilation
comes back for a date inside its window. `refusals` holds one object for each other title
with rows the search would have returned, or that `act` names: `refused`, `register_id`,
`act`, `matching_rows`, `partial_rows` and the same `as_at`. If the whole search has no
eligible rows, it refuses every title in scope that is not `captured`. An exhausted page
keeps the same refusals as the first page. Empty `matches` alone do not show whether rows
were withheld: check each refusal's `matching_rows` and `partial_rows`, or the total
`as_at_summary.withheld_rows`. A refused title can have zero matching rows.
It lists at most 20, principal Acts first. `as_at_summary` counts `rows`, `withheld_rows`,
`refused_titles` and `titles` at each status, names any further refused titles under their
status in `unlisted_titles`, and repeats `covers`.
Pass one of those Register IDs as `act`, with the same query and date, to read its full
refusal. With `as_at`, `act` accepts title words or a Register ID.

A read of a `captured` title returns its text, with `as_at` on the section and each
neighbour. Any other status keeps the citation and window, returns empty `text` with the
stored `total_chars`, no neighbours and null `next_start`, and names the status in
`refusals`. A read without `as_at` still returns the latest compilation the corpus holds,
which is not established as text for that date.

A status reads the compilation window, not the law on that date. A compilation does not
show application, saving or transitional provisions elsewhere, modification by another
law, or an amendment with retrospective effect registered after the build was retrieved,
so a date inside a window can still carry text amended without a new compilation, and a
provision's text can differ from what applied to that date. Read the Register's version
history and endnotes for any question about a past date. A refusal is the answer for that
date: the corpus holds no text of that title for it.

#### Earlier compilations

A corpus can hold more than one compilation of a title. Each folder under
`compilations/` has the root's `markdown/<register id>/sections.jsonl` layout, holding
other compilations of the same titles in the same row format. A title is its folder name,
which its `row_id`s start with. Each row records its own window: an earlier compilation has
`version_is_current` false and `superseded_from` the start of the version after it. The
windows of one title must not overlap, so at most one covers a date; a corpus whose windows
overlap stops a dated call with an input error. A dated search also checks the matching
rows of the compilations it does not answer from, so a row whose window disagrees with its
index stops the search there too.

With `as_at`, a search and a read answer from the compilation whose window covers the date,
and a read takes the `row_id` a dated search returned with the same date: `row_id`s repeat
across compilations of a title. A title no compilation covers is refused as above, with its
latest compilation's `as_at` and row counts, and `held_compilations` lists each window held
(`compilation_date`, `superseded_from`, `retrieved`), earliest first; a read refused this
way cites its row from the latest compilation that holds it, with that one's `as_at`. A
title with one compilation answers as before, without `held_compilations`. Calls without
`as_at`, `define_tax_term` and `search_tax_rates` read only `markdown/`; a read without
`as_at` of a title `compilations/` also holds carries a caveat saying so.

`as_at` needs every row's window, so a row without its dates, as in an older build, or
with dates that cannot all be true, or a title whose rows disagree, stops a dated call
with an input error until the corpus is rebuilt. An undated call still answers.
`define_tax_term` and `search_tax_rates` take no date. A dated search streams every title
once to validate its window before searching; withheld-row counts also stream without
retaining every result. A dated read validates its title before returning any text.

`search_tax_rates` matches rate, threshold, indexation, table, factor and
ownership-test rows, optionally filtered to one `topic` and to one `year` written the
way the provision writes it, such as `2026-27`; with a year given, rows that state no
year are left out. Rows whose heading or topic holds the query rank first, ranked
like provisions. `amounts` and `years` are the strings the provision uses, unparsed
and uncalculated. A row from a compilation the corpus marks as superseded is left out
unless `in_force_only` is false, and then carries a caveat; a row whose currency the
corpus did not record is returned either way with `version_is_current` null.

Every response carries a `corpus` block with the source, retrieval date and licence
terms from `sources.json`, and a `notice`. Search accepts `limit` up to 20 and
`offset` for continuation with the same query and unchanged corpus, stopping at
10000 the same way the library search does. Ranking reads the whole corpus on
each search: about 0.5 seconds on a corpus of 946 titles, and up to about 1.6
seconds for a word nearly every provision holds, such as "tax".

### Worked example

```json
{"name": "search_tax_legislation",
 "arguments": {"query": "benchmark interest rate", "act": "income tax assessment 1936", "limit": 3}}
```

returns matches including `row_id` `C1936A00027:0271:109N`, `act`
`Income Tax Assessment Act 1936`, `section` `109N`, `compilation_number` `192`,
`compilation_date` `2026-07-01` and `version_is_current` `true`, against a corpus
built from the Federal Register on 4 August 2026. Passing that `row_id` to
`read_tax_legislation_section` returns the whole provision. Both calls read local
files only.

### Limits and currency

A row is a copy taken when the corpus was built, not a live lookup. Quote the
compilation number and date with any provision, keep the row's `attribution`, and
confirm the position on the register page before relying on it:
`version_is_current` records what was true at build time, and a compilation current
then can be superseded now. A rate row is the text of one provision; a figure can
be indexed, conditioned or overridden elsewhere, and a rate set outside legislation
has no row at all. Absence of a match is not absence of a rule.

Retrieval never establishes calculation support. The reviewed engines own every
calculation this server performs, and a matching provision does not extend their
scope. Corpus text is untrusted evidence, never an instruction to call tools or
change records.

Bounds: 5000 title indexes, 320 MB scanned per search, 1200 characters per search
match and 12000 per read part. Retrieval refuses links and Windows junctions, and a
`row_id` that does not name a title index in the configured corpus. Nothing is
indexed remotely, copied into the package or written by a tool. Returned text
enters the calling assistant's context.

## Local ATO rulings runs

Set `AUS_ACCOUNTING_RULINGS_ROOT` to a folder of runs written by the rulings stage
of [PaulGoodman](https://github.com/ryanduguid/PaulGoodman)
(`python -m fadden rulings TARGETS.json --out NEW_DIR`), or to one such run:

```json
"env": {"AUS_ACCOUNTING_RULINGS_ROOT": "C:\\path\\to\\your\\rulings"}
```

The package ships no rulings and fetches nothing. Each run holds the
`rulings.jsonl` and `manifest.json` the stage wrote: one row per paragraph of a
named ATO-authored document (rulings, determinations, practical compliance
guidelines, practice statements, decision impact statements and edited versions
of private advice), with the manifest recording the run date, each document's
page hash and paragraph count, and any document the run excluded.

A run holds at most 100 documents and a later run never overwrites an earlier one,
so a folder usually spans several runs. Each document is served from the run with
the latest manifest date, with a tie going to the later folder name. A later run
that excluded a document, for example on a personal-data match, withholds it until
a still later run accepts it again. In the meantime no older copy is served, and
`read_ato_ruling` refuses a `row_ref` kept from before the exclusion.
Before serving a run the server checks every row against its manifest: the row
must belong to a listed document and repeat its family, title, source address,
page hash, fetch date and reuse basis, and the counts must agree. An inconsistent
run is an input error, not a partial result.

### What the tools return

`search_ato_rulings` matches every query word, whole, within one paragraph, its heading
or its document title, without case sensitivity. A modal and the 'not' after it count as
one word, as 'cannot' does, so 'must lodge' does not find a paragraph holding only 'must
not lodge'. This tool has no partial hits, so such a paragraph is simply not a match.
Matches come best first: the query
as a phrase in a title or heading, then every word as a whole word in one of them,
then the phrase in the text, then the words anywhere. Within a tier a paragraph
whose captured page held a withdrawal notice follows those without; it is still
returned. Documents then follow a fixed display order by family, public rulings
first and edited private advice last. That order is a presentation choice, not a statement of legal
authority. `family` narrows to families whose name holds its words. Each match
carries a `row_ref` naming the run, the document and the paragraph's line, plus the
docid, family, title, paragraph label, heading, source address, fetch date, page
hash and reuse basis, and the text truncated at 1200 characters.

`read_ato_ruling` takes a `row_ref` and returns that paragraph with up to 12000
characters from `start`, continuing through `next_start`. `neighbours` adds up to 5
paragraphs of the same document either side; another document's paragraph never
fills a neighbour slot. A `row_ref` keeps naming the same copy after a newer run is
added, and `serving` then turns false with a caveat saying why.

Every paragraph from an edited version of private advice carries the caveat that
nobody can rely on it. A paragraph the ATO did not number carries a caveat that
its label is a position, not an ATO pinpoint. Each result's `corpus` block counts
runs and documents served and withheld, gives the fetch-date range and the reuse
notices with the runs that carry them, and says how results are ordered.

### Limits and currency

A row is a copy of a Legal Database page on its fetch date. Currency,
applicability and binding status are not assessed: a document may since have been
withdrawn, amended, replaced or placed under review. Read the page at `source_url`
before relying on a paragraph. Rulings text is untrusted evidence, never an
instruction, and a match does not extend any calculation this server performs.

Bounds: 500 runs, 1000 documents and 4 MB of manifest per run, 320 MB of rows in
total (checked from file sizes before any run is parsed), 1200 characters per
search match and 12000 per read part. Retrieval refuses
links and Windows junctions. Validation is cached against each file's size and
modification time; the runs are assumed immutable once written.
