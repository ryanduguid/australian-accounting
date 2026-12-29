# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""Catalogue and source-URL updates applied to the published server reply."""

#: Post-1-July-2026 AASB links appended to worksheet sources: (index, tail_url, new_slug).
ADDED_AASB = (
    (3, "https://www.legislation.gov.au/F2023C00187/latest/text", "aasb-15-dec-2022-0"),
    (2, "https://standards.aasb.gov.au/aasb-136-dec-2022", "aasb-136-jan-2026-0"),
    (5, "https://standards.aasb.gov.au/aasb-101-dec-2022", "aasb-119-dec-2022-0"),
)

#: Scope updates reused by both catalogue checks and calculate_tax_worksheet wording rules.
UPWARD_VARIATION_SCOPE = (
    "Schedule 14 withholding for a payment from 1 July 2024 to 30 June 2027 covered by Schedule 1, "
    "where the payee asked in writing for an additional amount to be withheld and the payer "
    "agreed: the Schedule 1 amount for the pay period, as payg-withholding works it out from the "
    "same inputs (its scale, residency, tax offsets, Medicare levy adjustment and 53 or 27 pay "
    "options), plus the additional amount.",
    "Schedule 14 withholding for a payment from 1 July 2024 to 30 June 2027 covered by Schedule 1, "
    "where the payee asked in writing for an additional amount to be withheld and the payer "
    "agreed: the Schedule 1 amount for the pay period, as payg-withholding works it out from the "
    "same inputs (its scale, residency, tax offsets, Medicare levy adjustment and 53 or 27 pay "
    "options), plus any Schedule 8 study and training support loan component (for 2026-27 and "
    "2025-26 pays from 24 September 2025, scales 1, 2, 3, 5 and 6, without a Medicare levy "
    "reduction for dependants) and the additional amount.",
)
LODGMENT_REQUIRED_SCOPE = (
    "Whether one individual must lodge their own income tax return for an income year from "
    "2020-21 to 2025-26 under that year's lodgment instrument, made under ITAA 1936 s 161: not as "
    "a trustee, partner, agent, ship's master or person controlling a non-resident's money, not a "
    "full self-assessment taxpayer and without a substituted accounting period. The residency "
    "status, the conditions in s 6(2) that need a judgement and the exceptions' facts are the "
    "operator's answers.",
    "Whether one individual must lodge their own income tax return for an income year from "
    "2020-21 to 2025-26 under that year's lodgment instrument, made under ITAA 1936 s 161, and the "
    "ATO's 'Do you need to lodge a tax return?' instructions (2021 to 2026): not as a trustee, "
    "partner, agent, ship's master or person controlling a non-resident's money, not a full "
    "self-assessment taxpayer and without a substituted accounting period. Each exception lifts "
    "only the conditions it names (plus tax withheld and instalments for a non-resident, and the "
    "$416 condition for a listed payment where dividends and franking credits do not exceed "
    "$416). due_date is the instrument's 31 October date (s 8(1)); due_date_next_business_day "
    "moves weekend dates to the next business day as the ATO's 'Preparing your tax return' "
    "states. The residency status, the conditions in s 6(2) that need a judgement and the "
    "exceptions' facts are the operator's answers.",
)

_FIRST_USE_DATE = (
    "YYYY-MM-DD date the car was first held and used or available for use by anyone; when given, "
    "must be on or before 31 March of the FBT year and caps the private-use or holding days to "
    "the days remaining in the FBT year from that date inclusive (FBTAA s 9(1))"
)
#: Optional inputs added to existing worksheets in the native catalogue.
ADDED_OPTIONAL_INPUTS = {
    "fbt_car_statutory": {"first_use_date": _FIRST_USE_DATE},
    "fbt_car_operating_cost": {"first_use_date": _FIRST_USE_DATE},
    "upward_variation_withholding": {
        "study_loan": (
            "boolean, whether the payee declared a study and training support loan debt and "
            "claimed no Medicare levy reduction for a spouse or dependants and low family income; "
            "true adds Schedule 8's component (for scale 1, no tax-free threshold, and scales 2, "
            "3, 5 and 6) for 2026-27 and 2025-26 pays made from 24 September 2025; not with "
            "scale 4 or medicare_adjustment_children; omit for false"
        ),
        "pay_date": (
            "YYYY-MM-DD date the payment is made, within the income year, with study_loan true "
            "only; required with it for 2025-26, whose Schedule 8 coefficients apply from "
            "24 September 2025"
        ),
    },
}

#: Exact one-occurrence updates applied to the published catalogue after MOVED.
CATALOGUE_UPDATES = (
    ("(Act No. 112 of 2026 Sch 6); omit for none", "(Act No. 112 of 2026 Sch 6); 0 for none"),
    ("which read the same; the ATO's non-commercial loss pages",
     "which read the same but for the defined term real property added by Act No. 86 of 2026 "
     "for income years starting on or after 1 October 2026; the ATO's non-commercial loss pages"),
    ("and its $20 minimum (s 273), and Victoria's duty to the nearest whole dollar, 50 cents "
     "down (Duties Act 2000 (Vic) s 28(1)).",
     "and its $20 minimum (s 273), Victoria's duty to the nearest whole dollar, 50 cents down "
     "(Duties Act 2000 (Vic) s 28(1)), and Northern Territory duty rounded down to a multiple "
     "of 5 cents (Taxation Administration Act 2007 (NT) s 27)."),
    ("whose pensioner has not satisfied a condition of release with a nil cashing restriction; "
     "true adds maximum_payment, 10% of account_balance (SISR reg 6.01(2)), and leaves the "
     "minimum unchanged",
     "whose pensioner has not satisfied another condition of release with a nil cashing "
     "restriction; true adds maximum_payment, 10% of account_balance (SISR reg 6.01(2)), for "
     "age under 65 and omits it from age 65 (SISR Schedule 1 item 106), leaving the minimum "
     "unchanged"),
    ("AUD, average_cost only and required there: the lowest all-day fee any commercial parking "
     "station within 1 km charged on the day a car parking benefit was first provided",
     "AUD above nil, average_cost only and required there: the lowest all-day fee any commercial "
     "parking station within 1 km charged on the day a car parking benefit was first provided"),
    ("AUD, average_cost only and required there: the lowest all-day fee any commercial parking "
     "station within 1 km charged on the day a car parking benefit was last provided",
     "AUD above nil, average_cost only and required there: the lowest all-day fee any commercial "
     "parking station within 1 km charged on the day a car parking benefit was last provided"),
    ("daily_rate_amount (AUD, a benefit's value for the space",
     "daily_rate_amount (AUD above nil, a benefit's value for the space"),
    ("integer from 0, spaces only and required there: the employees the election covers at the "
     "start",
     "integer from 1, spaces only and required there: the employees the election covers at the "
     "start"),
    ("integer from 0, spaces only and required there: the employees the election covers at the "
     "end",
     "integer from 1, spaces only and required there: the employees the election covers at the "
     "end"),
    ("integer from 0, spaces only and required there: the spaces with an availability period at "
     "the start of the parking period (FBTAA s 39FB(1) and (4))",
     "integer from 1, spaces only and required there: the spaces with an availability period at "
     "the start of the parking period (FBTAA s 39FB(1), (4) and (5))"),
    ("integer from 0, spaces only and required there: the spaces with an availability period at "
     "the end of the parking period (FBTAA s 39FB(1) and (4))",
     "integer from 1, spaces only and required there: the spaces with an availability period at "
     "the end of the parking period (FBTAA s 39FB(1), (4) and (5))"),
    ("integer from 0 to the days in the FBT year, 12_week_register only",
     "integer from 1 to the days in the FBT year, 12_week_register only"),
    UPWARD_VARIATION_SCOPE,
    LODGMENT_REQUIRED_SCOPE,
    *((f'"{tail}"]', f'"{tail}", "https://standards.aasb.gov.au/{slug}"]')
      for _, tail, slug in ADDED_AASB),
)

#: Inclusive rate-coverage bounds clipped onto supported_periods in the native catalogue.
PERIOD_BOUNDS = {
    "age_pension": ("2025-09-20", "2027-03-19"),
    "carer_payment": ("2025-09-20", "2027-03-19"),
    "disability_support_pension": ("2025-09-20", "2027-03-19"),
    "rent_assistance": ("2026-07-01", "2027-03-19"),
    "jobseeker_payment": ("2026-07-01", "2027-03-19"),
    "fuel_tax_credits": ("2022-07-01", "2027-01-31"),
    "alcohol_excise": ("2022-07-01", "2027-01-31"),
}

#: Source addresses that the native server names at the page each now opens, read on 28 December 2026.
MOVED = {
    "https://www.ato.gov.au/forms-and-instructions/individual-supplementary-tax-ret"
    "urn-2026-instructions/tax-offset-questions-t3-t9-supplementary-tax-return-2026"
    "/t5-invalid-and-invalid-carer-2026":
        "https://www.ato.gov.au/individuals-and-families/your-tax-return/instructions-t"
        "o-complete-your-tax-return/paper-tax-return-instructions/2026/individual-suppl"
        "ementary-tax-return-2026-instructions/tax-offset-questions-t3-t9-supplementary"
        "-tax-return-2026/t5-invalid-and-invalid-carer-2026",
    "https://www.aasb.gov.au/admin/file/content105/c9/AASB16_02-16_COMPnov22_01-24."
    "pdf":
        "https://standards.aasb.gov.au/aasb-16-nov-2022",
    "https://www.aasb.gov.au/admin/file/content105/c9/AASB119_08-15_COMPdec22_01-23"
    ".pdf":
        "https://standards.aasb.gov.au/aasb-119-dec-2022",
    "https://www.aasb.gov.au/admin/file/content105/c9/IFRS16_IE_1-22.pdf":
        "https://web.archive.org/web/20230404161405/https://aasb.gov.au/admin/file/cont"
        "ent105/c9/IFRS16_IE_1-22.pdf",
    "https://www.ppsr.gov.au/fees":
        "https://www.ppsr.gov.au/about-us/laws-rules-and-regulations/fees-using-ppsr",
    "https://www.fairwork.gov.au/ending-employment/notice-and-final-pay/dismissal-h"
    "ow-much-notice":
        "https://www.fairwork.gov.au/ending-employment/dismissal",
    "https://www.aasb.gov.au/admin/file/content105/c9/AASB112_08-15_COMPmar20_07-21"
    ".pdf":
        "https://standards.aasb.gov.au/aasb-112-mar-2020",
    "https://www.aasb.gov.au/admin/file/content105/c9/AASB15_12-14_COMPdec22_01-23."
    "pdf":
        "https://standards.aasb.gov.au/aasb-15-dec-2022",
    "https://www.aasb.gov.au/admin/file/content105/c9/AASB3_08-15_COMPdec22_01-23.p"
    "df":
        "https://standards.aasb.gov.au/aasb-3-dec-2022",
    "https://www.aasb.gov.au/admin/file/content105/c9/AASB136_08-15_COMPdec22_01-23"
    ".pdf":
        "https://standards.aasb.gov.au/aasb-136-dec-2022",
    "https://aasb.gov.au/admin/file/content105/c9/AASB2022-9_12-22.pdf":
        "https://www.legislation.gov.au/F2023L00015/latest/text",
    "https://www.aasb.gov.au/admin/file/content105/c9/AASB101_07-15_COMPdec22_01-24"
    ".pdf":
        "https://standards.aasb.gov.au/aasb-101-dec-2022-0",
    "https://www.aasb.gov.au/admin/file/content105/c9/AASB101_07-15_ACOMPdec22_01-2"
    "3.pdf":
        "https://standards.aasb.gov.au/aasb-101-dec-2022",
    "https://www.ato.gov.au/forms-and-instructions/individual-supplementary-tax-ret"
    "urn-2026-instructions/deduction-questions-d11-d15-supplementary-tax-return-202"
    "6/d11-deductible-amount-of-upp-of-a-foreign-pension-or-annuity-2026":
        "https://www.ato.gov.au/individuals-and-families/your-tax-return/instructions-t"
        "o-complete-your-tax-return/paper-tax-return-instructions/2026/individual-suppl"
        "ementary-tax-return-2026-instructions/deduction-questions-d11-d15-supplementar"
        "y-tax-return-2026/d11-deductible-amount-of-upp-of-a-foreign-pension-or-annuity"
        "-2026",
    "https://www.servicesaustralia.gov.au/sites/default/files/2026-07/co029-2607.pd"
    "f":
        "https://www.servicesaustralia.gov.au/sites/default/files/2026-06/co029-2607.pd"
        "f",
}
