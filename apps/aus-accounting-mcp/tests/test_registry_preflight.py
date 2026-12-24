# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""The registry preflight: what it must refuse before mcp-publisher ever runs."""

from __future__ import annotations

import importlib.util
import io
import json
import os
import re
import shutil
import subprocess
from email.message import Message
from pathlib import Path
from unittest.mock import MagicMock
from urllib.error import HTTPError, URLError
from urllib.parse import unquote, urlsplit

import pytest

from repository_root import repository_root

APP = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location(
    "registry_preflight", APP / "scripts" / "registry_preflight.py"
)
assert SPEC is not None and SPEC.loader is not None
preflight = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(preflight)

NAME = "aus-accounting-mcp"
VERSION = "9.9.9"
DIGEST = "ab" * 32
SERVER_TAG = f"{NAME}/v{VERSION}"
BUNDLE_TAG = f"{NAME}-bundle-v{VERSION}"
README = (
    f"Release `{NAME}==0.1.0` added worksheets.\n\n"
    f"uvx {NAME}@{preflight.FINAL_PYPI}\n"
    f'"args": ["{NAME}@{preflight.FINAL_PYPI}"]\n'
)


def server(**overrides: object) -> dict[str, object]:
    document: dict[str, object] = {
        "name": preflight.SERVER_NAME,
        "version": VERSION,
        "remotes": [{"type": "streamable-http", "url": preflight.REMOTE_URL}],
        "packages": [package()],
    }
    document.update(overrides)
    return document


def package(**overrides: object) -> dict[str, object]:
    base: dict[str, object] = {
        "registryType": "mcpb",
        "identifier": preflight.bundle_url(VERSION),
        "transport": {"type": "stdio"},
    }
    base.update(overrides)
    return base


def release(tag: str) -> dict[str, object]:
    return {
        "tag_name": tag,
        "draft": False,
        "prerelease": False,
        "published_at": "2026-10-17T00:00:00Z",
        "assets": [
            {"name": "SHA256SUMS", "digest": f"sha256:{'cd' * 32}"},
            {"name": f"{NAME}-{VERSION}.mcpb", "digest": f"sha256:{DIGEST}"},
        ],
    }


class FakeGitHub:
    """Serves the 2 fabricated releases; records every URL asked for."""

    def __init__(self) -> None:
        self.releases = {tag: release(tag) for tag in (SERVER_TAG, BUNDLE_TAG)}
        self.urls: list[str] = []

    def __call__(self, url: str) -> object:
        self.urls.append(url)
        tag = unquote(url.rpartition("/")[2])
        if tag not in self.releases:
            raise preflight.PreflightError(f"{url}: HTTP 404")
        return self.releases[tag]


def write_tree(tmp_path: Path, document: dict[str, object] | None = None) -> Path:
    (tmp_path / "VERSION").write_text(f"{VERSION}\n", encoding="utf-8")
    (tmp_path / "README.md").write_text(README, encoding="utf-8")
    (tmp_path / "server.json").write_text(
        json.dumps(document if document is not None else server()), encoding="utf-8"
    )
    return tmp_path


def test_the_committed_server_json_binds_to_the_committed_version() -> None:
    version = (APP / "VERSION").read_text(encoding="utf-8").strip()
    for path in (APP / "server.json", repository_root() / "server.json"):
        document = json.loads(path.read_text(encoding="utf-8"))
        assert "fileSha256" not in preflight.registry_package(document, version)


def test_the_registry_accepts_the_shape_of_the_bundle_url() -> None:
    # The registry matches the decoded path, so neither a slash nor %2F can be in the tag:
    # modelcontextprotocol/registry v1.8.41, internal/validators/registries/mcpb.go.
    pattern = (
        r"/([a-zA-Z0-9]([a-zA-Z0-9\-]{0,37}[a-zA-Z0-9])?)/([a-zA-Z0-9._\-]+)"
        r"/releases/download/([^/]+)/([^/]+)"
    )
    for path in (APP / "server.json", repository_root() / "server.json"):
        [listed] = json.loads(path.read_text(encoding="utf-8"))["packages"]
        url = urlsplit(listed["identifier"])
        assert (url.scheme, url.netloc) == ("https", "github.com")
        assert re.fullmatch(pattern, unquote(url.path)), url.path


def test_a_complete_release_passes_and_reports_both_digests(tmp_path: Path) -> None:
    root = write_tree(tmp_path)
    github = FakeGitHub()
    lines = preflight.run(root, github)
    assert lines[0].startswith(f"server.json names {preflight.SERVER_NAME} -> https://github.com/")
    assert lines[-3:-1] == [f"version={VERSION}", f"bundle-sha256={DIGEST}"]
    assert re.fullmatch(r"server-json-sha256=[0-9a-f]{64}", lines[-1])
    api = f"https://api.github.com/repos/{preflight.REPOSITORY}/releases/tags"
    assert github.urls == [f"{api}/{NAME}%2Fv{VERSION}", f"{api}/{NAME}-bundle-v{VERSION}"]


@pytest.mark.parametrize(
    "field, value",
    [("draft", True), ("prerelease", True), ("tag_name", "v0"), ("published_at", None)],
)
@pytest.mark.parametrize("tag", [SERVER_TAG, BUNDLE_TAG])
def test_a_release_that_is_not_published_and_stable_fails(
    tag: str, field: str, value: object, tmp_path: Path
) -> None:
    root = write_tree(tmp_path)
    github = FakeGitHub()
    github.releases[tag][field] = value
    with pytest.raises(preflight.PreflightError, match="no published stable release"):
        preflight.run(root, github)


@pytest.mark.parametrize(
    "file, text, message",
    [
        ("VERSION", "9.9\n", "is not MAJOR.MINOR.PATCH"),
        ("server.json", "[]", "server.json is not an object"),
    ],
)
def test_a_malformed_file_fails(file: str, text: str, message: str, tmp_path: Path) -> None:
    root = write_tree(tmp_path)
    (root / file).write_text(text, encoding="utf-8")
    with pytest.raises(preflight.PreflightError, match=message):
        preflight.run(root, FakeGitHub())


def test_a_fetch_returns_the_json_or_says_which_address_failed(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    url = "https://example.com/a"
    opened = MagicMock(return_value=io.BytesIO(b'{"a": 1}'))
    monkeypatch.setattr(preflight.urllib.request, "urlopen", opened)
    assert preflight._fetch_json(url) == {"a": 1}
    failures = {
        "HTTP 404": HTTPError(url, 404, "Not Found", Message(), None),
        "offline": URLError("offline"),
    }
    for message, failure in failures.items():
        opened.side_effect = failure
        with pytest.raises(preflight.PreflightError, match=f"{url}: .*{message}"):
            preflight._fetch_json(url)


@pytest.mark.parametrize("tag", [SERVER_TAG, BUNDLE_TAG])
def test_an_absent_release_fails(tag: str, tmp_path: Path) -> None:
    root = write_tree(tmp_path)
    github = FakeGitHub()
    del github.releases[tag]
    with pytest.raises(preflight.PreflightError, match="HTTP 404"):
        preflight.run(root, github)


@pytest.mark.parametrize(
    "assets",
    [
        None,
        [],
        [{"name": f"{NAME}-9.9.8.mcpb", "digest": f"sha256:{DIGEST}"}],
        [{"name": f"{NAME}-{VERSION}.mcpb", "digest": None}],
        [{"name": f"{NAME}-{VERSION}.mcpb", "digest": f"sha256:{DIGEST}"}] * 2,
    ],
)
def test_a_bundle_release_without_one_digest_fails(assets: object, tmp_path: Path) -> None:
    github = FakeGitHub()
    github.releases[BUNDLE_TAG]["assets"] = assets
    with pytest.raises(preflight.PreflightError, match="with a SHA-256"):
        preflight.run(write_tree(tmp_path), github)


@pytest.mark.parametrize(
    "document, message",
    [
        (server(name="io.github.someone/else"), "server.json name"),
        (server(version="9.9.8"), "server.json version"),
        (server(remotes=[]), "server.json remotes"),
        (server(remotes=[{"type": "sse", "url": preflight.REMOTE_URL}]), "server.json remotes"),
        (
            server(remotes=[{"type": "streamable-http", "url": "https://example.com/mcp"}]),
            "server.json remotes",
        ),
        (server(packages=[]), "exactly one package"),
        (server(packages=[package(registryType="pypi")]), "must be an MCP Bundle"),
        (server(packages=[package(identifier=preflight.bundle_url("9.9.8"))]), "package '"),
        (server(packages=[package(fileSha256=DIGEST)]), "must leave fileSha256"),
    ],
)
def test_identity_and_version_mismatches_fail(
    tmp_path: Path, document: dict[str, object], message: str
) -> None:
    root = write_tree(tmp_path, document)
    github = FakeGitHub()
    with pytest.raises(preflight.PreflightError, match=message):
        preflight.run(root, github)
    assert github.urls == []


@pytest.mark.parametrize(
    "readme, pins",
    [
        (README.replace("@1.0.0\n", "@9.9.8\n"), "['1.0.0', '9.9.8']"),
        (README.replace("@1.0.0", "@9.9.8"), "['9.9.8']"),
        (f"Release `{NAME}=={VERSION}` only.\n", "[]"),
    ],
)
def test_readme_install_pins_must_select_the_last_pypi_version(
    tmp_path: Path, readme: str, pins: str
) -> None:
    root = write_tree(tmp_path)
    (root / "README.md").write_text(readme, encoding="utf-8")
    github = FakeGitHub()
    with pytest.raises(preflight.PreflightError, match=re.escape(f"README install pins {pins}")):
        preflight.run(root, github)
    assert github.urls == []


def test_main_reports_failures_on_stderr_and_writes_the_digest_output(
    tmp_path: Path, capsys: pytest.CaptureFixture[str], monkeypatch: pytest.MonkeyPatch
) -> None:
    root = write_tree(tmp_path)
    output = tmp_path / "output.txt"
    monkeypatch.setenv("GITHUB_OUTPUT", str(output))
    assert preflight.main(root, FakeGitHub()) == 0
    assert re.fullmatch(
        rf"version={VERSION}\nbundle-sha256={DIGEST}\nserver-json-sha256=[0-9a-f]{{64}}\n",
        output.read_text(encoding="utf-8"),
    )

    github = FakeGitHub()
    del github.releases[BUNDLE_TAG]
    assert preflight.main(root, github) == 1
    assert "FAIL" in capsys.readouterr().err

    (root / "server.json").write_text("{not json", encoding="utf-8")
    assert preflight.main(root, FakeGitHub()) == 1


def test_publication_is_gated_by_the_preflight_the_main_ref_and_an_environment() -> None:
    workflow = (repository_root() / ".github" / "workflows" / "publish-mcp.yml").read_text(
        encoding="utf-8"
    )
    preflight_job = workflow[workflow.index("\n  preflight:") : workflow.index("\n  publish:")]
    publish_job = workflow[workflow.index("\n  publish:") :]

    assert 'test "$GITHUB_REF" = "refs/heads/main"' in preflight_job
    assert "python scripts/registry_preflight.py" in preflight_job
    assert "id-token" not in preflight_job
    assert 'gh attestation verify "$file"' in preflight_job
    assert "mcp-publisher" not in preflight_job

    assert "needs: preflight" in publish_job
    assert "if: github.ref == 'refs/heads/main'" in publish_job
    assert "environment:\n      name: mcp-registry" in publish_job
    assert "EXPECTED_SHA256: ${{ needs.preflight.outputs.server-json-sha256 }}" in publish_job
    assert publish_job.index("sha256sum --check") < publish_job.index("Install mcp-publisher")
    assert workflow.count("id-token: write") == 1


def posix_bash() -> str | None:
    """A real POSIX bash, never the WSL launcher.

    On Windows, PATH resolves `bash` to C:\\Windows\\System32\\bash.exe, which
    starts WSL. On a runner with no distribution installed that exits 1 with a
    UTF-16LE error before the script under test runs, so prefer Git Bash and
    refuse the System32 stub.
    """
    if os.name == "nt":
        for variable in ("ProgramFiles", "ProgramW6432", "ProgramFiles(x86)"):
            root = os.environ.get(variable)
            if not root:
                continue
            candidate = Path(root) / "Git" / "bin" / "bash.exe"
            if candidate.is_file():
                return str(candidate)
    found = shutil.which("bash")
    if found and os.name == "nt" and Path(found).parent.name.lower() == "system32":
        return None
    return found


@pytest.mark.parametrize(
    "ref, expected",
    [("refs/heads/main", 0), ("refs/heads/feature", 1), ("refs/tags/aus-accounting-mcp/v0.2.4", 1)],
)
def test_the_ref_guard_admits_only_main(ref: str, expected: int, tmp_path: Path) -> None:
    workflow = (repository_root() / ".github" / "workflows" / "publish-mcp.yml").read_text(
        encoding="utf-8"
    )
    lines = workflow.splitlines()
    marker = 'test "$GITHUB_REF" = "refs/heads/main"'
    first = next(i for i, line in enumerate(lines) if marker in line)
    guard = chr(10).join(line.strip() for line in lines[first : first + 2])
    bash = posix_bash()
    if bash is None:
        pytest.skip("no POSIX bash available; System32 bash.exe only launches WSL")
    preflight_job = workflow[workflow.index("\n  preflight:") : workflow.index("\n  publish:")]
    defaults, steps = preflight_job.split("    steps:", 1)
    guard_step = steps.split("      - uses:", 1)[0]
    directory = re.search(r"^        working-directory: (.+)$", guard_step, re.M)
    if directory is None:
        directory = re.search(r"^        working-directory: (.+)$", defaults, re.M)
    # The guard runs before checkout, so only the empty workspace exists.
    working_directory = tmp_path / directory.group(1) if directory else tmp_path
    completed = subprocess.run(
        [bash, "-euo", "pipefail", "-c", guard],
        cwd=working_directory,
        env={**os.environ, "GITHUB_REF": ref},
        capture_output=True,
        text=True,
        check=False,
    )
    assert completed.returncode == expected, completed.stderr


class FakePublished(FakeGitHub):
    """Public Registry and GitHub responses, without any network request."""

    def __init__(self) -> None:
        super().__init__()
        self.document = server(repository={"url": f"https://github.com/{preflight.REPOSITORY}"})
        registered = json.loads(json.dumps(self.document))
        registered["packages"][0]["fileSha256"] = DIGEST
        self.entry = {
            "server": registered,
            "_meta": {
                "io.modelcontextprotocol.registry/official": {"status": "active", "isLatest": True}
            },
        }
        self.registry: object = {"servers": [self.entry]}

    def __call__(self, url: str) -> object:
        if url.startswith(preflight.REGISTRY):
            self.urls.append(url)
            return self.registry
        return super().__call__(url)


def test_readback_checks_published_identity_without_changing_the_default(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    published = FakePublished()
    root = write_tree(tmp_path, published.document)
    assert len(preflight.run(root, published)) == 5
    assert all("registry.modelcontextprotocol.io" not in url for url in published.urls)
    published.urls.clear()
    lines = preflight.run(root, published, readback=True)
    assert len(lines) == 6
    assert "Registry latest is active" in lines[2]
    assert published.urls[-1].endswith(
        "?search=io.github.ryanduguid%2Faus-accounting&version=latest"
    )
    monkeypatch.delenv("GITHUB_OUTPUT", raising=False)
    assert preflight.main(root, published, readback=True) == 0


@pytest.mark.parametrize("response", [None, {}, {"servers": None}, {"servers": []}])
def test_readback_refuses_absent_or_malformed_registry(response: object, tmp_path: Path) -> None:
    published = FakePublished()
    published.registry = response
    with pytest.raises(preflight.PreflightError, match="Registry"):
        preflight.run(write_tree(tmp_path, published.document), published, readback=True)


def test_readback_refuses_ambiguous_records_and_does_not_match_substrings(tmp_path: Path) -> None:
    published = FakePublished()
    root = write_tree(tmp_path, published.document)
    published.registry = {"servers": [published.entry, published.entry]}
    with pytest.raises(preflight.PreflightError, match="2 exact-name"):
        preflight.run(root, published, readback=True)
    published.registry = {"servers": [{"server": server(name=preflight.SERVER_NAME + "-other")}]}
    with pytest.raises(preflight.PreflightError, match="0 exact-name"):
        preflight.run(root, published, readback=True)


@pytest.mark.parametrize(
    "overrides, message",
    [
        ({"version": "0.0.1"}, "version"),
        ({"remotes": []}, "server.json remotes"),
        (
            {"remotes": [{"type": "streamable-http", "url": "https://example.com/mcp"}]},
            "server.json remotes",
        ),
        ({"packages": [package(fileSha256="cd" * 32)]}, "fileSha256"),
        ({"packages": [package()]}, "fileSha256"),
        ({"packages": [package(identifier="other-package")]}, "package"),
        ({"repository": {"url": "https://github.com/other/repo"}}, "repository"),
        (
            {"packages": [package(fileSha256=DIGEST, transport={"type": "streamable-http"})]},
            "stdio",
        ),
    ],
)
def test_readback_refuses_registry_identity_drift(
    overrides: dict[str, object], message: str, tmp_path: Path
) -> None:
    published = FakePublished()
    root = write_tree(tmp_path, published.document)
    published.entry["server"].update(overrides)
    with pytest.raises(preflight.PreflightError, match=message):
        preflight.run(root, published, readback=True)


@pytest.mark.parametrize(
    "metadata",
    [None, {}, {"status": "deleted", "isLatest": True}, {"status": "active", "isLatest": False}],
)
def test_readback_requires_active_latest_metadata(metadata: object, tmp_path: Path) -> None:
    published = FakePublished()
    published.entry["_meta"] = {"io.modelcontextprotocol.registry/official": metadata}
    with pytest.raises(preflight.PreflightError, match="Registry record"):
        preflight.run(write_tree(tmp_path, published.document), published, readback=True)
