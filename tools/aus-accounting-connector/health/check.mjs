// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

// The same synthetic requests run on the five-minute timer and in the daily
// off-platform check. Neither the response nor a transport error leaves here.
import { LEGACY, MODERN, headers, message } from '../tests/protocol.mjs';

async function call(request, era, method, params) {
  const body = message(era, method, method, params);
  const response = await request('https://duguid.com.au/mcp', {
    method: 'POST', headers: headers(body, era), body: JSON.stringify(body),
    signal: AbortSignal.timeout(8000), redirect: 'manual',
  });
  if (response.status !== 200) return;
  const reply = await response.json();
  if (reply?.jsonrpc === '2.0' && reply.id === method && !('error' in reply)) return reply.result;
}

export async function healthy(request = fetch) {
  // Only the older protocol supports ping. A working ping alone can hide
  // failures in the calculator service, including the GST description.
  const [ping, tool] = await Promise.allSettled([
    call(request, LEGACY, 'ping'),
    call(request, MODERN, 'tools/call', { name: 'describe_tax_worksheet', arguments: { kind: 'gst' } }),
  ]);
  const pong = ping.value;
  const description = tool.value;
  return pong !== null && typeof pong === 'object' && !Array.isArray(pong)
    && Object.keys(pong).length === 0 && description?.resultType === 'complete'
    && description.isError === false && description.structuredContent?.required_inputs?.kind === 'gst';
}
