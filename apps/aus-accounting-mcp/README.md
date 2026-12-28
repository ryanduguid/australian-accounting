# Aus Accounting MCP

<div align="center">

[![tests](https://github.com/ryanduguid/australian-accounting/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/ryanduguid/australian-accounting/actions/workflows/ci.yml)<br>
[![PyPI](https://img.shields.io/pypi/v/aus-accounting-mcp.svg?color=66023C&labelColor=000000&style=flat)](https://pypi.org/project/aus-accounting-mcp/)
[![License: AGPL-3.0-or-later](https://img.shields.io/badge/License-AGPL--3.0--or--later-66023C?labelColor=000000&style=flat&color=66023C)](https://github.com/ryanduguid/australian-accounting/blob/main/apps/aus-accounting-mcp/LICENSE)
[![Wellknown: live](https://wellknown.network/agents/aus-accounting-mcp/badge.svg)](https://wellknown.network/agents/aus-accounting-mcp)

</div>

Australian accounting tools for Claude, Antigravity, Codex and other MCP clients. The
server runs on your machine over stdio, needs no API key or account, and makes no
network calls. Your AI assistant's provider still receives the inputs and
results of each tool call. For web clients that only accept remote servers (such as
Claude.ai and ChatGPT connectors), use `https://duguid.com.au/mcp` over Streamable
HTTP without an API key. The [hosted connector](https://github.com/ryanduguid/australian-accounting/blob/main/tools/aus-accounting-connector/README.md#deployment-status)
serves 8 tools. Release `aus-accounting-connector/v0.4.2` refuses tool calls from
30 June 2027 UTC (`serve_until=2027-06-30`) and `calc_payday_super_deadline` from
31 March 2027 UTC. With the hosted connector, use only public
or fictional data. Never send client records or identifying numbers. The
[privacy page](https://duguid.com.au/privacy/) says what it processes.

Find its published identity in the
[MCP Registry](https://registry.modelcontextprotocol.io/v0.1/servers?search=io.github.ryanduguid%2Faus-accounting&version=latest).
The listing identifies the distribution; it does not prove a client's installed transport works.

- **ATO small business benchmarks:** compare a business's P&L figures with the
  benchmark ranges for its industry.
- **Payday Super:** review contribution timing for one payday or a whole employer,
  and build a 4-file evidence pack for a practitioner's workpaper.
- **Division 7A:** get the benchmark interest rate and review s 109N loan terms and
  s 109E minimum yearly repayments for one loan. Matters outside that scope are refused.
- **181 tax and super worksheet kinds.** These include GST, resident basic tax, CGT, FBT, first-year
  depreciation, quarterly SG, Schedule 1 PAYG withholding, super contribution caps,
  account-based pension minimums, study and training loan repayments, Schedule 8 study
  loan withholding, a single person's Medicare levy, the low income tax offset and
  Division 293 tax, each within a stated period and scope. The Medicare levy worksheet
  refuses a person to whom s 9A (lump sum payments in arrears) applies. The annual
  Medicare worksheet does not apply Medicare adjustments to payroll withholding.
  The catalogue also includes the main residence exemption, borrowing expenses
  and the Division 296 estimate.
- **GST and BAS:** give each coded bank line a review state against supplied GST
  registration dates. Compare lodged G1, G2, G3, G10, G11, 1A and 1B with ledger lines per
  period. Release 1.0.1 also compares PAYG withholding labels
  with payroll totals, and the other labels that 8A and 8B add with amounts you supply.
  It also checks that W5, 4, 8A, 8B and 9 add up, compares the year to date with
  the ledger's totals and, on request, grades each comparison. Release 1.0.0 on PyPI
  checks GST labels only.
- **Lodgment and identifiers:** list ATO 2026-27 lodgment program due dates and test
  ABN and ACN check digits. A valid check digit proves neither ABR nor GST registration.
- **Reviewed rates:** look up an ATO rate or threshold by record id and date, with its
  source page and a verbatim quote. The records cover 2025-26 and 2026-27 only, and any
  other date is refused.
- **Cited research:** search your own Markdown library, or a local copy of federal tax
  legislation, with every result cited to its file and line, or its Act, section and
  compilation. Search a local ATO rulings corpus and read one cited ruling paragraph.
- **Test data:** generate synthetic CTR and BAS fixtures for integration testing.

## Install

With [uv](https://docs.astral.sh/uv/):

```bash
uvx aus-accounting-mcp@1.0.0
```

This selects the final PyPI release ([1.0.0](https://github.com/ryanduguid/australian-accounting/releases/tag/aus-accounting-mcp/v1.0.0)),
a native executable for Windows, macOS and Linux on x86-64 and ARM64. It holds every
tool, the 181 tax and super worksheets and their data, so it installs no other package and
runs no Python code. For [1.0.2](https://github.com/ryanduguid/australian-accounting/releases/tag/aus-accounting-mcp/v1.0.2)
and later releases, use the Claude Desktop bundle or the installer below.

**Moving from 0.17.2 or earlier.** A version in your client configuration keeps running
that version until you edit it:

- Change the version after `@` or `==` to 1.0.0, so the command reads
  `uvx aus-accounting-mcp@1.0.0`.
- Remove `--with australian-tax-calculators`, if you added it. The command also works with
  it, but the option does nothing.

The server no longer reads `AUS_TAX_CALCULATORS_BIN` or `AUS_TAX_CALCULATORS_SHA256`.
Remove them. The [release notes](https://github.com/ryanduguid/australian-accounting/blob/main/apps/aus-accounting-mcp/RELEASE_NOTES.md)
list what else changed. Version 1.0.0 is the last release on PyPI; later ones are on
[GitHub Releases](https://github.com/ryanduguid/australian-accounting/releases?q=aus-accounting-mcp&expanded=true).

**Claude Desktop.** Download `aus-accounting-mcp-1.0.2.mcpb` from the
[bundle releases](https://github.com/ryanduguid/australian-accounting/releases?q=aus-accounting-mcp-bundle&expanded=true)
and open it with Claude Desktop. The bundle holds the executable for x86-64 Windows,
x86-64 Linux and macOS on Intel or Apple silicon. It needs neither uv nor Python.

**Without uv.** An installer verifies the release's checksum and attestation, then puts
`aus-accounting-mcp` in a folder on your `PATH`. It needs the
[GitHub CLI](https://cli.github.com/), but no GitHub sign-in. On macOS and Linux:

```sh
curl --proto '=https' --tlsv1.2 -fsSL https://raw.githubusercontent.com/ryanduguid/release-policy/d7039efe6d8c441f1f213c674902909e80535599/scripts/install.sh | sh -s -- ryanduguid/australian-accounting aus-accounting-mcp/v1.0.2 --modify-path
```

In PowerShell on Windows:

```powershell
& ([scriptblock]::Create((irm https://raw.githubusercontent.com/ryanduguid/release-policy/d7039efe6d8c441f1f213c674902909e80535599/scripts/install.ps1))) ryanduguid/australian-accounting aus-accounting-mcp/v1.0.2 -ModifyPath
```

Then set your MCP client's command to `aus-accounting-mcp`, with no arguments. Without
`--modify-path` or `-ModifyPath`, the installer leaves your `PATH` alone.

The server waits for an MCP client over stdio. Tool calls read bundled data and any
folders you configure. They do not contact the ATO or the Federal Register, change
records or lodge.

You may use de-identified client figures in the local tools. If you connect one to a
cloud AI app, its provider receives the inputs and results, so get the client's
permission first. Use only public or fictional data with the hosted connector. Never
send tax file numbers to either.

Call `get_data_freshness` to see the installed version and the periods its bundled data
records. It cannot tell you whether a newer release or newer official figures exist.
The default keeps worksheet details in a summary. Use `kind: "gst"` or
`dataset: "tax_worksheet:gst"` for one complete record. For all matching
records, set `response_detail` to `"full"`. Each page contains up to 4 datasets.
Keep the same filters and use `next_offset` as `offset` until it is null.

## Client integration

Use the bundle release's `SHA256SUMS` and GitHub attestation to verify the `.mcpb` file.
Its settings offer the 3 optional research folders described under Tools. If Claude
Desktop does not start the bundle, use the configuration below.

For Claude Desktop, Antigravity, Windsurf and other hosts that run local stdio servers
(in Antigravity, the `mcp_config.json` that Customisations, Installed, MCP Servers,
Copy Config File Path names):

```json
{
  "mcpServers": {
    "aus-accounting": {
      "command": "uvx",
      "args": ["aus-accounting-mcp@1.0.0"]
    }
  }
}
```

[Add to Cursor](https://cursor.com/en/install-mcp?name=aus-accounting&config=eyJjb21tYW5kIjoidXZ4IiwiYXJncyI6WyJhdXMtYWNjb3VudGluZy1tY3BAMS4wLjAiXX0=),
or from a terminal:

```bash
claude mcp add --scope user aus-accounting -- uvx aus-accounting-mcp@1.0.0
codex mcp add aus-accounting -- uvx aus-accounting-mcp@1.0.0
```

The [client setup guide](https://github.com/ryanduguid/australian-accounting/blob/main/apps/aus-accounting-mcp/docs/REFERENCE.md#client-setup)
covers Gemini CLI, VS Code, Zed and others. ChatGPT connectors and the Claude.ai web
app accept only remote servers; point them at the live production endpoint
`https://duguid.com.au/mcp`. Check the [deployment status](https://github.com/ryanduguid/australian-accounting/blob/main/tools/aus-accounting-connector/README.md#deployment-status)
for the current release and its cut-off date.

## Example requests

Ask in plain English. Each of these fabricated requests resolves to one tool call:

| Ask | Tool |
|---|---|
| 'Compare a hairdresser with $180,000 sales, no other income, $60,000 wages, $30,000 rent and $40,000 other expenses to the ATO benchmarks.' | `get_ato_benchmarks` |
| 'Super for a 6 August 2026 payday was $120 and was sent on 14 August. As at 20 August, is it on time?' | `calc_payday_super_deadline` |
| 'What is the Division 7A benchmark interest rate for 2026-27?' | `get_div7a_benchmark_rate` |
| 'An employee who gave a TFN and claims the tax-free threshold (scale 2) is paid a regular $1,000 weekly wage in 2026-27, with no offsets, loans, bonuses or other adjustments. How much PAYG should be withheld?' | `calculate_tax_worksheet` |

## Tools

| Tool | Use |
|---|---|
| `list_ato_benchmark_industries` | Find a business type in the bundled ATO dataset. |
| `get_ato_benchmarks` | Compare supplied P&L figures with ATO benchmark ranges. |
| `calc_payday_super_deadline` | Review timing for one super contribution. |
| `review_payday_super_contributions` | Review related contributions together for one employer. |
| `build_payday_super_evidence_pack` | Return 4 review files in memory for a practitioner's workpaper. |
| `calculate_tax_worksheet` | Calculate any of the 181 worksheets, with established scope and period, optionally with a Markdown file note. |
| `get_div7a_benchmark_rate` | Get a reviewed Division 7A benchmark rate, or `UNKNOWN`. |
| `review_div7a_loan` | Review s 109N terms and s 109E minimum yearly repayments for one supplied amalgamated loan. |
| `refuse_div7a` | Explain unsupported Division 7A matters. Call without arguments. |
| `review_gst_coding` | Give each bank line a review state against supplied GST registration dates. |
| `reconcile_bas` | Compare lodged GST labels with ledger lines per period. Release 1.0.1 also checks PAYG withholding labels, summary labels and the year to date and, on request, grades each comparison (1.0.0 on PyPI checks GST labels only). |
| `get_lodgment_due_dates` | List ATO 2026-27 lodgment program due dates for BAS, IAS and income tax returns, self-lodged or through an agent, with `UNKNOWN` where a fact is missing. |
| `validate_abn` | Test an ABN against ABN Lookup's published check digit arithmetic. A valid check digit proves neither ABR nor GST registration. |
| `validate_acn` | Test an ACN against ASIC's published check digit arithmetic. A valid check digit proves neither ABR nor GST registration. |
| `validate_bsb_format` | Test a BSB against AusPayNet's published 6 digit format, XXX-XXX. It holds no BSB directory, so a valid format proves no institution, branch or account. |
| `validate_account_number_format` | Test a bank account number against the account number field in AusPayNet's BECS Procedures: up to 9 letters, digits, hyphens or spaces, not all zeros. A valid format proves no account, payee or BSB match. |
| `get_reviewed_rate` | Return a reviewed ATO rate or threshold for a date, with its source and a verbatim quote. Records cover 2025-26 and 2026-27 only; any other date is refused. |
| `itr_label` | Look up the paper question and label or the myTax heading for domestic employee union fees in 2025-26. An unmapped item or year stays open. |
| `search_accounting_library` | Search a configured local Markdown library. |
| `read_accounting_library` | Read cited lines from that library. |
| `search_tax_legislation` | Find provisions in a configured local legislation corpus, best match first. A plain question works: stop words are dropped, and provisions holding at least 2 of the words but not all, a modal word's opposite form counting towards the 2, come back labelled as partial hits, never as matches. `as_at` answers for a date from each title's compilation window and refuses by name any title it cannot answer for. |
| `read_tax_legislation_section` | Read one cited provision in full, in parts when it is long. `as_at` adds the title's status and window, and withholds the text unless the status is `captured`. |
| `define_tax_term` | Find an expression's statutory definitions in that corpus. `defined: false` says no entry for the term itself was found and lists the nearest longer defined terms. |
| `find_citing_provisions` | List the provisions in that corpus whose text cites one section by number. |
| `search_tax_rates` | Find legislated rates and thresholds with the provision that sets them. |
| `search_ato_rulings` | Find paragraphs in a configured local ATO rulings corpus. |
| `read_ato_ruling` | Read one cited ruling paragraph. |
| `generate_synthetic_sbr_fixture` | Generate fabricated CTR/BAS test data. |
| `calculate_business_days` | Add or count Australian business days between dates, nationally or for one state or territory, and list the public holidays used. |
| `calculate_part_ivc_objection_deadline` | Work out the ordinary Part IVC objection deadline for an income tax assessment from the review period you confirm. |
| `get_bas_preparation_checklist` | Prepare a checklist for one monthly or quarterly 2026-27 BAS of a GST-registered business. |
| `score_pcg_2021_4_risk` | Score a professional practitioner's profit allocation risk zone under PCG 2021/4, 2022-23 to 2026-27. |
| `get_data_freshness` | Report each bundled dataset's recorded periods, engine version and source dates, with `UNKNOWN` where none is recorded. |

No tool validates a TFN: the ATO gives its TFN algorithm only to software developers, so no
published source fixes one. The 5 search and definition tools refuse a query that looks
like it holds one. That screen uses a check-digit pattern with no published source, so it
can miss a TFN or refuse another number. Remove TFNs first.

Missing figures remain unknown. Preserve `UNKNOWN`, `REFUSED`, `not_supplied` and
`null` results; `ok: true` means the tool ran, not that a review passed. Supply an
explicit assessment date and fund-receipt evidence, both the date and the amount
received (`received` with `matched_amount`), before reading a Payday Super result
as `ON_TIME`.

Payday Super tools do not assess a contribution the fund returned. Set `returned_by_fund`
when you know of a return, and the review is refused. Otherwise every `ON_TIME`, including
a candidate in `horizon_verdicts`, assumes the fund kept every receipt and says so in
`verdict_qualification` and its caveats, and the evidence pack repeats it. Check fund
records for returns before relying on `ON_TIME`.

The research tools need a folder you supply: set `AUS_ACCOUNTING_LIBRARY_ROOT` to an
authorised Markdown folder, `AUS_ACCOUNTING_CORPUS_ROOT` to a legislation corpus or
`AUS_ACCOUNTING_RULINGS_ROOT` to ATO rulings runs, such as those built by
[PaulGoodman](https://github.com/ryanduguid/PaulGoodman). Its
[published snapshot](https://github.com/ryanduguid/australian-accounting/blob/main/apps/aus-accounting-mcp/docs/corpus-setup.md#download-the-published-snapshot) of 9 principal
Acts, each at its current compilation on 18 November 2026 and with a rates index, needs no
build: unpack it and set `AUS_ACCOUNTING_CORPUS_ROOT` to its `dist` folder.
[`python -m fadden quick --out <empty folder>`](https://github.com/ryanduguid/australian-accounting/blob/main/apps/aus-accounting-mcp/docs/corpus-setup.md#build-the-principal-acts-with-one-command)
in that repository builds the same Acts at their current compilations on your machine,
without a rates index, and prints the setting. The
[corpus setup walkthrough](https://github.com/ryanduguid/australian-accounting/blob/main/apps/aus-accounting-mcp/docs/corpus-setup.md) also verifies the existing builder
and MCP tools together using a fabricated page before any live capture.
The package ships none of them. From 0.8.0, run
`aus-accounting-mcp doctor` with the same variables set to see each folder's row count;
it exits 1 if a configured folder is broken.
A corpus or rulings row is a point-in-time copy, not
a live lookup, and an edited version of private advice cannot be relied on by anyone.
Legislation results preserve a row's capture date and recorded successor date when
available. Search and read tools have reported the status for an `as_at` date
since 0.8.0. Use 1.0.2 or later to search and read earlier compilations.
Earlier releases could miss a compilation held in the folder. The `captured` status
does not establish which law applied. An amendment can take effect before the next
compilation. Rulings results expose a captured withdrawal notice; `UNKNOWN` means
withdrawal status was not established, including in older runs. Notice presence
does not decide its effect for an earlier period or establish today's status.
Point the library at reference material, or at one engagement at a time, never at a
folder of mixed client files: every match enters the assistant's context, whichever
client it came from.

The [reference](https://github.com/ryanduguid/australian-accounting/blob/main/apps/aus-accounting-mcp/docs/REFERENCE.md)
covers every exclusion, input rule, prompt, resource, the evidence pack format and
the evaluation suite. The [website guide](https://duguid.com.au/tools/australian-tax-ai-agents/)
has further examples. For the supplier information a firm needs for its AI register,
and answers to the questions buyers put to tax-research tools, see
[For a firm assessing this server](https://github.com/ryanduguid/australian-accounting/blob/main/apps/aus-accounting-mcp/docs/firm-assessment.md).

## Resources

The server exposes 6 read-only policy and metadata resources (`aus-accounting://scope`,
`aus-accounting://disclaimer`, `aus-accounting://div7a-scope`,
`aus-accounting://benchmark-dataset-years`, `aus-accounting://component-versions` and
`aus-accounting://payday-coverage`).

From 1.0.0 it also exposes the 2 index resources and 2 resource templates below. They serve
83 bundled rate records and 181 worksheet JSON Schemas (Draft 2020-12) without filesystem or
network reads. The hosted `https://duguid.com.au/mcp` connector does not offer them:

| URI or template | MIME type | Contents |
|---|---|---|
| `aus-accounting://rates` | `application/json` | Index of all bundled reviewed ATO rate and threshold records with title, unit, period, source URL, retrieval date and canonical `aus-accounting://rates/{id}` URI. |
| `aus-accounting://worksheets` | `application/json` | Index of all supported calculation worksheet kinds from the linked `australian-tax-calculators` engine with scope summary, supported periods and canonical `aus-accounting://worksheets/{kind}/schema` URI. |
| `aus-accounting://rates/{id}` | `application/json` | One bundled reviewed ATO rate or threshold record with value, unit, period, source attribution, verbatim quote and point-in-time limitations. Use `get_reviewed_rate` for date-gated applicability checks. |
| `aus-accounting://worksheets/{kind}/schema` | `application/schema+json` | Self-contained Draft 2020-12 JSON Schema for one worksheet kind's `facts` object accepted by `calculate_tax_worksheet`. |

## 30-second demonstration

From `apps/aus-accounting-mcp/` in a repository checkout, run the fabricated example. It shows the tools running on synthetic data; it is not evidence that a review passed:

```bash
cargo run --locked --bin aus-accounting-mcp-demo
```

![Static terminal demonstration of synthetic BAS output and Division 7A loan review](https://raw.githubusercontent.com/ryanduguid/australian-accounting/main/apps/aus-accounting-mcp/docs/quick-proof.webp)

The [checked text transcript](https://github.com/ryanduguid/australian-accounting/blob/main/apps/aus-accounting-mcp/docs/quick-proof.txt)
and [proof and provenance](https://github.com/ryanduguid/australian-accounting/blob/main/apps/aus-accounting-mcp/docs/REFERENCE.md#demonstration-and-provenance)
record the expected output, limitations and asset source.

## Conformance cases

[`conformance/cases.json`](https://github.com/ryanduguid/australian-accounting/blob/main/apps/aus-accounting-mcp/conformance/cases.json) holds 33 calls. Fifteen PAYG
withholding cases take their expected amounts from the ATO's published Schedule 1
sample data, and 11 Payday Super and Division 7A cases take theirs from an ATO
example or a section worked by hand (`basis: authority`). Seven cases, including those
it leaves `UNKNOWN` or refuses, pin this server's own results, each with its reason
(`basis: self-pinned`). Another implementation can replay them; see
[conformance/README.md](https://github.com/ryanduguid/australian-accounting/blob/main/apps/aus-accounting-mcp/conformance/README.md).

## Licence and releases

Ryan Duguid's code is licensed under [AGPL-3.0-or-later](https://github.com/ryanduguid/australian-accounting/blob/main/apps/aus-accounting-mcp/LICENSE) with [section 7(b) attribution terms](https://github.com/ryanduguid/australian-accounting/blob/main/apps/aus-accounting-mcp/NOTICE). Created by Ryan Duguid. If you redistribute this work or build on it, keep the copyright notices in [NOTICE](https://github.com/ryanduguid/australian-accounting/blob/main/apps/aus-accounting-mcp/NOTICE).

Versions released before this change keep the licences they were released with, including any future grants under those terms.

Release `aus-accounting-mcp==0.5.0` provides 14 worksheets through
`australian-tax-calculators==0.2.0`, including Schedule 8 study-loan withholding,
the bounded annual Medicare levy, LITO and Division 293. The preceding 0.4.0
release provides 10 through calculators 0.1.8. From 0.10.0 the 14 run through the
`australian-tax-calculators` 1.0.0 executable instead. Release 0.11.0 serves all 66 kinds in the 1.1.0 catalogue, 0.12.0 all 102 in the 1.2.0 catalogue, 0.13.0 all 148 in the 1.4.0 catalogue, and 0.14.0 to 0.14.2 all 179 in the 2.0.0 catalogue. Release 0.15.0 serves all 179 in the 2.1.1 catalogue. Release 0.15.1 serves the same 179 in the 2.1.3 catalogue, 0.16.0 all 181 in the 2.2.0 catalogue, and 0.17.0 all 181 in the 2.3.0 catalogue. Release 0.17.2 serves the same 181 through 2.3.2 or a later 2.3 patch, 1.0.0 links 2.3.6 and both 1.0.1 and 1.0.2 link 2.3.7. See the
[worksheet release verification](https://github.com/ryanduguid/australian-accounting/blob/main/apps/aus-accounting-mcp/docs/worksheet-release.md) for the installed
package checks.

[Release notes](https://github.com/ryanduguid/australian-accounting/blob/main/apps/aus-accounting-mcp/RELEASE_NOTES.md),
[v1.0.2 release record](https://github.com/ryanduguid/australian-accounting/releases/tag/aus-accounting-mcp/v1.0.2),
[CITATION.cff](https://github.com/ryanduguid/australian-accounting/blob/main/apps/aus-accounting-mcp/CITATION.cff).

<sub>Not tax, legal or financial advice. Payday Super and Division 7A reviews are experimental and need human review before consequential accounting action; fixtures are not a lodgement. Ryan Duguid is not a registered tax agent or BAS agent. Support covers software issues reproduced with fabricated data: do not send taxpayer information or ask for advice, return preparation, tax-treatment confirmation or lodgement. See [DISCLAIMER.md](https://github.com/ryanduguid/australian-accounting/blob/main/apps/aus-accounting-mcp/DISCLAIMER.md).</sub>

<!-- mcp-name: io.github.ryanduguid/aus-accounting -->
