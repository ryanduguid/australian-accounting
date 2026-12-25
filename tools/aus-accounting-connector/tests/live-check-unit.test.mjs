// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

// Unit tests for live-check.mjs against an in-process HTTP stub so ci.yml can
// measure line coverage without building the Worker.
import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { createServer } from 'node:http';
import { createRequire } from 'node:module';
import { after, before, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { check } from '../live-check.mjs';
import { MODERN } from './protocol.mjs';

const require = createRequire(import.meta.url);
const modern = new Map(Object.entries(require('./fixtures/reference.json'))).get(MODERN);
const { cases } = require('../../../apps/aus-accounting-mcp/conformance/cases.json');

const RELEASE = 'aus-accounting-connector/v0.3.0; 2026-12-25';
const SCRIPT = fileURLToPath(new URL('../live-check.mjs', import.meta.url));

function reply(id, result) {
  return `{"jsonrpc":"2.0","id":${JSON.stringify(id)},"result":${result}}`;
}

function respondFor(body) {
  if (body.method === 'server/discover') return reply(body.id, '{}');
  if (body.method === 'tools/list') return reply(body.id, modern.tools);
  const item = cases.at(body.id);
  assert.equal(body.params.name, item.tool);
  assert.deepEqual(body.params.arguments, item.arguments);
  const recorded = modern.calls.find(call => call.name === item.id);
  return reply(body.id, recorded.result);
}

let server;
let endpoint;

before(async () => {
  server = createServer(async (req, res) => {
    try {
      const chunks = [];
      for await (const chunk of req) chunks.push(chunk);
      const body = JSON.parse(Buffer.concat(chunks).toString('utf8'));
      res.writeHead(200, {
        'content-type': 'application/json',
        'x-connector-release': RELEASE,
      });
      res.end(respondFor(body));
    } catch (error) {
      res.writeHead(500);
      res.end(String(error));
    }
  });
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  endpoint = `http://127.0.0.1:${server.address().port}/mcp`;
});

after(async () => {
  if (!server?.listening) return;
  await new Promise((resolve, reject) => server.close(err => (err ? reject(err) : resolve())));
});

test('passes against a conforming local endpoint', async () => {
  const result = await check(endpoint, 'aus-accounting-connector/v0.3.0');
  assert.equal(result.cases, 33);
  assert.equal(result.release, RELEASE);
});

test('allows https for a remote endpoint without hitting the network', async () => {
  const stub = async (_url, init) => {
    const body = JSON.parse(init.body);
    return new Response(respondFor(body), {
      status: 200,
      headers: { 'content-type': 'application/json', 'x-connector-release': RELEASE },
    });
  };
  const result = await check('https://example.invalid/mcp', 'aus-accounting-connector/v0.3.0', stub);
  assert.equal(result.cases, 33);
});

test('refuses plain HTTP to a remote host before sending anything', async () => {
  let calls = 0;
  const counted = async () => { calls += 1; throw new Error('sent'); };
  await assert.rejects(check('http://example.invalid/mcp', undefined, counted), /refusing http:/);
  assert.equal(calls, 0);
});

test('fails on non-200 HTTP responses with and without a tool name', async () => {
  const failDiscover = async () => new Response('down', { status: 503 });
  await assert.rejects(check(endpoint, undefined, failDiscover), /server\/discover : HTTP 503/);
  const failCall = async (url, init) => {
    const body = JSON.parse(init.body);
    if (body.method === 'tools/call') return new Response('err', { status: 500 });
    return fetch(url, init);
  };
  await assert.rejects(check(endpoint, undefined, failCall), /tools\/call \w+: HTTP 500/);
});

test('fails on a mismatched or missing release header during discovery', async () => {
  await assert.rejects(check(endpoint, 'aus-accounting-connector/v0.4.0'), /release is/);
  const noHeader = async (url, init) => {
    const response = await fetch(url, init);
    const headers = new Headers(response.headers);
    headers.delete('x-connector-release');
    return new Response(await response.text(), { status: response.status, headers });
  };
  await assert.rejects(check(endpoint, 'aus-accounting-connector/v0.3.0', noHeader), /release is ''/);
  const ok = await check(endpoint, undefined, noHeader);
  assert.equal(ok.release, '');
});

test('fails when the tool list differs from the expected set', async () => {
  const wrongTools = async (url, init) => {
    const body = JSON.parse(init.body);
    if (body.method === 'tools/list') {
      return new Response(reply(body.id, '{"tools":[{"name":"unexpected_tool"}]}'), {
        status: 200,
        headers: { 'content-type': 'application/json', 'x-connector-release': RELEASE },
      });
    }
    return fetch(url, init);
  };
  await assert.rejects(check(endpoint, undefined, wrongTools), /tools are unexpected_tool/);
});

test('fails when another or missing release answers mid-run', async () => {
  const swap = value => async (url, init) => {
    const body = JSON.parse(init.body);
    const response = await fetch(url, init);
    if (body.method !== 'tools/call' || body.id !== 5) return response;
    const headers = new Headers(response.headers);
    if (value === null) headers.delete('x-connector-release');
    else headers.set('x-connector-release', value);
    return new Response(await response.text(), { status: response.status, headers });
  };
  await assert.rejects(check(endpoint, undefined, swap('aus-accounting-connector/v0.2.0')), /answered by 'aus-accounting-connector\/v0\.2\.0'/);
  await assert.rejects(check(endpoint, undefined, swap(null)), /answered by ''/);
});

test('fails when a single result byte differs from the reference', async () => {
  const tampered = async (url, init) => {
    const body = JSON.parse(init.body);
    const response = await fetch(url, init);
    if (body.method !== 'tools/call' || body.id !== 3) return response;
    const text = (await response.text()).replace('"isError":', '"isError" :');
    return new Response(text, { status: response.status, headers: response.headers });
  };
  await assert.rejects(check(endpoint, undefined, tampered), /differs from the reference/);
});

function runCli(args) {
  return new Promise(resolve => {
    execFile(process.execPath, [SCRIPT, ...args], { encoding: 'utf8', timeout: 15_000 }, (error, stdout, stderr) => {
      resolve({ status: error ? error.code : 0, stdout, stderr });
    });
  });
}

test('CLI handles missing args, success and failure exit codes', async () => {
  const usage = await runCli([]);
  assert.equal(usage.status, 2);
  assert.match(usage.stderr, /usage:/);

  const ok = await runCli([endpoint, 'aus-accounting-connector/v0.3.0']);
  assert.equal(ok.status, 0);
  assert.match(ok.stdout, /^ok: 33 conformance cases match; /);

  const fail = await runCli(['http://example.invalid/mcp']);
  assert.equal(fail.status, 1);
  assert.match(fail.stderr, /^live check failed: refusing http:/);
});
