# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""Preflight for the MCP Registry publication of aus-accounting-mcp.

The registry lists ``server.json``, which points at the MCP Bundle on GitHub. Nothing on
the registry side checks that the version named there is the one this repository
released, so this script does, with public reads only (sending an optional read-only
GitHub token to ``api.github.com`` when set to avoid runner rate limits). It binds
``server.json`` and every README install pin to ``VERSION``, and requires a published
GitHub release of both the server and its bundle.

An MCP client checks the bundle against ``fileSha256``, which no commit can hold before
the bundle exists. So the reviewed ``server.json`` leaves it out, and this script prints
the digest GitHub records for the released file. ``publish-mcp.yml`` downloads that file,
verifies its digest and attestation, and adds the digest to the copy it publishes.

Run from ``apps/aus-accounting-mcp``. Exit 0 prints the checks it made; any
failure exits 1 and names the first mismatch.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import sys
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path
from typing import Callable, cast

SERVER_NAME = "io.github.ryanduguid/aus-accounting"
REPOSITORY = "ryanduguid/australian-accounting"
NAME = "aus-accounting-mcp"
FINAL_PYPI = "1.0.0"  # PyPI gets no later version.
REGISTRY = "https://registry.modelcontextprotocol.io/v0.1/servers"
REMOTE_URL = "https://duguid.com.au/mcp"
EXPECTED_REMOTES: list[dict[str, str]] = [{"type": "streamable-http", "url": REMOTE_URL}]


class PreflightError(Exception):
    """One named mismatch; the first one found stops the run."""


def bundle_url(version: str) -> str:
    return (
        f"https://github.com/{REPOSITORY}/releases/download/"
        f"{NAME}-bundle-v{version}/{NAME}-{version}.mcpb"
    )


def registry_remotes(server: dict[str, object]) -> None:
    """Require the single expected Streamable HTTP remote."""
    if server.get("remotes") != EXPECTED_REMOTES:
        raise PreflightError(
            f"server.json remotes {server.get('remotes')!r} != {EXPECTED_REMOTES!r}"
        )


def registry_package(server: dict[str, object], version: str) -> dict[str, object]:
    """Bind server.json to VERSION; return its one package."""
    if server.get("name") != SERVER_NAME:
        raise PreflightError(f"server.json name {server.get('name')!r} != {SERVER_NAME!r}")
    if server.get("version") != version:
        raise PreflightError(
            f"server.json version {server.get('version')!r} != VERSION {version!r}"
        )
    registry_remotes(server)
    packages = server.get("packages")
    if not isinstance(packages, list) or len(packages) != 1 or not isinstance(packages[0], dict):
        raise PreflightError("server.json must list exactly one package")
    package = cast(dict[str, object], packages[0])
    if package.get("registryType") != "mcpb":
        raise PreflightError("server.json package must be an MCP Bundle")
    if package.get("identifier") != bundle_url(version):
        raise PreflightError(
            f"server.json package {package.get('identifier')!r} != {bundle_url(version)!r}"
        )
    return package


def readme_pins(readme: str) -> None:
    """Install pins must all select the last version PyPI holds."""
    pins = set(re.findall(rf"{re.escape(NAME)}@([0-9][0-9.]*[0-9])", readme))
    if pins != {FINAL_PYPI}:
        raise PreflightError(f"README install pins {sorted(pins)} != {FINAL_PYPI!r} on PyPI")


def verify_github_release(fetch_json: Callable[[str], object], tag: str) -> dict[str, object]:
    """Require the exact published stable release; return it."""
    release = fetch_json(
        f"https://api.github.com/repos/{REPOSITORY}/releases/tags/"
        f"{urllib.parse.quote(tag, safe='')}"
    )
    if (
        not isinstance(release, dict)
        or release.get("tag_name") != tag
        or release.get("draft") is not False
        or release.get("prerelease") is not False
        or not isinstance(release.get("published_at"), str)
        or not release["published_at"]
    ):
        raise PreflightError(f"GitHub has no published stable release for {tag}")
    return cast(dict[str, object], release)


def bundle_digest(release: dict[str, object], version: str) -> str:
    """The SHA-256 GitHub records for the release's one bundle."""
    assets = release.get("assets")
    bundles = [
        asset
        for asset in (assets if isinstance(assets, list) else [])
        if isinstance(asset, dict) and asset.get("name") == f"{NAME}-{version}.mcpb"
    ]
    digest = bundles[0].get("digest") if len(bundles) == 1 else None
    match = re.fullmatch(r"sha256:([0-9a-f]{64})", str(digest))
    if match is None:
        raise PreflightError(f"the bundle release has no {NAME}-{version}.mcpb with a SHA-256")
    return match.group(1)


def verify_readback(
    fetch_json: Callable[[str], object], server: dict[str, object], version: str, digest: str
) -> str:
    """After publication, the active latest Registry record must name the same bundle."""
    query = urllib.parse.urlencode({"search": SERVER_NAME, "version": "latest"})
    response = fetch_json(f"{REGISTRY}?{query}")
    entries = response.get("servers") if isinstance(response, dict) else None
    if not isinstance(entries, list):
        raise PreflightError("Registry response has no server list")
    matches = [
        entry
        for entry in entries
        if isinstance(entry, dict)
        and isinstance(entry.get("server"), dict)
        and entry["server"].get("name") == SERVER_NAME
    ]
    if len(matches) != 1:
        raise PreflightError(f"Registry returned {len(matches)} exact-name records, not 1")
    entry = matches[0]
    registered = entry["server"]
    if registry_package(registered, version).get("fileSha256") != digest:
        raise PreflightError("the Registry record's fileSha256 is not the released bundle's")
    expected_repository = f"https://github.com/{REPOSITORY}"
    for document in (server, registered):
        repository = document.get("repository")
        if not isinstance(repository, dict) or repository.get("url") != expected_repository:
            raise PreflightError("Registry and server.json must name the expected repository")
        packages = cast(list[dict[str, object]], document["packages"])
        transport = packages[0].get("transport")
        if not isinstance(transport, dict) or transport.get("type") != "stdio":
            raise PreflightError("Registry and server.json must both use stdio transport")
    metadata = entry.get("_meta")
    official = (
        metadata.get("io.modelcontextprotocol.registry/official")
        if isinstance(metadata, dict)
        else None
    )
    if not isinstance(official, dict) or official.get("status") != "active":
        raise PreflightError("Registry record is not active")
    if official.get("isLatest") is not True:
        raise PreflightError("Registry record is not marked latest")
    registry_url = (
        f"{REGISTRY}/{urllib.parse.quote(SERVER_NAME, safe='')}"
        f"/versions/{urllib.parse.quote(version, safe='')}"
    )
    return (
        f"Registry latest is active: {SERVER_NAME} {version}, "
        "matching bundle/SHA-256/repository/stdio/remote. "
        f"[Exact Registry record]({registry_url})"
    )


def run(
    root: Path, fetch_json: Callable[[str], object], *, readback: bool = False
) -> list[str]:
    """Every check, in order; returns the lines a passing run prints."""
    version = (root / "VERSION").read_text(encoding="utf-8").strip()
    if re.fullmatch(r"\d+\.\d+\.\d+", version) is None:
        raise PreflightError(f"VERSION {version!r} is not MAJOR.MINOR.PATCH")
    server_bytes = (root / "server.json").read_bytes()
    server = json.loads(server_bytes)
    if not isinstance(server, dict):
        raise PreflightError("server.json is not an object")
    if "fileSha256" in registry_package(server, version):
        raise PreflightError("server.json must leave fileSha256 to the publish workflow")
    readme_pins((root / "README.md").read_text(encoding="utf-8"))
    verify_github_release(fetch_json, f"{NAME}/v{version}")
    digest = bundle_digest(verify_github_release(fetch_json, f"{NAME}-bundle-v{version}"), version)
    published = [verify_readback(fetch_json, server, version, digest)] if readback else []
    return [
        f"server.json names {SERVER_NAME} -> {bundle_url(version)}, matching VERSION and README",
        f"GitHub holds the published stable releases of {NAME} {version} and its bundle",
        *published,
        f"version={version}",
        f"bundle-sha256={digest}",
        f"server-json-sha256={hashlib.sha256(server_bytes).hexdigest()}",
    ]


def _github_token() -> str | None:
    token = (os.environ.get("GH_TOKEN") or "").strip() or (
        os.environ.get("GITHUB_TOKEN") or ""
    ).strip()
    if not token:
        return None
    if re.fullmatch(r"[\x21-\x7e]+", token) is None:
        raise PreflightError("GitHub token contains invalid header characters")
    return token


def _build_request(url: str) -> urllib.request.Request:
    request = urllib.request.Request(url, headers={"Accept": "application/json"})
    parsed = urllib.parse.urlparse(url)
    if parsed.scheme == "https" and parsed.netloc == "api.github.com":
        token = _github_token()
        if token is not None:
            request.add_unredirected_header("Authorization", f"Bearer {token}")
    return request


def _fetch_json(url: str) -> object:
    request = _build_request(url)
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            return json.load(response)
    except urllib.error.HTTPError as error:
        raise PreflightError(f"{url}: HTTP {error.code}") from error
    except (urllib.error.URLError, ValueError) as error:
        raise PreflightError(f"{url}: {error}") from error


def main(
    root: Path | None = None,
    fetch_json: Callable[[str], object] = _fetch_json,
    *,
    readback: bool = False,
) -> int:
    try:
        lines = run(root or Path.cwd(), fetch_json, readback=readback)
    except (PreflightError, OSError, json.JSONDecodeError) as error:
        print(f"FAIL {error}", file=sys.stderr)
        return 1
    for line in lines:
        print(line)
    output = os.environ.get("GITHUB_OUTPUT")
    if output:
        with open(output, "a", encoding="utf-8") as handle:
            handle.writelines(f"{line}\n" for line in lines[-3:])
    return 0


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--readback",
        action="store_true",
        help="after publication, also verify the active latest Registry entry",
    )
    raise SystemExit(main(readback=parser.parse_args().readback))
