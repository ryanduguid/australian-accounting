// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

import assert from 'node:assert/strict';
import { registerHooks } from 'node:module';
import { before, test } from 'node:test';

// Only the Worker runtime and the generated Wasm shim are absent in Node.
export class WorkerEntrypoint {
  constructor(ctx, env) {
    this.env = env;
  }
}

export default class extends WorkerEntrypoint {
  fetch(request) {
    return this.env.respond(request, this.env.COUNTER);
  }
}

let entry;
before(async () => {
  const hooks = registerHooks({
    resolve(name, context, next) {
      if (name === 'cloudflare:workers' || name === './build/worker/shim.mjs') {
        return { url: import.meta.url, shortCircuit: true };
      }
      return next(name, context);
    },
  });
  try {
    entry = await import('../entry.mjs');
  } finally {
    hooks.deregister();
  }
});

test('a Worker without usage storage passes the request through without a counter', async () => {
  const request = new Request('https://example.org/mcp-test');
  const reply = new Response('answer');
  const env = { respond(input, counter) {
    assert.equal(input, request);
    assert.equal(counter, undefined);
    return reply;
  } };
  assert.equal(await entry.default.fetch(request, env, {}), reply);
});

test('the recorder measures dispatch time and excludes timings and sizes from refusals', async t => {
  let now = 100;
  t.mock.method(Date, 'now', () => now);
  const points = [];
  const USAGE = { writeDataPoint: point => points.push(point) };
  const recorder = new entry.Usage({}, { USAGE });
  const pending = [];
  const ctx = {
    exports: { Usage: { record: async point => recorder.record(point) } },
    waitUntil: promise => pending.push(promise),
  };
  const env = { USAGE, respond(point, counter) {
    counter.writeDataPoint(point);
    now += 7;
  } };
  const call = { indexes: ['get_data_freshness'], blobs: ['success'] };
  const refusal = { indexes: ['rate_limited'], blobs: ['published'] };
  await entry.default.fetch({ ...call, doubles: [42], extra: 'omit' }, env, ctx);
  await entry.default.fetch({ ...refusal, doubles: [99] }, env, ctx);
  assert.equal(pending.length, 2);
  await Promise.all(pending);
  assert.deepEqual(points, [{ ...call, doubles: [7, 42] }, refusal]);
});

test('synchronous and asynchronous recording failures leave the reply intact', async () => {
  const reply = new Response('answer');
  const env = { USAGE: true, respond(point, counter) {
    counter.writeDataPoint(point);
    return reply;
  } };
  const pending = [];
  let attempts = 0;
  const Usage = { record() {
    if (++attempts === 1) throw new Error('unavailable');
    return Promise.reject(new Error('write failed'));
  } };
  const ctx = { exports: { Usage }, waitUntil: promise => pending.push(promise) };
  const point = { indexes: ['rate_limited'], blobs: ['other'] };
  assert.equal(await entry.default.fetch(point, env, ctx), reply);
  assert.equal(await entry.default.fetch(point, env, ctx), reply);
  assert.equal(attempts, 2);
  assert.deepEqual(await Promise.all(pending), [undefined]);
});
