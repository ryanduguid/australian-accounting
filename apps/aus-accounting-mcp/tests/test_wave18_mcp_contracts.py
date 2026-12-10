# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""Wave 18 MCP contract tests: Schedule 9 Method A, SAPTO spouse transfer,
not_covered boundaries and sibling tool disambiguation."""

import asyncio

from aus_accounting_mcp.adapters import tax
from aus_accounting_mcp.server import mcp


def _call_worksheet(facts):
    return asyncio.run(mcp.call_tool("calculate_tax_worksheet", {"facts": facts}))


def test_schedule_5_method_a_schedule_9_inputs_exposed_and_callable():
    entry = tax.worksheet_catalogue()["schedule_5_method_a"]
    optional = entry["optional_inputs"]
    for name in ("status", "medicare_levy_exemption", "schedule_9_declaration_confirmed"):
        assert name in optional, f"schedule_5_method_a missing optional input {name}"
    result = _call_worksheet({
        "kind": "schedule_5_method_a",
        "scope_confirmed": True,
        "year": "2026-27",
        "earnings": "1000.00",
        "additional_payment": "2600.00",
        "pay_periods": 52,
        "pay_period": "weekly",
        "status": "single",
        "medicare_levy_exemption": "none",
        "schedule_9_declaration_confirmed": True,
        "study_loan": False,
    })
    assert not result.is_error
    assert result.structured_content["calculation"] == "schedule_5_method_a"


def test_sapto_spouse_transfer_inputs_exposed_and_callable():
    entry = tax.worksheet_catalogue()["seniors_pensioners_tax_offset"]
    optional = entry["optional_inputs"]
    for name in ("spouse_sapto_eligible", "spouse_exempt_pension_income"):
        assert name in optional, f"seniors_pensioners_tax_offset missing optional input {name}"
    result = _call_worksheet({
        "kind": "seniors_pensioners_tax_offset",
        "scope_confirmed": True,
        "year": "2025-26",
        "rebate_income": "40000",
        "status": "couple",
        "spouse_rebate_income": "8000",
        "spouse_taxable_income": "4000",
        "spouse_exempt_pension_income": "4000",
        "spouse_sapto_eligible": True,
    })
    assert not result.is_error
    assert result.structured_content["amounts"]["spouse_unused_amount_transferred"] == "1302.00"


def test_payday_super_tools_emit_structured_not_covered_boundaries():
    single = asyncio.run(mcp.call_tool("calc_payday_super_deadline", {
        "qe_day": "2027-07-01",
        "sg_amount": "120.00",
        "as_at": "2027-08-01",
    }))
    assert not single.is_error
    single_nc = single.structured_content["not_covered"]
    assert isinstance(single_nc, list) and len(single_nc) == 4
    assert any("item 4" in item for item in single_nc)

    group = asyncio.run(mcp.call_tool("review_payday_super_contributions", {
        "contributions": [{
            "employee_id": "SYN001",
            "qe_day": "2027-07-01",
            "sg_amount": "120.00",
            "first_to_fund": False,
            "out_of_cycle": False,
            "db_interest": False,
        }],
        "as_at": "2027-08-01",
    }))
    assert not group.is_error
    group_nc = group.structured_content["not_covered"]
    assert isinstance(group_nc, list) and len(group_nc) == 3
    assert any("receipts" in item for item in group_nc)


def test_sibling_tool_descriptions_disambiguate_routing():
    tools = {tool.name: tool.description or "" for tool in asyncio.run(mcp.list_tools())}
    assert "does not perform" in tools["get_reviewed_rate"]
    assert "search_tax_rates" in tools["get_reviewed_rate"]
    assert "does not establish" in tools["search_tax_rates"]
    assert "get_reviewed_rate" in tools["search_tax_rates"]
    assert "review_payday_super_contributions" in tools["calc_payday_super_deadline"]
    assert "calc_payday_super_deadline" in tools["review_payday_super_contributions"]
    assert "get_reviewed_rate" in tools["calculate_tax_worksheet"]
    assert "search_tax_rates" in tools["calculate_tax_worksheet"]
