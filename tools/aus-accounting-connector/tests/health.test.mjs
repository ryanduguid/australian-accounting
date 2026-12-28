// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

import assert from 'node:assert/strict';
import { test } from 'node:test';
import { healthy } from '../health/check.mjs';
import timer, { Monitor } from '../health/worker.mjs';
import { LEGACY, MODERN } from './protocol.mjs';

const START = Date.parse('2027-01-02');
const STEP = 300_000;

test.beforeEach(t => {
  t.mock.method(Date, 'now', () => START);
});

function reply(body) {
  const { id, method } = JSON.parse(body);
  return { jsonrpc: '2.0', id, result: method === 'ping' ? {} : {
    resultType: 'complete', isError: false, structuredContent: { required_inputs: { kind: 'gst' } },
  } };
}

test('the probe calls both protocols without credentials and follows no redirects', async () => {
  const sent = [];
  const good = await healthy(async (url, init) => {
    sent.push({ url, ...init });
    return Response.json(reply(init.body));
  });
  assert.equal(good, true);
  assert.equal(sent.length, 2);
  for (const request of sent) {
    assert.equal(request.url, 'https://duguid.com.au/mcp');
    assert.equal(request.method, 'POST');
    assert.equal(request.redirect, 'manual');
    assert.ok(request.signal instanceof AbortSignal);
    assert.equal(request.headers.authorization, undefined);
  }
  assert.equal(sent[0].headers['mcp-protocol-version'], LEGACY);
  assert.equal(JSON.parse(sent[0].body).method, 'ping');
  assert.equal(sent[1].headers['mcp-protocol-version'], MODERN);
  assert.equal(sent[1].headers['mcp-name'], 'describe_tax_worksheet');
  assert.deepEqual(JSON.parse(sent[1].body).params.arguments, { kind: 'gst' });
});

test('the probe counts streamed bytes across chunks even without a content length', async () => {
  for (const size of [65_536, 65_537]) {
    const ok = await healthy(async (_, { body }) => {
      const data = reply(body);
      if (data.id === 'ping') return Response.json(data);
      const text = JSON.stringify({ ...data, note: 'é' });
      const bytes = new TextEncoder().encode(text.padEnd(size - 1));
      assert.equal(bytes.byteLength, size);
      const split = bytes.indexOf(0xc3) + 1;
      return new Response(new ReadableStream({
        start(controller) {
          controller.enqueue(bytes.subarray(0, split));
          controller.enqueue(bytes.subarray(split));
          controller.close();
        },
      }));
    });
    assert.equal(ok, size === 65_536);
  }
});

test('HTTP 200 is insufficient and either failing call makes the probe fail', async () => {
  for (const method of ['ping', 'tools/call']) {
    for (const fail of [
      () => { throw new Error('network timeout'); },
      () => new Response('error 1102', { status: 500 }),
      data => Response.json(data, { status: 302 }),
      () => new Response('<html>blocked</html>'),
      data => {
        const bytes = new TextEncoder().encode(JSON.stringify({ ...data, note: '~' }));
        bytes[bytes.indexOf(0x7e)] = 0xff; // Invalid UTF-8 inside an otherwise valid JSON string.
        return new Response(bytes);
      },
      () => Response.json(null),
      data => Response.json({ ...data, id: 42 }),
      data => Response.json({ ...data, error: { code: -32601 } }),
      data => Response.json({ ...data, result: [] }),
      data => Response.json({ ...data, result: { ...data.result, isError: true } }),
      data => Response.json({ ...data, result: { ...data.result, structuredContent: {} } }),
    ]) {
      let count = 0;
      assert.equal(await healthy(async (_, { body }) => {
        count++;
        const data = reply(body);
        return data.id === method ? fail(data) : Response.json(data);
      }), false);
      assert.equal(count, 2);
    }
  }
});

function fixture() {
  const messages = [];
  const records = new Map();
  let lock = Promise.resolve();
  const ctx = {
    storage: {
      async get(key) { return structuredClone(records.get(key)); },
      async put(entries) {
        for (const [key, value] of Object.entries(entries)) records.set(key, structuredClone(value));
      },
      async list({ prefix, limit }) {
        const keys = [...records.keys()].filter(key => key.startsWith(prefix)).sort().slice(0, limit);
        return new Map(keys.map(key => [key, structuredClone(records.get(key))]));
      },
      async delete(key) { return records.delete(key); },
    },
    blockConcurrencyWhile(run) {
      const result = lock.then(run);
      lock = result.catch(() => {});
      return result;
    },
  };
  const env = {
    ALERT_TO: 'destination@example.invalid', ALERT_FROM: 'sender@example.invalid',
    ALERT: { async send(mail) { messages.push(mail); } },
    MONITOR: { getByName(name) {
      assert.equal(name, 'production');
      return { fetch: (url, options) => new Monitor(ctx, env).fetch(new Request(url, options)) };
    } },
  };
  const tick = async (time, ok = true) => env.MONITOR.getByName('production').fetch('https://monitor.invalid/', {
    method: 'POST', body: JSON.stringify({ time, ok }),
  });
  return { messages, env, tick, records, state: () => records.get('health') };
}

test('restarts, duplicates, late ticks, gaps and a single failure do not create false incidents', async () => {
  const { messages, tick, state, env } = fixture();
  await tick(START, false);
  await tick(START + 1, false);
  await tick(START + STEP);
  await tick(START + STEP * 2, false);
  await tick(START + STEP * 4, false);
  assert.equal(messages.length, 0);
  await Promise.all([tick(START + STEP * 5, false), tick(START + STEP * 5, false)]);
  await tick(START + STEP * 3);
  await tick(START + STEP * 6, false);
  assert.equal(messages.length, 1);
  await tick(START + STEP * 7);
  await tick(START + STEP * 8);
  await tick(START + STEP * 9, false);
  await tick(START + STEP * 10, false);
  assert.deepEqual(messages.map(m => m.subject), ['Connector check failed twice', 'Connector recovered', 'Connector check failed twice']);
  assert.equal(messages[0].to, env.ALERT_TO);
  assert.equal(messages[0].from, env.ALERT_FROM);
  assert.doesNotMatch(JSON.stringify(state()), /@|subject|text|headers|arguments/);
});

test('an unaccepted notification is retried without exposing the address, then recovery is reported', async () => {
  const { messages, tick, env } = fixture();
  const send = env.ALERT.send;
  env.ALERT.send = async () => { throw new Error(env.ALERT_TO); };
  await tick(START, false);
  assert.equal((await tick(START + STEP, false)).status, 503);
  env.ALERT.send = send;
  await tick(START + STEP * 2);
  assert.deepEqual(messages.map(m => m.subject), ['Connector check failed twice', 'Connector recovered']);
});

test('a rejected recovery keeps its time and precedes the next incident', async () => {
  const { messages, env, tick, state } = fixture();
  const send = env.ALERT.send;
  await tick(START, false);
  await tick(START + STEP, false);
  env.ALERT.send = async () => { throw new Error(env.ALERT_TO); };
  for (const slot of [2, 3, 4]) {
    assert.equal((await tick(START + slot * STEP, slot === 2)).status, 503);
  }
  assert.equal(messages.length, 1);
  assert.doesNotMatch(JSON.stringify(state()), /@|subject|text|headers|arguments/);
  env.ALERT.send = send;
  await tick(START + STEP * 4, false);
  await tick(START + STEP * 5, false);
  await tick(START + STEP * 6);
  assert.deepEqual(messages.map(m => m.subject), [
    'Connector check failed twice', 'Connector recovered', 'Connector check failed twice', 'Connector recovered',
  ]);
  assert.deepEqual(messages.map(m => m.text.split('Checked at ')[1]),
    [1, 2, 4, 6].map(slot => new Date(START + slot * STEP).toISOString()));
});

test('a backlog drains in pairs and does not resend the accepted part of a pair', async () => {
  const { messages, env, tick } = fixture();
  const send = env.ALERT.send;
  const reject = async () => { throw new Error('rejected'); };
  env.ALERT.send = reject;
  await tick(START, false);
  for (const slot of [1, 2, 3, 4, 5]) {
    assert.equal((await tick(START + slot * STEP, slot === 2 || slot === 5)).status, 503);
  }
  env.ALERT.send = async mail => {
    await send(mail);
    env.ALERT.send = reject;
  };
  assert.equal((await tick(START + STEP * 6)).status, 503);
  assert.equal(messages.length, 1);
  env.ALERT.send = send;
  await tick(START + STEP * 7);
  assert.equal(messages.length, 3);
  await tick(START + STEP * 8);
  assert.deepEqual(messages.map(m => m.text.split('Checked at ')[1]),
    [1, 2, 4, 5].map(slot => new Date(START + slot * STEP).toISOString()));
});

test('a prolonged delivery failure keeps health state small and drains in order', async () => {
  const { messages, tick, env, state, records } = fixture();
  const send = env.ALERT.send;
  env.ALERT.send = async () => { throw new Error('mail unavailable'); };
  const expected = [];
  for (let slot = 0; slot < 90; slot++) {
    const time = START + slot * STEP;
    const response = await tick(time, slot % 3 === 2);
    assert.equal(response.status, slot === 0 ? 204 : 503);
    if (slot % 3 !== 0) expected.push(new Date(time).toISOString());
  }
  assert.deepEqual(state(), { slot: Math.floor(START / STEP) + 89, failures: 0, outage: false, warnings: new Map() });
  assert.equal(records.size, 61);
  assert.doesNotMatch(JSON.stringify([...records]), /@|subject|text|headers|arguments/);
  env.ALERT.send = send;
  for (let slot = 90; slot < 120; slot++) await tick(START + slot * STEP);
  assert.deepEqual(messages.map(m => m.text.split('Checked at ')[1]), expected);
  assert.equal(records.size, 1);
});

test('a rejected incident does not block a warning due on the same tick', async () => {
  const { env, tick, messages } = fixture();
  const due = Date.parse('2027-03-01');
  const send = env.ALERT.send;
  env.ALERT.send = async mail => {
    if (mail.subject === 'Connector check failed twice') throw new Error(env.ALERT_TO);
    await send(mail);
  };
  await tick(due - STEP, false);
  assert.equal((await tick(due, false)).status, 503);
  assert.deepEqual(messages.map(m => m.subject), ['Payday Super deadline check stops on 2027-03-31']);
  env.ALERT.send = send;
  await tick(due + STEP);
  assert.deepEqual(messages.slice(1).map(m => m.subject), ['Connector check failed twice', 'Connector recovered']);
});

test('a stalled incident send times out before the warning and is retried', async t => {
  const { env, tick, messages } = fixture();
  const due = Date.parse('2027-03-01');
  await tick(due - STEP, false);
  const send = env.ALERT.send;
  t.mock.timers.enable({ apis: ['setTimeout'] });
  env.ALERT.send = mail => mail.subject === 'Connector check failed twice'
    ? new Promise(resolve => setTimeout(resolve, 60_000))
    : send(mail);
  const failure = tick(due, false);
  await new Promise(resolve => setImmediate(resolve));
  t.mock.timers.tick(4_000);
  assert.equal((await failure).status, 503);
  t.mock.timers.tick(56_000);
  assert.deepEqual(messages.map(m => m.subject), ['Payday Super deadline check stops on 2027-03-31']);
  env.ALERT.send = send;
  await tick(due + STEP, false);
  assert.equal(messages.length, 2);
  assert.ok(messages[1].text.endsWith(new Date(due).toISOString()));
});

test('a rejected 30-day warning keeps its time without suppressing the 7-day warning', async () => {
  const { env, tick, messages, state } = fixture();
  const due = Date.parse('2027-06-30');
  const first = due - 30 * 86_400_000;
  const second = due - 7 * 86_400_000;
  const send = env.ALERT.send;
  env.ALERT.send = async mail => {
    if (mail.text.startsWith('Days remaining when checked: 30.')) throw new Error(env.ALERT_FROM);
    await send(mail);
  };
  for (const time of [first, first + STEP, second]) {
    assert.equal((await tick(time)).status, 503);
  }
  assert.doesNotMatch(JSON.stringify(state()), /@|subject|text|headers|arguments/);
  assert.deepEqual(state().warnings, new Map([
    ['2027-06-30/30', { name: 'Hosted accounting connector', date: '2027-06-30', days: 30, time: first }],
    ['2027-06-30/7', null],
  ]));
  assert.equal(messages.length, 1);
  assert.match(messages[0].text, /^Days remaining when checked: 7\./);
  env.ALERT.send = send;
  await tick(second + STEP);
  await tick(second + 2 * STEP);
  assert.equal(messages.length, 2);
  assert.match(messages[1].text, /^Days remaining when checked: 30\./);
  assert.ok(messages[1].text.endsWith(new Date(first).toISOString()));
});

test('a delayed pre-deadline tick cannot send a reminder after the stop', async () => {
  const { messages, tick, state } = fixture();
  const stop = Date.parse('2027-03-31');
  Date.now.mock.mockImplementation(() => stop);
  assert.equal((await tick(stop - STEP)).status, 204);
  assert.deepEqual(messages, []);
  assert.equal(state().warnings.size, 0);
});

test('a rejected warning expires at the stop time', async () => {
  const { messages, env, tick } = fixture();
  const send = env.ALERT.send;
  env.ALERT.send = async () => { throw new Error('mail unavailable'); };
  const stop = Date.parse('2027-03-31');
  assert.equal((await tick(stop - STEP)).status, 503);
  env.ALERT.send = send;
  await tick(stop);
  await tick(stop + STEP);
  assert.equal(messages.length, 0);
});

test('a changed stop date replaces a pending reminder for the earlier date', async () => {
  const { messages, state, tick } = fixture();
  const time = Date.parse('2027-03-23');
  await tick(START);
  state().warnings.set('2027-03-30/7', {
    name: 'Payday Super deadline check', date: '2027-03-30', days: 7, time,
  });
  await tick(Date.parse('2027-03-24'));
  assert.deepEqual(state().warnings, new Map([['2027-03-31/7', null]]));
  assert.deepEqual(messages.map(m => m.subject), ['Payday Super deadline check stops on 2027-03-31']);
});

test('each stop warns once at 30 days and once at 7 days in UTC, including after a missed run', async () => {
  const { tick, messages } = fixture();
  const stops = [['2027-03-31', 'Payday Super deadline check'], ['2027-06-30', 'Hosted accounting connector']];
  for (const [date, label] of stops) {
    const stop = Date.parse(date);
    for (const days of [30, 7]) {
      const due = stop - days * 86_400_000;
      const count = messages.length;
      await tick(due - STEP);
      assert.equal(messages.length, count);
      await tick(due);
      await tick(due + STEP);
      assert.equal(messages.length, count + 1);
      assert.equal(messages.at(-1).subject, label + ' stops on ' + date);
      assert.ok(messages.at(-1).text.startsWith(`Days remaining when checked: ${days}.`));
    }
    await tick(stop);
  }
  assert.equal(messages.length, 4);
  const late = fixture();
  await late.tick(Date.parse('2027-03-25'));
  await late.tick(Date.parse('2027-03-26'));
  assert.equal(late.messages.length, 1);
});

test('cron records health through the private binding and fails on a rejected write', async t => {
  const { env, state } = fixture();
  t.mock.method(globalThis, 'fetch', async (_, init) => Response.json(reply(init.body)));
  await timer.scheduled({ scheduledTime: START }, env);
  assert.equal(state().failures, 0);
  env.ALERT.send = async () => { throw new Error(env.ALERT_TO); };
  await assert.rejects(timer.scheduled({ scheduledTime: Date.parse('2027-03-01') }, env),
    { message: 'Connector notification failed' });
  env.MONITOR.getByName = () => ({ fetch: async () => new Response(null, { status: 500 }) });
  await assert.rejects(timer.scheduled({ scheduledTime: START + STEP }, env), /record connector health/);
});
