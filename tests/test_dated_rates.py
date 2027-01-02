# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""Pin dated figures that more than one copy keeps.

tools/ci-tools tests the table expiry warnings (`ci-tools rate-expiry`).

The 2026-27 concessional cap sits in payday-super-checker's rates.json and in
australian-tax-calculators' metadata/thresholds.rs, and the maximum contributions base is
derived from it. Nothing compared the copies, so an update to one would leave
the other silently stale. The engines' copies of figures that
packages/au-tax-rates-data records, with their ATO sources, are held to those
records too. Standard library only, and no component is imported, as in
tests/test_shared_blocks.py.
"""

from __future__ import annotations

import ast
import csv
import json
import re
import unittest
from datetime import date
from decimal import Decimal
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
PACKAGES = ROOT / "packages"
PAYDAY_RATES = PACKAGES / "payday-super-checker" / "data" / "rates.json"
PAYDAY_GIC = PACKAGES / "payday-super-checker" / "data" / "gic_rates.json"
PAYDAY_CALENDAR = PACKAGES / "payday-super-checker" / "data" / "business_days.json"
LODGMENT_HOLIDAYS = PACKAGES / "lodgment-calendar" / "lodgmentcalendar" / "holidays.py"
CALCULATOR_SRC = PACKAGES / "australian-tax-calculators" / "src"
CALCULATOR_METADATA = CALCULATOR_SRC / "metadata.rs"
THRESHOLDS = CALCULATOR_SRC / "metadata/thresholds.rs"
HISTORICAL = CALCULATOR_SRC / "metadata/historical.rs"
CALCULATIONS = CALCULATOR_SRC / "engine.rs"
ENGINE_DIR = CALCULATOR_SRC / "engine"
DIV7A_RATES = PACKAGES / "div7a-loan-review" / "data" / "benchmark_rates.csv"
DATASET = PACKAGES / "au-tax-rates-data" / "data"

# How many engine copies of dataset figures _dataset_pairs() compares. An engine
# table that starts holding a dataset figure needs its own entry there.
DATASET_PAIRS = 101


def _strip_rust_comments(text: str) -> str:
    """Strip `//` line comments outside double-quoted string literals."""
    return re.sub(
        r'"(?:\\.|[^"\\])*"|//[^\n]*',
        lambda m: m.group(0) if m.group(0).startswith('"') else "",
        text,
    )


def _rust_const(path: Path, name: str):
    """A `const` array or slice in a Rust source file as a Python literal."""
    text = _strip_rust_comments(path.read_text(encoding="utf-8"))
    pattern = rf"^\s*(?:pub(?:\([^)]*\))?\s+)?const {name}: [^=]*=\s*&?(\[.*?\]);\s*$"
    match = re.search(pattern, text, re.S | re.M)
    if match is None:
        raise AssertionError(f"{name} not found in {path.relative_to(ROOT)}")
    literal = re.sub(
        r'"(?:\\.|[^"\\])*"|&\[',
        lambda m: m.group(0) if m.group(0).startswith('"') else "[",
        match.group(1),
    )
    literal = re.sub(r'Some\(("[^"]*"|\d+)\)', r"\1", literal)
    literal = re.sub(r"\btrue\b", "True", literal)
    literal = re.sub(r"\bfalse\b", "False", literal)
    return ast.literal_eval(literal)


def _rust_int_const(path: Path, name: str) -> int:
    text = path.read_text(encoding="utf-8")
    match = re.search(
        rf"^\s*(?:pub(?:\([^)]*\))?\s+)?const {name}: [^=]*=\s*([0-9_]+);$", text, re.M
    )
    if match is None:
        raise AssertionError(f"{name} not found in {path.relative_to(ROOT)}")
    return int(match.group(1).replace("_", ""))


def _rust_string_const(path: Path, name: str) -> str:
    text = path.read_text(encoding="utf-8")
    match = re.search(
        rf'^\s*(?:pub(?:\([^)]*\))?\s+)?const {name}: &str = "([^"]*)";$', text, re.M
    )
    if match is None:
        raise AssertionError(f"{name} not found in {path.relative_to(ROOT)}")
    return match.group(1)


def _metadata_literal(name: str, source: Path = THRESHOLDS):
    """Read a calculator table as the dictionary the Python engine kept."""
    return dict(_rust_const(source, name))


def _car_cents_per_km_2026_27() -> Decimal:
    source = (ENGINE_DIR / "work_expenses" / "car.rs").read_text(encoding="utf-8")
    body = source.split("fn rate_per_kilometre(", 1)[1].split("\n}", 1)[0]
    explicit = re.search(r'\b2026\b[^=]*=>\s*"([^"]+)"', body)
    if explicit is not None:
        return Decimal(explicit.group(1)) * 100
    years = [int(y) for y in re.findall(r"\b(20\d{2})\b", body)]
    if max(years, default=0) != 2025:
        raise AssertionError("work_expenses/car.rs rate_per_kilometre needs an explicit 2026 arm")
    fallback = re.search(r'_\s*=>\s*"([^"]+)"', body)
    if fallback is None:
        raise AssertionError("2026-27 rate_per_kilometre arm not found in work_expenses/car.rs")
    return Decimal(fallback.group(1)) * 100


def _vic_lct_band_start() -> Decimal:
    source = (ENGINE_DIR / "motor_vehicle_duty" / "scales.rs").read_text(encoding="utf-8")
    body = source.split("pub(super) const VIC: Scale", 1)[1].split("};", 1)[0]
    starts = [int(v.replace("_", "")) for v in re.findall(r"band\(([0-9_]+),", body)]
    if len(starts) < 2:
        raise AssertionError("VIC duty scale bands not found in motor_vehicle_duty/scales.rs")
    return Decimal(starts[1])


def _iawo_from_2026_07_01() -> Decimal:
    source = (ENGINE_DIR / "instant_asset_write_off.rs").read_text(encoding="utf-8")
    match = re.search(r'used >= day\("2026-07-01"\)\s*\{\s*return Ok\(Limit::Below\("([^"]+)"', source)
    if match is None:
        raise AssertionError("2026-07-01 limit not found in instant_asset_write_off.rs")
    return Decimal(match.group(1))


def _depreciation_pool_2026_27() -> Decimal:
    source = (ENGINE_DIR / "depreciation_pools.rs").read_text(encoding="utf-8")
    match = re.search(r'year == "2026-27"\s*\{\s*\(\s*Some\(int\((\d+)\)\)', source)
    if match is None:
        raise AssertionError("2026-27 low pool threshold not found in depreciation_pools.rs")
    return Decimal(match.group(1))


def _calculator_caps() -> dict[str, tuple[str, str]]:
    return _metadata_literal("CONTRIBUTION_CAPS")


def _fbt_working(name: str) -> str:
    """A rate fbt() reports in its working, read from engine.rs."""
    source = CALCULATIONS.read_text(encoding="utf-8")
    body = source.split("\npub fn fbt(", 1)[1].split("\n}", 1)[0]
    match = re.search(rf'rate\("{name}", (?:"([^"]+)"|(\w+))\)', body)
    if match is None:
        raise AssertionError(f"fbt() reports no {name} in src/engine.rs")
    literal, binding = match.groups()
    if literal is not None:
        return literal
    assigned = re.search(rf'let {binding} = d\("([^"]+)"\);', body)
    if assigned is None:
        raise AssertionError(f"fbt() reports {name} but has no literal for {binding}")
    return assigned.group(1)


def _record(name: str) -> dict:
    return json.loads((DATASET / f"{name}.json").read_text(encoding="utf-8"))


def _value(name: str) -> Decimal:
    return Decimal(str(_record(name)["value"]))


def _dataset_pairs() -> list[tuple[str, Decimal, Decimal | None]]:
    """(figure, dataset value, engine copy in the dataset's unit) for each copy.

    Percentages compare as per cent: the engines store fractions (0.0877) or
    per cent strings ("11.43"), the dataset per cent numbers (8.77).
    """
    pairs: list[tuple[str, Decimal, Decimal | None]] = []
    scales = _metadata_literal("RESIDENT_TAX_SCALES", CALCULATOR_METADATA)
    for year in ("2025-26", "2026-27"):
        taxed = [row for row in _record(f"resident-tax-rates-{year}")["value"] if row["marginal_rate"]]
        for row, (low, _high, rate) in zip(taxed, scales[year]):
            where = f"{year} resident scale over {low} (metadata.rs RESIDENT_TAX_SCALES)"
            pairs.append((f"{where} threshold", Decimal(row["from"]) - 1, Decimal(low)))
            pairs.append((f"{where} rate", Decimal(str(row["marginal_rate"])), Decimal(rate) * 100))
    # The foreign resident scale starts at $0, so its brackets compare by their tops.
    foreign = _metadata_literal("FOREIGN_RESIDENT_TAX_SCALES", CALCULATOR_METADATA)["2025-26"]
    for row, (low, high, rate) in zip(_record("foreign-resident-tax-rates-2025-26")["value"], foreign):
        where = f"2025-26 foreign resident scale over {low} (metadata.rs FOREIGN_RESIDENT_TAX_SCALES)"
        if high is not None:
            pairs.append((f"{where} upper bound", Decimal(row["to"]), Decimal(high)))
        pairs.append((f"{where} rate", Decimal(str(row["marginal_rate"])), Decimal(rate) * 100))
    payday = json.loads(PAYDAY_RATES.read_text(encoding="utf-8"))["financial_years"]["2026-27"]
    caps = _calculator_caps()
    pairs += [
        ("2026-27 super guarantee rate (paydaysuper rates.json)",
         _value("super-guarantee-rate-2026-27"), Decimal(payday["charge_percentage"])),
        ("2026-27 concessional cap (paydaysuper rates.json)",
         _value("concessional-cap-2026-27"), Decimal(payday["concessional_cap"])),
        ("2026-27 transfer balance cap (thresholds.rs CONTRIBUTION_CAPS)",
         _value("transfer-balance-cap-2026-27"), Decimal(caps["2026-27"][1])),
        ("FBT rate (engine.rs fbt())", _value("fbt-rate"), Decimal(_fbt_working("fbt_rate")) * 100),
        ("FBT type 1 gross-up rate (engine.rs fbt())",
         _value("fbt-type-1-gross-up-rate"), Decimal(_fbt_working("type_one"))),
        ("FBT type 2 gross-up rate (engine.rs fbt())",
         _value("fbt-type-2-gross-up-rate"), Decimal(_fbt_working("type_two"))),
        ("carry-forward concessional balance limit (historical.rs CARRY_FORWARD_BALANCE_LIMIT)",
         _value("carry-forward-concessional-balance-limit"),
         Decimal(_rust_string_const(HISTORICAL, "CARRY_FORWARD_BALANCE_LIMIT"))),
    ]
    for year in ("2025-26", "2026-27"):
        pairs += [
            (f"{year} concessional cap (thresholds.rs CONTRIBUTION_CAPS)",
             _value(f"concessional-cap-{year}"), Decimal(caps[year][0])),
            # ITAA 1997 s 292-85(2): four times the concessional cap, as the calculators derive it.
            (f"{year} non-concessional cap (thresholds.rs, 4 x CONTRIBUTION_CAPS)",
             _value(f"non-concessional-cap-{year}"), Decimal(caps[year][0]) * 4),
        ]
    medicare = _metadata_literal("MEDICARE_LOW_INCOME_THRESHOLDS")
    tables = {
        "STUDY_LOAN_REPAYMENT_THRESHOLDS 2026-27":
            dict(_metadata_literal("STUDY_LOAN_REPAYMENT_THRESHOLDS")["2026-27"]),
        "STUDY_LOAN_REPAYMENT_RATES": _metadata_literal("STUDY_LOAN_REPAYMENT_RATES"),
        **{f"MEDICARE_LOW_INCOME_THRESHOLDS {year}":
           {"threshold": medicare[year][0], "phase_in": medicare[year][1]}
           for year in ("2025-26", "2026-27")},
        "MEDICARE_LEVY_RATES": _metadata_literal("MEDICARE_LEVY_RATES"),
        "LOW_INCOME_TAX_OFFSET": _metadata_literal("LOW_INCOME_TAX_OFFSET"),
        "DIVISION_293": _metadata_literal("DIVISION_293"),
        "DIVISION_296": _metadata_literal("DIVISION_296"),
        "TERMINATION_PAYMENT": _metadata_literal("TERMINATION_PAYMENT"),
        "FBT_BENCHMARK_INTEREST_RATES": _metadata_literal("FBT_BENCHMARK_INTEREST_RATES", HISTORICAL),
        "FBT_CAR_PARKING_THRESHOLDS": _metadata_literal("FBT_CAR_PARKING_THRESHOLDS", HISTORICAL),
    }
    for name, table, key in (
        ("study-loan-repayment-threshold-2026-27", "STUDY_LOAN_REPAYMENT_THRESHOLDS 2026-27", "minimum"),
        ("study-loan-repayment-upper-threshold-2026-27", "STUDY_LOAN_REPAYMENT_THRESHOLDS 2026-27", "step"),
        ("study-loan-repayment-base-amount-2026-27", "STUDY_LOAN_REPAYMENT_THRESHOLDS 2026-27", "printed_base"),
        ("study-loan-repayment-flat-threshold-2026-27", "STUDY_LOAN_REPAYMENT_THRESHOLDS 2026-27", "flat_from"),
        ("study-loan-repayment-lower-rate-2026-27", "STUDY_LOAN_REPAYMENT_RATES", "lower"),
        ("study-loan-repayment-upper-rate-2026-27", "STUDY_LOAN_REPAYMENT_RATES", "upper"),
        ("study-loan-repayment-flat-rate-2026-27", "STUDY_LOAN_REPAYMENT_RATES", "flat"),
        ("medicare-low-income-lower-threshold-2025-26", "MEDICARE_LOW_INCOME_THRESHOLDS 2025-26", "threshold"),
        ("medicare-low-income-upper-threshold-2025-26", "MEDICARE_LOW_INCOME_THRESHOLDS 2025-26", "phase_in"),
        # The records' notes: Act No. 58, 2026 applies the 2025-26 figures to later years.
        ("medicare-low-income-lower-threshold-2025-26", "MEDICARE_LOW_INCOME_THRESHOLDS 2026-27", "threshold"),
        ("medicare-low-income-upper-threshold-2025-26", "MEDICARE_LOW_INCOME_THRESHOLDS 2026-27", "phase_in"),
        ("medicare-levy-rate", "MEDICARE_LEVY_RATES", "levy"),
        ("lito-maximum", "LOW_INCOME_TAX_OFFSET", "maximum"),
        ("lito-income-limit", "LOW_INCOME_TAX_OFFSET", "cut_out"),
        ("division-293-threshold", "DIVISION_293", "threshold"),
        ("division-293-tax-rate", "DIVISION_293", "rate"),
        ("division-296-large-super-balance-threshold-2026-27", "DIVISION_296", "large_threshold"),
        ("division-296-very-large-super-balance-threshold-2026-27", "DIVISION_296", "very_large_threshold"),
        ("division-296-tax-rate", "DIVISION_296", "rate"),
        ("division-296-very-large-balance-tax-rate", "DIVISION_296", "very_large_rate"),
        ("etp-cap-life-benefit-2026-27", "TERMINATION_PAYMENT", "etp_cap"),
        ("etp-whole-of-income-cap-2026-27", "TERMINATION_PAYMENT", "whole_of_income_cap"),
        ("genuine-redundancy-base-limit-2026-27", "TERMINATION_PAYMENT", "base_amount"),
        ("genuine-redundancy-service-amount-2026-27", "TERMINATION_PAYMENT", "service_amount"),
        ("fbt-benchmark-interest-rate-fbt-year-2027", "FBT_BENCHMARK_INTEREST_RATES", "2027"),
        ("fbt-car-parking-threshold-fbt-year-2027", "FBT_CAR_PARKING_THRESHOLDS", "2027"),
    ):
        copy = Decimal(tables[table][key])
        if _record(name)["unit"] == "percent":
            copy *= 100
        pairs.append((f"{name} (calculator {table} {key})", _value(name), copy))
    lines = DIV7A_RATES.read_text(encoding="utf-8").splitlines()
    benchmark = {row["year_of_income"]: row["rate"]
                 for row in csv.DictReader(line for line in lines if not line.startswith("#"))}
    pairs.append(("2026-27 Division 7A benchmark rate (div7a-loan-review benchmark_rates.csv)",
                  _value("div7a-benchmark-rate-2026-27"), Decimal(benchmark["2026-27"]) * 100))
    quarters = {(q["from"], q["to"]): q["annual_pct"]
                for q in json.loads(PAYDAY_GIC.read_text(encoding="utf-8"))["quarters"]}
    for name in ("gic-annual-rate-apr-jun-2026", "gic-annual-rate-jul-sep-2026",
                 "gic-annual-rate-oct-dec-2026", "gic-annual-rate-jan-mar-2027"):
        period = _record(name)["period"]
        copy = quarters.get((period["effective_from"], period["effective_to"]))
        pairs.append((f"GIC from {period['effective_from']} (paydaysuper gic_rates.json)",
                      _value(name), None if copy is None else Decimal(copy)))
    car_limits = dict(_rust_const(ENGINE_DIR / "trade_in.rs", "CAR_LIMITS"))
    co_contrib = {y: (lo, hi) for y, lo, hi in _rust_const(ENGINE_DIR / "government_super_amounts.rs", "THRESHOLDS")}
    surcharge_26 = _metadata_literal("SURCHARGE_THRESHOLDS")["2026-27"]
    surcharge_rates = _rust_const(THRESHOLDS, "SURCHARGE_RATES")
    lct = {y: (eff, other) for y, eff, other in _rust_const(ENGINE_DIR / "luxury_car_tax.rs", "TABLE")}
    help_factors = {y: f for y, f, _, _ in _rust_const(ENGINE_DIR / "help_indexation.rs", "FACTORS")}
    penalty_units = dict(_rust_const(ENGINE_DIR / "ato_interest_penalties" / "rates.rs", "PENALTY_UNITS"))
    staff_sg = {y: (r, b) for y, r, b, _ in _rust_const(ENGINE_DIR / "staff_cost.rs", "SG")}
    sal_div = ENGINE_DIR / "salary_dividend.rs"
    sal_div_sg = dict(_rust_const(sal_div, "SUPER_GUARANTEE"))
    super_proj = ENGINE_DIR / "super_projection.rs"
    untaxed_plan_cap = _metadata_literal("SUPER_UNTAXED_PLAN_CAP")
    sole_trader = ENGINE_DIR / "sole_trader_set_aside.rs"
    pairs += [
        ("2026-27 car limit (trade_in.rs CAR_LIMITS)",
         _value("car-limit-2026-27"), Decimal(car_limits["2026-27"])),
        ("2026-27 cents per km (work_expenses/car.rs rate_per_kilometre)",
         _value("cents-per-km-2026-27"), _car_cents_per_km_2026_27()),
        ("2026-27 co-contribution lower threshold (government_super_amounts.rs THRESHOLDS)",
         _value("co-contribution-lower-threshold-2026-27"), Decimal(co_contrib["2026-27"][0])),
        ("2026-27 co-contribution higher threshold (government_super_amounts.rs THRESHOLDS)",
         _value("co-contribution-higher-threshold-2026-27"), Decimal(co_contrib["2026-27"][1])),
        ("2026-27 MLS single threshold (thresholds.rs SURCHARGE_THRESHOLDS)",
         _value("mls-single-threshold-2026-27"), Decimal(surcharge_26[0])),
        ("2026-27 MLS single tier 1 threshold (thresholds.rs SURCHARGE_THRESHOLDS)",
         _value("mls-single-tier-1-threshold-2026-27"), Decimal(surcharge_26[1])),
        ("2026-27 MLS single tier 2 threshold (thresholds.rs SURCHARGE_THRESHOLDS)",
         _value("mls-single-tier-2-threshold-2026-27"), Decimal(surcharge_26[2])),
        ("2026-27 MLS family threshold (thresholds.rs 2 x SURCHARGE_THRESHOLDS)",
         _value("mls-family-threshold-2026-27"), Decimal(surcharge_26[0]) * 2),
        ("2026-27 MLS family tier 1 threshold (thresholds.rs 2 x SURCHARGE_THRESHOLDS)",
         _value("mls-family-tier-1-threshold-2026-27"), Decimal(surcharge_26[1]) * 2),
        ("2026-27 MLS family tier 2 threshold (thresholds.rs 2 x SURCHARGE_THRESHOLDS)",
         _value("mls-family-tier-2-threshold-2026-27"), Decimal(surcharge_26[2]) * 2),
        ("2026-27 MLS family child increase (thresholds.rs SURCHARGE_CHILD_INCREASE)",
         _value("mls-family-threshold-child-increase-2026-27"),
         Decimal(_rust_string_const(THRESHOLDS, "SURCHARGE_CHILD_INCREASE"))),
        ("2026-27 MLS tier 1 rate (thresholds.rs SURCHARGE_RATES)",
         _value("mls-rate-tier-1-2026-27"), Decimal(surcharge_rates[0]) * 100),
        ("2026-27 MLS tier 2 rate (thresholds.rs SURCHARGE_RATES)",
         _value("mls-rate-tier-2-2026-27"), Decimal(surcharge_rates[1]) * 100),
        ("2026-27 MLS tier 3 rate (thresholds.rs SURCHARGE_RATES)",
         _value("mls-rate-tier-3-2026-27"), Decimal(surcharge_rates[2]) * 100),
        ("2026-27 LCT fuel-efficient threshold (luxury_car_tax.rs TABLE)",
         _value("lct-threshold-fuel-efficient-2026-27"), Decimal(lct["2026-27"][0])),
        ("2026-27 LCT other threshold (luxury_car_tax.rs TABLE)",
         _value("lct-threshold-other-2026-27"), Decimal(lct["2026-27"][1])),
        ("2025-26 HELP indexation rate (help_indexation.rs FACTORS)",
         _value("help-indexation-rate-2025-26"), (Decimal(help_factors["2025-26"]) - 1) * 100),
        ("2026-27 Commonwealth penalty unit (ato_interest_penalties/rates.rs PENALTY_UNITS)",
         _value("commonwealth-penalty-unit-2026-27"), Decimal(penalty_units["2026-07-01"])),
        ("2026-27 SG maximum contribution base (paydaysuper rates.json)",
         _value("sg-maximum-contribution-base-2026-27"), Decimal(payday["max_contributions_base"])),
        ("2026-27 super guarantee rate (staff_cost.rs SG)",
         _value("super-guarantee-rate-2026-27"), Decimal(staff_sg["2026-27"][0]) * 100),
        ("2026-27 SG maximum contribution base (staff_cost.rs SG)",
         _value("sg-maximum-contribution-base-2026-27"), Decimal(staff_sg["2026-27"][1])),
        ("2026-27 super guarantee rate (salary_dividend.rs SUPER_GUARANTEE)",
         _value("super-guarantee-rate-2026-27"), Decimal(sal_div_sg["2026-27"][0]) * 100),
        ("2026-27 SG maximum contribution base (salary_dividend.rs SUPER_GUARANTEE)",
         _value("sg-maximum-contribution-base-2026-27"), Decimal(sal_div_sg["2026-27"][1])),
        ("2026-27 SG maximum contribution base (super_projection.rs MAXIMUM_CONTRIBUTION_BASE)",
         _value("sg-maximum-contribution-base-2026-27"),
         Decimal(_rust_int_const(super_proj, "MAXIMUM_CONTRIBUTION_BASE")) / 100),
        ("2026-27 concessional cap (super_projection.rs CONCESSIONAL_CAP)",
         _value("concessional-cap-2026-27"),
         Decimal(_rust_int_const(super_proj, "CONCESSIONAL_CAP")) / 100),
        ("2026-27 non-concessional cap (super_projection.rs NON_CONCESSIONAL_CAP)",
         _value("non-concessional-cap-2026-27"),
         Decimal(_rust_int_const(super_proj, "NON_CONCESSIONAL_CAP")) / 100),
        ("2026-27 LCT other threshold (motor_vehicle_duty/scales.rs VIC band - 1)",
         _value("lct-threshold-other-2026-27"), _vic_lct_band_start() - 1),
        ("2026-27 CGT/untaxed plan cap (thresholds.rs SUPER_UNTAXED_PLAN_CAP)",
         _value("cgt-cap-amount-2026-27"), Decimal(untaxed_plan_cap["2026-27"])),
        ("base rate entity company tax rate (salary_dividend.rs BASE_RATE)",
         _value("company-tax-rate-base-rate-entity"),
         Decimal(_rust_string_const(sal_div, "BASE_RATE")) * 100),
        ("full company tax rate (salary_dividend.rs FULL_RATE)",
         _value("company-tax-rate-full"),
         Decimal(_rust_string_const(sal_div, "FULL_RATE")) * 100),
        ("Division 293 threshold (salary_dividend.rs DIVISION_293_THRESHOLD)",
         _value("division-293-threshold"),
         Decimal(_rust_string_const(sal_div, "DIVISION_293_THRESHOLD"))),
        ("small business CGT turnover limit (sb_cgt_concessions.rs TURNOVER)",
         _value("small-business-cgt-concessions-turnover-limit"),
         Decimal(_rust_string_const(ENGINE_DIR / "sb_cgt_concessions.rs", "TURNOVER"))),
        ("small business income tax offset turnover limit (small_business_income_offset.rs TURNOVER)",
         _value("small-business-income-tax-offset-turnover-limit"),
         Decimal(_rust_string_const(ENGINE_DIR / "small_business_income_offset.rs", "TURNOVER"))),
        ("GST registration threshold (sole_trader_set_aside.rs GST_THRESHOLD)",
         _value("gst-registration-threshold"),
         Decimal(_rust_string_const(sole_trader, "GST_THRESHOLD"))),
        ("PAYG instalments entry instalment income (sole_trader_set_aside.rs INSTALMENT_INCOME)",
         _value("payg-instalments-entry-instalment-income"),
         Decimal(_rust_string_const(sole_trader, "INSTALMENT_INCOME"))),
        ("PAYG instalments entry tax payable (sole_trader_set_aside.rs INSTALMENT_TAX)",
         _value("payg-instalments-entry-tax-payable"),
         Decimal(_rust_string_const(sole_trader, "INSTALMENT_TAX"))),
        ("instant asset write-off from 1 July 2026 (instant_asset_write_off.rs)",
         _value("instant-asset-write-off-threshold-from-2026-07-01"),
         _iawo_from_2026_07_01()),
        ("2026-27 small business low pool threshold (depreciation_pools.rs)",
         _value("instant-asset-write-off-threshold-from-2026-07-01"),
         _depreciation_pool_2026_27()),
    ]
    return pairs


# The weekdays the ATO's lodgment program lists that the payday table counts as
# business days, because SGAA 1992 s 6(1) needs a public holiday for the whole of
# a State or Territory. The payday README and its 15 August 2026 source review
# record each reason.
LODGMENT_ONLY = {
    date(2026, 9, 28): "King's Birthday: some regional WA areas keep another date",
    date(2026, 11, 3): "Melbourne Cup: non-metro Victorian councils may arrange another day",
    date(2026, 12, 24): "Christmas Eve: a part-day holiday in QLD, NT and SA",
    date(2026, 12, 31): "New Year's Eve: a part-day holiday in NT and SA",
}


def _lodgment_holidays() -> set[date]:
    tree = ast.parse(LODGMENT_HOLIDAYS.read_text(encoding="utf-8"))
    table = next(node.value for node in tree.body if isinstance(node, ast.AnnAssign)
                 and isinstance(node.target, ast.Name) and node.target.id == "HOLIDAYS")
    return {date(*(part.value for part in key.args)) for key in table.keys}


def _payday_holidays() -> set[date]:
    rows = json.loads(PAYDAY_CALENDAR.read_text(encoding="utf-8"))["non_business_days"]
    return {date.fromisoformat(row["date"]) for row in rows if not row["provisional"]}


class HolidayTableTests(unittest.TestCase):
    def test_the_payday_and_lodgment_tables_differ_only_on_the_recorded_days(self) -> None:
        lodgment = _lodgment_holidays()
        first, last = min(lodgment), max(lodgment)
        payday = {day for day in _payday_holidays()
                  if first <= day <= last and day.weekday() < 5}
        self.assertEqual(lodgment - payday, set(LODGMENT_ONLY))
        self.assertEqual(payday - lodgment, set())


class DatedRateTests(unittest.TestCase):
    def test_the_concessional_cap_copies_agree(self) -> None:
        payday = json.loads(PAYDAY_RATES.read_text(encoding="utf-8"))["financial_years"]
        calculators = _calculator_caps()
        # Every year payday-super-checker carries must also be in the calculators'
        # table, so a new year added to one copy cannot skip the comparison.
        self.assertLessEqual(set(payday), set(calculators))
        for year in sorted(payday):
            with self.subTest(year=year):
                self.assertEqual(payday[year]["concessional_cap"], calculators[year][0])

    def test_the_maximum_contributions_base_follows_the_cap(self) -> None:
        # SGAA s 10A(5): concessional cap x 100 / charge percentage, rounded
        # down to the nearest $10.
        payday = json.loads(PAYDAY_RATES.read_text(encoding="utf-8"))["financial_years"]
        for year, row in payday.items():
            with self.subTest(year=year):
                base = Decimal(row["concessional_cap"]) * 100 / Decimal(row["charge_percentage"])
                self.assertEqual(Decimal(row["max_contributions_base"]), (base // 10) * 10)

    def test_the_gic_and_sic_copies_agree_across_calculators(self) -> None:
        rates_rs = ENGINE_DIR / "ato_interest_penalties" / "rates.rs"
        calc_gic = {start: Decimal(bps) / 100 for start, bps in _rust_const(rates_rs, "GIC")}
        payday_quarters = json.loads(PAYDAY_GIC.read_text(encoding="utf-8"))["quarters"]
        payday_gic = {q["from"]: Decimal(q["annual_pct"]) for q in payday_quarters}
        self.assertLessEqual(set(payday_gic), set(calc_gic))
        for start, pct in sorted(payday_gic.items()):
            with self.subTest(gic_quarter=start):
                self.assertEqual(calc_gic[start], pct)
        self.assertEqual(
            _rust_string_const(rates_rs, "TABLE_END"),
            max(q["to"] for q in payday_quarters),
        )

        calc_sic = {start: Decimal(bps) / 100 for start, bps in _rust_const(rates_rs, "SIC")}
        fhss_sic = {
            f"{y:04d}-{m:02d}-01": Decimal(pct)
            for y, m, pct in _rust_const(ENGINE_DIR / "fhss" / "earnings.rs", "SIC")
        }
        self.assertLessEqual(set(fhss_sic), set(calc_sic))
        for start, pct in sorted(fhss_sic.items()):
            with self.subTest(sic_quarter=start):
                self.assertEqual(calc_sic[start], pct)
        self.assertEqual(max(fhss_sic), max(calc_sic))


ACT_SHORT_NAMES = {"Income Tax Assessment Act 1997": "ITAA 1997"}


class LegislationCitationTests(unittest.TestCase):
    """CI has no corpus, so citations are held to the list built from one."""

    package = ROOT / "packages" / "au-tax-rates-data"

    def setUp(self) -> None:
        self.records = [
            json.loads(path.read_text(encoding="utf-8"))
            for path in sorted((self.package / "data").glob("*.json"))
        ]
        self.listing = json.loads(
            (self.package / "legislation-provisions.json").read_text(encoding="utf-8")
        )

    def test_every_citation_resolves_and_every_listed_provision_is_cited(self) -> None:
        listed = {(p["title_id"], p["provision"]) for p in self.listing["provisions"]}
        cited = {
            (c["title_id"], c["provision"])
            for record in self.records
            for c in record.get("legislation", ())
        }
        self.assertTrue(cited)
        self.assertEqual(cited, listed)

    def test_the_list_records_where_each_provision_came_from(self) -> None:
        self.assertRegex(self.listing["corpus"]["retrieved"], r"^\d{4}-\d{2}-\d{2}$")
        for provision in self.listing["provisions"]:
            with self.subTest(provision=provision["provision"]):
                self.assertRegex(provision["sections_sha256"], r"^[0-9a-f]{64}$")
                self.assertRegex(provision["compilation_date"], r"^\d{4}-\d{2}-\d{2}$")
                self.assertEqual(provision["row_id"].split(":")[0], provision["title_id"])
                self.assertEqual(
                    provision["heading"].replace("\u2011", "-").split()[0],
                    provision["provision"],
                )

    def test_each_citation_is_one_its_own_notes_make(self) -> None:
        acts = {p["title_id"]: p["act"] for p in self.listing["provisions"]}
        for record in self.records:
            for citation in record.get("legislation", ()):
                with self.subTest(record=record["id"], provision=citation["provision"]):
                    act = acts[citation["title_id"]]
                    self.assertTrue(
                        act in record["notes"] or ACT_SHORT_NAMES.get(act, act) in record["notes"],
                        act,
                    )
                    self.assertRegex(
                        record["notes"],
                        r"(?:\bss?|\bsections?|\bregulations?) "
                        + re.escape(citation["provision"])
                        + r"(?![\w-]|\.\d)",
                    )

    def test_a_quoted_income_year_is_the_records_period(self) -> None:
        checked = 0
        for record in self.records:
            quoted = re.search(r"(\d{4})[\u2013-](\d{2}) income year", record["quote"])
            year = record["period"].get("income_year")
            if quoted and year:
                checked += 1
                with self.subTest(record=record["id"]):
                    self.assertEqual(f"{quoted[1]}-{quoted[2]}", year)
        self.assertGreaterEqual(checked, 2)

    def test_an_application_provision_quotes_the_notes(self) -> None:
        for record in self.records:
            for citation in record.get("legislation", ()):
                if "application" in citation:
                    with self.subTest(record=record["id"]):
                        self.assertIn(citation["application"], record["notes"])


class DatasetAgreementTests(unittest.TestCase):
    def test_every_engine_copy_equals_the_dataset_record(self) -> None:
        for figure, dataset, engine in _dataset_pairs():
            with self.subTest(figure=figure):
                self.assertIsNotNone(engine, f"{figure}: no engine copy for the record's period")
                self.assertEqual(engine, dataset, figure)

    def test_no_listed_copy_drops_out_of_the_comparison(self) -> None:
        # A copy removed from _dataset_pairs(), or a tax bracket added on one side
        # only, changes these counts instead of passing quietly.
        self.assertEqual(len(_dataset_pairs()), DATASET_PAIRS)
        scales = _metadata_literal("RESIDENT_TAX_SCALES", CALCULATOR_METADATA)
        for year in ("2025-26", "2026-27"):
            taxed = [row for row in _record(f"resident-tax-rates-{year}")["value"] if row["marginal_rate"]]
            with self.subTest(year=year):
                self.assertEqual(len(taxed), len(scales[year]))
        foreign = _record("foreign-resident-tax-rates-2025-26")["value"]
        self.assertEqual(len(foreign), len(_metadata_literal("FOREIGN_RESIDENT_TAX_SCALES", CALCULATOR_METADATA)["2025-26"]))


if __name__ == "__main__":
    unittest.main()
