# Native server candidate

This unpublished Rust 1.0.0 candidate has passed local Windows and Linux runtime
qualification and independent review. The Python server remains the supported
runtime. Consumer cutover, distribution and release require further qualification.

The native facade links the existing Rust accounting engines. Statutory
calculations, data, warnings and source metadata remain owned by those engines.
Most discovery and validation descriptors retain the original MCP boundary.
Worksheets use the Python 0.14.2 request and result schemas. The linked
calculator supplies their catalogue and validates each kind's facts.

Cargo builds the server against 6 local engine directories. When packaging
the server, Cargo removes the paths and keeps the exact version requirements.
The repository test `dependencies_match_the_manifests` checks each pin against
the corresponding engine's `Cargo.toml`. To test an unpacked server before the
engines are published, supply all 6 packaged engines through a local Cargo
source and check their SHA-256 values against the server's packaged `Cargo.lock`.
Server publication remains disabled.

Run the fabricated proof from this directory with:

```sh
cargo run --locked --bin aus-accounting-mcp-demo
```

The demo prints both original calls and their complete structured results through
the server's validated tool dispatcher. It needs no Python, network, subprocess
or external data files. The BAS fixture is synthetic and is not a lodgment.
The Division 7A result retains every warning and limitation. This proof does not
verify current law or establish a real taxpayer's position. The stdio server
remains the default `cargo run` command and writes only protocol messages.

Native tests compare the full transcript with `docs/quick-proof.txt`, allowing
only the command header and the existing native engine version and table URI
differences below. A separate stdio test replays both calls and compares complete
results. The original Python proof and its derived image remain tied to the
supported Python distribution.

The short-lived CI candidate archive keeps the server, demo and evaluator beside
each other and includes `examples/group_review` (`.exe` on Windows). Extract it
outside the checkout, keep that layout and run these commands from its root:

```sh
./aus-accounting-mcp --version
./aus-accounting-mcp-demo
./aus-accounting-mcp-evaluate context
./aus-accounting-mcp-evaluate questions
./examples/group_review /approved/local/path/manifest.json
```

On Windows, append `.exe` to each executable name. Point an MCP client's stdio
command at the absolute server path without `--version`. Optional retrieval
folders still need their own local setup.

Component and engine licences, notices and disclaimers retain their repository
paths under `apps/` and `packages/` in the archive. `BUILD-INFO.json` records the
source commit, target, compiler, version and SHA-256 of every other bundled file.
This is an unsigned CI content record. It does not authenticate the producer,
provide a complete dependency licence inventory or replace release attestations.
CI extracts the finished archive and checks its contents and all 4 executables
with fabricated inputs, an empty PATH and an empty working directory before
retaining it. Hosted archive creation and macOS checks remain unverified until
CI runs. The supported Python release, Registry entry and cutover gates remain
unchanged.

The native supplementary evaluation tool preserves the full offline workflow:

```sh
cargo run --locked --bin aus-accounting-mcp-evaluate -- context
cargo run --locked --bin aus-accounting-mcp-evaluate -- questions
cargo run --locked --bin aus-accounting-mcp-evaluate -- score run.json --reference-sha256 SHA256
```

Build the server alongside the evaluator before running `context`. That command
initialises the sibling `aus-accounting-mcp` executable through MCP and prints
its complete instructions, tool definitions and actual scope resource. It
inherits configured retrieval folders and closes its owned child on success,
failure or timeout. The server must be beside the evaluator after installation.
The embedded reference lets `questions` and `score` run without the checkout,
Python, a server or network access. Use `--reference PATH` before the command to
evaluate a separate UTF-8 XML reference; the digest always identifies the exact
reference bytes.

The default reference keeps 43 questions for earlier recordings. To use the
44 questions from Python 0.15.0, run these commands from the extracted
candidate directory. In a source checkout, use `evaluation/questions.xml`
from this component instead. Keep the reference digest with the recording.

```sh
ref=apps/aus-accounting-mcp/evaluation/questions.xml
./aus-accounting-mcp-evaluate --reference "$ref" questions
./aus-accounting-mcp-evaluate --reference "$ref" score run.json --reference-sha256 92f7590d5791e7cd480d92f9dbc7edb1daf433c4b14905decc2757e5c2f29ad8
```

Scoring never executes recorded calls. It preserves integer/decimal/boolean
types, exact decimal values, call order and repetitions, complete arguments,
surrounding answer whitespace rules and the legacy tools-only warning. Duplicate
keys, non-finite numbers, malformed references and digest mismatches are refused
before any scores print. An imperfect valid recording exits 0: this remains a
supplementary measurement requiring human interpretation, rather than a model
performance gate. Native parser diagnostics may differ from Python. Custom
references must be UTF-8; lone surrogate JSON strings, integers beyond 4,300
digits and JSON nesting beyond 1,000 containers are refused. JSON parsing also
has a 1 GiB cumulative scanning budget, counting each nested raw value, to bound
work on large values wrapped in many containers. Intermediate raw values borrow
the input rather than copying every subtree. Custom XML DTDs are
refused before expansion to bound entity amplification. Standard XML escapes and
numeric character references remain supported; external entities are never fetched.

Native installation checks run through a copied stdio server outside the checkout,
with an empty working directory and PATH:

```sh
cargo test --locked --test native_installation -- --nocapture
```

The installation test calls every worksheet example with a file note. It
checks the headings, figures, warnings and linked engine identities. It also
requires a successful call for every advertised period. Where changing
the period invalidates other facts, the test checks the exact refusal and
then applies the synthetic inputs in `tests/fixtures/native/worksheet-periods.json`.
Each entry replaces named facts or removes them with `null`. It cannot change
the requested period. Unused entries fail the test.
These synthetic comparisons check the distribution and delegation. They
cannot establish whether a tax position is correct.

`tests/native_relations.rs` also checks relationships against current sources:
served boundary paragraphs remain in `DISCLAIMER.md`, scope and guidance name the
registered tools and resources, prompt prerequisites match discovery, shared site
and icons match `server.json`, omitting any required worksheet input fails,
resource provenance follows linked tables and input bounds admit every shipped
benchmark name/year and engine date format. These complement frozen payload
comparisons; neither a captured call nor this set proves every original assertion.

The source-bound [behaviour record](tests/fixtures/native/behaviour-coverage.json)
reconciles all 594 original test functions across 43 files. It records 445 with
native observable checks, 75 with explicit native adaptations and 74 retained
with the supported Python distribution and its release, Registry, documentation
or media workflow. The shared evaluation covers all 29 Python tools. The 4
additional native tools sit outside that question set. The tests use the
packaged Python reference for the current questions and scores and keep
the original 43-question checks for `data/evaluation.v1.xml`.
The record identifies proof symbols and limitations for each function; a Rust
test refuses changed original source hashes until the reconciliation is reviewed.
To review a changed file, reread every row the record lists for it against the
file's new assertions and the native proofs. Where a row's status, proofs and limit
still hold, set the file's new SHA-256 in `original_sources` and in each of its
rows' `source_sha256`; where they do not, correct the row first, and update `counts`
and the figures above. Never rebind a hash without that reread. These are function
dispositions, not 594 independent Rust tests or proof of untested inputs, current
law or real taxpayer results.

`tests/original_behaviours.rs` tests relationships that frozen payloads cannot
establish: the exact 46 money paths, published grammar and Draft 2020-12 inputs,
model bounds, pension day limits, receipt rounding against the actual CSV,
related-payday alignment, current GIC provenance, conformance cases, labour
warning prerequisites, Division 7A response sizes, current lodgment facts and
linked versions. Retrieval tests use valid external link targets and an invalid
manifest to test refusal and parse ordering. The stdio tests use fabricated files
to derive all 44 Python answers in 50 calls and check result-dependent
arguments, including the 2 bank format checks and `itr_label`.
Another session tests unknown arguments on all 33 tools, partial receipts, input
errors, all 11 rejected evidence-pack argument variants and recovery. It checks
for working-directory writes after every reply.

The same test target includes an ignored integration check
(`native_builder_fabricated_page_reaches_registered_mcp_citation_tools`) that
drives a `fake-http` builder checkout via `FADDEN_SETUP_BINARY` (with optional
`FADDEN_SETUP_OUT` retention); see
[the corpus connection guide](docs/corpus-setup.md) for the build command and limits.

## Retained Python tooling

These are explicit remaining migration decisions, not retirement approval.
Runtime parity alone does not justify removing the supported Python package.

| Tool or dependency | Current disposition |
| --- | --- |
| `aus_accounting_mcp/demo.py` | Native command implemented above. Retain the Python command and its proof/media checks whilst Python remains supported. |
| `evaluation/tool_selection.py` | All 3 native commands implemented above. Retain the original as the supported Python workflow and migration oracle until distribution and consumer cutover are approved. |
| `examples/group_review.py` | A native Cargo example preserves independent reports, metadata, byte digests and scope without an aggregate verdict. See [the group review guide](examples/GROUP-REVIEW.md) for its command, encodings and limits. Retain the supported Python example until its workflow is retired explicitly. |
| `scripts/check_installed_worksheets.py` | The native installation test above covers every worksheet kind and period and linked engine identities. Retain this script's Python wheel/pin checks whilst Python remains supported; they describe a different distribution. |
| `scripts/check_corpus_setup.py` | The native installation test above feeds fabricated HTML through the real native builder and registered MCP retrieval, with optional retained run files and setup report. Retain the Python helper for compatible Python builder checkouts whilst that workflow remains supported. |
| `scripts/registry_preflight.py` | Retain for the supported PyPI/Registry release. Native distribution and provenance checks need an approved release design before replacement. |
| `scripts/render_demo_image.py` | Retain as optional development media tooling. Pillow renders the existing checked transcript; it is not a native server runtime dependency. A maintained Rust renderer is not required to run either native command. |
| `scripts/publish-github-about.sh` | Retain the small native shell helper. Running it changes external metadata and requires separate authority. |
| Python adapters, fixtures, tests and exact engine pins | Retain for the supported Python runtime and as the migration oracle until assertion coverage, packaging and consumer cutover are resolved. |
| Root uv overrides, development tools and Dependabot ignores | Retain whilst the supported Python checks need them. Remove only with the corresponding runtime/tooling retirement. |

The package's `compatibility.json`, `server.json`, Python version and external
consumer pins still describe the supported distribution. Updating or publishing
them is a separate release step.

## Scope of this candidate

The native server exposes all 29 tool names in Python 0.15.0, plus 4 native
tools. It lists 8 concrete resources (the 6 policy and metadata resources plus
`aus-accounting://rates` and `aus-accounting://worksheets`), advertises 2
resource templates (`aus-accounting://rates/{id}` and
`aus-accounting://worksheets/{kind}/schema`) resolved strictly against its
build-time embedded catalogue with no runtime filesystem or network reads, and
offers 5 prompts. The 2 extra prompts prepare a BAS workpaper and a Division 7A
repayment schedule for approval. Both legacy handshake sessions (`2025-11-25`)
and modern MCP (`2026-07-28`, where `rmcp` maps `RESOURCE_NOT_FOUND` to
`INVALID_PARAMS`) return `-32602` (`INVALID_PARAMS`) for missing or malformed
resource URIs (with `data.uri` for well-formed missing URIs and no echoed URI
data for malformed/oversized URIs), whilst internal resource errors return
`-32603` (`INTERNAL_ERROR`).

Use the loan review input descriptions to distinguish the agreed term from
the remaining statutory term. Rulings search accepts both `GST determination`
and `Goods and Services Tax Determination` as names for the same family.
The citation retains the name used in the captured run. The family filter
does not add words to the text search. Keep the supported Python entry points.

### Worksheet compatibility

Read `calculation_worksheets` in `aus-accounting://scope` before calling.
The catalogue lists each kind, its periods, required and optional inputs,
scope, sources and an example. The same catalogue drives dispatch, the scope
text, freshness and file notes. Only catalogue kinds can reach the engine.
The hosted connector retains its narrower catalogue and also rejects boolean,
string and decimal withholding scales.

Send `kind` and an explicit boolean `scope_confirmed` with established facts.
Send a withholding scale as a JSON integer token such as `2`. JSON Schema
may accept `2.0` or `2e0` as integers, but both servers reject those spellings,
strings and booleans. Local PAYG scale `4` also requires `foreign_resident`.
Check the hosted catalogue separately for supported scales. Use plain decimal
strings for amounts, including inside lists and objects.

#### Moving to calculators 2.1.3

The native server links exactly 2.1.3. For `aml_cdd_review` in `cdd_review`
mode, supply `service_commencement_date` when
`acting_representative_foreign_pep` is true. For `contribution_caps`, the
new `july_2026_transitional_contributions` input is optional.

Check `engine_version` in the result and the engine version in
`get_data_freshness`. Python 0.14.2 installations using the published 2.0.0
executable can keep that pairing.

For `payroll_tax_group`, supply `interstate_wages` for every group member in
`persons`. The earlier example omitted this fact. Version 2.1.1 refuses an
omission, even if other members supplied their amounts. When you have
confirmed a member paid no interstate wages, its record can look like this.

```json
{"id": "A", "taxable_wages": "1000000.00", "interstate_wages": "0.00"}
```

If the amount is unknown, establish it before running the worksheet.

The adapter test reuses all 222 historical worksheet requests. The reference
in `tests/fixtures/native/worksheets-0.14.2.json` comes from the released wheel
and its verified 2.0.0 calculator. Keys index the concatenated adapter,
validation and coverage cases from zero. Refusals store the full message.
Successful cases store SHA-256 of the entire structured reply as compact UTF-8
JSON with recursively sorted object keys and literal Unicode. The text channel
must decode to the same value. The test checks the linked version in the reply
and any file note. For Medicare levy results it also checks the current ATO M1
address in the source list and any file note. It restores just those verified
values to their 2.0.0 forms before comparing the full reply with its digest.

### Other tools

The 26 earlier tool definitions remain in `data/catalogue.v1.json`.
`data/return-and-format-tools.json` records the other 3 definitions from
Python 0.14.2. Their replies are checked against that wheel. Validation errors
link to the Pydantic 2.14 documentation used by the Python lockfile.

- `itr_label` reads the same packaged destinations as Python. An unmapped
  year, channel or item leaves the destination open. Use `get_data_freshness`
  with `tool` set to `itr_label` for the recorded period and source dates.
- `validate_bsb_format` and `validate_account_number_format` check written
  formats offline. A match establishes neither ownership nor the existence
  of an account. Keep the limits returned in `not_established`.

The shared evaluation now checks all 44 reference answers through the server.
`aus-accounting-mcp doctor` includes the recorded return period. The 31 earlier
freshness cases still run alongside the new period and source checks.

The server keeps the bundled source records in memory after the first
freshness request. It applies each caller's date and tool filter to that
reply alone.

The adapter tests read fact descriptions from the linked calendar through
`lodgment_calendar::fact_meanings`. The 3 synthetic BAS requests live in the
server's own test fixtures so the tests also run outside the repository.
Use a calendar build with that accessor when packaging the server.

The lodgment rules have 2 implementations in `packages/lodgment-calendar` until
MCP cutover: the Python source for the supported release and rollback, and the
Rust crate bound to its results by oracle. Rust owns the rules from cutover, when
the Python source and `NATIVE_CANDIDATES` in `tests/test_boundaries.py` and
`tools/ci-tools/tests/rust_workflows.rs` retire.
The [calendar engine](../../packages/lodgment-calendar/NATIVE.md#export-an-icalendar-file)
provides `to_ics` in Rust and Python. Calendar export stays outside MCP.

## Runtime qualification

Effective input validation follows the original strict Pydantic models and
shared money/date gates. Published schema annotations are also preserved, but
are not imposed as extra input rules where they differ from callable behaviour,
such as accepted surrounding whitespace in money strings. Every successful
output is checked against its complete published output schema.

The fixtures were first captured at an earlier Python commit and refrozen with
reviewed transforms at the recorded base; `tests/fixtures/native/origin.json`
keeps both commits, and its `oracle_sha256` values remain the first capture's raw
hashes. The second refreeze, at 035847a, added main's ABN and ACN tools, the
returned-contribution qualification on Payday ON_TIME results and packs, and 143
calls from main's new and changed tests and independent ABN and ACN probes. The
third, at 03baab7, followed main's ranked library search, `in_force_only` and
`version_is_current` on rate searches, later ranking of rulings that carry a
withdrawal notice, the unmatched-industry refusal naming
`list_ato_benchmark_industries` and the stated SG-charge estimate exclusions. It
recaptured the retrieval cases from the Python suite and added 6 benchmark calls
from main's new tests and independent probes. The fourth, at d87dac3, followed
`get_reviewed_rate`, the `doctor` command and its folder census, file notes on
worksheet results, the `returned_by_fund` refusal, dated legislation retrieval
(`as_at`), whole-word rulings matching, `dropped_words` and `partial_hits` in
corpus search, and the changed synthetic corpus and rulings builders. It
recaptured the retrieval cases, with the doctor census, and added 648 calls from
main's new and changed tests and probes. The fifth, at 56afe0c, followed main's
classification of a dated title from its first row (#594), the renamed
PaulGoodman and DrDebits repositories (#598) and the `first_to_fund` description
(#600). It recaptured the retrieval cases on Linux and kept each committed case
whose outcome was unchanged, so the Windows capture's CRLF inputs remain, and
added 20 calls from #594's 6 new tests. Of the 54 recaptured cases of calls
whose outcome changed, 30 name the renamed corpus builder and 24 are library
searches whose file hashes follow the LF inputs a Linux capture writes. Other
counts below date from the first capture.

The native comparison covers 1,583 captured effective SDK calls for all
non-retrieval tools and unknown tools, plus 39 independent validation probes and
22 further original-only money, date, year and large-pack cases and 9 year-zero
refusal cases. Three large-catalogue cases compare complete original rulings
provenance at 500 runs and 15,000/30,000/60,000 documents.
All pass, including Payday's four complete evidence-pack files and compact
responses. Six resource payloads, 34 prompt cases and 1,175 JSON-RPC replies across
34 legacy and modern sessions also pass. The latter include 200-row full and
compact packs, pagination and configured-folder status without disclosing paths.
Negative schema checks reject misleading money, dates, safety markers and missing
audit sections whilst retaining engine extension fields. All eight retrieval entry points are
implemented, with 843 captured core/boundary/helper/census calls from 420
original retrieval test nodes and 19 further original-only edge cases. Two nodes,
`test_a_title_changed_after_validation_cannot_return_uncaptured_text` and
`test_a_read_failure_while_counting_refusals_stops_the_search`, change the corpus
or its reader in the middle of the call, which a frozen replay cannot do; native
unit tests in `src/retrieval/corpus.rs` prove the guards they cover. The 28 cases of
`test_the_one_word_floor_fails_the_gate_as_recorded` replace corpus search's
partial-match floor and stop words, a configuration the server never runs, and
are not replayed. The capture deselects 2 nodes of `tests/test_as_at.py`,
`test_withheld_counts_stream_without_retaining_every_result` and
`test_dated_search_does_not_retain_each_titles_first_text`: they measure the
Python process's memory, which the capture's own snapshots inflate, so they yield
no cases. Comparisons cover
complete returned objects and exact refusals. Windows and isolated WSL Linux fmt, locked Clippy, debug/release tests, release
builds and copied-binary runs with an empty cwd/PATH pass. Root checks and a fresh
RustSec audit pass. Independent Sol 6.1 and Calvino reviews found no remaining
blocking defect for this local candidate. Aikido was unavailable; hosted CI,
hosted scans and macOS remain unrun gates.
The original 1,083 Python tests passed during oracle
capture. Mapping those tests is not proof of native coverage.

Comparisons preserve all figures, warnings and refusal messages. JSON object
order and pretty-print indentation are incidental; both successful output
channels must contain the same complete JSON payload. The following exact
identity and already-reviewed provenance differences are allowed:

- Each native engine reports the version linked in Cargo.lock. The calendar
  reports the [23 December 2026 source check](../../packages/lodgment-calendar/docs/primary-source-review-2026-10-20.md#source-check-23-december-2026)
  in the freshness report, due dates and each obligation.
- Division 7A's bundled rate table URI is `data/benchmark_rates.csv`, rather
  than the Python package path `div7aloan/data/benchmark_rates.csv`. Its bytes,
  hash and source remain unchanged.
- Payday's bundled GIC URI is `data/gic_rates.json`, rather than
  `paydaysuper/data/gic_rates.json`, including the update-path wording in stale
  rate caveats. Its business-day calendar caveat likewise names
  `data/business_days.json`, rather than `paydaysuper/data/business_days.json`. Evidence-pack version strings and report SHA-256 references
  reflect the actual native version and exact returned CSV bytes. All four
  returned files retain their remaining content, BOM and newlines.
- Study loan repayment results retain native engine commit `4915b94`: the moved
  ATO minimum repayment income page and `source_checked: 2026-10-20`. That
  existing engine change records its official-source recheck and changes no
  calculation. The frozen Python oracle retains the historical address.
- Medicare levy worksheet sources retain native engine commit `afa19a4`: the moved
  ATO lump-sum payment in arrears page. No figure depends on the address.
- The native server links the engine crates on main. The worksheet checks above
  replace the earlier restricted 0.2.0 comparison. The other historical
  comparisons retain their explicit adjustments in `tests/engine/mod.rs`.
  Payday `56afe0c` (#602) clarifies the first contribution after starting or
  recommencing employment or switching funds. The report digest follows the
  changed wording. Deadlines, verdicts and figures stay the same.

No other provenance changes are normalised. The original Python application,
published compatibility metadata and external consumer pins are unchanged.

The rmcp handler preserves the original legacy initialise flags and separate
modern discovery capabilities. A small service adapter retains the original
modern unsupported-version error list whilst using the SDK's validation and
dispatch. Protocol tests use expected replies frozen only from the original
server. Only JSON formatting and the specific documented identities above are
adapted; schemas are compared in full, apart from the generated title that each
recorded one carries. This server drops those titles, as the published Python server
does for each field, and `tests/native_relations.rs` limits the size of the tool list.

CI also sends the same calls over stdio to `aus-accounting-mcp` 0.17.2 from PyPI and to
the packaged executable (`.github/ci/test_published_server.py` at the repository root).
They are the recorded requests in `adapter-contracts.json` and `return-and-format.json`,
the conformance cases, every payday from 26 August 2026 to 4 January 2027, each
worksheet's example and the 9 lookup tools over fabricated folders. Every figure,
verdict, date and refusal must agree. The script lists each allowed difference in wording
or provenance with its reason. `tests/published_worked_cases.rs` and
`tests/business_days.rs` hold the 4 tools that the Python server never had to cases worked
in ATO publications.

Modern subscription listening acknowledges the accepted notification filter and
remains open until cancellation. Its 1,024 concurrent stream limit refuses excess
requests before acknowledgement and frees slots on cancellation. The first
request fixes the connection's protocol era. Legacy initialise capabilities retain their
historical flags. The typed transport adapter preserves the original unknown
bootstrap method and metadata diagnostics whilst retaining rmcp's negotiation,
dispatch and active-session metadata checks. Discover-only EOF exits cleanly.
Malformed JSON-RPC envelopes remain governed by the SDK: an invalid method type
can receive `-32600` where the original Python transport stayed silent, and a
`tools/call`, `prompts/get` or `resources/read` missing its required parameter
receives `-32601` where Python returns `-32602`. Non-string prompt arguments
receive Python's `-32602` on the wire.

Retrieval reads only operator-configured folders and never writes or downloads
source material. Link and Windows reparse checks, bounded scans, immutable run
assumptions, Unicode 17 word/case folding and code point offsets are preserved.
Rulings validate every run before serving any paragraph, retain historical
citations and apply later exclusions across older copies. Validated runs are
cached by both files' sizes and modification times.

The Rust JSON boundary cannot represent lone surrogate names. Relevant Markdown
paths with non-Unicode filesystem names are explicitly refused instead of being
lossily attributed to another file. Hidden and unrelated non-Markdown files are
ignored. Incremental UTF-8 reads handle CR, CRLF and LF records; decoder read-ahead
can differ from Python when invalid bytes occur after a requested row, including
after the first row a dated call classifies a title from. `doctor`
reports an undecodable line in Python's words; Python counts the position from
its 8,192-byte read chunk and the native server from the start of the file, so
the two agree for an error in the first chunk or at the end of the file. Rare JSON
metadata deeper than serde's default 128 containers uses a bounded larger stack,
with a refusal above 1,000 containers. These are explicit parser limits, not
claims of support for every malformed or Python-specific value.

## Release notes for 1.0.0

`RELEASE_NOTES.md` keeps 0.7.1 first until the release, as its release test
requires; the release moves these notes there. Against the published 0.7.1:

New tools and command:

- `get_bas_preparation_checklist` prepares one monthly or quarterly 2026-27
  BAS for a GST-registered business. It accepts the native calendar engine's
  `bas-checklist` request. The response carries preparation steps, labels,
  records, due dates, citations and the date the checklist sources were read.
  Missing date facts can produce `UNKNOWN`. The caller supplies the basis,
  reporting method and obligations. This tool does not determine amounts,
  lodge a statement or make a payment. Read `sources_read` and each item's
  citation for checklist source dates. The native server supplies this tool.

- `calculate_business_days` adds or counts Australian business days over the
  half-open interval `(start_date, end_date]` (`start_date` excluded, `end_date`
  included) using `payday-super-checker`'s verified public-holiday calendar.
  `all_australia_payday_super` applies the SGAA 1992 s 6(1) national definition
  (excluding weekends and any state-wide or territory-wide public holiday);
  `single_jurisdiction` filters to state-wide or territory-wide holidays for one
  jurisdiction (`ACT`, `NSW`, `NT`, `QLD`, `SA`, `TAS`, `VIC`, `WA`; regional
  show days excluded). Dates outside the verified holiday coverage window and
  unresolved s 6(1) holidays are refused rather than approximated. The native
  server supplies this tool.

- `calculate_part_ivc_objection_deadline` calculates the ordinary statutory
  Part IVC objection deadline for an original or amended income tax assessment
  under TAA 1953 s 14ZW(1)(aa), (1B) and (1BA) with TAA 1953 Schedule 1
  s 388-52 (ITAA 1997 s 995-1) and Acts Interpretation Act 1901 ss 2G and
  36(2) nationwide weekend and state/territory public-holiday rollover within
  verified calendar coverage, delegating date arithmetic to
  `australian-tax-calculators`'s `objection-deadline` engine.
  `review_period_years` (and `amended_before` for amended assessments under
  s 14ZW(1C)) must be supplied explicitly, unsupported decision types (GST,
  FBT, private rulings, other Part IVC decisions) are refused explicitly,
  `notice_given_date` is never derived from an issue date, definitive
  `OUT_OF_TIME` requires settled nationwide holiday coverage and explicit
  `confirm_no_local_holiday_or_office_closure: true` (AIA 1901 s 36(3)), and
  TAA 1953 s 14ZW(2) extension-of-time requests are distinguished from the
  ordinary deadline. The native server supplies this tool.

- `score_pcg_2021_4_risk` scores an individual professional practitioner's
  (IPP's) profit allocation risk zone under ATO PCG 2021/4 (2022-23 to
  2026-27), delegating Table 1 band scoring, Table 2 2-factor vs 3-factor
  thresholds and paragraph 81 full-return handling to
  `australian-tax-calculators`'s `pcg-2021-4` engine. `scope_confirmed`
  (confirming all 4 non-gateway PCG 2021/4 paragraph 28 conditions, which with
  Gateways 1 and 2 form the 6 paragraph 28 criteria: the IPP provides
  professional services to clients of the firm or is actively involved in
  managing the firm; the IPP is an equity holder in the firm, directly or
  through an associated entity, with a legal or beneficial interest and
  entitlement to share in firm profits; the firm's structure is legally
  effective; and the income is not subject to the personal services income
  (PSI) rules under ITAA 1997 Part 2-42, Divisions 85-86) and Gateways 1
  (paragraphs 39-46) and 2 (paragraphs 47-59) must be supplied explicitly as
  booleans (failing any returns
  `OUTSIDE_FRAMEWORK` with no risk zone), paragraph 81 allows omitting Factor
  2 when 100% of profit entitlement is returned to the IPP, omitting Factor 3
  evaluates strictly on the 2-factor scale (never scoring Factor 3 as 0), and
  every response states that Green zone is not a safe harbour. The native
  server supplies this tool.

- `get_reviewed_rate` returns one bundled, reviewed ATO rate or threshold for a
  date in 2025-26 or 2026-27, with its source page and verbatim quote. Any other
  date, a date outside the record's period or an unknown id is refused with no
  figure. `get_data_freshness` lists the reviewed records.
- `validate_abn` and `validate_acn` test the check digit arithmetic that ABN
  Lookup and ASIC publish. A valid check digit proves neither ABR nor GST
  registration.
- `aus-accounting-mcp doctor` prints the version, data periods and each
  configured folder, and exits 1 if a folder is broken.

Changed tools:

- The tool list no longer repeats each schema's generated title. With the 4 new tools it
  is 216,389 bytes, about 26 KB smaller than with the titles.
- `calculate_tax_worksheet` takes `file_note`; true also returns a Markdown note
  restating the result for a workpaper.
- `calc_payday_super_deadline`, and each row of
  `review_payday_super_contributions` and `build_payday_super_evidence_pack`,
  take `returned_by_fund`; true refuses the review, because the checker cannot
  assess a returned contribution. Otherwise an `ON_TIME` verdict, or an `UNKNOWN`
  listing `ON_TIME` in `horizon_verdicts`, carries `verdict_qualification`
  saying it assumes the fund kept every receipt. The SG-charge estimate fields
  and the disclaimer say the estimates exclude choice loading, the maximum
  contributions base and post-assessment penalties.
- `search_tax_legislation` and `search_tax_rates` take a plain question. Stop
  words are dropped and listed in `dropped_words`; words of legal force such as
  'must', 'may' and 'not' stay. Room left on a page goes to `partial_hits`,
  ranked below every match and labelled with the words each holds and lacks.
- All 4 searches match whole words only, and read a modal with its 'not', so
  'must lodge' does not match 'must not lodge'. Library search lists lines whose
  heading holds the words first, then lines holding them as a phrase. Rulings
  search puts a paragraph whose captured page held a withdrawal notice after
  those without, within the same tier.
- `search_tax_legislation` and `read_tax_legislation_section` take `as_at` and
  answer for that date from each title's compilation window: text comes back
  only from a title whose status is captured, and other titles are refused by
  name with their status and next step.
- `search_tax_rates` takes `in_force_only`, which defaults to true, so a rate
  search now leaves out rows from a compilation the corpus marks as superseded.
  Set it to false to see them, each with a caveat. `search_tax_legislation` and
  `define_tax_term` keep their default of true; with `as_at`, the date's status
  decides instead.
- An unknown industry in `get_ato_benchmarks` names
  `list_ato_benchmark_industries` and the year to search.
- The server instructions say to state a differing figure beside the tool's,
  and never substitute either silently.

Historical worksheet engine changes

- `carry_forward_applied` in the `contribution_caps` worksheet is now only the
  unused concessional cap needed to cover contributions over the year's general
  cap (ITAA 1997 s 291-20, engine commit `04d493f7`). With $15,000 of eligible
  unused cap and $40,000 contributed, it is $10,000 for 2024-25 and 2025-26
  ($30,000 cap) and $7,500 for 2026-27 ($32,500 cap), where 0.7.1 reported
  $15,000. Available capacity, remaining room and excess are unchanged. No other
  figure differed in the 1,716-call parity replay against the Python server,
  which runs 0.7.1's engine releases.
- The PAYG withholding and FBT worksheets cite an added ATO source and extend
  the source passage (`b4a70733`, `d8f34dc2`). Read the current catalogue for supported years and inputs.
