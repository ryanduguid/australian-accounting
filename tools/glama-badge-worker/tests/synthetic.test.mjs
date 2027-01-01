// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

import assert from 'node:assert/strict';
import { readdir, writeFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { test } from 'node:test';
import { convertV4MiniflareOptions, Miniflare, Response } from 'miniflare';

const origin = 'https://trial.example';
let outbound = 0;
const active = { SYNTHETIC_START_MS: String(Date.now() - 1_000), SYNTHETIC_END_MS: String(Date.now() + 120_000) };
const build = new URL('../build-synthetic/', import.meta.url);
// worker-build leaves its modules unbundled, some in folders named by hash.
const scripts = (await readdir(build, { recursive: true })).filter(name => name.endsWith('.js'));
const module = (type, path) => ({ type, path: fileURLToPath(new URL(path, build)) });
function runtime(bindings, entry = 'worker/shim.mjs') {
  const modules = [...new Set([entry, 'worker/shim.mjs', ...scripts])].map(path => module('ESModule', path));
  return new Miniflare(convertV4MiniflareOptions({
    modulesRoot: fileURLToPath(build),
    modules: [...modules, module('CompiledWasm', 'index_bg.wasm')],
    compatibilityDate: '2026-07-30',
    bindings,
    outboundService: () => { outbound++; throw new Error('Synthetic trial must not make outbound requests'); },
  }));
}
async function failure(response, status) {
  assert.equal(response.status, status);
  assert.equal(response.headers.get('cache-control'), 'no-store');
  assert.match(response.headers.get('content-type'), /^text\/plain/);
  await response.text();
}

await test('Synthetic-only compiled Worker', { timeout: 30_000 }, async t => {
  const mf = runtime(active);
  t.after(async () => { await mf.dispose(); assert.equal(outbound, 0); });
  await mf.ready;
  const fetch = (path = '/synthetic.svg', init) => mf.dispatchFetch(origin + path, init);
  let svg;
  await t.test('visible test label, centred fixture and security headers', async () => {
    const response = await fetch();
    assert.equal(response.status, 200);
    assert.equal(response.headers.get('x-synthetic-cache'), 'MISS');
    assert.equal(response.headers.get('cache-control'), 'public, max-age=60, must-revalidate');
    assert.equal(response.headers.get('content-type'), 'image/svg+xml; charset=utf-8');
    assert.equal(response.headers.get('content-security-policy'), "default-src 'none'; sandbox");
    assert.equal(response.headers.get('x-content-type-options'), 'nosniff');
    assert.equal(response.headers.get('referrer-policy'), 'no-referrer');
    svg = await response.text();
    assert.match(svg, /width="240" height="52" viewBox="0 0 240 52"/);
    assert.match(svg, /x="120" y="16" text-anchor="middle"/);
    assert.match(svg, /SYNTHETIC TEST DATA/);
    assert.match(svg, /Recorded fixture, not a live rating/);
    assert.match(svg, /<svg x="65" y="24"[^>]*width="110" height="20"/);
    assert.match(svg, /#FFD32A/);
    assert.doesNotMatch(svg, /linearGradient|<script|<foreignObject/);
    await writeFile(new URL('../build-synthetic/preview.svg', import.meta.url), svg);
  });
  await t.test('HEAD and warm GET reuse the Cache API without a body on HEAD', async () => {
    const head = await fetch('/synthetic.svg', { method: 'HEAD' });
    assert.equal(head.status, 200);
    assert.equal(head.headers.get('x-synthetic-cache'), 'HIT');
    assert.equal(await head.text(), '');
    const hit = await fetch();
    assert.equal(hit.headers.get('x-synthetic-cache'), 'HIT');
    assert.equal(await hit.text(), svg);
  });
  await t.test('live provider paths, queries and unknown routes are absent', async () => {
    for (const path of ['/', '/glama/servers/ryanduguid/australian-accounting.svg', '/synthetic.svg?', '/synthetic.svg?x=1', '/synthetic.svg/', '/%73ynthetic.svg']) {
      await failure(await fetch(path), 404);
    }
    const response = await fetch('/synthetic.svg', { method: 'POST', body: 'ignored' });
    assert.equal(response.headers.get('allow'), 'GET, HEAD');
    await failure(response, 405);
  });
  await t.test('deliberate failure stays uncached for GET and HEAD', async () => {
    await failure(await fetch('/failure.svg'), 503);
    const head = await fetch('/failure.svg', { method: 'HEAD' });
    assert.equal(head.status, 503);
    assert.equal(head.headers.get('cache-control'), 'no-store');
    assert.equal(await head.text(), '');
    await failure(await fetch('/failure.svg'), 503);
  });
  await t.test('invalid cached data is replaced and old timestamps do not extend freshness', async () => {
    const cache = (await mf.getCaches()).default;
    const key = `https://flat-glama-synthetic.invalid/v1/${active.SYNTHETIC_START_MS}/${active.SYNTHETIC_END_MS}.svg`;
    for (const entry of [{ body: svg, time: Date.now() - 301_000 }, { body: svg, time: Date.now() + 60_000 }, { body: new Uint8Array(65_537), time: Date.now() }, { body: new Uint8Array([255]), time: Date.now() }]) {
      await cache.put(key, new Response(entry.body, { headers: { 'cache-control': 'max-age=300', 'x-synthetic-rendered-at': String(entry.time) } }));
      const response = await fetch();
      assert.equal(response.headers.get('x-synthetic-cache'), 'MISS');
      assert.equal(await response.text(), svg);
    }
  });
  await t.test('32 simultaneous cold synthetic renders make no upstream calls', async () => {
    await mf.purgeCache();
    await Promise.all(Array.from({ length: 32 }, async () => {
      const response = await fetch();
      assert.equal(response.status, 200);
      assert.equal(await response.text(), svg);
    }));
    assert.equal(outbound, 0);
  });
  await t.test('missing, malformed, reversed, future, expired and oversized windows fail closed', async () => {
    const now = Date.now();
    for (const bindings of [{}, { SYNTHETIC_START_MS: 'bad', SYNTHETIC_END_MS: String(now + 10_000) }, { SYNTHETIC_START_MS: String(now), SYNTHETIC_END_MS: '18446744073709551616' }, { SYNTHETIC_START_MS: String(now + 60_000), SYNTHETIC_END_MS: String(now) }, { SYNTHETIC_START_MS: String(now + 60_000), SYNTHETIC_END_MS: String(now + 120_000) }, { SYNTHETIC_START_MS: '0', SYNTHETIC_END_MS: '0' }, { SYNTHETIC_START_MS: String(now - 60_000), SYNTHETIC_END_MS: String(now - 1) }, { SYNTHETIC_START_MS: String(now - 1_000), SYNTHETIC_END_MS: String(now + 3_600_000) }]) {
      const inactive = runtime(bindings);
      try { await failure(await inactive.dispatchFetch(origin + '/synthetic.svg'), 410); }
      finally { await inactive.dispose(); }
    }
  });
  await t.test('trial expiry bounds client freshness and overrides a warm cache', async () => {
    const now = Date.now();
    const expiring = runtime({ SYNTHETIC_START_MS: String(now - 1_000), SYNTHETIC_END_MS: String(now + 5_000) });
    try {
      const response = await expiring.dispatchFetch(origin + '/synthetic.svg');
      assert.equal(response.status, 200);
      assert.match(response.headers.get('cache-control'), /max-age=[0-4],/);
      await response.text();
      await new Promise(resolve => setTimeout(resolve, Math.max(0, now + 5_050 - Date.now())));
      await failure(await expiring.dispatchFetch(origin + '/synthetic.svg'), 410);
      const head = await expiring.dispatchFetch(origin + '/synthetic.svg', { method: 'HEAD' });
      assert.equal(head.status, 410);
      assert.equal(await head.text(), '');
    } finally { await expiring.dispose(); }
  });
  await t.test('cache I/O crossing expiry fails closed for cold and warm GET/HEAD', async () => {
    // Override the clock only in this local test wrapper, at the real Cache API boundary.
    await writeFile(new URL('../build-synthetic/expiry-clock-test.mjs', import.meta.url), `
      import worker from './worker/shim.mjs';
      export default class extends worker { async fetch(request) {
        const RealDate = Date;
        let now = Number(request.headers.get('x-test-before'));
        const after = Number(request.headers.get('x-test-after'));
        globalThis.Date = class extends RealDate {
          constructor(...args) { super(...(args.length ? args : [now])); }
          static now() { return now; }
        };
        const prototype = Object.getPrototypeOf(caches.default);
        const match = prototype.match;
        prototype.match = async function(...args) {
          const response = await match.apply(this, args);
          now = after;
          return response;
        };
        try { return await super.fetch(request); }
        finally { prototype.match = match; globalThis.Date = RealDate; }
      } };
    `);
    const before = Date.now();
    const end = before + 60_000;
    const bindings = { SYNTHETIC_START_MS: String(before - 1_000), SYNTHETIC_END_MS: String(end) };
    const delayed = runtime(bindings, 'expiry-clock-test.mjs');
    try {
      const cache = (await delayed.getCaches()).default;
      const key = `https://flat-glama-synthetic.invalid/v1/${bindings.SYNTHETIC_START_MS}/${bindings.SYNTHETIC_END_MS}.svg`;
      for (const after of [end, end - 500, end - 3_500]) {
        for (const warm of [false, true]) {
          for (const method of ['GET', 'HEAD']) {
            await delayed.purgeCache();
            if (warm) await cache.put(key, new Response(svg, { headers: { 'cache-control': 'max-age=300', 'x-synthetic-rendered-at': String(before) } }));
            const response = await delayed.dispatchFetch(origin + '/synthetic.svg', {
              method, headers: { 'x-test-before': String(before), 'x-test-after': String(after) },
            });
            assert.equal(response.status, after >= end ? 410 : 200, `${method}, warm=${warm}, after=${after}`);
            const remaining = Math.floor((end - after) / 1_000);
            assert.equal(response.headers.get('cache-control'), after >= end ? 'no-store' : `public, max-age=${remaining}, must-revalidate`);
            if (after < end) assert.equal(response.headers.get('x-synthetic-cache'), warm ? 'HIT' : 'MISS');
            if (method === 'HEAD') assert.equal(await response.text(), '');
            else await response.text();
            if (remaining > 0 && !warm) {
              const stored = await cache.match(key);
              assert.equal(stored.headers.get('x-synthetic-rendered-at'), String(after));
              assert.equal(stored.headers.get('cache-control'), `public, max-age=${remaining}, must-revalidate`);
              await stored.text();
            }
          }
        }
      }
      for (const method of ['GET', 'HEAD']) {
        await cache.put(key, new Response(svg, { headers: { 'cache-control': 'max-age=300', 'x-synthetic-rendered-at': String(before - 299_500) } }));
        const response = await delayed.dispatchFetch(origin + '/synthetic.svg', {
          method, headers: { 'x-test-before': String(before), 'x-test-after': String(before + 1_000) },
        });
        assert.equal(response.status, 200);
        assert.equal(response.headers.get('x-synthetic-cache'), 'MISS', 'cache age must be checked after I/O');
        assert.equal(response.headers.get('cache-control'), 'public, max-age=59, must-revalidate');
        await response.text();
      }
    } finally { await delayed.dispose(); }
  });
});
