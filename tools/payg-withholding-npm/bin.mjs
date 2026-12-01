#!/usr/bin/env node
// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

// npm runs a JavaScript entry point; the arguments, input and every decision go to the Rust build.
import { EOL } from 'node:os';
import { createInterface } from 'node:readline';
import { cli, mcpHandle, readsStdin } from './pkg/payg_withholding_npm.js';

// The command line reads at most 8 MiB and a byte, then refuses; stop there too
// rather than wait for the end of a longer input.
async function stdin() {
  const chunks = [];
  let size = 0;
  for await (const chunk of process.stdin) {
    chunks.push(chunk);
    size += chunk.length;
    if (size > 8 << 20) break;
  }
  return Buffer.concat(chunks);
}

async function runMcp() {
  const lines = createInterface({ input: process.stdin, crlfDelay: Infinity });
  for await (const line of lines) {
    if (!line.trim()) continue;
    const reply = mcpHandle(line);
    if (reply) process.stdout.write(`${reply}\n`);
  }
}

const args = process.argv.slice(2);
if (args.length === 1 && args[0] === 'mcp') {
  await runMcp();
} else {
  const { code, stdout, stderr } = JSON.parse(cli(args, readsStdin(args) ? await stdin() : new Uint8Array(), EOL));
  process.stdout.write(stdout);
  process.stderr.write(stderr);
  process.exitCode = code;
}
