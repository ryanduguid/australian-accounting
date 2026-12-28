// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

// Run every signed case on the exact bundle the next release step packs.
// The supplied metadata simulates the test binding. Only staging measures CPU.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { check, verifyTag } from '../stress-check.mjs';
import { caller, start } from './harness.mjs';

const commit = process.argv[2];
const tag = JSON.parse(readFileSync(0, 'utf8'));
const { deployment } = verifyTag(tag, commit);
const worker = await start({ bindings: { MCP_PATH: '/mcp-test', CF_VERSION_METADATA: { id: deployment } } });
try {
  const result = await check(commit, '--verify-stage', {
    tag,
    pause: async () => {},
    request: (url, options) => {
      const { pathname, search } = new URL(url);
      assert.equal(pathname, '/mcp-test');
      return worker.mf.dispatchFetch(new URL(pathname + search, worker.url), {
        method: 'POST', body: options.body,
        headers: { ...options.headers, 'cf-connecting-ip': caller() },
      });
    },
  });
  assert.deepEqual(worker.outbound, []);
  assert.deepEqual(worker.output, []);
  console.log(result + ' against the local bundle');
} finally {
  await worker.mf.dispose();
}
