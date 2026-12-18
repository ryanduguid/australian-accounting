// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

// The npm package against the native command line: every row of the ATO's
// published PAYG withholding samples, and the bin's output for a fixture set.
// CALCULATORS_CLI names the native australian-tax-calculators executable.
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { once } from 'node:events';
import { closeSync, openSync, readFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { EOL } from 'node:os';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { mcpHandle, paygWithholding } from '../pkg/payg_withholding_npm.js';

const CLI = process.env.CALCULATORS_CLI;
const BIN = fileURLToPath(new URL('../bin.mjs', import.meta.url));

function native(args, input) {
  assert.ok(CLI, 'set CALCULATORS_CLI to the native australian-tax-calculators executable');
  return spawnSync(CLI, ['payg-withholding', ...args], { input, encoding: 'utf8' });
}

function npx(args, input = '') {
  return spawnSync(process.execPath, [BIN, ...args], { input, encoding: 'utf8' });
}

function same(given, expected, what) {
  assert.deepEqual(
    { status: given.status, stdout: given.stdout, stderr: given.stderr },
    { status: expected.status, stdout: expected.stdout, stderr: expected.stderr },
    what,
  );
}

test('require and import give the same export', () => {
  const required = createRequire(import.meta.url)('..');
  assert.equal(required.paygWithholding, paygWithholding);
  assert.equal(required.mcpHandle, mcpHandle);
});

// Published by the ATO on 17 June 2026 and 17 June 2024; the crate's own
// tests check the native engine against the same files.
for (const [file, years] of [
  ['payg_withholding_sample_2026_27.csv', ['2026-27']],
  ['payg_withholding_sample_2024_26.csv', ['2024-25', '2025-26']],
]) {
  test(`every row of ${file} matches the ATO and the native command`, () => {
    const [header, ...rows] = readFileSync(new URL(`../../../packages/australian-tax-calculators/tests/data/${file}`, import.meta.url), 'utf8').trim().split('\n');
    assert.equal(header, 'period,earnings,scale1,scale2,scale3,scale5,scale6');
    assert.equal(rows.length, 144);
    let checked = 0;
    for (const line of rows) {
      const [period, earnings, ...withheld] = line.split(',');
      for (const [column, scale] of [1, 2, 3, 5, 6].entries()) {
        for (const year of years) {
          const input = JSON.stringify({ earnings, pay_period: period, scale, year, scope_confirmed: true });
          const wasm = paygWithholding(input);
          assert.equal(JSON.parse(wasm).amounts.withholding, `${withheld[column]}.00`, `${year} ${line} scale ${scale}`);
          same({ status: 0, stdout: `${wasm}${EOL}`, stderr: '' }, native([], input), `${year} ${line} scale ${scale}`);
          checked += 1;
        }
      }
    }
    assert.equal(checked, 144 * 5 * years.length);
  });
}

const WEEKLY = { earnings: '1500', pay_period: 'weekly', scale: 2, year: '2026-27', scope_confirmed: true };
const STDIN = [
  JSON.stringify(WEEKLY),
  JSON.stringify({ ...WEEKLY, pay_period: 'quarterly', earnings: '19500.00', tax_offsets: '1200' }),
  JSON.stringify({ ...WEEKLY, scale: 4, foreign_resident: true }),
  JSON.stringify({ ...WEEKLY, medicare_adjustment_children: 2, earnings: '900' }),
  JSON.stringify({ ...WEEKLY, pay_period: 'fortnightly', extra_pay_withholding: true }),
  JSON.stringify({ ...WEEKLY, scope_confirmed: false }),
  JSON.stringify({ ...WEEKLY, year: '2027-28' }),
  JSON.stringify({ ...WEEKLY, earnings: 1500 }),
  JSON.stringify({ ...WEEKLY, tfn_exempt: true }),
  '{"earnings":"1500","earnings":"1600"}',
  '[1500]',
  '{',
  '',
  Buffer.from([0x7b, 0x22, 0xff, 0x22, 0x3a, 0x31, 0x7d]), // an object key that is not UTF-8
];

test('the bin gives the native command line its stdin input gives', () => {
  for (const input of STDIN) {
    for (const flags of [[], ['--refusal-json']]) {
      same(npx(flags, input), native(flags, input), `${flags} ${input}`);
    }
  }
});

test('flags give what the same fields on stdin give', () => {
  const cases = [
    [['--earnings', '1500', '--pay-period', 'weekly', '--scale', '2', '--year', '2026-27', '--scope-confirmed'], WEEKLY],
    [['--scope-confirmed', '--year', '2025-26', '--scale', '1', '--pay-period', 'monthly', '--earnings', '7200.50'],
      { scope_confirmed: true, year: '2025-26', scale: 1, pay_period: 'monthly', earnings: '7200.50' }],
    [['--earnings', '1500', '--pay-period', 'weekly', '--scale', '2', '--year', '2026-27'],
      { earnings: '1500', pay_period: 'weekly', scale: 2, year: '2026-27' }],
    [['--earnings', '1500', '--pay-period', 'weekly', '--scale', 'two', '--year', '2026-27', '--scope-confirmed'],
      { ...WEEKLY, scale: 'two' }],
    [['--earnings', '--year', '--pay-period', 'weekly', '--scale', '2', '--year', '2026-27', '--scope-confirmed'],
      { ...WEEKLY, earnings: '--year' }],
  ];
  for (const [args, fields] of cases) {
    for (const flags of [[], ['--refusal-json']]) {
      same(npx([...args, ...flags], 'ignored'), native(flags, JSON.stringify(fields)), args.join(' '));
    }
  }
});

test('a flag repeated, unknown or without its value prints the usage', () => {
  for (const args of [['--gross', '1500'], ['--earnings'], ['--scale', '1', '--scale', '2']]) {
    const run = npx(args);
    assert.equal(run.status, 2, args.join(' '));
    assert.equal(run.stdout, '');
    assert.match(run.stderr, /^usage: payg-withholding /);
  }
});

test('an input over 8 MiB is refused without waiting for its end', { timeout: 60_000 }, async () => {
  const big = Buffer.alloc((8 << 20) + 1, ' ');
  const child = spawn(process.execPath, [BIN, '--refusal-json']);
  child.stdin.on('error', () => {});
  child.stdin.write(big); // and the pipe stays open
  const output = [child.stdout, child.stderr].map(async (stream) => {
    stream.setEncoding('utf8');
    let text = '';
    for await (const chunk of stream) text += chunk;
    return text;
  });
  const [[status], stdout, stderr] = await Promise.all([once(child, 'close'), ...output]);
  child.stdin.destroy();
  same({ status, stdout, stderr }, native(['--refusal-json'], big), 'over 8 MiB');
});

test('mcp serves JSON-RPC 2.0 over stdio and matches library and native CLI parity', () => {
  const withOptions = {
    earnings: '2400.00',
    pay_period: 'weekly',
    scale: 2,
    year: '2026-27',
    scope_confirmed: true,
    tax_offsets: '1200',
    medicare_adjustment_children: 2,
    extra_pay_withholding: true,
  };
  const noTfn = {
    earnings: '1500.00',
    pay_period: 'weekly',
    scale: 4,
    year: '2026-27',
    scope_confirmed: true,
    foreign_resident: false,
  };
  const unconfirmed = { ...WEEKLY, scope_confirmed: false };
  const unknownField = { ...WEEKLY, extra: '1' };

  const requests = [
    '   ',
    JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'initialize', params: { protocolVersion: '2025-03-26' } }),
    JSON.stringify({ jsonrpc: '2.0', method: 'notifications/initialized' }),
    JSON.stringify({ jsonrpc: '2.0', id: 2, method: 'ping' }),
    JSON.stringify({ jsonrpc: '2.0', id: 3, method: 'tools/list' }),
    JSON.stringify({ jsonrpc: '2.0', id: 4, method: 'tools/call', params: { name: 'payg_withholding', arguments: WEEKLY } }),
    JSON.stringify({ jsonrpc: '2.0', id: 5, method: 'tools/call', params: { name: 'payg_withholding', arguments: noTfn } }),
    JSON.stringify({ jsonrpc: '2.0', id: 6, method: 'tools/call', params: { name: 'payg_withholding', arguments: withOptions } }),
    JSON.stringify({ jsonrpc: '2.0', id: 7, method: 'tools/call', params: { name: 'payg_withholding', arguments: unconfirmed } }),
    JSON.stringify({ jsonrpc: '2.0', id: 8, method: 'tools/call', params: { name: 'payg_withholding', arguments: unknownField } }),
    JSON.stringify({ jsonrpc: '2.0', id: 9, method: 'tools/call', params: { name: 'unknown_tool', arguments: {} } }),
    '{',
    JSON.stringify({ jsonrpc: '2.0', id: 10, method: 'unknown/method' }),
  ].join('\n') + '\n';

  const run = npx(['mcp'], requests);
  assert.equal(run.status, 0);
  assert.equal(run.stderr, '');
  const replies = run.stdout.trim().split(/\r?\n/).map((line) => JSON.parse(line));
  assert.equal(replies.length, 11);

  assert.equal(replies[0].result.protocolVersion, '2025-03-26');
  assert.equal(replies[0].result.serverInfo.name, 'payg-withholding');
  assert.deepEqual(replies[1].result, {});
  assert.equal(replies[2].result.tools[0].name, 'payg_withholding');
  assert.equal(replies[2].result.tools[0].annotations.readOnlyHint, true);

  for (const [idx, payload] of [[3, WEEKLY], [4, noTfn], [5, withOptions]]) {
    const res = replies[idx].result;
    assert.equal(res.isError, false);
    const expected = JSON.parse(paygWithholding(JSON.stringify(payload)));
    assert.deepEqual(res.structuredContent, expected);
    assert.deepEqual(JSON.parse(res.content[0].text), expected);
    assert.deepEqual(res.structuredContent, JSON.parse(native([], JSON.stringify(payload)).stdout));
  }

  for (const [idx, payload, code] of [[6, unconfirmed, 'scope.not_confirmed'], [7, unknownField, 'input.field_unknown']]) {
    const res = replies[idx].result;
    assert.equal(res.isError, true);
    const expected = JSON.parse(paygWithholding(JSON.stringify(payload)));
    assert.equal(expected.code, code);
    assert.deepEqual(res.structuredContent, expected);
    assert.deepEqual(JSON.parse(res.content[0].text), expected);
  }

  assert.equal(replies[8].error.code, -32602);
  assert.equal(replies[9].error.code, -32700);
  assert.equal(replies[10].error.code, -32601);
});

test('mcpHandle validates protocol fallback, notifications, duplicate keys and non-object args', () => {
  const init = JSON.parse(mcpHandle(JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'initialize' })));
  assert.equal(init.result.protocolVersion, '2025-11-25');
  assert.equal(mcpHandle(JSON.stringify({ jsonrpc: '2.0', method: 'notifications/cancelled' })), '');
  const dup = JSON.parse(mcpHandle('{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"payg_withholding","arguments":{"scale":1,"scale":2}}}'));
  assert.equal(dup.error.code, -32700);
  const badArgs = JSON.parse(mcpHandle(JSON.stringify({
    jsonrpc: '2.0',
    id: 2,
    method: 'tools/call',
    params: { name: 'payg_withholding', arguments: [1] },
  })));
  assert.equal(badArgs.result.isError, true);
  assert.equal(badArgs.result.structuredContent.code, 'input.not_object');
});

test('mcp with extra CLI arguments refuses and prints usage', () => {
  const run = npx(['mcp', '--extra']);
  assert.equal(run.status, 2);
  assert.equal(run.stdout, '');
  assert.match(run.stderr, /^usage: payg-withholding /);
});

test('mcp handles EOF without trailing newline and recovers cleanly from > 8 MiB lines', { timeout: 60_000 }, async () => {
  const eof = npx(['mcp'], JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'ping' }));
  assert.equal(eof.status, 0);
  assert.equal(eof.stderr, '');
  assert.deepEqual(JSON.parse(eof.stdout.trim()).result, {});

  const child = spawn(process.execPath, [BIN, 'mcp']);
  child.stdout.setEncoding('utf8');
  let stdout = '';
  let stderr = '';
  child.stdout.on('data', (chunk) => { stdout += chunk; });
  child.stderr.setEncoding('utf8');
  child.stderr.on('data', (chunk) => { stderr += chunk; });

  const writeAsync = (data) => new Promise((resolve) => {
    if (child.stdin.write(data)) resolve();
    else child.stdin.once('drain', resolve);
  });
  await writeAsync('\n');
  await writeAsync(Buffer.alloc(4 << 20, ' '));
  await writeAsync(Buffer.alloc((4 << 20) + 10, ' '));
  await writeAsync(Buffer.alloc(1024, ' '));
  await writeAsync(`\n${JSON.stringify({ jsonrpc: '2.0', id: 9, method: 'ping' })}\n`);
  await writeAsync(Buffer.alloc((8 << 20) + 1, ' '));
  child.stdin.end();

  const [status] = await once(child, 'close');
  assert.equal(status, 0);
  assert.equal(stderr, '');
  const replies = stdout.trim().split(/\r?\n/).map((line) => JSON.parse(line));
  assert.equal(replies.length, 3);
  assert.equal(replies[0].id, null);
  assert.equal(replies[0].error.code, -32600);
  assert.equal(replies[1].id, 9);
  assert.deepEqual(replies[1].result, {});
  assert.equal(replies[2].id, null);
  assert.equal(replies[2].error.code, -32600);
});

test('mcp rejects invalid UTF-8 and BOM-prefixed frames, handles split multibyte UTF-8 and >8 MiB invalid bytes', async () => {
  const input = Buffer.concat([
    Buffer.from([0x7b, 0x22, 0xff, 0x22, 0x3a, 0x31, 0x7d, 0x0a]),
    Buffer.from([0xef, 0xbb, 0xbf]),
    Buffer.from(`${JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'ping' })}\n`),
    Buffer.from(`${JSON.stringify({ jsonrpc: '2.0', id: 2, method: 'ping' })}\n`),
    Buffer.from([0x7b, 0xff]), // invalid UTF-8 at EOF without trailing newline
  ]);
  const run = spawnSync(process.execPath, [BIN, 'mcp'], { input, encoding: 'utf8' });
  assert.equal(run.status, 0);
  assert.equal(run.stderr, '');
  const replies = run.stdout.trim().split(/\r?\n/).map((line) => JSON.parse(line));
  assert.equal(replies.length, 4);
  assert.equal(replies[0].id, null);
  assert.equal(replies[0].error.code, -32700);
  assert.equal(replies[1].id, null);
  assert.equal(replies[1].error.code, -32700);
  assert.equal(replies[2].id, 2);
  assert.deepEqual(replies[2].result, {});
  assert.equal(replies[3].id, null);
  assert.equal(replies[3].error.code, -32700);

  // Multibyte UTF-8 split across chunks and >8 MiB line containing invalid UTF-8 bytes.
  const child = spawn(process.execPath, [BIN, 'mcp']);
  child.stdout.setEncoding('utf8');
  child.stderr.setEncoding('utf8');
  let stdout = '';
  let stderr = '';
  child.stdout.on('data', (chunk) => { stdout += chunk; });
  child.stderr.on('data', (chunk) => { stderr += chunk; });
  const euro = Buffer.from(JSON.stringify({ jsonrpc: '2.0', id: '€', method: 'ping' }) + '\n', 'utf8');
  const euroIdx = euro.indexOf(0xe2);
  child.stdin.write(euro.subarray(0, euroIdx + 1));
  child.stdin.write(euro.subarray(euroIdx + 1));
  child.stdin.write(Buffer.alloc((8 << 20) + 1, 0xff));
  child.stdin.write('\n');
  child.stdin.end();
  const [status] = await once(child, 'close');
  assert.equal(status, 0);
  assert.equal(stderr, '');
  const streamReplies = stdout.trim().split(/\r?\n/).map((line) => JSON.parse(line));
  assert.equal(streamReplies.length, 2);
  assert.equal(streamReplies[0].id, '€');
  assert.deepEqual(streamReplies[0].result, {});
  assert.equal(streamReplies[1].id, null);
  assert.equal(streamReplies[1].error.code, -32600);
});

test('stdio handles benign EPIPE on stdout and fails cleanly on writable stdout error', { timeout: 30_000 }, async () => {
  const child = spawn(process.execPath, [BIN, 'mcp']);
  child.stdin.on('error', () => {});
  let stderr = '';
  child.stderr.setEncoding('utf8');
  child.stderr.on('data', (chunk) => { stderr += chunk; });
  child.stdin.write(`${JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'ping' })}\n`);
  await once(child.stdout, 'data');
  child.stdout.destroy();
  await once(child.stdout, 'close');
  child.stdin.write(`${JSON.stringify({ jsonrpc: '2.0', id: 2, method: 'ping' })}\n`);
  const [status] = await once(child, 'close');
  assert.equal(status, 0);
  assert.equal(stderr, '');

  const ro = openSync(BIN, 'r');
  try {
    const failed = spawnSync(process.execPath, [BIN], {
      input: JSON.stringify(WEEKLY),
      stdio: ['pipe', ro, 'pipe'],
      encoding: 'utf8',
    });
    assert.equal(failed.status, 1);
    assert.match(failed.stderr, /^error: /);
  } finally {
    closeSync(ro);
  }
});
