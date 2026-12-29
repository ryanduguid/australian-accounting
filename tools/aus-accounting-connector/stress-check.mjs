// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

// Operator-side check of the test deployment. Only a complete passing run
// writes a tag message to stdout. CI independently replays the signed cases.
import { spawn } from 'node:child_process';
import { createHash, randomUUID } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { createInterface } from 'node:readline';
import { setTimeout as wait } from 'node:timers/promises';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { MODERN, headers, message, resultText, servedBy } from './tests/protocol.mjs';
import { answerHash, nativeMeta, stressCases } from './tests/stress-cases.mjs';

const root = dirname(fileURLToPath(import.meta.url));
const version = readFileSync(join(root, 'Cargo.toml'), 'utf8').match(/^version = "([0-9.]+)"$/m)[1];
const release = 'aus-accounting-connector/v' + version;
const endpoint = 'https://duguid.com.au/mcp-test';
const script = 'aus-accounting-connector-test';
const maxBytes = 144 * 1024;
const maxCPU = 10_000;
// Extend the accepted date together with the monitor's reviewed stop date.
const serveUntil = '2027-06-30';
const cases = stressCases();
const expected = JSON.parse(readFileSync(join(root, 'tests/fixtures/stress-results.json')));
const prefix = 'Connector stress v1 ';

function identity(commit, deployment) {
  if (typeof commit !== 'string' || typeof deployment !== 'string' ||
      !/^[0-9a-f]{40}$/.test(commit) || !/^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/.test(deployment)) {
    throw new Error('Expected a full commit SHA and a test Worker version ID');
  }
}

// Repeat the original failures, each maximum schedule and the five slowest
// and largest calls. The signed report must include these exact repeats.
function repeats(rows) {
  const selected = new Set(cases.filter((c, i) => i < 2 || (c.count && c.params.arguments.offset === undefined)));
  const measured = cases.map((test, i) => ({ test, row: rows.at(i) }));
  for (const order of [(a, b) => b.row.cpuMs - a.row.cpuMs, (a, b) => b.row.bytes - a.row.bytes]) {
    for (const { test } of measured.toSorted(order).slice(0, 5)) selected.add(test);
  }
  return [...selected].map(test => ({ ...test, label: 'repeat-' + test.label }));
}

function checkRows(plan, rows) {
  if (plan.length !== rows.length) throw new Error('Incomplete stress results');
  for (const [i, test] of plan.entries()) {
    const row = rows.at(i);
    if (row.label !== test.label || row.outcome !== 'ok' ||
        typeof row.sha256 !== 'string' || !/^[0-9a-f]{64}$/.test(row.sha256) ||
        !Number.isFinite(row.cpuMs) || row.cpuMs < 0 || row.cpuMs >= maxCPU ||
        !Number.isInteger(row.bytes) || row.bytes < 1 || row.bytes > maxBytes) {
      throw new Error('Failed stress case ' + test.label);
    }
  }
}

export function verifyTag(tag, commit) {
  const { verification, object } = tag;
  if (tag.tag !== release || tag.tagger?.email !== 'ryanduguid@users.noreply.github.com' ||
      object?.type !== 'commit' || object.sha !== commit ||
      verification?.verified !== true || verification.reason !== 'valid') {
    throw new Error('Expected the verified signed release tag for this commit');
  }
  const signed = verification.payload.split('\n').filter(line => line.startsWith(prefix));
  if (signed.length !== 1) throw new Error('Expected one signed stress report');
  const report = JSON.parse(signed[0].slice(prefix.length));
  identity(commit, report.deployment);
  if (report.commit !== commit || report.release !== release || report.worker !== script) {
    throw new Error('Wrong test deployment, commit or version');
  }
  const { rows, startedAt, deployment } = report;
  const age = Date.now() - startedAt;
  if (!Number.isSafeInteger(startedAt) || age < 0 || age >= 24 * 60 * 60 * 1000) {
    throw new Error('Expected test Worker measurements from the last 24 hours');
  }
  if (!Array.isArray(rows)) throw new Error('Missing stress measurements');
  checkRows(cases, rows.slice(0, cases.length));
  const extra = repeats(rows);
  checkRows(extra, rows.slice(cases.length));
  return { rows, deployment, plan: [...cases, ...extra] };
}

// Wrangler writes one pretty-printed JSON object per event. Keep no raw logs.
async function* events(stream) {
  let json = '';
  try {
    for await (const line of createInterface({ input: stream, crlfDelay: Infinity })) {
      if (!json && !line.startsWith('{')) continue;
      json += line;
      if (json.length > 131072) throw new RangeError();
      if (line.startsWith('}') || (line.startsWith('{') && line.endsWith('}'))) {
        yield JSON.parse(json);
        json = '';
      }
    }
  } catch (error) {
    throw new Error(error instanceof RangeError ? 'Oversized Worker trace' : 'Invalid Worker trace');
  }
}

const catalogue = JSON.parse(readFileSync(join(root, '../../apps/aus-accounting-mcp/core/data/catalogue.v1.json')));
const tool = catalogue.tools.find(entry => entry.name === 'calculate_tax_worksheet');
const properties = new Map(Object.entries(tool.outputSchema.properties));
// Match the worksheet decimal grammar without compiling a pattern from the catalogue.
const decimal = /^[+-]?(?:\d+|\d+\.\d*|\.\d+)(?:$|[eE][+-]?\d+$)/;
const isAmount = value => typeof value === 'string' && decimal.test(value);

function expectedAnswer(test, result, answers) {
  const data = result.structuredContent;
  for (const key of tool.outputSchema.required) {
    const { [key]: value } = data;
    const type = Array.isArray(value) ? 'array' : typeof value;
    if (value == null || type !== properties.get(key).type) return false;
  }
  const label = test.label.replace(/^repeat-/, '');
  if (answers.get(label) !== answerHash(test, data)) return false;
  try {
    return JSON.stringify(JSON.parse(result.content[0].text)) === JSON.stringify(data);
  } catch {
    return false;
  }
}

function matches(test, raw, id, context) {
  let body;
  try { body = JSON.parse(raw); } catch { throw new Error('Invalid JSON at ' + test.label); }
  const result = body?.result;
  if (body?.id !== id || body.jsonrpc !== '2.0' || Object.hasOwn(body, 'error') || !result || result.isError) {
    return false;
  }
  if (test.method === 'tools/list') {
    return JSON.stringify(result._meta) === context.meta &&
      result.tools?.some(t => t.name === 'calculate_tax_worksheet');
  }
  if (test.reference) return resultText(raw, id) === servedBy(test.reference, nativeMeta, context.meta);
  const data = result.structuredContent;
  if (test.params.name === 'describe_tax_worksheet') return data?.required_inputs?.kind === 'gst';
  return validWorksheet(test, data) && expectedAnswer(test, result, context.answers);
}

function validWorksheet(test, data) {
  if (data?.ok !== true || data.calculation !== test.params.arguments.facts.kind ||
      !data.amounts || typeof data.amounts !== 'object' || Array.isArray(data.amounts) ||
      !Object.values(data.amounts).every(isAmount) ||
      !test.amountKeys.every(key => Object.hasOwn(data.amounts, key))) return false;
  if (test.decision) {
    const [field, type] = test.decision;
    const { [field]: value } = data;
    return typeof value === type && value !== '';
  }
  if (!test.count) return true;
  const { offset } = test.params.arguments;
  const rows = data[test.key];
  if (test.key === 'intervals') {
    if (!isAmount(data.amounts.overall_gain_or_loss) || !isAmount(data.amounts.first_income_year_amount) ||
        !Array.isArray(data.income_years) || !data.income_years.length ||
        !data.income_years.every(year => isAmount(year?.compounding))) return false;
    if (offset !== undefined && (!Array.isArray(rows) || !rows.every((row, i) =>
      row?.interval === offset + i + 1 && isAmount(row.accrual)))) return false;
  }
  const balance = { intervals: 'closing_balance', statement_rows: 'balance' }[test.key] ?? 'closing';
  if (data.row_count !== test.count) return false;
  if (offset === undefined) return data.next_offset === 0 && rows === undefined;
  const end = Math.min(offset + 12, test.count);
  return data.next_offset === (end === test.count ? null : end) &&
    Array.isArray(rows) && rows.length === end - offset && rows.every(row => {
      const { [balance]: value } = row ?? {};
      return isAmount(value);
    });
}

async function receive(response, label) {
  const chunks = [];
  let bytes = 0;
  for await (const chunk of response.body ?? []) {
    bytes += chunk.length;
    if (bytes > maxBytes) throw new Error('Reply exceeds 144 KiB at ' + label);
    chunks.push(chunk);
  }
  const buffer = Buffer.concat(chunks);
  return { raw: buffer.toString('utf8'), sha256: createHash('sha256').update(buffer).digest('hex'),
    bytes, status: response.status,
    deployment: response.headers.get('x-connector-test-version'),
    server: response.headers.get('x-connector-release') ?? '' };
}

async function measure(test, id, context) {
  const { marker, request, trace, commit, deployment } = context;
  const url = endpoint + '?probe=' + marker + '-' + id;
  const body = message(MODERN, id, test.method, test.params);
  const controller = new AbortController();
  let pending = 'response headers';
  let timer;
  const deadline = new Promise((_, reject) => {
    timer = setTimeout(() => {
      reject(new Error('Timed out waiting for ' + pending + ' at ' + test.label));
      controller.abort();
    }, 30_000);
  });
  const [record, response] = await Promise.race([deadline, Promise.all([
    trace?.next(),
    request(url, {
      method: 'POST', body: JSON.stringify(body), headers: headers(body, MODERN, { [marker]: String(id) }),
      redirect: 'error', signal: controller.signal,
    }).then(async reply => {
      pending = 'response body';
      const received = await receive(reply, test.label);
      pending = 'Worker trace';
      return received;
    }),
  ])]).finally(() => {
    clearTimeout(timer);
    controller.abort();
  });
  const value = record?.value;
  if (trace && (value?.event?.request?.url !== url || value.event.request.method !== 'POST' ||
      value.scriptVersion?.id !== deployment || !Number.isFinite(value.cpuTime))) {
    throw new Error('Missing or mismatched test Worker trace at ' + test.label);
  }
  const row = { label: test.label, cpuMs: value?.cpuTime, bytes: response.bytes };
  if (response.status !== 200 || (trace && (value.outcome !== 'ok' || value.cpuTime < 0 || value.cpuTime >= maxCPU))) {
    context.log(JSON.stringify({ ...row, outcome: 'failed', status: response.status }));
    throw new Error('Worker failed at ' + test.label);
  }
  if (response.server !== release + '; commit=' + commit + '; serve-until=' + serveUntil) {
    throw new Error('Wrong release at ' + test.label);
  }
  if (response.deployment !== deployment) throw new Error('Wrong test Worker version at ' + test.label);
  return { ...row, outcome: matches(test, response.raw, id, context) ? 'ok' : 'invalid', sha256: response.sha256 };
}

function startTail(launch, marker) {
  const wrangler = join(root, 'node_modules/wrangler/wrangler-dist/cli.js');
  return launch(process.execPath, [wrangler, 'tail', script, '--config', 'wrangler.test.toml',
    '--format', 'json', '--header', marker], {
    cwd: root, windowsHide: true, stdio: ['ignore', 'pipe', 'ignore'], timeout: 600_000,
    env: { ...process.env, WRANGLER_SEND_METRICS: 'false' },
  });
}

export async function check(commit, mode, {
  launch = spawn, request = fetch, pause = wait, log = console.error, tag, answers = expected,
} = {}) {
  const verify = mode === '--verify-tag' || mode === '--verify-stage';
  const proof = verify ? verifyTag(tag ?? JSON.parse(readFileSync(0, 'utf8')), commit) : null;
  if (mode === '--verify-tag') return 'Verified ' + proof.rows.length + ' signed test Worker measurements';
  if (!proof) identity(commit, mode);
  // The native fixture uses a placeholder for the build that serves the reply.
  const meta = JSON.parse(nativeMeta);
  meta['io.modelcontextprotocol/serverInfo'].version = version + '+' + commit;
  const marker = 'x-check-' + randomUUID();
  const tail = proof ? null : startTail(launch, marker);
  const startedAt = Date.now();
  const context = { marker, request, trace: tail && events(tail.stdout), commit, deployment: proof?.deployment ?? mode,
    meta: JSON.stringify(meta), log, answers: new Map(Object.entries(answers)) };
  const plan = proof?.plan ?? [...cases];
  const rows = [];
  try {
    if (tail) await pause(9000);
    for (const [i, test] of plan.entries()) {
      // One request at a time, below 60 per minute even with instant replies.
      if (i) await pause(1250);
      if (tail && (tail.exitCode !== null || tail.killed)) throw new Error('Worker trace ended early');
      const row = await measure(test, i + 1, context);
      log(JSON.stringify(row));
      if (proof) {
        const signed = proof.rows.at(i);
        if (row.outcome !== 'ok' || row.bytes !== signed.bytes || row.sha256 !== signed.sha256) {
          throw new Error('Test deployment differs at ' + test.label);
        }
      } else {
        rows.push(row);
        if (rows.length === cases.length) plan.push(...repeats(rows));
      }
    }
    if (proof) return 'Replayed ' + plan.length + ' signed test Worker measurements';
    checkRows(plan, rows);
    return release + '\n\n' + prefix + JSON.stringify({ release, commit, worker: script, startedAt, deployment: mode, rows });
  } finally {
    tail?.kill();
  }
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    console.log(await check(process.argv[2], process.argv[3]));
  } catch (error) {
    console.error('Stress check failed:', error.message);
    process.exitCode = 1;
  }
}
