# Copyright 2026 Ryan Duguid
# SPDX-License-Identifier: AGPL-3.0-or-later
# Additional terms under AGPL-3.0 section 7(b): see NOTICE.

"""MCP result contracts; calculations and provenance remain owned by the engines.

Typed dictionaries preserve existing JSON objects. Separate variants require
summary/full and CTR/BAS fields without inserting defaults. Extra fields are
retained so engine audit information is never discarded during serialisation.
"""

from datetime import date
from typing import Annotated, Any, Literal

from pydantic import (
    AfterValidator,
    ConfigDict,
    Field,
    RootModel,
    TypeAdapter,
    model_validator,
    with_config,
)
from typing_extensions import NotRequired, TypedDict

DecimalText = Annotated[
    str,
    Field(
        description=(
            "Finite engine decimal string, including exponent notation; retain its precision."
        ),
        pattern=r"^[+-]?(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:[eE][+-]?[0-9]+)?$",
    ),
]
MaybeDecimal = Annotated[
    DecimalText | None,
    Field(description="Engine decimal string, or null when unavailable; null is not zero."),
]
SGC_EXCLUSIONS = (
    "Estimates exclude choice loading, the maximum contributions base and "
    "post-assessment penalties."
)
SgcEstimate = Annotated[
    DecimalText | None,
    Field(
        description=(
            "Experimental SG-charge estimate as an engine decimal string, or null when "
            f"unavailable; null is not zero. {SGC_EXCLUSIONS}"
        )
    ),
]


def _iso_date(value: str) -> str:
    date.fromisoformat(value)
    return value


DateText = Annotated[
    str,
    Field(
        description="Date in YYYY-MM-DD form.",
        pattern=r"^[0-9]{4}-(?:0[1-9]|1[0-2])-(?:0[1-9]|[12][0-9]|3[01])$",
        json_schema_extra={"format": "date"},
    ),
    AfterValidator(_iso_date),
]
YearText = Annotated[
    str,
    Field(
        description="Income or dataset year in YYYY-YY form.",
        pattern=r"^[0-9]{4}-[0-9]{2}$",
    ),
]
Caveats = Annotated[
    list[str], Field(description="Limitations to retain when presenting the result.")
]
Reasons = Annotated[list[str], Field(description="Engine reasons for the reported verdict.")]
#: The stable half of a reason: one token per entry in `reasons`, same order,
#: for a client that branches rather than reads. The engine's ReasonCode
#: vocabulary documents them; a code is not removed without a version bump.
ReasonCodes = Annotated[
    list[str],
    Field(description="Stable token per reason, aligned with `reasons` by position."),
]
Trace = Annotated[
    list[str], Field(description="Engine statutory citations and audit trace; full only.")
]
Provenance = Annotated[
    dict[str, Any],
    Field(description="Unmodified engine source metadata and review provenance."),
]


@with_config(ConfigDict(extra="allow", strict=True))
class ResultObject(TypedDict):
    """Preserve additional engine fields and reject coercion of declared values."""


class ReturnDestination(ResultObject):
    heading: Annotated[str, Field(description="Heading used in this channel's instructions.")]
    question: Annotated[str | None, Field(description="Paper question, or null for myTax.")]
    label: Annotated[str | None, Field(description="Paper amount label, or null for myTax.")]
    source_url: Annotated[str, Field(description="ATO instructions for this year and channel.")]
    source_quote: Annotated[str, Field(description="Short passage identifying the expense.")]
    checked_on: Annotated[DateText, Field(description="Date the ATO instructions were checked.")]


class ReturnLabelLookup(ResultObject):
    year: YearText
    channel: str
    item: str
    status: Literal["FOUND", "UNVERIFIED"]
    destination: ReturnDestination | None
    review_note: str


class EngineResult(ResultObject):
    ok: Annotated[
        Literal[True],
        Field(description="The review ran; this does not mean compliance or a known verdict."),
    ]
    engine: Annotated[str, Field(description="Delegated distribution that produced this result.")]
    engine_version: Annotated[str, Field(description="Installed version of that engine.")]


class Industry(ResultObject):
    name: Annotated[str, Field(description="Business-type name accepted by get_ato_benchmarks.")]
    key_ratio: Annotated[str, Field(description="ATO key-ratio identifier for this industry.")]


class IndustryList(EngineResult):
    benchmark_year: YearText
    count: Annotated[int, Field(ge=0, description="Number of industries returned in this page.")]
    total_count: Annotated[int, Field(ge=0, description="Matching industries before pagination.")]
    offset: Annotated[int, Field(ge=0, description="Requested position in the filtered results.")]
    has_more: Annotated[
        bool, Field(description="Whether another page of matching industries exists.")
    ]
    next_offset: Annotated[
        int | None,
        Field(ge=0, description="Pass as offset for the next page; null when no matches remain."),
    ]
    total_business_types: Annotated[
        int, Field(description="Total industries in the selected dataset.")
    ]
    industries: Annotated[
        list[Industry], Field(description="This page of matching industries; empty if none remain.")
    ]
    source: Provenance


class BenchmarkRatio(ResultObject):
    ratio: Annotated[str, Field(description="Ratio identifier.")]
    label: Annotated[str, Field(description="Human-readable ratio name.")]
    value: MaybeDecimal
    percent: Annotated[
        str | None, Field(description="Formatted percentage, or null if unavailable.")
    ]
    benchmark_min: MaybeDecimal
    benchmark_max: MaybeDecimal
    status: Annotated[
        str,
        Field(
            description=(
                "Engine comparison status; not_supplied means facts do not establish the ratio."
            )
        ),
    ]
    is_key_ratio: Annotated[bool, Field(description="Whether this is the selected ATO key ratio.")]
    benchmark_source: Annotated[
        str | None,
        Field(
            description=(
                "Where the range came from: ato_dataset, or ato_industry_page for an ATO other "
                "benchmark that is a guide only and never the key ratio; null without a range."
            )
        ),
    ]


class BenchmarkComparison(EngineResult):
    benchmark_year: YearText
    business_type: Annotated[str, Field(description="Selected ATO industry name.")]
    key_ratio: Annotated[str, Field(description="Selected ATO key-ratio identifier.")]
    turnover: MaybeDecimal
    turnover_basis: Annotated[
        str | None, Field(description="Engine denominator basis; null if unestablished.")
    ]
    turnover_band: Annotated[
        dict[str, str] | None,
        Field(description="Selected dataset band and label, or null if unavailable."),
    ]
    figures: Annotated[
        dict[str, MaybeDecimal], Field(description="Engine figures; unevidenced totals are null.")
    ]
    bucket_totals: Annotated[
        dict[str, MaybeDecimal], Field(description="Bucket amounts; omitted inputs remain null.")
    ]
    ratios: Annotated[
        list[BenchmarkRatio], Field(description="Comparisons, including unevidenced ratios.")
    ]
    unreviewed_accounts: Annotated[
        None, Field(description="Unknown: this tool receives totals, not an account ledger.")
    ]
    notes: Annotated[list[str], Field(description="Dataset and missing-fact explanations.")]
    checks_to_make: Annotated[
        list[str], Field(description="Suggested human checks, not findings of wrongdoing.")
    ]
    source: Provenance
    industry_page_source: Annotated[
        dict[str, Any] | None,
        Field(
            description=(
                "The ATO industry page behind any ato_industry_page range in the selected band "
                "(address, QC reference, retrieval date, text digest, reuse terms), or null."
            )
        ),
    ]
    disclaimer: Annotated[
        str, Field(description="Engine limitations on using benchmark comparisons.")
    ]
    supplied_buckets: Annotated[
        list[str], Field(description="Buckets explicitly supplied by the operator.")
    ]
    omitted_buckets: Annotated[
        list[str], Field(description="Buckets not supplied; never evidence of zero.")
    ]
    complete_buckets: Annotated[
        bool, Field(description="Whether all required expense buckets were supplied.")
    ]


class VerdictQualification(ResultObject):
    """What an ON_TIME verdict or horizon candidate did not assess. Absent otherwise."""

    code: Annotated[
        Literal["RETURNED_CONTRIBUTIONS_NOT_ASSESSED"],
        Field(description="Stable token for this limit."),
    ]
    returned_contributions_assessed: Annotated[
        Literal[False],
        Field(description="No tool input records a contribution the fund returned."),
    ]
    assumes_fund_kept_every_receipt: Annotated[
        Literal[True],
        Field(description="ON_TIME holds only if the fund kept every receipt."),
    ]
    statement: NotRequired[
        Annotated[str, Field(description="The limit in words, on a pack; rows hold it in caveats.")]
    ]


QualifiedVerdict = Annotated[
    VerdictQualification,
    Field(
        description=(
            "Limit on an ON_TIME verdict or horizon candidate, required with it; "
            "check fund records for returns."
        )
    ),
]


def _without_response_detail() -> ConfigDict:
    return ConfigDict(
        extra="allow",
        strict=True,
        json_schema_extra={
            "not": {"required": ["response_detail"]},
        },
    )


def _required_when(*conditions: dict[str, Any]) -> ConfigDict:
    """Publish a conditional requirement so a validating client refuses a bare result."""
    return ConfigDict(
        extra="allow",
        strict=True,
        json_schema_extra={
            "if": {
                "anyOf": [
                    {"properties": condition, "required": list(condition)}
                    for condition in conditions
                ]
            },
            "then": {"required": ["verdict_qualification"]},
        },
    )


class UnresolvedDay(ResultObject):
    date: DateText
    name: Annotated[str, Field(description="Holiday name.")]
    jurisdictions: Annotated[
        list[str], Field(description="States and territories where the holiday falls.")
    ]
    reason: Annotated[
        str, Field(description="Stable token for the question SGAA 1992 s 6(1) leaves open.")
    ]


@with_config(
    _required_when(
        {"verdict": {"const": "ON_TIME"}},
        {"horizon_verdicts": {"type": "array", "contains": {"const": "ON_TIME"}}},
    )
)
class PaydayAssessment(ResultObject):
    employee_id: Annotated[str, Field(description="Operator reference echoed from the input.")]
    qe_day: DateText
    sg_amount: DecimalText
    remitted_amount: Annotated[
        MaybeDecimal,
        Field(description="Explicit remitted amount; null preserves legacy semantics."),
    ]
    matched_amount: Annotated[
        MaybeDecimal,
        Field(description="Amount associated with this payday; null means not supplied."),
    ]
    remitted: Annotated[
        DateText | None, Field(description="Remittance date, YYYY-MM-DD, or null if unknown.")
    ]
    received: Annotated[
        DateText | None, Field(description="Fund-receipt date, YYYY-MM-DD, or null if unknown.")
    ]
    due: Annotated[
        DateText | None,
        Field(
            description=(
                "Engine deadline, YYYY-MM-DD; null when not applicable, or when status is "
                "UNRESOLVED (read possible_dues)."
            )
        ),
    ]
    status: NotRequired[
        Annotated[
            Literal["UNRESOLVED"],
            Field(
                description=(
                    "Status of the due date, not the verdict. Present only where an unresolved "
                    "2026 holiday leaves more than one possible due date."
                )
            ),
        ]
    ]
    possible_dues: NotRequired[
        Annotated[
            list[DateText],
            Field(description="Possible due dates, earliest first; present with status."),
        ]
    ]
    due_date_note: NotRequired[
        Annotated[str, Field(description="Why no due date is given; present with status.")]
    ]
    unresolved_days: NotRequired[
        Annotated[
            list[UnresolvedDay],
            Field(description="The holidays the due date turns on; present with status."),
        ]
    ]
    pathway: Annotated[str, Field(description="Deadline pathway chosen by the engine.")]
    verdict: Annotated[
        str,
        Field(
            description=(
                "Engine contribution verdict; read alongside caveats and pathway, and "
                "ON_TIME alongside verdict_qualification."
            )
        ),
    ]
    verdict_qualification: NotRequired[QualifiedVerdict]
    days_late: Annotated[
        int | None, Field(description="Engine days late, or null when not established.")
    ]
    lateness_basis: Annotated[
        str | None, Field(description="Receipt or assessment basis used to measure lateness.")
    ]
    base_shortfall: MaybeDecimal
    final_shortfall: MaybeDecimal
    notional_earnings: MaybeDecimal
    experimental_sgc_low: SgcEstimate
    experimental_sgc_high: SgcEstimate
    uplift: Annotated[
        dict[str, dict[str, DecimalText]] | None,
        Field(
            description="Experimental uplift scenarios by history and disclosure timing, or null."
        ),
    ]
    notes: Annotated[list[str], Field(description="Engine assessment notes.")]
    caveats: Caveats
    horizon_verdicts: Annotated[
        list[str] | None,
        Field(
            description=(
                "Engine horizon verdicts, when available; an ON_TIME candidate carries "
                "verdict_qualification."
            )
        ),
    ]


class PaydayReview(EngineResult):
    law_content_date: DateText
    assessment_scope: Annotated[
        Literal["single_contribution"],
        Field(description="Related contributions and SG entitlement were not reviewed."),
    ]
    as_at: Annotated[DateText, Field(description="Explicit operator assessment date, YYYY-MM-DD.")]
    disclaimer: Annotated[
        str, Field(description="Experimental review and fund-receipt limitations.")
    ]
    not_covered: Annotated[
        list[str],
        Field(description="Explicit statutory and operational boundaries outside this tool."),
    ]
    result: Annotated[
        PaydayAssessment,
        Field(description="Contribution assessment; not a compliance determination."),
    ]


class RateTableSource(ResultObject):
    uri: Annotated[str, Field(description="The rate table the engine read.")]
    sha256: Annotated[
        str, Field(description="SHA-256 of the table text the figure was computed from.")
    ]


class Manifest(ResultObject):
    """Which statutory tables a figure was computed from, and their digests."""

    rate_table_uris: Annotated[
        list[RateTableSource],
        Field(
            description=(
                "Statutory rate tables this answer consumed, each with the digest of "
                "what was read. Empty when no rate table was consulted."
            )
        ),
    ]


class VerificationSource(ResultObject):
    verify_at: Annotated[
        str | None,
        Field(description="Engine verification URL; empty or null when none is available."),
    ]
    rate_table_uris: Annotated[
        list[RateTableSource],
        Field(
            description=(
                "Statutory rate tables this answer consumed, each with the digest of "
                "what was read. Empty when the figure came from the request alone."
            )
        ),
    ]


class PaydayGroupReview(EngineResult):
    law_content_date: DateText
    as_at: DateText
    assessment_scope: Literal["contribution_group"]
    disclaimer: str
    not_covered: list[str]
    caveats: Caveats
    results: list[PaydayAssessment]


PaydayEvidenceFiles = TypedDict("PaydayEvidenceFiles", {
    "report.csv": str,
    "practitioner-review.md": str,
    "exceptions.json": str,
    "decision-log.md": str,
})


@with_config(_required_when({"review_exit_code": {"const": 0}}))
class PaydayEvidencePack(EngineResult):
    law_content_date: DateText
    as_at: DateText
    disclaimer: str
    review_exit_code: Literal[0, 2]
    verdict_qualification: NotRequired[QualifiedVerdict]
    files: PaydayEvidenceFiles
    caveats: Caveats


GstStatements = Annotated[list[str], Field(description="Retain when presenting the result.")]
LineRefs = Annotated[list[str], Field(description="Supplied line ids, in input order.")]


class GstCodingLine(ResultObject):
    id: str
    entity: str
    date: DateText
    amount: DecimalText
    state: Literal[
        "unknown_gst_code", "gst_differs_from_registration", "between_entities",
        "coded", "suggested", "nothing_suggested",
    ]
    reason: str
    counterpart: Annotated[
        str | None, Field(description="Matched line of another entity; null when none.")
    ]
    sections: Annotated[list[str], Field(description="GST Act provisions behind the state.")]


class GstCodingReview(EngineResult):
    review: Literal["gst_coding"]
    disclaimer: str
    lines: list[GstCodingLine]
    counts: Annotated[dict[str, int], Field(description="Lines per state, every state listed.")]
    facts_used: Annotated[dict[str, Any], Field(description="Registrations, window and codes.")]
    not_decided: GstStatements
    sources: list[str]
    source_checked: DateText
    warnings: GstStatements


class BasLabelComparison(ResultObject):
    status: Literal["matches", "differs", "not_reported", "negative_ledger"]
    ledger: DecimalText
    ledger_whole_dollars: DecimalText
    lodged: MaybeDecimal
    difference: Annotated[
        DecimalText | None,
        Field(description="Ledger whole dollars less lodged; null unless status is differs."),
    ]
    lines: Annotated[list[str], Field(description="Lines behind a differing or negative figure.")]


class BasPeriodReconciliation(ResultObject):
    period: str
    start: DateText
    end: DateText
    lodged: Annotated[bool, Field(description="Whether lodged figures were supplied.")]
    labels: dict[str, BasLabelComparison]
    kept_out: Annotated[list[str], Field(description="Lines coded as excluded from the BAS.")]
    timing: Annotated[
        list[str], Field(description="Lines invoiced in this period but attributed elsewhere.")
    ]


class BasReconciliation(EngineResult):
    review: Literal["bas_reconciliation"]
    disclaimer: str
    basis: Literal["cash", "accruals"]
    periods: list[BasPeriodReconciliation]
    not_lodged: Annotated[list[str], Field(description="Periods with lines but no figures.")]
    no_ledger_lines: Annotated[list[str], Field(description="Lodged periods with no lines.")]
    outside_periods: LineRefs
    unpaid: LineRefs
    facts_used: Annotated[dict[str, Any], Field(description="Basis, G1 choice, codes, rounding.")]
    not_decided: GstStatements
    sources: list[str]
    source_checked: DateText
    warnings: GstStatements


class LodgmentObligation(ResultObject):
    obligation: str
    period: Annotated[str, Field(description="Statement period or income year.")]
    kind: Literal["lodgment", "payment", "concession"]
    status: Annotated[
        Literal["DETERMINED", "UNKNOWN"],
        Field(description="UNKNOWN names what is missing; never replace it with a date."),
    ]
    due_date: Annotated[
        DateText | None, Field(description="Date after the next-business-day roll; null when "
                               "UNKNOWN.")
    ]
    nominal_due_date: Annotated[
        DateText | None, Field(description="Date the rule names, before the roll.")
    ]
    rule_id: str
    summary: str
    source_url: str
    source_provision: str
    source_checked: DateText
    holiday_roll: Annotated[
        dict[str, Any] | None, Field(description="Weekend days and holidays passed over.")
    ]
    missing: Annotated[list[str], Field(description="Facts not supplied or questions open.")]
    payment: NotRequired[Annotated[
        Literal["with_lodgment", "separate", "none", "unknown"],
        Field(description="On lodgment rows: how the payment date relates to this one."),
    ]]


class LodgmentCalendar(EngineResult):
    calendar: Literal["lodgment_due_dates"]
    disclaimer: str
    program_year: YearText
    request: Annotated[dict[str, Any], Field(description="Obligation, entity, year, channel.")]
    facts_used: Annotated[dict[str, bool | None], Field(description="Each fact; null is "
                                                         "not supplied.")]
    obligations: list[LodgmentObligation]
    counts: Annotated[dict[str, int], Field(description="Rows per status.")]
    holiday_calendar: Annotated[
        dict[str, Any], Field(description="Holiday rule, ATO table source and coverage.")
    ]
    not_decided: GstStatements
    warnings: GstStatements
    source_checked: DateText


class LibraryExcerpt(ResultObject):
    path: str
    sha256: str
    start_line: int
    end_line: int
    total_lines: int
    heading: str | None
    pdf_page: int | None
    text: str
    notice: str


class LibrarySearch(ResultObject):
    matches: list[LibraryExcerpt]
    has_more: bool
    next_offset: int | None
    skipped_files: int
    notice: str


CorpusProvenance = Annotated[
    dict[str, Any],
    Field(
        description=(
            "Corpus-level source, retrieval date and licence terms from the operator's "
            "configured corpus; empty when the corpus ships no manifest."
        )
    ),
]


class AsAtStanding(ResultObject):
    """A title's compilation window against one date, in the corpus builder's field names."""

    date: DateText
    status: Annotated[
        Literal["captured", "before_compilation", "superseded", "after_retrieval"],
        Field(description="How the compilation the corpus holds relates to date. captured is "
                          "not a finding that the text was the law then."),
    ]
    compilation_date: DateText
    superseded_from: Annotated[
        DateText | None, Field(description="When a later version started, or null if the "
                                           "version was current when the corpus was built."),
    ]
    retrieved: DateText
    covers: Annotated[str, Field(description="What the status covers. Retain it.")]
    next_step: Annotated[
        str | None, Field(description="What to do about a refused title; null for captured."),
    ]


class CompilationWindow(ResultObject):
    """One compilation of a title the corpus holds, in the corpus builder's field names."""

    compilation_date: DateText
    superseded_from: Annotated[
        DateText | None, Field(description="When the next version started, or null if the "
                                           "version was current when the corpus was built."),
    ]
    retrieved: DateText


class AsAtRefusal(ResultObject):
    """One title a date withheld, so that no row is left out silently."""

    refused: Literal[True]
    register_id: str | None
    act: str | None
    matching_rows: Annotated[
        int, Field(ge=0, description="Rows withheld that hold every word, or for a read, "
                                     "the rows that read asked for.")
    ]
    partial_rows: Annotated[
        int, Field(ge=0, description="Rows withheld that the search would have offered as "
                                     "partial hits.")
    ]
    as_at: AsAtStanding
    held_compilations: NotRequired[Annotated[
        list[CompilationWindow],
        Field(description="Only for a title the corpus holds in more than one compilation: "
                          "each window it holds, earliest first. None covers the date."),
    ]]


class AsAtSummary(ResultObject):
    date: DateText
    rows: Annotated[int, Field(ge=0, description="Rows returned on this page.")]
    withheld_rows: Annotated[int, Field(ge=0, description="Rows withheld across all refusals.")]
    refused_titles: Annotated[
        int, Field(ge=0, description="Titles refused, which can exceed the refusals listed.")
    ]
    unlisted_titles: Annotated[
        dict[str, list[str | None]],
        Field(description="Register ids of refused titles past the refusals list, by status."),
    ]
    titles: Annotated[
        dict[str, int], Field(description="Titles in the corpus at each status for date.")
    ]
    covers: Annotated[str, Field(description="What the status covers. Retain it.")]


Refusals = Annotated[
    list[AsAtRefusal],
    Field(description="Only with as_at. Each title withheld for that date, with its status "
                      "and next step. A refusal is an answer, not an empty search."),
]


class LegislationSection(ResultObject):
    """One cited provision copied from the operator's corpus at its build date."""

    row_id: str | None
    register_id: str | None
    act: str | None
    collection: str | None
    section: str | None
    heading: str | None
    container: str | None
    kind: str | None
    compilation_number: str | None
    compilation_date: str | None
    retrieved: NotRequired[Annotated[
        str | None, Field(description="Date this stored text was captured, not a live check."),
    ]]
    superseded_from: NotRequired[Annotated[
        str | None, Field(description="Recorded successor-version start, when supplied by "
                                      "the corpus; not the application date of every provision."),
    ]]
    version_is_current: bool | None
    register_page: str | None
    source_url: str | None
    licence: str | None
    attribution: str | None
    text: str
    total_chars: Annotated[
        int, Field(ge=0, description="Characters in the stored provision before truncation.")
    ]
    caveats: Caveats
    as_at: NotRequired[Annotated[
        AsAtStanding, Field(description="Only with as_at. This row's status and window."),
    ]]


PartialLabel = Annotated[
    Literal["partial"],
    Field(description="Holds at least 2 of the query's words but not all, a modal word's "
                      "opposite form counting towards the 2: not a match."),
]
MatchedWords = Annotated[list[str], Field(description="The query words this row holds.")]
MissingWords = Annotated[list[str], Field(description="The query words this row lacks.")]
DroppedWords = Annotated[
    list[str],
    Field(description="Stop words left out of the query before searching; matches need not "
                      "hold them."),
]


class PartialLegislationHit(LegislationSection):
    """A provision holding only some of the query's words, which is not a match."""

    match: PartialLabel
    matched_words: MatchedWords
    missing_words: MissingWords


class LegislationSearch(ResultObject):
    matches: Annotated[
        list[LegislationSection],
        Field(description="Provisions holding every query word other than dropped_words."),
    ]
    partial_hits: Annotated[
        list[PartialLegislationHit],
        Field(description="Provisions whose heading and text hold at least 2 of the words "
                          "and every word with a digit, but not all the words, ranked below "
                          "every match. A modal word's opposite form counts towards the 2 but "
                          "stays in missing_words, so matched_words can hold fewer than 2 "
                          "words. Never present one as a match."),
    ]
    dropped_words: DroppedWords
    has_more: bool
    next_offset: int | None
    corpus: CorpusProvenance
    notice: str
    refusals: NotRequired[Refusals]
    as_at_summary: NotRequired[Annotated[
        AsAtSummary, Field(description="Only with as_at. Counts rows and every title's status."),
    ]]


class LegislationExcerpt(ResultObject):
    section: LegislationSection
    start: Annotated[
        int, Field(ge=0, description="Character of the stored provision this part starts at.")
    ]
    next_start: Annotated[
        int | None,
        Field(ge=1, description="Where the next part begins; pass it as start to continue. "
                                "null when this part reaches the end of the provision."),
    ]
    before: Annotated[
        list[LegislationSection],
        Field(description="Up to neighbours provisions before the cited one in document "
                          "order, nearest last, at search length."),
    ]
    after: Annotated[
        list[LegislationSection],
        Field(description="Up to neighbours provisions after the cited one in document "
                          "order, nearest first, at search length."),
    ]
    corpus: CorpusProvenance
    notice: str
    refusals: NotRequired[Refusals]


RulingsProvenance = Annotated[
    dict[str, Any],
    Field(
        description=(
            "The operator's configured rulings runs: how many are configured and serving, "
            "documents served and withheld, the fetch-date range, each reuse notice with the "
            "runs carrying it and how results are ordered."
        )
    ),
]


class RulingParagraph(ResultObject):
    """One paragraph copied from an ATO Legal Database document on its fetch date."""

    row_ref: Annotated[
        str,
        Field(description="Run, document and line of this copy; pass it to read_ato_ruling."),
    ]
    docid: str | None
    family: str | None
    title: str | None
    paragraph: str | None
    numbering: str | None
    heading: str | None
    text: str
    total_chars: Annotated[
        int, Field(ge=0, description="Characters in the stored paragraph before truncation.")
    ]
    source_url: str | None
    source_sha256: str | None
    fetched_on: str | None
    licence_basis: str | None
    withdrawal_status: NotRequired[Annotated[
        Literal["UNKNOWN", "NOTICE_PRESENT"],
        Field(description="Notice observed in the stored page on fetched_on, not live status. "
                          "UNKNOWN includes older captures and never means not withdrawn."),
    ]]
    withdrawal_notice: NotRequired[Annotated[
        str, Field(description="Captured withdrawal notice text; truncation appears in caveats."),
    ]]
    run: str
    serving: Annotated[
        bool,
        Field(description="False when a later run holds a newer copy of this document."),
    ]
    caveats: Caveats


class RulingsSearch(ResultObject):
    matches: list[RulingParagraph]
    has_more: bool
    next_offset: int | None
    corpus: RulingsProvenance
    notice: str


class RulingExcerpt(ResultObject):
    paragraph: RulingParagraph
    start: Annotated[
        int, Field(ge=0, description="Character of the stored paragraph this part starts at.")
    ]
    next_start: Annotated[
        int | None,
        Field(ge=1, description="Where the next part begins; pass it as start to continue. "
                                "null when this part reaches the end of the paragraph."),
    ]
    before: Annotated[
        list[RulingParagraph],
        Field(description="Up to neighbours paragraphs of the same document before the cited "
                          "one in the run's order, nearest last, at search length."),
    ]
    after: Annotated[
        list[RulingParagraph],
        Field(description="Up to neighbours paragraphs of the same document after the cited "
                          "one in the run's order, nearest first, at search length."),
    ]
    corpus: RulingsProvenance
    notice: str


class TermDefinition(LegislationSection):
    """One statutory definition with the citation of the dictionary section holding it."""

    head: Annotated[
        str, Field(description="The defined expression as the dictionary writes it.")
    ]
    match: Annotated[
        Literal["exact", "partial"],
        Field(description="exact when the defined expression is the term; partial when it "
                          "contains every word of the term."),
    ]


class TermDefinitions(ResultObject):
    term: str
    defined: Annotated[
        bool,
        Field(description="true when a dictionary entry for the term itself was found; false "
                          "when none was, which is not a finding that the law leaves the "
                          "expression undefined."),
    ]
    nearest_terms: Annotated[
        list[str],
        Field(description="When defined is false, the longer defined expressions found that "
                          "hold every word of the term, best ranked first; otherwise empty."),
    ]
    defined_note: Annotated[
        str | None,
        Field(description="Why defined is false and what it does not establish; null when "
                          "defined is true."),
    ]
    definitions: list[TermDefinition]
    has_more: bool
    corpus: CorpusProvenance
    notice: str


class CitingProvision(LegislationSection):
    """A provision whose text cites the section, cut to the paragraph citing it."""

    citations: Annotated[
        list[str],
        Field(description="Each distinct citation of the section in the provision's text, as "
                          "written."),
    ]


class CitedProvision(ResultObject):
    row_id: str | None
    register_id: str | None
    act: str | None
    section: str | None
    heading: str | None


class CitingProvisions(ResultObject):
    provision: CitedProvision
    cited_by: list[CitingProvision]
    has_more: bool
    corpus: CorpusProvenance
    notice: str


class RateEntry(ResultObject):
    """One legislated rate, threshold or factor with the provision that sets it."""

    rate_id: str | None
    register_id: str | None
    act: str | None
    collection: str | None
    section: str | None
    heading: str | None
    topic: str | None
    kind: str | None
    amounts: Annotated[
        list[str], Field(description="Amounts as they appear in the provision, unparsed.")
    ]
    years: Annotated[
        list[str], Field(description="Years as they appear in the provision, unparsed.")
    ]
    compilation_number: str | None
    compilation_date: str | None
    version_is_current: bool | None
    register_page: str | None
    content: str
    total_chars: Annotated[
        int, Field(ge=0, description="Characters in the stored passage before truncation.")
    ]
    caveats: Caveats


class PartialRateHit(RateEntry):
    """A rate row holding only some of the query's words, which is not a match."""

    match: PartialLabel
    matched_words: MatchedWords
    missing_words: MissingWords


class RateSearch(ResultObject):
    matches: Annotated[
        list[RateEntry],
        Field(description="Rows holding every query word other than dropped_words."),
    ]
    partial_hits: Annotated[
        list[PartialRateHit],
        Field(description="Rows whose heading, topic and content hold at least 2 of the words "
                          "and every word with a digit, but not all the words, ranked below "
                          "every match. A modal word's opposite form counts towards the 2 but "
                          "stays in missing_words, so matched_words can hold fewer than 2 "
                          "words. Never present one as a match."),
    ]
    dropped_words: DroppedWords
    has_more: bool
    next_offset: int | None
    corpus: CorpusProvenance
    notice: str


class TaxCalculation(EngineResult):
    calculation: str
    period: str
    amounts: dict[str, DecimalText]
    rates: dict[str, Annotated[str, Field(
        description="A rate as an engine decimal string, or a date or basis the worksheet "
        "applied.")]]
    scope: str
    sources: list[str]
    source_checked: DateText
    warnings: list[str]
    file_note: NotRequired[Annotated[str, Field(
        description="Markdown file note restating this result, present only when requested: "
        "facts relied on, calculation, assumptions, provisions and dated sources, and open "
        "issues. It adds no figure; retain its caveats.")]]


Unknown = Annotated[
    Literal["UNKNOWN"], Field(description="The installed engine records no such fact.")
]


class FreshnessPeriod(ResultObject):
    id: Annotated[str, Field(description="Engine label for the period.")]
    basis: Annotated[str, Field(description="What kind of period the label names.")]
    start: DateText
    end: DateText


class DatasetFreshness(ResultObject):
    dataset: Annotated[str, Field(description="Bundled dataset identifier.")]
    description: str
    tools: Annotated[list[str], Field(description="Tools that read this dataset.")]
    engine: Annotated[str, Field(description="Distribution that ships the dataset.")]
    engine_version: Annotated[
        str, Field(description="Installed version of that engine, or UNKNOWN.")
    ]
    effective_periods: Annotated[
        list[FreshnessPeriod] | Unknown,
        Field(description="Periods the installed data records; never a currency claim."),
    ]
    sources: Annotated[list[str] | Unknown, Field(description="Source URLs the engine records.")]
    retrieved: Annotated[
        list[DateText] | Unknown, Field(description="Recorded retrieval or seen dates.")
    ]
    source_checked: Annotated[
        DateText | Unknown, Field(description="Recorded source review date.")
    ]
    provenance: Provenance
    as_at_status: NotRequired[Annotated[
        Literal["INSIDE_RECORDED_PERIOD", "OUTSIDE_RECORDED_PERIOD", "UNKNOWN"],
        Field(description="Only with as_at. Inside a recorded period is not current data."),
    ]]


class DataFreshness(ResultObject):
    ok: Annotated[Literal[True], Field(description="The report ran.")]
    server: Annotated[
        dict[str, str], Field(description="Installed server distribution and version, or "
                              "UNKNOWN. A cached release can be older than the latest.")
    ]
    bundled_data: Literal[True]
    live_lookup: Literal[False]
    currency: Annotated[
        Literal["NOT_ESTABLISHED"],
        Field(description="This tool never establishes that data is current."),
    ]
    statement: Annotated[str, Field(description="Limits to retain when presenting the result.")]
    as_at: Annotated[DateText | None, Field(description="The as_at supplied, or null.")]
    tool: Annotated[str | None, Field(description="The tool filter supplied, or null.")]
    datasets: list[DatasetFreshness]
    not_listed: Annotated[str, Field(description="Tools whose data is not bundled.")]


class ReviewedRateRecord(ResultObject):
    """One reviewed record exactly as the bundled dataset holds it."""

    id: str
    label: str
    value: Annotated[
        Any, Field(description="A number, an ISO date or a list of tax brackets, per unit.")
    ]
    unit: Annotated[
        str, Field(description="AUD, percent, cents_per_km, factor, date or tax_scale.")
    ]
    period: Annotated[
        dict[str, str], Field(description="The record's income_year or effective dates.")
    ]
    source_url: Annotated[str, Field(description="The ATO page the value was read from.")]
    retrieved_at: Annotated[
        str, Field(description="When that page was captured, not a live check.")
    ]
    quote: Annotated[str, Field(description="Verbatim page text containing the value.")]
    period_quote: NotRequired[Annotated[
        str, Field(description="Verbatim page text naming the year, when quote does not.")
    ]]
    pattern: NotRequired[Annotated[
        str, Field(description="Regex with one group that re-reads the value from the page.")
    ]]
    legislation: NotRequired[Annotated[
        list[dict[str, str]],
        Field(description="Provisions the notes cite: title_id, provision, any application."),
    ]]
    notes: NotRequired[Annotated[
        str, Field(description="The record's caveats; retain them with the value.")
    ]]


class ReviewedRate(ResultObject):
    ok: Annotated[Literal[True], Field(description="The lookup ran; see status for its outcome.")]
    status: Annotated[
        Literal["FOUND", "REFUSED"],
        Field(description="REFUSED carries no figure; never fill the gap with a nearby year."),
    ]
    record_id: str
    as_at: DateText
    covered_years: Annotated[
        list[YearText], Field(description="The income years the bundled records cover.")
    ]
    record: Annotated[
        ReviewedRateRecord | None, Field(description="The record when FOUND, otherwise null.")
    ]
    refusal: Annotated[
        Literal["UNKNOWN_ID", "OUTSIDE_COVERED_YEARS", "OUTSIDE_RECORD_PERIOD",
                "NO_RECORDED_PERIOD"] | None,
        Field(description="Why no figure came back, or null when FOUND."),
    ]
    reason: Annotated[str | None, Field(description="The refusal in words; null when FOUND.")]
    record_period: Annotated[
        dict[str, str] | None,
        Field(description="The period the named record holds; null when FOUND or unknown."),
    ]
    covering_ids: Annotated[
        list[str],
        Field(description="Records of the same figure that do cover as_at, if any."),
    ]
    known_ids: Annotated[
        list[str], Field(description="Every record id; supplied for an unknown id only.")
    ]
    after_last_read: Annotated[
        bool,
        Field(description="True when an open-ended record is asked about a date after it was "
                          "last read, so it does not show the figure still applied."),
    ]
    after_last_read_note: Annotated[
        str | None,
        Field(description="That limit in words; retain it. Null when after_last_read is false."),
    ]
    currency: Annotated[
        Literal["NOT_ESTABLISHED"],
        Field(description="A record never establishes that a figure is current."),
    ]
    statement: Annotated[str, Field(description="Limits to retain when presenting the result.")]


class Div7aResult(EngineResult):
    law_content_date: DateText
    law_compilation: Annotated[str, Field(description="Compiled law identified by the engine.")]
    disclaimer: Annotated[
        str, Field(description="Experimental scope and human-review requirements.")
    ]


class SummaryDetails(ResultObject):
    response_detail: Annotated[Literal["summary"], Field(description="Summary response marker.")]
    source: Annotated[VerificationSource, Field(description="Concise verification source.")]


class RateFields(Div7aResult):
    year_of_income: YearText
    verdict: Annotated[
        Literal["KNOWN", "UNKNOWN"], Field(description="Whether the engine has a reviewed rate.")
    ]
    benchmark_rate: Annotated[
        DecimalText | None,
        Field(description="Decimal fraction, e.g. 0.08 means 8%; null if UNKNOWN."),
    ]
    reason: Annotated[
        str | None,
        Field(description="Engine explanation when the rate is unavailable; otherwise null."),
    ]


class RateSummary(RateFields, SummaryDetails):
    """Concise rate result with source link."""


@with_config(_without_response_detail())
class RateFull(RateFields):
    provenance: Provenance
    manifest: Manifest
    statutory_trace: Trace


class Div7aRate(RootModel[RateSummary | RateFull]):
    model_config = ConfigDict(json_schema_extra={"type": "object"})

    @model_validator(mode="before")
    @classmethod
    def require_summary_source(cls, value: Any) -> Any:
        if isinstance(value, dict) and "response_detail" in value:
            # Do not let a malformed summary fall back to the full union branch.
            TypeAdapter(RateSummary).validate_python(value)
        return value


class Div7aGate(ResultObject):
    verdict: Annotated[
        Literal["COMPLYING", "NOT_COMPLYING", "UNKNOWN"],
        Field(description="Reviewed s 109N gate only; UNKNOWN never means false or compliant."),
    ]
    loan_id: Annotated[str, Field(description="Operator loan reference.")]
    benchmark_year_used: Annotated[
        YearText | Literal[""] | None,
        Field(description="Engine benchmark year, YYYY-YY, or empty/null when unknown."),
    ]
    benchmark_rate: MaybeDecimal
    maximum_term_years_allowed: MaybeDecimal
    reasons: Reasons
    reason_codes: ReasonCodes
    caveats: Caveats


class GateFull(Div7aGate):
    benchmark_provenance: Provenance | None
    manifest: Manifest
    limbs: Annotated[list[dict[str, str]], Field(description="Individual s 109N findings.")]
    statutory_trace: Trace


class Div7aRepayment(ResultObject):
    verdict: Annotated[
        str,
        Field(
            description="Engine s 109E outcome, including MYR_MET, MYR_SHORT, UNKNOWN or REFUSED."
        ),
    ]
    loan_id: Annotated[str, Field(description="Operator loan reference.")]
    year_of_income: YearText
    gate_verdict: Annotated[
        str | None, Field(description="s 109N gate outcome used in the repayment review.")
    ]
    benchmark_rate: MaybeDecimal
    amalgamated_loan_unpaid_at_end_of_previous_year: MaybeDecimal
    remaining_term_years_used: MaybeDecimal
    myr_required: Annotated[
        DecimalText | None, Field(description="Required repayment in AUD; null if not determined.")
    ]
    payments_applied: MaybeDecimal
    shortfall: MaybeDecimal
    experimental_deemed_dividend_exposure: Annotated[
        DecimalText | None,
        Field(
            description="Experimental AUD exposure only, not an assessed dividend; null if unknown."
        ),
    ]
    rounding: Annotated[str, Field(description="Rounding rule reported by the engine.")]
    reasons: Reasons
    reason_codes: ReasonCodes
    caveats: Caveats


class RepaymentFull(Div7aRepayment):
    benchmark_provenance: Provenance | None
    manifest: Manifest
    statutory_trace: Trace


class ReviewSummary(Div7aResult, SummaryDetails):
    gate: Annotated[Div7aGate, Field(description="s 109N gate outcome and reasons.")]
    minimum_yearly_repayment: Annotated[
        Div7aRepayment, Field(description="s 109E review or refusal.")
    ]


@with_config(_without_response_detail())
class ReviewFull(Div7aResult):
    gate: Annotated[GateFull, Field(description="s 109N gate with full audit fields.")]
    minimum_yearly_repayment: Annotated[
        RepaymentFull, Field(description="s 109E review with full audit fields.")
    ]


class Div7aReview(RootModel[ReviewSummary | ReviewFull]):
    model_config = ConfigDict(json_schema_extra={"type": "object"})

    @model_validator(mode="before")
    @classmethod
    def require_summary_source(cls, value: Any) -> Any:
        if isinstance(value, dict) and "response_detail" in value:
            TypeAdapter(ReviewSummary).validate_python(value)
        return value


class IdentifierCheck(ResultObject):
    ok: Annotated[Literal[True], Field(description="The check ran; not that the number passed.")]
    identifier: Literal["ABN", "ACN"]
    result: Annotated[
        Literal["CHECK_DIGIT_VALID", "CHECK_DIGIT_INVALID", "MALFORMED"],
        Field(description="Outcome of the arithmetic; never a registration status."),
    ]
    check_digit_valid: bool
    formatted: Annotated[
        str | None, Field(description="The digits in the usual groups; null when malformed.")
    ]
    reason: str
    abr_registration_established: Annotated[
        Literal[False], Field(description="A check digit never establishes ABR registration.")
    ]
    gst_registration_established: Annotated[
        Literal[False], Field(description="A check digit never establishes GST registration.")
    ]
    not_established: Annotated[str, Field(description="Retain when presenting the result.")]
    source_url: str
    source_provision: str
    source_checked: DateText


class BsbFormatCheck(ResultObject):
    ok: Annotated[Literal[True], Field(description="The check ran; not that the BSB exists.")]
    identifier: Literal["BSB"]
    result: Annotated[
        Literal["FORMAT_VALID", "MALFORMED"],
        Field(description="Outcome of the format test; never a directory lookup."),
    ]
    formatted: Annotated[str | None, Field(description="The BSB as XXX-XXX; null when malformed.")]
    reason: str
    institution_established: Annotated[
        Literal[False],
        Field(description="A format test never establishes that AusPayNet issued the BSB."),
    ]
    not_established: Annotated[str, Field(description="Retain when presenting the result.")]
    source_url: str
    source_provision: str
    source_checked: DateText


class AccountNumberFormatCheck(ResultObject):
    ok: Annotated[Literal[True], Field(description="The check ran; not that the account exists.")]
    identifier: Literal["account number"]
    result: Annotated[
        Literal["FORMAT_VALID", "MALFORMED"],
        Field(description="Outcome of the format test; never an account lookup."),
    ]
    formatted: Annotated[
        str | None,
        Field(description="The account number as the BECS field carries it, without its blank "
                          "fill; null when malformed."),
    ]
    reason: str
    account_established: Annotated[
        Literal[False],
        Field(description="A format test never establishes that the account exists."),
    ]
    not_established: Annotated[str, Field(description="Retain when presenting the result.")]
    source_url: str
    source_provision: str
    source_checked: DateText


class ScopeRefusal(ResultObject):
    ok: Annotated[Literal[False], Field(description="Unsupported request was refused.")]
    available: Annotated[
        Literal[False], Field(description="This compatibility tool cannot calculate a repayment.")
    ]
    reviewed_engine: Annotated[
        Literal[True], Field(description="Separate tools expose the reviewed engine scope.")
    ]
    code: Annotated[
        Literal["ERR_POLICY_DIV7A_SCOPE_REFUSED"],
        Field(description="Machine-readable refusal code."),
    ]
    reason: Annotated[str, Field(description="Supported alternatives and excluded matters.")]


class FixtureFields(ResultObject):
    synthetic: Annotated[
        Literal[True], Field(description="Fabricated test data; never real client results.")
    ]
    not_a_lodgment: Annotated[Literal[True], Field(description="Never a lodgment-ready payload.")]
    entity: Annotated[dict[str, Any], Field(description="Fabricated identity and period fields.")]


CTR_SECTIONS = ("income_statement", "reconciliation")
BAS_SECTIONS = ("gst_labels", "payg_withholding_labels", "summary")


@with_config(
    ConfigDict(
        extra="allow",
        strict=True,
        json_schema_extra={
            "not": {"anyOf": [{"required": [name]} for name in BAS_SECTIONS]},
        },
    )
)
class CtrFixture(FixtureFields):
    form_type: Literal["CTR_AU_2025"]
    income_statement: Annotated[
        dict[str, DecimalText], Field(description="Synthetic CTR income figures.")
    ]
    reconciliation: Annotated[
        dict[str, DecimalText], Field(description="Synthetic CTR reconciliation.")
    ]


@with_config(
    ConfigDict(
        extra="allow",
        strict=True,
        json_schema_extra={
            "not": {"anyOf": [{"required": [name]} for name in CTR_SECTIONS]},
        },
    )
)
class BasFixture(FixtureFields):
    form_type: Literal["BAS_AU_ACTIVITY_STATEMENT"]
    gst_labels: Annotated[dict[str, DecimalText], Field(description="Synthetic BAS GST labels.")]
    payg_withholding_labels: Annotated[
        dict[str, DecimalText], Field(description="Synthetic BAS PAYG labels.")
    ]
    summary: Annotated[dict[str, DecimalText], Field(description="Synthetic BAS total.")]


class SyntheticFixture(RootModel[CtrFixture | BasFixture]):
    model_config = ConfigDict(json_schema_extra={"type": "object"})

    @model_validator(mode="before")
    @classmethod
    def reject_mixed_forms(cls, value: Any) -> Any:
        if isinstance(value, dict):
            form = value.get("form_type")
            forbidden = (
                BAS_SECTIONS
                if form == "CTR_AU_2025"
                else (CTR_SECTIONS if form == "BAS_AU_ACTIVITY_STATEMENT" else ())
            )
            if any(name in value for name in forbidden):
                raise ValueError("Fixture contains sections from the other form")
        return value
