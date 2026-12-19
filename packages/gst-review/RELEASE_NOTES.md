# v1.1.0

Adds opt-in BAS label line tracing, a bank-reconciliation hold gate and Division 48 GST group consolidation to `gst_review::bas`.

- **Line-level BAS label tracing (`trace_all`)**: when `trace_all: true` is supplied, every populated BAS label emits contributing `line_id` values in `label_lines`. Omitted or `false` preserves the existing output shape.
- **Bank-reconciliation hold gate**: flags unconfirmed bank reconciliations before BAS review sign-off.
- **Division 48 GST groups**: adds opt-in group consolidation for BAS review.

All existing `v1.0.0` callers remain compatible without changes.
`counts` gains that state's key, and a supplied ABN adds a warning that a valid
check digit does not show the ABN is active or registered for GST.

Licensed under `AGPL-3.0-or-later` with section 7(b) attribution terms (see
`LICENSE` and `NOTICE`). Historical Python releases (`<=0.1.0`) keep their own
licences.

# v0.1.0

This is the first PyPI release of `gst-review`, published through
`release-gst-review.yml`, the monorepo's namespaced, attested release workflow.

- `review_coding` gives each coded bank line one review state with a reason:
  `unknown_gst_code`, `gst_differs_from_registration`, `between_entities`, `coded`,
  `suggested` or `nothing_suggested`. Registration conflicts cite GST Act ss 9-5 and 11-5.
- `reconcile_bas` compares lodged G1, G2, G3, G10, G11, 1A and 1B figures with the
  ledger for each period on the cash or accruals basis (GST Act ss 29-5 and 29-10),
  rounding ledger totals down to whole dollars and listing the lines behind each
  difference and timing differences. It refuses a period's line that it cannot place
  on a label rather than comparing totals without it.
- Both reviews do their arithmetic in a fixed Decimal context, so a caller's
  precision or rounding setting cannot change a total, a pairing or the amount limit.
