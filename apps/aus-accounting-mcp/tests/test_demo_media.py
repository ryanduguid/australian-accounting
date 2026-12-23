# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

import sys
from hashlib import sha256
from pathlib import Path
from types import SimpleNamespace

import pytest


def test_committed_image_and_transcript_match_the_recorded_pair() -> None:
    root = Path(__file__).resolve().parents[1]
    image = (root / "docs" / "quick-proof.webp").read_bytes()
    transcript = (root / "docs" / "quick-proof.txt").read_text(encoding="utf-8").encode()
    record = next(
        line
        for line in (root / "docs" / "REFERENCE.md").read_text(encoding="utf-8").splitlines()
        if line.startswith("| `docs/quick-proof.webp` |")
    )

    # A changed transcript fails here until the image is regenerated and both
    # digests are recorded again.
    assert sha256(transcript).hexdigest() in record
    assert sha256(image).hexdigest() in record
    assert (image[:4], image[8:12]) == (b"RIFF", b"WEBP")
    assert len(image) < 100_000


def test_static_proof_selects_both_checked_outcomes(monkeypatch: pytest.MonkeyPatch) -> None:
    # The script needs Pillow only to draw, and the locked environment leaves it out.
    pil = SimpleNamespace(Image=None, ImageDraw=None, ImageFont=None)
    monkeypatch.setitem(sys.modules, "PIL", pil)
    from scripts.render_demo_image import proof_lines

    root = Path(__file__).resolve().parents[1]
    lines = proof_lines(root / "docs" / "quick-proof.txt")

    assert lines[0] == "$ uv run --locked aus-accounting-mcp-demo"
    assert "generate_synthetic_sbr_fixture" in lines
    assert "  synthetic: true" in lines
    assert "  not_a_lodgment: true" in lines
    assert '  form_type: "BAS_AU_ACTIVITY_STATEMENT"' in lines
    assert '  summary.total_payable_to_ato: "42500.00"' in lines
    assert "review_div7a_loan" in lines
    assert '  gate.verdict: "COMPLYING"' in lines
    assert '  gate.caveat: "Interest-floor interpretation unresolved"' in lines
    assert '  minimum_yearly_repayment.verdict: "MYR_MET"' in lines
    assert '  minimum_yearly_repayment.myr_required: "108770.00"' in lines
    assert '  minimum_yearly_repayment.shortfall: "0.00"' in lines
