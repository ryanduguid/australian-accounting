// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

// Print candidate answers from the local build. Never regenerate in a release
// workflow. Review changes against the native engine before replacing the pins.
import assert from 'node:assert/strict';
import { caller, headers, message, MODERN, start } from './harness.mjs';
import { answerHash, stressCases } from './stress-cases.mjs';

const worker = await start();
try {
  const answers = {};
  for (const [index, test] of stressCases().entries()) {
    if (test.params?.name !== 'calculate_tax_worksheet') continue;
    const body = message(MODERN, index, test.method, test.params);
    const response = await worker.mf.dispatchFetch(new URL('/mcp', worker.url), {
      method: 'POST', body: JSON.stringify(body),
      headers: headers(body, MODERN, { 'cf-connecting-ip': caller() }),
    });
    assert.equal(response.status, 200, test.label);
    const { result, id } = await response.json();
    assert.equal(id, index);
    assert.equal(result.isError, false, test.label);
    const data = result.structuredContent;
    assert.equal(data.ok, true, test.label);
    assert.equal(data.calculation, test.params.arguments.facts.kind);
    assert.deepEqual(JSON.parse(result.content[0].text), data);
    assert.ok(!Object.hasOwn(answers, test.label));
    answers[test.label] = answerHash(test, data);
  }
  assert.deepEqual(worker.outbound, []);
  assert.deepEqual(worker.output, []);
  console.log(JSON.stringify(answers, null, 2));
} finally {
  await worker.mf.dispose();
}
