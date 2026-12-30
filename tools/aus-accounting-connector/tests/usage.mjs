// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

// Test only. Exercise the loopback binding and the real recorder, replacing
// only the final write. No data point survives its request.
import { WorkerEntrypoint } from 'cloudflare:workers';
import connector, { Usage as Recorder } from '../entry.mjs';

export class Usage extends WorkerEntrypoint {
  record(point) {
    let captured;
    const USAGE = {
      writeDataPoint: data => {
        if (this.env.FAIL_USAGE) throw new Error('analytics unavailable');
        captured = data;
      },
    };
    new Recorder(this.ctx, { USAGE }).record(point);
    return captured;
  }
}

export default {
  async fetch(request, env, ctx) {
    const pending = [];
    const reply = await connector.fetch(request, { ...env, USAGE: true }, {
      exports: ctx.exports,
      waitUntil(promise) {
        if (env.FAIL_WAIT_UNTIL) throw new Error('scheduling unavailable');
        pending.push(promise);
      },
    });
    const points = (await Promise.all(pending)).filter(Boolean);
    const response = new Response(reply.body, reply);
    response.headers.set('x-test-usage', JSON.stringify(points));
    return response;
  },
};
