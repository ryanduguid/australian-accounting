// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { PassThrough } from 'node:stream';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { check, verifyTag } from '../stress-check.mjs';
import { answerHash, stressCases } from './stress-cases.mjs';
import { MODERN } from './protocol.mjs';

const root = new URL('../', import.meta.url);
const script = fileURLToPath(new URL('stress-check.mjs', root));
const version = readFileSync(new URL('Cargo.toml', root), 'utf8').match(/^version = "([0-9.]+)"$/m)[1];
const release = 'aus-accounting-connector/v' + version;
const commit = 'a'.repeat(40);
const deployment = '12345678-9876-4321-9012-123456789abc';
const server = release + '; commit=' + commit + '; serve-until=2027-06-30';
const cases = stressCases();
const worksheets = cases.filter(c => c.params?.name === 'calculate_tax_worksheet');
const { [MODERN]: { calls } } = createRequire(import.meta.url)('./fixtures/reference.json');
const serverKey = 'io.modelcontextprotocol/serverInfo';
const info = { name: 'aus-accounting-connector', title: 'Aus Accounting MCP hosted calculators',
  version: version + '+' + commit };
const worker = { [serverKey]: info };

function resultFor(testCase) {
  if (testCase.method === 'tools/list') return { _meta: worker, tools: [{ name: 'calculate_tax_worksheet' }] };
  if (testCase.params.name === 'describe_tax_worksheet') return { structuredContent: { required_inputs: { kind: 'gst' } } };
  if (testCase.params.name !== 'calculate_tax_worksheet') {
    const call = calls.find(c => c.name === testCase.label);
    return { ...JSON.parse(call.result), _meta: worker };
  }
  const { facts, offset } = testCase.params.arguments;
  const amounts = Object.fromEntries(testCase.amountKeys.map(key => [key, '420.00']));
  const data = { ok: true, calculation: facts.kind, amounts, engine: 'synthetic', engine_version: '1',
    period: '2025-26', rates: {}, scope: 'test', sources: [], source_checked: '2026-12-27', warnings: [] };
  if (testCase.decision) {
    const [key, type] = testCase.decision;
    data[key] = type === 'boolean' ? false : 'recorded';
  }
  if (testCase.count) {
    data.row_count = testCase.count;
    data.next_offset = offset === undefined ? 0 : testCase.last ? null : 12;
    if (offset !== undefined) {
      data[testCase.key] = Array.from({ length: Math.min(12, testCase.count - offset) }, (_, i) =>
        ({ period: offset + i + 1, closing: '0', closing_balance: '0.00', balance: '12' }));
    }
  }
  if (testCase.key === 'intervals') {
    data.amounts = { overall_gain_or_loss: '10736.00', first_income_year_amount: '200.00' };
    data.income_years = [{ income_year: '2020-21', compounding: '200.00' }];
    if (offset !== undefined) data.intervals = data.intervals.map((_, i) => ({
      interval: testCase.params.arguments.offset + i + 1, accrual: '1.25', closing_balance: '10000.00',
    }));
  }
  return { structuredContent: data, content: [{ type: 'text', text: JSON.stringify(data) }] };
}

// Pin the original synthetic replies before any individual test mutates them.
const answers = Object.fromEntries(worksheets.map(c => [c.label, answerHash(c, resultFor(c).structuredContent)]));

// No account or network. Feed the same output shapes as Wrangler and the Worker.
async function simulate(change = () => {}, ended = false, tag) {
  const stdout = new PassThrough();
  const rows = [];
  const times = [];
  const tail = { stdout, exitCode: ended ? 1 : null, killed: false, kill() { this.killed = true; stdout.end(); } };
  let marker;
  let launched = false;
  let elapsed = 0;
  let pending = false;
  try {
    const payload = await check(commit, tag ? '--verify-stage' : deployment, {
      tag, answers,
      launch(command, args, options) {
        launched = true;
        assert.equal(command, process.execPath);
        assert.deepEqual(args.slice(1, -1), ['tail', 'aus-accounting-connector-test', '--config', 'wrangler.test.toml',
          '--format', 'json', '--header']);
        assert.equal(options.env.WRANGLER_SEND_METRICS, 'false');
        marker = args.at(-1);
        return tail;
      },
      pause: async ms => { elapsed += ms; },
      request: async (url, options) => {
        assert.equal(pending, false);
        pending = true;
        times.push(elapsed);
        const body = JSON.parse(options.body);
        const { id } = body;
        assert.equal(options.method, 'POST');
        assert.equal(options.redirect, 'error');
        marker ??= Object.keys(options.headers).find(k => k.startsWith('x-check-'));
        assert.equal(options.headers[marker], String(id));
        assert.equal(url, 'https://duguid.com.au/mcp-test?probe=' + marker + '-' + id);
        const testCase = cases[id - 1] ?? cases.find(c => c.method === body.method && c.params?.name === body.params.name &&
          JSON.stringify(c.params?.arguments) === JSON.stringify(body.params.arguments));
        assert.equal(body.method, testCase.method);
        assert.equal(body.params.name, testCase.params?.name);
        assert.deepEqual(body.params.arguments, testCase.params?.arguments);
        const event = { event: { request: { url, method: 'POST' } }, scriptVersion: { id: deployment },
          outcome: 'ok', cpuTime: id === 20 ? 911 : id % 7 };
        const fixture = { event, status: 200, server, deployment, reply: { jsonrpc: '2.0', id, result: resultFor(testCase) } };
        change(fixture, testCase.label, options.signal);
        if (fixture.traceError) stdout.destroy(fixture.traceError);
        else if (fixture.end) stdout.end();
        else if (!tag && !fixture.stall) stdout.write('wrangler\r\n' + (fixture.trace ?? JSON.stringify(event, null, id % 2 ? 2 : 0)) + '\r\n');
        if (fixture.headers) return fixture.headers;
        return new Response(fixture.empty ? null : fixture.raw ?? JSON.stringify(fixture.reply), {
          status: fixture.status, headers: fixture.server ? {
            'x-connector-release': fixture.server, 'x-connector-test-version': fixture.deployment,
          } : {},
        });
      },
      log(line) { rows.push(JSON.parse(line)); pending = false; },
    });
    return { payload, rows, times };
  } finally {
    assert.equal(launched, !tag);
    assert.equal(tail.killed, !tag);
  }
}

function signed(payload) {
  return { tag: release, tagger: { email: 'ryanduguid@users.noreply.github.com' }, object: { type: 'commit', sha: commit },
    verification: { verified: true, reason: 'valid', payload: 'object ' + commit + '\n\n' + payload + '\n' } };
}

test('each released kind has a unique test, including long terms, the 0.4.2 failures and the final pages', () => {
  const released = readFileSync(new URL('../../apps/aus-accounting-mcp/core/data/released-worksheets.txt', root), 'utf8')
    .split(/\r?\n/).filter(k => k && !k.startsWith('#'));
  assert.throws(() => stressCases([]), /Missing or wrong example/);
  const incomplete = structuredClone(calls);
  const gst = incomplete.find(call => call.name === 'example_gst');
  gst.result = JSON.stringify({ structuredContent: { amounts: {} } });
  assert.throws(() => stressCases(incomplete), /No reference amounts for gst/);
  assert.equal(new Set(cases.map(c => c.label)).size, cases.length);
  assert.equal(new Set(released).size, 159);
  assert.equal(released.length, 159);
  assert.deepEqual(new Set(worksheets.map(c => c.params.arguments.facts.kind)), new Set(released));
  for (const last of cases.filter(c => c.last)) {
    const first = cases.find(c => c.label === last.label.replace(/-last$/, '-first'));
    assert.deepEqual(first.params.arguments, { ...last.params.arguments, offset: 0 });
    assert.equal(resultFor(first).structuredContent[first.key].length, 12);
  }
  const partial = cases.find(c => c.label === 'tofa_accruals-322-3-last');
  assert.equal(partial.params.arguments.offset, 312);
  assert.equal(resultFor(partial).structuredContent.intervals.length, 10);
  for (const [kind, n] of [['hire_purchase_schedule', 84], ['chattel_mortgage_schedule', 180],
    ['lessee_lease', 600], ['lease_remeasurement', 2599], ['tofa_accruals', 360]]) {
    const last = cases.find(c => c.last && c.params.arguments.facts.kind === kind && c.count === n);
    assert.equal(last.params.arguments.offset % 12, 0);
    assert.ok(n - last.params.arguments.offset >= 1 && n - last.params.arguments.offset <= 12);
    assert.equal(last.params.arguments.response_detail, 'full');
  }
});

test('the plan exercises the 6 added tools and a full page of data freshness', () => {
  for (const name of ['get_lodgment_due_dates', 'get_reviewed_rate', 'validate_abn', 'validate_acn',
    'list_ato_benchmark_industries', 'get_ato_benchmarks', 'get_data_freshness']) {
    const probe = cases.find(c => c.params?.name === name);
    assert.ok(probe, name);
    const call = calls.find(c => c.name === probe.label);
    assert.equal(call.tool, name);
    assert.deepEqual(probe.params.arguments, call.arguments);
    assert.equal(JSON.parse(call.result).isError, false);
    if (name === 'get_data_freshness') assert.equal(call.arguments.response_detail, 'full');
  }
  assert.throws(() => stressCases(calls.filter(c => c.name !== 'benchmark_comparison')), /benchmark_comparison/);
});

test('the list and all reference replies cannot agree on a false server identity', async () => {
  for (const meta of [null, { [serverKey]: { ...info, name: 'other' } },
    { [serverKey]: { ...info, version: version + '+' + 'b'.repeat(40) } }]) {
    await assert.rejects(simulate(f => {
      if (Object.hasOwn(f.reply.result, '_meta')) f.reply.result._meta = meta;
    }), /Failed stress case list/);
  }
});

test('the signed report covers all calls, maximum terms and repeats within the rate limit', async () => {
  const { payload, rows, times } = await simulate();
  assert.equal(verifyTag(signed(payload), commit).rows.length, times.length);
  assert.deepEqual(rows.slice(0, cases.length).map(r => r.label), cases.map(c => c.label));
  assert.ok(rows.every(r => r.cpuMs >= 0 && r.bytes > 0 && r.outcome === 'ok'));
  for (const key of ['cpuMs', 'bytes']) {
    const top = rows.slice(0, cases.length).sort((a, b) => b[key] - a[key]).slice(0, 5);
    for (const row of top) assert.ok(rows.some(r => r.label === 'repeat-' + row.label));
  }
  for (let i = 60; i < times.length; i++) assert.ok(times[i] - times[i - 60] >= 60_000);
  assert.ok(times.at(-1) < 360_000);
  assert.doesNotMatch(payload, /arguments|headers|fixture|structuredContent|probe=/);
  const checked = spawnSync(process.execPath, [script, commit, '--verify-tag'],
    { input: JSON.stringify(signed(payload)), encoding: 'utf8', timeout: 10_000 });
  assert.equal(checked.status, 0, checked.stderr);
  assert.match(checked.stdout, new RegExp('Verified ' + rows.length));
  const bad = spawnSync(process.execPath, [script, commit, 'invalid'], { encoding: 'utf8', timeout: 10_000 });
  assert.equal(bad.status, 1);
  assert.equal(bad.stdout, '');
  assert.match(bad.stderr, /^Stress check failed: .*test Worker version ID/);
});

test('CI independently replays every signed measurement on the test Worker without Wrangler', async () => {
  const { payload, rows } = await simulate();
  const tag = signed(payload);
  const replay = await simulate(undefined, false, tag);
  assert.equal(replay.payload, 'Replayed ' + rows.length + ' signed test Worker measurements');
  assert.equal(replay.rows.length, rows.length);
  assert.ok(replay.rows.every(r => r.cpuMs === undefined));
  await assert.rejects(simulate(f => { f.reply.extra = true; }, false, tag), /deployment differs/);
  await assert.rejects(simulate((f, label) => {
    if (label === 'gst') f.reply.result.structuredContent.amounts.gst = '421.00';
  }, false, tag), /deployment differs at gst/);
  await assert.rejects(simulate(f => { f.server = 'wrong'; }, false, tag), /Wrong release/);
  await assert.rejects(simulate(f => { f.deployment = 'other'; }, false, tag), /Wrong test Worker version/);
  await assert.rejects(simulate(f => { f.deployment = ''; }, false, tag), /Wrong test Worker version/);
  await assert.rejects(simulate(f => { f.server = server.slice(0, -10); }, false, tag), /Wrong release/);
});

test('rejects wrong, unsigned, duplicated, incomplete or unsuccessful release evidence', async () => {
  const { payload } = await simulate();
  for (const edit of [
    tag => { tag.tag += '.old'; }, tag => { tag.object.type = 'tag'; }, tag => { tag.object.sha = 'b'.repeat(40); },
    tag => { tag.tagger.email = 'stranger@example.invalid'; },
    tag => { tag.verification.verified = false; }, tag => { tag.verification.reason = 'invalid'; },
    tag => { tag.verification.payload = ''; }, tag => { tag.verification.payload += payload; },
  ]) {
    const tag = signed(payload);
    edit(tag);
    assert.throws(() => verifyTag(tag, commit));
  }
  const [heading, json] = payload.split('Connector stress v1 ');
  for (const edit of [
    r => { delete r.startedAt; }, r => { r.startedAt = String(Date.now()); },
    r => { r.startedAt = Date.now() - 24 * 60 * 60 * 1000; }, r => { r.startedAt = Date.now() + 60_000; },
    r => { r.commit += '0'; }, r => { r.release = 'earlier'; }, r => { r.worker = 'aus-accounting-connector'; },
    r => { r.rows = {}; }, r => { r.deployment = [deployment]; }, r => r.rows.pop(), r => r.rows.shift(), r => { r.rows.length = 1; },
    r => { r.rows[4].cpuMs = null; }, r => { r.rows[3].cpuMs = -1; }, r => { r.rows[1].cpuMs = 10_000; },
    r => { r.rows[0].sha256 = 'bad'; }, r => { delete r.rows[1].sha256; },
    r => { r.rows[2].bytes = 0; }, r => { r.rows[0].bytes = 147457; }, r => { r.rows.at(-1).outcome = 'invalid'; },
  ]) {
    const report = JSON.parse(json);
    edit(report);
    assert.throws(() => verifyTag(signed(heading + 'Connector stress v1 ' + JSON.stringify(report)), commit));
  }
});

test('deadlines abort the outstanding call and never continue after a stalled request or trace', async t => {
  const { payload } = await simulate();
  t.mock.timers.enable({ apis: ['setTimeout'] });
  for (const tag of [undefined, signed(payload)]) {
    const phases = tag ? ['response headers', 'response body'] : ['response headers', 'response body', 'Worker trace'];
    for (const phase of phases) {
      let count = 0;
      let aborted = false;
      await assert.rejects(simulate((fixture, _, signal) => {
        count++;
        signal.addEventListener('abort', () => { aborted = true; });
        if (phase === 'response headers') {
          fixture.headers = new Promise((_, reject) => signal.addEventListener('abort', () => reject(signal.reason)));
        } else if (phase === 'response body') {
          fixture.raw = new ReadableStream({
            start(controller) { signal.addEventListener('abort', () => controller.error(signal.reason)); },
          });
        } else {
          fixture.stall = true;
        }
        setImmediate(() => t.mock.timers.tick(30_000));
      }, false, tag), new RegExp('Timed out waiting for ' + phase + ' at list'));
      assert.equal(aborted, true);
      assert.equal(count, 1);
    }
  }
});

test('incomplete or unrelated traces, wrong release and HTTP or CPU faults stop the run', async () => {
  await assert.rejects(simulate(undefined, true), /trace ended early/);
  for (const [change, reason] of [
    [f => { f.end = true; }, /mismatched/],
    [f => { f.traceError = new Error('private trace detail'); }, /^Error: Invalid Worker trace$/],
    [f => { f.trace = '{oops}'; }, /Invalid Worker trace/],
    [f => { f.trace = '{' + ' '.repeat(131072); }, /Oversized/],
    [f => { f.event.event.request.url += 'other'; }, /mismatched/],
    [f => { f.event.event.request.method = 'GET'; }, /mismatched/],
    [f => { f.event.cpuTime = null; }, /mismatched/],
    [f => { f.event.scriptVersion.id += '0'; }, /mismatched/],
    [f => { f.server = 'older'; }, /Wrong release/],
    [f => { f.deployment = 'different'; }, /Wrong test Worker version/],
    [f => { f.server = null; }, /Wrong release/],
    [f => { f.server = server.replace('2027-06-30', '2028-06-30'); }, /Wrong release/],
    [f => { f.event.outcome = 'exceededCpu'; f.status = 500; f.raw = 'error code: 1102'; }, /Worker failed/],
    [f => { f.event.outcome = 'exceededCpu'; }, /Worker failed/],
    [f => { f.status = 429; }, /Worker failed/],
    [f => { f.event.cpuTime = 10_000; }, /Worker failed/],
    [f => { f.event.cpuTime = -1; }, /Worker failed/],
    [f => { f.empty = true; }, /Invalid JSON/],
    [f => { f.raw = 'not JSON'; }, /Invalid JSON/],
  ]) await assert.rejects(simulate(change), reason);
});

test('a successful HTTP response cannot hide oversized replies, refusals or broken pages', async () => {
  await assert.rejects(simulate((f, label) => {
    if (label === 'chattel_mortgage_schedule-180') f.reply.result.padding = 'x'.repeat(144 * 1024);
  }), /exceeds 144 KiB at chattel_mortgage_schedule-180/);
  for (const [name, change] of [
    ['list', f => { f.reply.result.tools = []; }],
    ['list', f => { f.reply.error = null; }],
    ['describe-gst', f => { f.reply.result.isError = true; }],
    ['bas_with_test_holiday', f => { f.reply.result.isError = true; }],
    ['abn_check_digit_valid', f => { f.reply.result.structuredContent.check_digit_valid = false; }],
    ['benchmark_comparison', f => { f.reply.result.content[0].text = '{}'; }],
    ['freshness_page', f => { f.reply.result._meta = { server: 'another build' }; }],
    ['hire_purchase_schedule-84', f => { f.reply.error = { code: -32000 }; }],
    ['lessee_lease-600-last', f => { f.reply.result.structuredContent.schedule.pop(); }],
    ['lessee_lease-600-last', f => { f.reply.result.structuredContent.schedule[0] = null; }],
    ['tofa_accruals-360-1', f => { f.reply.result.structuredContent.amounts = {}; }],
    ['tofa_accruals-360-1', f => { f.reply.result.structuredContent.income_years = []; }],
    ['tofa_accruals-360-1', f => { f.reply.result.structuredContent.row_count--; }],
    ['tofa_accruals-360-1-last', f => {
      const rows = f.reply.result.structuredContent.intervals;
      rows[1] = rows[0];
    }],
    ['tofa_accruals-360-1-last', f => { f.reply.result.structuredContent.intervals = null; }],
    ['tofa_accruals-322-3-last', f => { f.reply.result.structuredContent.intervals.pop(); }],
    ['gst', f => { f.reply.result.structuredContent.amounts = '10.00'; }],
    ['gst', f => { f.reply.result.structuredContent.amounts = []; }],
    ['gst', f => { f.reply.result.structuredContent.amounts = {}; }],
    ['gst', f => { f.reply.result.structuredContent.amounts.gst = '421.00'; }],
    ['gst', f => { delete f.reply.result.structuredContent.engine; }],
    ['gst', f => { f.reply.result.structuredContent.rates = false; }],
    ['gst', f => { f.reply.result.content[0].text = 'invalid'; }],
    ['gst', f => { f.reply.result.content[0].text = '{}'; }],
    ['gst_going_concern', f => { f.reply.result.structuredContent.gst_free = true; }],
    ['lessee_lease-600-first', f => {
      const rows = f.reply.result.structuredContent.schedule;
      rows[1] = rows[0];
      f.reply.result.content[0].text = JSON.stringify(f.reply.result.structuredContent);
    }],
    ['gst', f => { delete f.reply.result.structuredContent.amounts.exclusive; }],
    ['gst', f => { f.reply.result.structuredContent.amounts.gst = 'NaN'; }],
    ['residency_tests', f => { delete f.reply.result.structuredContent.resident; }],
    ['objection_deadline', f => { f.reply.result.structuredContent.last_day = ''; }],
    ['loan_transactions-363-first', f => { f.reply.result.structuredContent.statement_rows.pop(); }],
    ['loan_transactions-363-first', f => { f.reply.result.structuredContent.next_offset = null; }],
    ['tofa_accruals-322-3-first', f => { f.reply.result.structuredContent.next_offset = 11; }],
    ['gst', f => { f.reply.result.structuredContent.ok = false; }],
    ['gst', f => { f.reply.result.structuredContent.calculation = 'wrong'; }],
  ]) await assert.rejects(simulate((f, label) => { if (label === name) change(f); }), new RegExp('Failed stress case ' + name));
});
