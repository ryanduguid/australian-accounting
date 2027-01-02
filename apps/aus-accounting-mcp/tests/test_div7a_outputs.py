# Copyright 2027 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""A summary still needs a source when full audit fields are present."""

import pytest
from pydantic import ValidationError

from aus_accounting_mcp.adapters.div7a import get_benchmark_rate
from aus_accounting_mcp.outputs import Div7aRate


def test_full_audit_fields_do_not_rescue_a_summary_without_a_source() -> None:
    rate = get_benchmark_rate("2025-26", response_detail="full")
    assert Div7aRate.model_validate(rate).root == rate
    with pytest.raises(ValidationError, match="source"):
        Div7aRate.model_validate({**rate, "response_detail": "summary"})
