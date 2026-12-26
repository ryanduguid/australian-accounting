# Primary-source review, 27 December 2026: amalgamated loans

This review records the sources behind forming an amalgamated loan from
constituent loans. The output is a review aid, not a determination.

## What was read

- [*Income Tax Assessment Act 1936*](https://www.legislation.gov.au/C1936A00027/2026-10-01/text),
  compilation 193 (C2026C00454), in force from 1 October 2026: ss 109D, 109E, 109N,
  109NA, 109NB, 109P, 109Q and 109R.
- ATO, [Loans by private companies](https://www.ato.gov.au/businesses-and-organisations/corporate-tax-measures-and-assurance/private-company-benefits-division-7a-dividends/in-detail/division-7a-loans),
  last updated 2 July 2026.
- [ATO ID 2010/82](https://www.ato.gov.au/law/view/document?docid=AID/AID201082/00001),
  the first minimum yearly repayment and repayments made before the lodgment day.
- [ATO ID 2012/61](https://www.ato.gov.au/law/view/document?docid=AID/AID201261/00001),
  the year an amalgamated loan is made.
- [ATO ID 2013/36](https://www.ato.gov.au/law/view/document?docid=AID/AID201336/00001),
  a shortfall and the next year's balance.

The 1998 explanatory memorandum was not found in a readable form and was not used.

## What each rule rests on

| Rule | Source |
| --- | --- |
| One company, one entity, loans made in one year of income | s 109E(3) |
| The loan is not fully repaid before the lodgment day | s 109E(3)(a); s 109D(6) |
| The loan would be a s 109D dividend apart from s 109N | s 109E(3)(b) |
| All the loans have the same maximum term under s 109N | s 109E(3)(c); s 109N(3) |
| The amount is what was not repaid before the lodgment day | s 109E(3), closing words; ATO ID 2010/82 |
| The amalgamated loan is made in the year the loans were made, not the year the agreement was signed | s 109D(4); ATO ID 2012/61 |
| A later payment on a constituent loan is a payment on the amalgamated loan | s 109E(4) |
| The first year's payments include those made before the lodgment day | ATO ID 2010/82 |
| The remaining term runs from the longest term of any constituent loan, rounded up | s 109E(6) |
| Interest runs at the benchmark rate for each year | s 109E(7); s 109N(2) |
| A shortfall does not reduce the next year's balance | ATO ID 2013/36 |
| There is no dividend where the loan is repaid at the end of the year | s 109E(1)(b) |

## Open points, and what the engine does

- **A loan that fails s 109N.** Section 109E(3)(b) covers a loan that would be a
  dividend 'apart from section 109N'. Read alone, that could take in a loan that
  fails s 109N. The ATO reads it as a loan that 'would be treated as a dividend,
  except it's under a complying loan agreement'. The engine follows the ATO, leaves
  the loan out and says so.
- **Different maximum terms in one year.** Section 109E(3)(c) keeps them out of
  the same amalgamated loan. The ATO says each amalgamated loan is considered
  separately, but gives no example of 2 made in one year. The engine reviews one for
  each maximum term and says so.
- **The first year's interest.** The ATO's worked example charges a repayment made
  before the lodgment day to its own date. The paragraph before it says such a
  repayment is taken to have been made in the loan year. The engine follows the
  example, as `rollforward` does, and a caveat says so.
- **Interest inside a repayment made before the lodgment day.** ATO ID 2010/82
  takes the whole repayment off the loan. The guidance page counts principal only.
  The engine takes the whole repayment, and a caveat says when that is too much.
- **Refinanced loans, and loans secured and extended later.** Sections 109N(3A) to
  (3D) and 109E(3A) and (3B) change the maximum term, the year made and the amount.
  They are not modelled. The loan, and any amalgamated loan it could change, is
  `UNKNOWN`.
- **The annual interest requirement.** It stays unresolved, as the
  [31 August 2026 review](primary-source-review-2026-08-31.md) records.
