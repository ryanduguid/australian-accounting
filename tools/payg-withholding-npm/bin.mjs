#!/usr/bin/env node
// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

// npm runs a JavaScript entry point; the arguments, input and every decision go to the Rust build.
import { EOL } from 'node:os';
import { cli, mcpHandle, readsStdin } from './pkg/payg_withholding_npm.js';

const MAX_BYTES = 8 << 20;
const UTF8 = new TextDecoder('utf-8', { fatal: true, ignoreBOM: true });
const TOO_LARGE = JSON.stringify({
  jsonrpc: '2.0',
  id: null,
  error: { code: -32600, message: 'JSON-RPC message exceeds 8 MiB' },
});
const INVALID_UTF8 = JSON.stringify({
  jsonrpc: '2.0',
  id: null,
  error: { code: -32700, message: 'Invalid UTF-8 in JSON-RPC message' },
});

function onStreamError(err) {
  process.stderr.write(`error: ${err.message}${EOL}`);
  process.exit(1);
}

process.stdin.on('error', onStreamError);
process.stdout.on('error', (err) => {
  if (err.code === 'EPIPE') {
    process.stdin.destroy();
    return;
  }
  onStreamError(err);
});

// The command line reads at most 8 MiB and a byte, then refuses; stop there too
// rather than wait for the end of a longer input.
function stdin() {
  return new Promise((resolve) => {
    const chunks = [];
    let size = 0;
    const finish = () => {
      process.stdin.off('data', onData);
      process.stdin.off('end', finish);
      resolve(Buffer.concat(chunks));
    };
    const onData = (chunk) => {
      chunks.push(chunk);
      size += chunk.length;
      if (size > MAX_BYTES) {
        process.stdin.destroy();
        finish();
      }
    };
    process.stdin.on('data', onData);
    process.stdin.on('end', finish);
  });
}

function startMcp() {
  let parts = [];
  let size = 0;
  let drop = false;
  const flush = () => {
    const buf = Buffer.concat(parts);
    const dropped = drop;
    parts = [];
    size = 0;
    drop = false;
    if (dropped) return;
    let line;
    try {
      line = UTF8.decode(buf);
    } catch {
      process.stdout.write(`${INVALID_UTF8}\n`);
      return;
    }
    if (line.trim()) {
      const reply = mcpHandle(line);
      if (reply) process.stdout.write(`${reply}\n`);
    }
  };
  process.stdin.on('data', (chunk) => {
    let start = 0;
    while (start < chunk.length) {
      const nl = chunk.indexOf(10, start);
      const end = nl === -1 ? chunk.length : nl;
      if (!drop) {
        const take = Math.min(end - start, MAX_BYTES - size);
        if (take > 0) parts.push(chunk.subarray(start, start + take));
        size += end - start;
        if (size > MAX_BYTES) {
          drop = true;
          parts = [];
          process.stdout.write(`${TOO_LARGE}\n`);
        }
      }
      if (nl !== -1) flush();
      start = end + 1;
    }
  });
  process.stdin.on('end', () => {
    if (size > 0) flush();
  });
}

const args = process.argv.slice(2);
if (args.length === 1 && args[0] === 'mcp') {
  startMcp();
} else {
  const { code, stdout, stderr } = JSON.parse(cli(args, readsStdin(args) ? await stdin() : new Uint8Array(), EOL));
  process.stdout.write(stdout);
  process.stderr.write(stderr);
  process.exitCode = code;
}
