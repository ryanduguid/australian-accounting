# Contributing

Each component is developed, tested and released from its own directory. The root
holds a development entrypoint so a fresh clone can be set up and verified in one
command; it does not change where a component is developed or released from.

## Quick start

From a fresh clone:

```
uv sync        # install every component and the shared toolchain
just test      # every component's suite, plus the repository boundary checks
```

`just test` runs `just setup` first, which repeats `uv sync`. It is the sum of 2 parts
that can run apart, for a runner that limits each job's time: `just python-test` (the
boundary checks and each Python component's pytest) and `just rust-test` (`cargo test
--locked` in every crate). `just rust-test packages/australian-tax-calculators` tests
only the crate directories named, so each crate can be its own job.

`uv sync` creates one `.venv` at the root and installs the Python components into it
as editable workspace members. Australian Tax Calculators, Division 7A Loan
Review, ATO Benchmark Compare, Payday Super Checker and GST Review are Rust crates;
until the MCP server links them, the workspace installs the last Python
releases of the last 4, 0.3.2, 0.2.2, 0.2.3 and 0.1.0, from PyPI.

`just` is optional tooling; install it with `uv tool install rust-just`. The recipes
are `setup`, `lint`, `typecheck`, `test` and `check` (the last 3 together). Each
loops over the per-component commands in the table below, which remain the authority;
`just` runs them from one place, it does not replace them.

`just check` is the fast local pass, not a CI equivalent. It runs ruff, pyright and
pytest. CI additionally runs, per component, the dependency audit, the distribution
build, the installed-wheel and sdist smoke tests and changed-line coverage listed in
that table and in `ci-package.yml`. A green `just check` is not a green CI.

The same locked environment also supports these commands from the repository root,
after `just setup`:

```bash
uv run --locked --group dev ruff check .
uv run --locked --group dev pyright
uv run --locked --group dev pytest
```

Root pyright checks all 9 runtime packages. Root pytest runs the repository checks
and each component's existing suite in a separate process, from that component's
directory. This keeps repeated test module names and relative fixture paths
independent. It leaves out the crates `ci.yml`'s `rust` job runs, which already
run the same `cargo test` there. Component configuration and CI gates remain
authoritative.

Two consequences of the workspace are worth knowing before you run a component's
own commands:

- `uv run --locked` from a component directory now validates the root `uv.lock`,
  not the component's. Regenerate it with `uv lock` at the root after changing any
  component's dependencies, and commit it.
- The 2 Python engines pin the shared toolchain (`ruff`, `pyright`, `pytest`, `pytest-cov`,
  `coverage`, `build`) to one exact version each, so the workspace resolves them without
  an override. One
  workspace cannot hold 2 exact pins of the same tool, so keep the 2 identical when
  changing one.

## Rust engines

The 7 Rust engines under `packages/`, the `au-accounting` command in
`apps/au-accounting/`, which links them, and the LodgeiT calculator adapter in
`apps/lodgeit-calculator-adapter/` are standalone Cargo crates excluded from the
uv workspace. From a crate's directory, run `cargo fmt --check`,
`cargo clippy --locked --all-targets -- -D warnings`,
`cargo clippy --locked --all-targets --all-features -- -D warnings` and `cargo test --locked`.
`cargo build --locked --release` builds the native command. Root `just test`
and `just lint` include these checks; typecheck remains Python-only. CI calls
`ci-rust.yml` once per crate on Ubuntu and Windows, and on macOS too except on a pull
request, from the anchor workflow (the adapter from its own workflow), and keeps each platform's binary for 7 days as the archive the crate's
`[package.metadata.binstall]` names (the adapter has none: it is not released). On Ubuntu
the tests run under `cargo llvm-cov` with the crate's floor from
`.github/ci/rust_coverage_floors.json`, its measured line coverage rounded down; raise a
floor with the tests, never lower it to pass. Each engine's `tests/no_network.rs` watches a
real calculation with `strace` on Linux, which CI installs, and scans the binary for
selected network and process API names on Windows. Neither sees `io_uring` networking
or, on Windows, a network path opened as a file. The `umbrella-parity` job then runs
`apps/au-accounting/tests/parity.rs` over the engines' and `au-accounting`'s
binaries; the adapter is not part of it. CodeQL and Dependabot
include Cargo. Each crate's `cargo audit` fails a pull request or push on a vulnerability
or an unsound or yanked crate; an unmaintained crate fails only the weekly scheduled run
(Ryan's decision, 18 November 2026). `.github/ci/audit_locks.sh` then checks the same
`Cargo.lock` with OSV-Scanner, which lists advisories RustSec does not. All candidate
builds have read-only permissions.

A binary release uses Release Policy's `release-binary.yml`, which builds and attests
Windows, macOS and Linux executables for x86-64 and ARM64. The Australian Tax
Calculators' release workflow also wraps those 6 executables, byte for byte, in PyPI
wheels. The other 8 Rust projects do so for 1 tag only, their final PyPI release, which
the `if` of the workflow's `wheels` job names; every later tag skips PyPI.
`native-wheels.yml` builds those wheels with `ci-tools release-wheel`. If a final
release stops after its tag is pushed, prepare the next patch version and change that
`if` with it.

## Command routing

Run the checks from the component directory. Inside the workspace, `uv run --locked`
validates the root `uv.lock`; the component's own lockfile is what builds and releases it
on its own.

Every Python engine under `packages/` runs the same gates with the same commands. `ruff`, `pyright`
and `pytest --cov` read their scope from the engine's own `pyproject.toml` (`[tool.ruff]`,
`[tool.pyright]` and `[tool.coverage.run]`), so nothing in the commands names the engine:

```bash
uv run --locked --extra dev ruff check .
uv run --locked --extra dev pyright
uv run --locked --extra dev pytest --cov --cov-branch --cov-report=term-missing --cov-report=xml
bash ../../.github/ci/audit_locks.sh .
uv run --locked --extra dev --python 3.14 python -m build
```

`audit_locks.sh` runs a Python release's OSV-Scanner audit, at the Release Policy commit the
release workflows pin, on the `uv.lock` the release audits and the component's own. It
installs OSV-Scanner on x86-64 Linux; elsewhere, install the version its
installer names and give its path in `OSV_SCANNER_BIN`.

CI also checks that the engine's own `uv.lock` still resolves on its own. Inside the
workspace `uv lock --check` validates the root lock, so run it from a copy of the engine
outside the checkout, the same way the lockfile is regenerated below.

The [README's Components table](README.md#components) gives each engine's directory and
import package.

The 2 applications, the rates dataset and the repository boundary checks use their own
commands:

| Component | Directory | Checks |
|---|---|---|
| Aus Accounting MCP | `apps/aus-accounting-mcp/` | `uv run --locked --extra dev pytest -q --cov=aus_accounting_mcp --cov-branch --cov-report=term-missing`; `bash ../../.github/ci/audit_locks.sh .`; `uv run --locked --extra dev ruff check aus_accounting_mcp tests`; `uv run --locked --extra dev pyright aus_accounting_mcp` |
| LodgeiT calculator adapter (Rust) | `apps/lodgeit-calculator-adapter/` | `cargo fmt --check`; `cargo clippy --locked --all-targets -- -D warnings`; `cargo test --locked`. Its gates run from `.github/workflows/ci-lodgeit-adapter.yml`, not `ci.yml`. |
| AU tax rates data (Rust) | `packages/au-tax-rates-data/` | `cargo fmt --check`; `cargo clippy --locked --all-targets -- -D warnings`; `cargo test --locked`; `cargo run --locked --release -- validate`. These run in the `au-tax-rates-data` job of `.github/workflows/ci.yml` on Ubuntu and Windows, and on macOS too except on a pull request. The dataset is never released on its own. |
| Repository boundaries | `.` | `python -m unittest -v tests/test_boundaries.py tests/test_shared_blocks.py` |

The hosted connector in `tools/aus-accounting-connector/`, live at
`https://duguid.com.au/mcp`, and its core in
`apps/aus-accounting-mcp/core/` link the tax calculator, Division 7A and Payday Super
engines by path; their checks are in each README and run from
`.github/workflows/aus-accounting-connector.yml`. A change to a reply its reference
records (the calls in `tests/reference.rs`) fails the connector's `cargo test` until the
reference is recorded again: from `tools/aus-accounting-connector/`, run `RECORD_REFERENCE=1 cargo test --locked --test reference`
and commit `tests/fixtures/reference.json` with the change.

The shared toolchain is pinned to one version per tool in every engine's `pyproject.toml`,
so a gate behaves the same wherever it runs, and the workspace resolution takes the same
versions for `just`. Changing a pin means changing both, then relocking twice: `uv lock`
at the root, which is what CI validates, and each engine's own lockfile, which is what
builds and releases it alone. Inside the workspace `uv lock` always writes the root lock,
so an engine's own lockfile is regenerated from a copy of the engine outside it:

```bash
tmp=$(mktemp -d) && cp -r packages/<engine>/. "$tmp" && (cd "$tmp" && uv lock) \
  && cp "$tmp/uv.lock" packages/<engine>/uv.lock
```

## CI routing

Dependabot runs one Python update job at the workspace root. All 10 components
share that resolution, so separate component jobs can propose conflicting exact
toolchain pins or fail to update the root lockfile. Keep Python updates grouped
at `/`.
Dependabot updates the workspace lock; before merging a dependency PR, regenerate
each affected component's standalone release lock using the procedure above.
The existing component lock checks remain required.

`ci.yml` is the anchor workflow. It carries no path filter, so its required checks always
report, and it runs 2 things: the MCP application's own gates, and one call of the
reusable `ci-package.yml` for each engine, from a package-name matrix.
The `root-checks` job in `boundaries.yml` runs the exact root lock, ruff, pyright and
pytest commands on Ubuntu with Python 3.15, shellcheck over the tracked shell scripts
and actionlint over the workflows. Before pytest it builds the calculators executable,
which the MCP application's suite runs. The adapter's jobs run in their own
workflow with a `lodgeit-gates` result check, keeping the MCP application's existing
release-check names unchanged. Branch protection requires one aggregate per
workflow, `tests-gates`, `boundaries-gates`, `lodgeit-gates`, `public-fixtures-gates`
and `codeql-gates`, plus the `CodeQL` results check and `Attribution policy`. Each
aggregate also fails when a job in its workflow is missing from its `needs`, or when
a pull request removes a job without adding a `# removed-jobs: <job>` comment, at the
start of a line, to that workflow (`release-policy check-gates`). Release callers select these aggregates as
well as the named component jobs.

A pull request runs fewer systems than any other event:

| Jobs | Pull request | Push to `main`, weekly and manual runs |
|---|---|---|
| Crate and adapter checks (`check` in `ci-rust.yml`) | Ubuntu and Windows, for the crates selected | Ubuntu, Windows and macOS, for every crate |
| `au-accounting` parity | Ubuntu, for the engines selected | Ubuntu, Windows and macOS, for every linked engine |
| MCP application Python tests | Ubuntu on 3.14, and on 3.15 when the change affects the application | Ubuntu on 3.14 and 3.15, Windows and macOS on 3.14 |

When a change needs macOS, or Windows for parity or the MCP application, run the whole
workflow on its branch before merging. A manual run applies no path selection:

```bash
gh workflow run ci.yml --ref <branch>
gh workflow run ci-lodgeit-adapter.yml --ref <branch>   # the adapter's crate checks
```

`boundaries.yml`, `joined-fixtures.yml`, `devcontainer.yml` and `llms.yml` also run
weekly on `main`, so a change outside the repository that breaks one shows without a push.

For engines with held files, the Python 3.14 test job filters its existing coverage
data to those files and applies the 100% changed-line branch-coverage gate. The
release callers require that test job; no second pytest run is needed.

- `ci-package.yml` gives every engine the same gates from the engine's own directory,
  the same definition `ryanduguid/accounting-review-pipeline` uses for its components: a
  check that the engine's own `uv.lock` resolves on its own, `ruff`, `pyright`, `pytest` with
  branch coverage on Python 3.14 and 3.15 (the floor and ceiling of the declared
  `requires-python`), an OSV-Scanner dependency audit, and a build of the distribution
  followed by an install of the one built wheel into a clean environment, an import of
  the engine from it, and the engine's own wheel smoke script.
- The path filter is applied inside each call, by `ci-tools select-package`, rather
  than on the trigger. A change under `packages/<engine>/` runs that engine and skips the
  rest; a change to a root policy file (`AGENTS.md`, `CONTRIBUTING.md`, `README.md`,
  `SECURITY.md`, `IMPORTS.md`, `.editorconfig`, `.gitignore`, `.mailmap`, `.gitattributes`),
  to a root workspace file (`pyproject.toml`, `uv.lock`, `justfile`) or to anything under
  `.github/` runs every engine. The root workspace files are in that list because the root
  `uv.lock` is what `uv run --locked` validates from inside every component directory. A
  run with no usable comparison point, such as a dispatch or a new branch, runs every engine.
  Git paths use NUL delimiters so Unicode, tabs and newlines remain intact; malformed
  input also runs every engine.
  On a push to `main`, an engine whose pyproject version has no `<engine>/v<version>` tag
  yet also runs, whatever changed, so its release can be tagged on `main`'s head.
- Each engine's Linux test matrix runs on every pull request. Its gates job requires
  that matrix to pass and allows the other jobs to skip when their paths are unchanged.
  The required `tests-gates` check depends on every engine's workflow call.
- Codecov requires a fresh 100% report from each Python component, and holds the
  whole repository to the project target in `codecov.yml`. The MCP application and
  lodgment calendar each upload their Linux Python 3.14 report on pull requests and
  pushes to `main`. Each Rust crate uploads the Linux report of its coverage run under
  its own flag (`<crate>-rust` for those 2), and a crate that did not run carries its
  last report forward.
- Application jobs use `ci-tools app-ci` (tools/ci-tools) to select PR changes. An application's own
  files, its engine dependencies, root tests, shared policy and workspace files, and any
  unknown path or comparison run its complete checks. For known unrelated paths, the MCP
  application's Linux Python 3.14 test still runs and its other checks can skip.
  The MCP application includes its 4 engine dependencies; the
  adapter includes the 2 engines its trials link. Root pytest checks these
  dependency lists against each application's manifest on every change. The aggregate requires a
  successful selection and exactly the corresponding successful or skipped app jobs.
  Every main push and manual run executes all app checks, preserving release evidence.
- The `crates` job selects the `rust` crate calls and `umbrella-parity` the same way.
  A change to a crate runs it and the crates that link it. A change to a workflow,
  `.github/ci/`, `pyproject.toml`, `justfile` or an unknown path runs them all. These
  affect no crate: the other components' paths, root `tests/`, `tools/`, the root
  `README.md`, `CONTRIBUTING.md`, `SECURITY.md`, `AGENTS.md`, `IMPORTS.md`, `llms.txt`,
  `server.json` and `uv.lock`, `.github/dependabot.yml`, `.github/assets/` and
  `.github/mutation-score/`. Root pytest checks that those crates link only each other
  by path. `tests-gates` holds each selection to its own jobs, and every main push and
  manual run executes all of them.
- `devcontainer.yml`, `glama-badges.yml` and `readme-quick-start.yml` have no pull request
  path filter, so `devcontainer-gates`, `glama-badges-gates` and `readme-quick-start-gates`
  report on every pull request. Each changes job passes its former trigger paths to
  `ci-tools app-ci` in `CI_PATHS`. A pull request runs the other jobs only when its merge
  changes one of those paths or what changed is unknown; any other run executes them all.
- `.github/ci/<engine>/checks.sh` holds an engine's own source guards, and
  `.github/ci/<engine>/smoke.sh` its checks against the built wheel. Both are optional.
- `boundaries.yml` and `codeql.yml` run on every change.
- The `ci-tools` job in `boundaries.yml` runs `ci-tools orphan-tests`, which reads the workflows
  and fails on a tracked test file or crate that no workflow step runs. A new test
  location needs a step that runs it; a deliberate exception goes in
  `.github/ci/orphan_tests_allowed.txt` with its reason. The check reads only the
  forms its module documentation lists and stops on a test step that uses any other; extend
  that grammar exactly when a workflow needs a new form. It guarantees that a
  credited target runs in any CI run in which the crediting job runs and passes.
  A failing step turns CI red, which puts it outside that scope only when
  `continue-on-error` is absent, so the check stops on `continue-on-error`.
- The `ci-tools` tests refuse a `curl` or `wget` in a workflow, composite action or
  `.github/ci/` file that can follow a redirect without `--proto '=https'` and
  `--proto-redir '=https'`. Options read from a config file, an array or an unquoted
  variable count as ones that may follow a redirect, so quote a variable that holds an
  address. `wget` cannot be held to HTTPS, so it needs `--max-redirect=0`. The tests read
  commands that name the program: they cannot see one run through a variable, an option
  inside a quoted variable or a `.curlrc`.
- Only root workflows run; component directories carry no workflow files.

## Rules

`tools/fixture-screen` runs in `boundaries.yml` on every pull request and push to
`main`. It fails on a checksum-valid TFN, ABN, ACN or Medicare number in any tracked
file, and on a zip archive it cannot read. It reads UTF-8 text as it is, each part of
a zip archive such as an xlsx workbook, and the printable runs of any other binary
file. A match is skipped only when its first and last digit groups are both inside
numbers: a hexadecimal token of 16 or more characters, a `0x` literal, a float's
exponent or a percentage. Use a value whose check digit fails, or list a documented
test value for its file, with its reason, in
`tools/fixture-screen/tests/synthetic-identifiers.txt`. It uses evatt's detectors
from `ryanduguid/accounting-review-pipeline`, pinned to one commit.

`secrets.yml` runs the shared secrets scan from `ryanduguid/release-policy`
(betterleaks) with `.gitleaks.toml`, and the `au-bank-account` rule it extends
from `.github/secrets-rules.toml` matches a made-up bank detail as readily as a
real one. It looks on one
line for a label, `BSB` or `account number` (any case; `account no` and
`account_number` count, so a JSON key or a function name such as
`validate_account_number_format` is a label), then up to 20 characters that
are not digits, then 3 digits, an optional space or hyphen and 3 more digits,
or a run of 6 to 10 digits. In a test or fixture, keep such a value off the
line that holds the label, for example in a parametrised list, or use a value
the rule does not match, such as `12-3456` or `12345`. The pull request scan
reads every commit, so a match in an earlier commit fails the check even after
a later commit removes it: rebuild the branch without that commit. For this
rule, only the fixture screen's own tests are allowlisted, and a new allowlist
entry must reach `main` in its own pull request first.

`joined-fixtures.yml` checks the close-to-forecast, quarter and WIP-to-cash examples
on pull requests, pushes to `main`, weekly and manual runs, on Linux and Windows.
It uses this repository's proposed
checkout with full commit pins for Accounting Review Pipeline and OzFPA.
Update companion pins deliberately when adopting compatible changes.

`readme-quick-start.yml` follows the root README's "Try one contribution" in an empty
directory: it downloads the linked synthetic CSV, runs the README's `uvx` command and
checks the verdict and due date its **Output:** line states, then the exit 2 it
promises without `--confirm-remittance-only`. It runs on README changes, pushes to
`main` that change the README, manual runs and weekly, so a moved CSV or a pinned
release that stops matching the README surfaces without a README edit.
Its `server` job runs `.github/ci/test_server_command.py` on x86-64 Windows and Linux, macOS
and ARM Linux. The README's MCP server command must resolve from wheels on 6 platforms and
complete a `payg_withholding` worksheet over stdio, or name the missing executable where PyPI
has no calculators wheel. A wheel built from the checkout must do the same through `uvx` and
`uv tool install`. It also runs when the MCP application's `pyproject.toml` or tax adapter
changes.

`calculators-install.yml` runs the one-command install of the
`australian-tax-calculators` release that its README's Install section gives (the
MCP application's `CONTRIBUTING.md` must give the same commands) on Linux and Windows,
with no GitHub sign-in, through `.github/ci/check_calculators_install.sh` and `.ps1`: the installed
executable must report the tag's version, and the same command with the archive or
`SHA256SUMS` altered in transit must refuse and install nothing. It runs when those
documents, scripts or the workflow change, on pushes to `main` that change them,
manually and weekly. A pull request or push that names this checkout's own version
passes without installing until that version is published. It is not a required check
and publishes nothing. Both
checkers name the reviewed release-policy commit and refuse a README pinned to
another, so a new installer pin changes both documents and both checkers.

The existing [joined example driver](https://github.com/ryanduguid/accounting-review-pipeline/blob/3dcb5304f4c67c01de98b34638999b5f274d1810/packages/monthly-close-control-plane/docs/utility-workflows.md)
checks both fabricated thirteen-week cash scenarios and retains REVIEW findings.
Processes and fresh environments stay separate; workspace locks remain authoritative.
Separate operating-system artefacts retain fabricated results, failure diagnostics,
the escaped summary, success manifest and replay record for seven days. No private
checkout or secret is needed. Linux keeps the `public-fixtures` check name; configure
the added `public-fixtures (Windows)` check separately if it should block merges.

`context7.json` tells [Context7](https://context7.com/docs/library-owners) which
folders hold the component documentation and gives coding agents rules on
calculation scope, refusals and privacy. It submits, claims and refreshes nothing. `tests/test_context7.py`
checks it against Context7's published schema and holds the commands its rules name
to the tax calculators' command table, so update the rules when a withholding command
or a `pay_date` argument is added.

- Keep a change inside one component unless it is a root policy or workflow change.
- Do not move, rename or refactor a component in the same change that alters its
  behaviour.
- The root `pyproject.toml`, `uv.lock` and `justfile` are a development entrypoint
  only. The root is a virtual uv workspace: no root distribution, no root version, no
  root runtime dependency, nothing published from the root. Never add a root package,
  a shared runtime library, a unified version or a code generator.
- The workspace redirects the MCP application's lodgment-calendar dependency to the
  checked-out source for development. It does not change the dependency direction.
  The exact pins in `apps/aus-accounting-mcp/pyproject.toml` stay authoritative, uv
  sources are development metadata and are never written into a built distribution,
  and engines still depend on nothing in this repository.
- Engines must not import the MCP application or each other, and production code must
  not use relative imports that leave the component directory. One shared `.venv` makes
  every component importable from every other; `tests/test_boundaries.py` is what keeps
  that from becoming a dependency, and it runs on every change.
- Use fabricated data only, and follow the component's own `CONTRIBUTING.md` and
  `SECURITY.md`.

## Releases

A release covers one component, from `main`, on the annotated namespaced tag
`<component>/vX.Y.Z`, where `<component>` is both the final segment of the component
directory and the normalised distribution name. The tag triggers only
`.github/workflows/release-<component>.yml`, which calls the pinned Release Policy
reusable workflow with that component's `source-directory` and `tag-prefix`. The policy
checks the tag, the `main` commit, the clean tree, the component's `RELEASE_NOTES.md`
header (`# vX.Y.Z` on the first line), the lockfile and the distribution identity, then
builds, attests and publishes the GitHub release. Every Python component workflow then publishes the
exact attested distribution to PyPI under the component's own `pypi-<component>`
environment and trusted publisher. The MCP application additionally publishes to the MCP
Registry through `publish-mcp.yml`.

| Component | Tag | Workflow | Version source | PyPI environment |
|---|---|---|---|---|
| aus-accounting-mcp | `aus-accounting-mcp/vX.Y.Z` | `release-aus-accounting-mcp.yml` | `pyproject.toml` | `pypi-aus-accounting-mcp` |
| lodgment-calendar (Python) | `lodgment-calendar/v0.Y.Z` | `release-lodgment-calendar.yml` | `pyproject.toml` | `pypi-lodgment-calendar` |
| lodgment-calendar (Rust) | `lodgment-calendar/vX.Y.Z`, from v1 | `release-lodgment-calendar.yml`, GitHub Releases, and PyPI wheels for v1.0.3 only | `Cargo.toml` and `VERSION` | `pypi-lodgment-calendar` |
| the-exchequer-tally (Rust) | `the-exchequer-tally/vX.Y.Z` | `release-the-exchequer-tally.yml`, GitHub Releases, and PyPI wheels for v1.0.3 only | `Cargo.toml` and `VERSION` | `pypi-the-exchequer-tally` |
| solomons-sword (Rust) | `solomons-sword/vX.Y.Z` | `release-solomons-sword.yml`, GitHub Releases, and PyPI wheels for v1.1.2 only | `Cargo.toml` and `VERSION` | `pypi-solomons-sword` |
| the-wip-tally (Rust) | `the-wip-tally/vX.Y.Z` | `release-the-wip-tally.yml`, GitHub Releases, and PyPI wheels for v1.0.2 only | `Cargo.toml` and `VERSION` | `pypi-the-wip-tally` |
| australian-tax-calculators (Rust) | `australian-tax-calculators/vX.Y.Z` | `release-australian-tax-calculators.yml`, GitHub Releases, then the release's own executables as PyPI wheels | `Cargo.toml` and `VERSION` | `pypi-australian-tax-calculators` |
| div7a-loan-review (Rust) | `div7a-loan-review/vX.Y.Z` | `release-div7a-loan-review.yml`, GitHub Releases, and PyPI wheels for v1.0.2 only | `Cargo.toml` and `VERSION` | `pypi-div7a-loan-review` |
| ato-benchmark-compare (Rust) | `ato-benchmark-compare/vX.Y.Z` | `release-ato-benchmark-compare.yml`, GitHub Releases, and PyPI wheels for v1.0.3 only | `Cargo.toml` and `VERSION` | `pypi-ato-benchmark-compare` |
| payday-super-checker (Rust) | `payday-super-checker/vX.Y.Z` | `release-payday-super-checker.yml`, GitHub Releases, and PyPI wheels for v1.0.2 only | `Cargo.toml` and `VERSION` | `pypi-payday-super-checker` |
| gst-review (Rust) | `gst-review/vX.Y.Z` | `release-gst-review.yml`, GitHub Releases, and PyPI wheels for v1.2.1 only | `Cargo.toml` and `VERSION` | `pypi-gst-review` |

Use the [native release procedure](packages/lodgment-calendar/NATIVE.md#release)
for the Rust calendar. Tag and push Python releases with `just release <component>...`
from the repository root, with `gh`
authenticated with Administration read access. Before tagging anything it refuses unless
release immutability is enabled and every named component has a release workflow, a
`RELEASE_NOTES.md` header for its pyproject version, no tag locally or on GitHub, no
GitHub or PyPI release of that version, and a successful job for each of its
`required-checks` in the push runs of `main`'s head. It then tags `main`'s head and releases the
components in the order given, pushing each tag on its own: GitHub creates no push event,
so starts no workflow, for any tag when more than 3 tags arrive in one push ([events that
trigger
workflows](https://docs.github.com/en/actions/reference/workflows-and-actions/events-that-trigger-workflows#push)).
The next tag waits until the previous release run succeeds, and the first failure stops
the run and lists the components left untagged. Release an engine before an MCP release
that pins it. `--dry-run` runs the checks and tags nothing. `just release` reads a
`pyproject.toml`, so it releases the Python components only: push a Rust binary release's
annotated tag on `main`'s head by hand, once that commit's push runs have passed the
workflow's `required-checks`.

Do not merge to `main` until `just release` finishes. Every tag is made on the same `main`
commit, and Release Policy's first job requires that commit to be `main`'s head, so a merge
before the last tag's run is under way stops the remaining releases. Once a run is past that
job, a merge stops it only if it changes that component's source directory or its release
workflow. A stopped version cannot be reused, because a pushed tag cannot be deleted.

`weekly-release-rehearsal.yml` dry-runs each Rust binary release on `main` every week,
and by hand, one at a time. A dry run builds, tests and attests every platform's
executables and publishes nothing. The rehearsal fails with a list of the releases that
did not pass. When you add a binary release, add its workflow to that list.

Nothing publishes from a
contribution branch, and no tag or release is created without explicit approval.

## Release checks

The release caller names the component checks that must have succeeded for the
exact release commit on `main`. It advances the policy SHA, `required-checks`
and `actions: read` together. Skipped, missing, cancelled or failed checks block
publication, including component tests skipped by a path filter. Every caller also
requires `tests-gates`, `boundaries-gates`, `lodgeit-gates`, `public-fixtures-gates`
and `codeql-gates`, so a failure on `main` in any job they hold blocks every release.
An aggregate gates job cannot replace the component checks. Before tagging, choose a main-branch
commit with successful component CI; a successful run for an older commit is
not evidence for the release. Once the version bump is on `main`, every push to
`main` runs that component until its tag exists, so `main`'s head carries the
checks as soon as its push CI passes. Tags and publication still require explicit approval.
