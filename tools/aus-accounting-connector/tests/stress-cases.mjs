// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

// The hosted catalogue supplies fabricated facts for each worksheet.
// Only change facts that control term length or keep that term valid.
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { MODERN, metaOf } from './protocol.mjs';

const read = path => readFileSync(new URL(path, import.meta.url), 'utf8');
const { [MODERN]: { calls, tools } } = JSON.parse(read('fixtures/reference.json'));
export const nativeMeta = metaOf(tools);
const terms = JSON.parse(read('fixtures/long-schedules.json'));
const released = read('../../../apps/aus-accounting-mcp/core/data/released-worksheets.txt')
  .split(/\r?\n/).filter(line => line && !line.startsWith('#')).sort();

const longest = {
  annuity_withholding: { instalments: 366, deductible_amount: '3660.00' },
  fixed_fee: { instalments: 24 },
  wip_lockup: { days: 3660 },
  fbt_car_statutory: { days_available: 365 },
  rental_property: { days_available: 365 },
  depreciation: { days: 365 },
  capital_works: { days_used: 365 },
  zone_tax_offset: { days: 365 },
  residency_tests: { presence: [{ from: '2025-07-01', to: '2026-06-30' }] },
  super_projection: { age: 15, retirement_age: 75 },
  prepayments: { service_end: '2036-05-31' },
  impairment_test: { cash_flows: Array(50).fill('200') },
  ato_interest_penalties: { due_date: '1999-07-01', to: '2027-03-31', payments: [] },
  deferred_revenue: {
    end: '2035-06-30',
    period_ends: Array.from({ length: 120 }, (_, i) => new Date(Date.UTC(2025, 7 + i, 0)).toISOString().slice(0, 10)),
  },
};

// These worksheets return a finding instead of money. All other examples
// must keep their reviewed amount keys, including GST's 3 totals.
const decisions = {
  aml_cdd_review: ['country_risk_rating', 'string'],
  residency_tests: ['resident', 'boolean'],
  lodgment_required: ['lodgment_required', 'boolean'],
  gst_going_concern: ['gst_free', 'boolean'],
  gst_error_correction: ['may_correct', 'boolean'],
  gst_credit_time_limit: ['claimable', 'boolean'],
  objection_deadline: ['last_day', 'string'],
  scholarship_exemption: ['exempt', 'boolean'],
  endorsement_review: ['status', 'string'],
};

function example(kind, catalogue) {
  const call = catalogue.find(item => item.name === 'example_' + kind);
  if (call?.arguments.facts.kind !== kind || call.tool !== 'calculate_tax_worksheet') {
    throw new Error('Missing or wrong example for ' + kind);
  }
  const facts = structuredClone(call.arguments.facts);
  if (kind === 'leave_provisions') {
    for (const line of facts.lines) if (line.years_to_settlement) line.years_to_settlement = 50;
  }
  if (kind === 'borrowing_expenses_schedule') {
    facts.loans = [{ ...facts.loans[0], loan_term_end: '2054-07-02', repaid_on: null }];
  }
  const amountKeys = Object.keys(JSON.parse(call.result).structuredContent.amounts);
  const decision = decisions[kind];
  if (!amountKeys.length && !decision) throw new Error('No reference amounts for ' + kind);
  return { base: { ...facts, ...longest[kind] }, expected: { amountKeys, decision } };
}

function calculation(label, facts, page = {}, expect = {}) {
  return { label, method: 'tools/call',
    params: { name: 'calculate_tax_worksheet', arguments: { facts, file_note: true, ...page } }, ...expect };
}

// Keep the original 84 and 180 month regressions as well as maximum terms.
// Moving the lease review to period 2 gives the longest revised schedule.
terms.push(
  { kind: 'hire_purchase_schedule', changes: { instalments: 84 }, key: 'schedule', count: 84 },
  { kind: 'chattel_mortgage_schedule', changes: { instalments: 180 }, key: 'schedule', count: 180 },
  { kind: 'lease_remeasurement', changes: { frequency: 'weekly', payments: 2600, review_period: 2 },
    key: 'revised_schedule', count: 2599 },
);

export function answerHash(test, data) {
  // Exclude the request ID and deployment metadata, which vary at each release.
  return createHash('sha256').update(JSON.stringify([test.params.arguments, data])).digest('hex');
}

export function stressCases(catalogue = calls) {
  const plan = [
    { label: 'list', method: 'tools/list' },
    { label: 'describe-gst', method: 'tools/call', params: { name: 'describe_tax_worksheet', arguments: { kind: 'gst' } } },
  ];
  for (const kind of released) {
    const { base, expected } = example(kind, catalogue);
    const schedules = terms.filter(row => row.kind === kind);
    if (!schedules.length) plan.push(calculation(kind, base, {}, expected));
    for (const { changes, key, count } of schedules) {
      const facts = { ...base, ...changes };
      const label = [kind, count, changes.interval_months].filter(Boolean).join('-');
      const offset = 12 * Math.floor((count - 1) / 12);
      const check = { ...expected, key, count };
      plan.push(calculation(label, facts, {}, check),
        calculation(label + '-first', facts, { response_detail: 'full', offset: 0 }, check),
        calculation(label + '-last', facts, { response_detail: 'full', offset }, { ...check, last: true }));
    }
  }
  for (const label of ['bas_with_test_holiday', 'reviewed_inside_record', 'abn_check_digit_valid',
    'acn_check_digit_valid', 'industries_first_page', 'benchmark_comparison', 'freshness_page']) {
    const call = catalogue.find(item => item.name === label);
    if (!call) throw new Error('Missing reference case ' + label);
    plan.push({ label, method: 'tools/call', params: { name: call.tool, arguments: call.arguments },
      reference: call.result });
  }
  return plan;
}
