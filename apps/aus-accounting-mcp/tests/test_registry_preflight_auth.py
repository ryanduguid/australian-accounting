# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""Tests for optional GitHub API token scoping in registry_preflight.py."""

from __future__ import annotations

import importlib.util
import io
import urllib.request
from pathlib import Path

import pytest

APP = Path(__file__).resolve().parents[1]
REPO = APP.parents[1]
SPEC = importlib.util.spec_from_file_location(
    "registry_preflight_auth_under_test", APP / "scripts" / "registry_preflight.py"
)
assert SPEC is not None and SPEC.loader is not None
preflight = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(preflight)


def test_build_request_scopes_unredirected_bearer_token_to_https_api_github(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.delenv("GH_TOKEN", raising=False)
    monkeypatch.delenv("GITHUB_TOKEN", raising=False)
    req = preflight._build_request("https://api.github.com/repos/x/y")
    assert req.get_header("Accept") == "application/json"
    assert req.get_header("Authorization") is None

    monkeypatch.setenv("GH_TOKEN", "   \t ")
    monkeypatch.setenv("GITHUB_TOKEN", " fallback-token ")
    req = preflight._build_request("https://api.github.com/repos/x/y")
    assert req.get_header("Authorization") == "Bearer fallback-token"
    assert "Authorization" not in req.headers
    assert req.unredirected_hdrs.get("Authorization") == "Bearer fallback-token"

    monkeypatch.setenv("GH_TOKEN", "primary-token")
    req = preflight._build_request("https://api.github.com/repos/x/y")
    assert req.get_header("Authorization") == "Bearer primary-token"

    redirect = urllib.request.HTTPRedirectHandler().redirect_request(
        req, None, 302, "Found", {}, "https://evil.example/steal"
    )
    assert redirect is not None
    assert redirect.get_header("Authorization") is None

    for other_url in (
        "https://registry.modelcontextprotocol.io/v0.1/servers",
        "http://api.github.com/repos/x/y",
        "https://api.github.com.example.invalid/repos/x/y",
        "https://api.github.com:444/repos/x/y",
        "https://user@api.github.com/repos/x/y",
        "https://API.GITHUB.COM/repos/x/y",
    ):
        other = preflight._build_request(other_url)
        assert other.get_header("Authorization") is None


def test_invalid_github_token_is_refused_without_echoing_value(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    secret = "secret-line1\r\nX-Injected: yes"
    monkeypatch.setenv("GH_TOKEN", secret)
    monkeypatch.delenv("GITHUB_TOKEN", raising=False)
    with pytest.raises(preflight.PreflightError, match="invalid header characters") as exc_info:
        preflight._build_request("https://api.github.com/repos/x/y")
    assert "secret-line1" not in str(exc_info.value)


def test_fetch_json_passes_scoped_headers(monkeypatch: pytest.MonkeyPatch) -> None:
    seen: list[urllib.request.Request] = []

    class FakeResponse(io.BytesIO):
        def __enter__(self) -> FakeResponse:
            return self

        def __exit__(self, *args: object) -> None:
            return None

    def fake_urlopen(request: urllib.request.Request, timeout: int = 30) -> FakeResponse:
        seen.append(request)
        return FakeResponse(b'{"ok": true}')

    monkeypatch.setenv("GH_TOKEN", "scoped-token")
    monkeypatch.setattr(urllib.request, "urlopen", fake_urlopen)
    assert preflight._fetch_json("https://api.github.com/repos/x/y") == {"ok": True}
    assert seen[-1].get_header("Authorization") == "Bearer scoped-token"

    assert preflight._fetch_json("https://registry.modelcontextprotocol.io/v0.1/servers") == {
        "ok": True
    }
    assert seen[-1].get_header("Authorization") is None


def test_publish_mcp_workflow_passes_github_token_to_preflight_and_readback() -> None:
    workflow = (REPO / ".github" / "workflows" / "publish-mcp.yml").read_text(encoding="utf-8")
    preflight_step = workflow[
        workflow.index("- name: Check server.json against VERSION") : workflow.index(
            "- name: Verify the released bundle's digest and attestation"
        )
    ]
    readback_job = workflow[workflow.index("\n  readback:") :]
    assert "GH_TOKEN: ${{ github.token }}" in preflight_step
    assert "GH_TOKEN: ${{ github.token }}" in readback_job
