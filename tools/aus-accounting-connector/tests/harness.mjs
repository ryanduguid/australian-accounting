// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

// The built Worker in local workerd through Miniflare, with the rate limiter
// wrangler.toml declares, every outbound request recorded and workerd's own
// log messages captured. Nothing here reaches the network.
import { readdir, readFile } from 'node:fs/promises';
import { fileURLToPath } from 'node:url';
import { convertV4MiniflareOptions, Miniflare } from 'miniflare';

export * from './protocol.mjs';
const root = new URL('../', import.meta.url);

// The ratelimits table of wrangler.toml, read from its exact lines.
export async function limiter() {
  const text = await readFile(new URL('wrangler.toml', root), 'utf8');
  const block = text.slice(text.indexOf('[[ratelimits]]'));
  const pairs = block.split(/\r?\n/).map(line => line.trim().split(' = ')).filter(pair => pair.length === 2);
  const lines = new Map(pairs);
  const value = key => JSON.parse(lines.get(key));
  return { name: value('name'), namespace_id: value('namespace_id'), simple: { limit: value('limit'), period: value('period') } };
}

export async function start({ bundle = 'build', limit = true, bindings = {}, usage = false } = {}) {
  const outbound = [];
  const output = [];
  const { name, namespace_id, simple } = await limiter();
  const build = new URL(`${bundle}/`, root);
  const module = (type, path) => ({ type, path: fileURLToPath(new URL(path, root)) });
  const modules = [module('ESModule', 'entry.mjs')];
  // worker-build leaves its modules unbundled, some in folders named by hash.
  const scripts = (await readdir(build, { recursive: true })).filter(name => name.endsWith('.js'));
  for (const file of ['worker/shim.mjs', ...scripts, 'index_bg.wasm']) {
    const item = module(file.endsWith('.wasm') ? 'CompiledWasm' : 'ESModule', 'build/' + file);
    if (bundle !== 'build') item.contents = await readFile(new URL(file, build));
    modules.push(item);
  }
  if (usage) modules.unshift(module('ESModule', 'tests/usage.mjs'));
  const mf = new Miniflare(convertV4MiniflareOptions({
    modulesRoot: fileURLToPath(root),
    modules,
    compatibilityDate: '2026-07-30',
    ratelimits: limit ? { [name]: { namespace_id, simple } } : {},
    bindings,
    outboundService: request => {
      outbound.push(request.url);
      return new Response('outbound requests are not allowed', { status: 599 });
    },
    handleStructuredLogs: log => output.push(log.message),
  }));
  const url = await mf.ready;
  return { mf, url, outbound, output };
}

let address = 0;
// A fresh caller address per request, so the suite stays under the limiter.
export function caller() {
  address += 1;
  return `192.0.2.${address % 250 + 1}`;
}

