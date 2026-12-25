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


def test_request_headers_scope_bearer_token_to_https_api_github_only(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.delenv("GH_TOKEN", raising=False)
    monkeypatch.delenv("GITHUB_TOKEN", raising=False)
    assert preflight._request_headers("https://api.github.com/repos/x/y") == {
        "Accept": "application/json"
    }

    monkeypatch.setenv("GITHUB_TOKEN", "fallback-token")
    assert preflight._request_headers("https://api.github.com/repos/x/y") == {
        "Accept": "application/json",
        "Authorization": "Bearer fallback-token",
    }

    monkeypatch.setenv("GH_TOKEN", "primary-token")
    assert preflight._request_headers("https://api.github.com/repos/x/y") == {
        "Accept": "application/json",
        "Authorization": "Bearer primary-token",
    }

    for other_url in (
        "https://registry.modelcontextprotocol.io/v0.1/servers",
        "http://api.github.com/repos/x/y",
        "https://api.github.com.example.invalid/repos/x/y",
        "https://api.github.com:444/repos/x/y",
    ):
        assert preflight._request_headers(other_url) == {"Accept": "application/json"}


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
    preflight_job = workflow[workflow.index("\n  preflight:") : workflow.index("\n  publish:")]
    readback_job = workflow[workflow.index("\n  readback:") :]
    assert "GH_TOKEN: ${{ github.token }}" in preflight_job
    assert "GH_TOKEN: ${{ github.token }}" in readback_job
