// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

import { WorkerEntrypoint } from 'cloudflare:workers';
import Connector from './build/worker/shim.mjs';

// The deployed clock is frozen during CPU work. A private loopback call starts
// a new invocation, so elapsed time includes calculation and local dispatch.
export class Usage extends WorkerEntrypoint {
  record(point) {
    if (point.doubles) point.doubles[0] = Math.max(0, Date.now() - point.doubles[0]);
    this.env.USAGE.writeDataPoint(point);
  }
}

function record(ctx, start, { indexes, blobs, doubles }) {
  try {
    const point = { indexes, blobs };
    if (indexes[0] !== 'rate_limited') point.doubles = [start, doubles[0]];
    const write = ctx.exports.Usage.record(point);
    ctx.waitUntil(write.catch(() => undefined));
  } catch {
    // Counting is best effort. Never log an exception or change a tool reply.
  }
}

export default {
  async fetch(request, env, ctx) {
    if (!env.USAGE) return new Connector(ctx, env).fetch(request);

    const start = Date.now();
    let point;
    const COUNTER = { writeDataPoint(data) { point = data; } };
    const reply = await new Connector(ctx, { ...env, COUNTER }).fetch(request);
    if (point) record(ctx, start, point);
    return reply;
  },
};
