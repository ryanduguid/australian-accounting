# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""Rust owns its checks, command and release format independently of Python."""
import tomllib
import unittest
from pathlib import Path

from test_boundaries import (
    DATASETS,
    NATIVE_CANDIDATES,
    ROOT,
    RUST_APPLICATIONS,
    RUST_ENGINES,
)

# The Python import package each port removed.
REMOVED_IMPORTS = {
    "the-exchequer-tally": "edwinnixon",
    "solomons-sword": "louisgoldberg",
    "the-wip-tally": "wiptally",
    "australian-tax-calculators": "austaxcalc",
    "div7a-loan-review": "div7aloan",
    "ato-benchmark-compare": "atobenchmark",
    "payday-super-checker": "paydaysuper",
    "gst-review": "gstreview",
}
# Crates release-policy's release-binary.yml publishes as executables.
BINARY_RELEASES = {"australian-tax-calculators", "solomons-sword", "the-exchequer-tally"}
# The line each audit step ends with: cargo-audit 0.22.2 prints one of these and
# exits 0 when it cannot fetch, open or read the crates.io index.
UNCHECKED_YANKED = (
    "! grep -qE \"couldn't (check if the package is yanked|update crates.io index|"
    "open crates.io index)\" \"$RUNNER_TEMP/audit.log\""
)
# Runtime crates an engine may use; none is another engine or a path dependency.
ALLOWED_DEPENDENCIES = {"num-bigint", "num-integer", "num-traits", "serde_json", "jiff", "sha2"}


class RustEngineTests(unittest.TestCase):
    def test_component_and_root_routing(self):
        root = tomllib.loads((ROOT / "pyproject.toml").read_text())
        self.assertEqual(set(REMOVED_IMPORTS), set(RUST_ENGINES.values()))
        for component, name in RUST_ENGINES.items():
            with self.subTest(component=component):
                directory = ROOT / component
                cargo = tomllib.loads((directory / "Cargo.toml").read_text())
                self.assertEqual(cargo["package"]["name"], name)
                self.assertFalse((directory / "pyproject.toml").exists())
                self.assertFalse((directory / REMOVED_IMPORTS[name]).exists())
                self.assertTrue((directory / "src/main.rs").is_file())
                self.assertIn(component, root["tool"]["uv"]["workspace"]["exclude"])
                # The engine is standalone: no engine/application/path dependency can sneak in.
                self.assertLessEqual(set(cargo["dependencies"]), ALLOWED_DEPENDENCIES)
                for value in cargo["dependencies"].values():
                    self.assertNotIn("path", value if isinstance(value, dict) else {})

    def test_binstall_metadata_names_the_ci_archive_layout(self):
        # ci-rust.yml packages <crate>-<version>-<target>/<bin> as .tgz, or .zip on
        # Windows; every crate's binstall metadata must name that layout, except a
        # crate with a binary release, whose archives hold <bin> at the top level
        # as .tar.gz, or .zip on Windows.
        layout = {
            "pkg-url": "{ repo }/releases/download/{ name }/v{ version }/{ name }-{ version }-{ target }{ archive-suffix }",
            "bin-dir": "{ name }-{ version }-{ target }/{ bin }{ binary-ext }",
            "pkg-fmt": "tgz",
            "overrides": {"x86_64-pc-windows-msvc": {"pkg-fmt": "zip"}},
        }
        released = {**layout, "bin-dir": "{ bin }{ binary-ext }"}
        workflow = (ROOT / ".github/workflows/ci-rust.yml").read_text()
        self.assertIn('base="$CRATE-$version-$target"', workflow)
        self.assertIn('7z a -tzip "$base.zip" "$base"', workflow)
        self.assertIn('tar -C dist -czf "dist/$base.tgz" "$base"', workflow)
        for component in [*RUST_ENGINES, "apps/au-accounting"]:
            with self.subTest(component=component):
                manifest = tomllib.loads((ROOT / component / "Cargo.toml").read_text())
                package = manifest["package"]
                binary_release = package["name"] in BINARY_RELEASES
                expected = released if binary_release else layout
                self.assertEqual(package["repository"], "https://github.com/ryanduguid/australian-accounting")
                self.assertEqual(package["metadata"]["binstall"], expected)
                binary = manifest.get("bin", [{"name": package["name"]}])[0]["name"]
                for target in ("x86_64-unknown-linux-gnu", "aarch64-apple-darwin", "x86_64-pc-windows-msvc"):
                    metadata = package["metadata"]["binstall"]
                    fmt = metadata.get("overrides", {}).get(target, {}).get("pkg-fmt", metadata["pkg-fmt"])
                    suffix = {"tgz": ".tar.gz" if binary_release else ".tgz", "zip": ".zip"}[fmt]
                    extension = ".exe" if target.endswith("windows-msvc") else ""
                    url, binary_path = metadata["pkg-url"], metadata["bin-dir"]
                    values = {"repo": package["repository"], "name": package["name"],
                              "version": package["version"], "target": target,
                              "archive-suffix": suffix, "bin": binary, "binary-ext": extension}
                    for key, value in values.items():
                        url = url.replace("{ " + key + " }", value)
                        binary_path = binary_path.replace("{ " + key + " }", value)
                    base = f"{package['name']}-{package['version']}-{target}"
                    self.assertEqual(url, f"{package['repository']}/releases/download/{package['name']}/v{package['version']}/{base}{suffix}")
                    folder = "" if binary_release else f"{base}/"
                    self.assertEqual(binary_path, f"{folder}{binary}{extension}")

    def test_umbrella_links_every_engine_by_path(self):
        cargo = tomllib.loads((ROOT / "apps/au-accounting/Cargo.toml").read_text())
        engines = {name: dep for name, dep in cargo["dependencies"].items()
                   if name not in {"serde", "serde_json"}}
        self.assertEqual(engines, {name: {"path": f"../../{component}"} for component, name in RUST_ENGINES.items()})
        source = (ROOT / "apps/au-accounting/src/main.rs").read_text()
        for name in RUST_ENGINES.values():
            self.assertIn(name.replace("-", "_") + "::", source)

    def test_cargo_ci_security_and_publisher_boundary(self):
        workflows = ROOT / ".github/workflows"
        caller = (workflows / "ci.yml").read_text()
        self.assertIn(
            "needs: [changes, packages, crates, rust, umbrella-parity, dependency-policy, test, dependency-audit, lint]",
            caller,
        )
        workflow = (workflows / "ci-rust.yml").read_text()
        for gate in ("cargo fmt --check", "cargo clippy --locked --all-targets -- -D warnings", "cargo clippy --locked --all-targets --all-features -- -D warnings", "cargo test --locked", "cargo build --locked --release", "cargo audit", "cargo llvm-cov --locked --fail-under-lines"):
            self.assertIn(gate, workflow)
        self.assertIn("os: [ubuntu-latest, windows-latest, macos-latest]", workflow)
        self.assertNotIn("contents: write", workflow)
        self.assertNotIn("id-token: write", workflow)
        self.assertIn("language: rust", (workflows / "codeql.yml").read_text())
        for name in RUST_ENGINES.values():
            with self.subTest(engine=name):
                release = workflows / f"release-{name}.yml"
                self.assertEqual(release.exists(), name in BINARY_RELEASES)
                if name in BINARY_RELEASES:
                    # Only the pinned policy workflow, which holds the write scopes
                    # in its publisher job, releases a crate; nothing reaches crates.io.
                    text = release.read_text()
                    self.assertRegex(text, r"(?m)^    uses: ryanduguid/release-policy/"
                                           r"\.github/workflows/release-binary\.yml@[0-9a-f]{40}$")
                    self.assertIn(f"tag-prefix: {name}\n", text)
                    self.assertIn(f"source-directory: packages/{name}\n", text)
                    # The policy refuses a tag unless these agree with the literal
                    # Cargo.toml version and the toolchain names an exact patch.
                    directory = ROOT / "packages" / name
                    version = tomllib.loads((directory / "Cargo.toml").read_text())["package"]["version"]
                    self.assertEqual((directory / "VERSION").read_text(), f"{version}\n")
                    notes = (directory / "RELEASE_NOTES.md").read_text()
                    self.assertTrue(notes.startswith(f"# v{version}\n"))
                    toolchain = tomllib.loads((directory / "rust-toolchain.toml").read_text())
                    self.assertRegex(toolchain["toolchain"]["channel"], r"^\d+\.\d+\.\d+$")

    def test_every_cargo_audit_denies_unmaintained_crates_only_on_its_weekly_run(self):
        # Ryan, 18 November 2026: a vulnerability, an unsound or a yanked crate fails
        # every run; an unmaintained crate fails only the scheduled run.
        audit = "cargo audit ${{ github.event_name == 'schedule' && '--deny warnings' || '--deny unsound --deny yanked' }}"
        for path in sorted((ROOT / ".github/workflows").glob("*.yml")):
            text = path.read_text()
            if "cargo audit" in text:
                with self.subTest(workflow=path.name):
                    self.assertEqual(text.count("cargo audit"), text.count(audit))
                    # cargo-audit exits 0 when its yanked lookup fails; the step must not.
                    self.assertEqual(text.count(audit), text.count(UNCHECKED_YANKED))
            if ("cargo audit" in text and "workflow_call:" not in text) or "uses: ./.github/workflows/ci-rust.yml" in text:
                with self.subTest(workflow=path.name, trigger="schedule"):
                    self.assertIn("  schedule:\n", text)

    def test_crate_lists_follow_the_manifests(self):
        # The Cargo.toml files are the one list of Rust crates. CI and the justfile
        # derive theirs; the lists that cannot be derived must match them.
        # tools/ci-tools lists every one of these, or stops; its tests check the rows.
        directories = {manifest.parent.relative_to(ROOT).as_posix()
                       for manifest in [*ROOT.glob("packages/*/Cargo.toml"), *ROOT.glob("apps/*/Cargo.toml")]}
        self.assertEqual(directories, set(RUST_ENGINES) | set(DATASETS) | set(RUST_APPLICATIONS) | NATIVE_CANDIDATES | {"apps/au-accounting"})
        root = tomllib.loads((ROOT / "pyproject.toml").read_text())
        exclude = root["tool"]["uv"]["workspace"]["exclude"]
        self.assertEqual(len(exclude), len(set(exclude)))
        self.assertEqual(set(exclude), directories - NATIVE_CANDIDATES)
        # Dependabot's directories key takes globs, but GitHub does not document
        # what a glob matching a directory without a Cargo.toml does, so the list
        # stays explicit: every crate, every crate's fuzz harness, every crate's
        # WebAssembly wrapper and every tool crate.
        fuzz = {manifest.parent.relative_to(ROOT).as_posix()
                for manifest in [*ROOT.glob("packages/*/fuzz/Cargo.toml"), *ROOT.glob("apps/*/fuzz/Cargo.toml")]}
        wasm = {manifest.parent.relative_to(ROOT).as_posix() for manifest in ROOT.glob("packages/*/wasm/Cargo.toml")}
        tools = {manifest.parent.relative_to(ROOT).as_posix() for manifest in ROOT.glob("tools/*/Cargo.toml")}
        cargo = dependabot_directories("cargo", (ROOT / ".github/dependabot.yml").read_text())
        self.assertEqual(len(cargo), len(set(cargo)))
        self.assertEqual(set(cargo), {f"/{d}" for d in directories | fuzz | wasm | tools})
        workflows = ROOT / ".github/workflows"
        caller = (workflows / "ci.yml").read_text()
        self.assertIn("matrix: ${{ fromJSON(needs.crates.outputs.ci-matrix) }}", caller)
        # A crate with its own caller workflow is checked there, not again in ci.yml.
        self.assertIn("package: lodgeit-calculator-adapter\n", (workflows / "ci-lodgeit-adapter.yml").read_text())
        self.assertIn('pattern: "${{ needs.crates.outputs.parity }}-${{ matrix.os }}"', caller)
        for directory in sorted(directories):
            # A native candidate's Python component keeps its own CI callers.
            if directory in NATIVE_CANDIDATES:
                continue
            with self.subTest(crate=directory):
                self.assertNotIn(f"package: {Path(directory).name}\n", caller)
        self.assertIn("      windows-coverage: ${{ matrix.windows-coverage }}\n", caller)

    def test_mcp_candidate_archive_inputs_reach_ci(self):
        # tools/ci-tools/tests/rust_crates.rs checks the candidate's row.
        caller = (ROOT / ".github/workflows/ci.yml").read_text()
        for key in ("extra-binaries", "extra-examples", "candidate-files", "candidate-test"):
            self.assertIn(f"      {key}: ${{{{ matrix.{key} }}}}", caller)

    def test_dependabot_reader_sees_every_directory(self):
        base = ("version: 2\nupdates:\n  - package-ecosystem: cargo\n    directories:\n"
                "      - /packages/a\n      - /packages/b\n    schedule:\n      interval: weekly\n")
        self.assertEqual(dependabot_directories("cargo", base), ["/packages/a", "/packages/b"])
        hidden = {
            "after a comment": base.replace("      - /packages/b\n", "      - /packages/b\n      # more\n      - /packages/c\n"),
            "with a trailing comment": base.replace("/packages/b\n", "/packages/b  # note\n      - /packages/c\n"),
            "in a second entry": base + "  - package-ecosystem: cargo\n    directory: /packages/c\n",
        }
        for case, text in hidden.items():
            with self.subTest(case=case):
                self.assertIn("/packages/c", dependabot_directories("cargo", text))
                self.assertNotIn("/packages/b  # note", dependabot_directories("cargo", text))
        unsupported = {
            "flow style": base.replace('    directories:\n      - /packages/a\n      - /packages/b\n', '    directories: ["/packages/a"]\n'),
            "nested": base.replace("      - /packages/b\n", "      - /packages/b\n        - /packages/c\n"),
        }
        for case, text in unsupported.items():
            with self.subTest(case=case), self.assertRaises(ValueError):
                dependabot_directories("cargo", text)


def dependabot_directories(ecosystem: str, text: str) -> list[str]:
    """Every directory the dependabot.yml entries for ecosystem name, without a YAML parser.

    Blank and comment lines are skipped; a directories list in any other shape fails.
    """
    directories = []
    for entry in text.split("\n  - ")[1:]:
        lines = entry.splitlines()
        if lines[0].strip() != f"package-ecosystem: {ecosystem}":
            continue
        listing = False
        for line in lines[1:]:
            value = "" if line.strip().startswith("#") else line.split(" #", 1)[0].strip()
            if not value:
                continue
            if value.startswith("directory:"):
                directories.append(value.removeprefix("directory:").strip())
                listing = False
            elif value.startswith("directories:"):
                if value != "directories:":
                    raise ValueError(f"unsupported directories value: {line!r}")
                listing = True
            elif listing and line.startswith("      - "):
                directories.append(value.removeprefix("- ").strip())
            elif listing and line.startswith("      "):
                raise ValueError(f"unsupported directories line: {line!r}")
            else:
                listing = False
    return directories
