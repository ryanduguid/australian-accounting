#!/usr/bin/env node
// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

// npm runs a JavaScript entry point; the arguments, input and every decision go to the Rust build.
'use strict';
const { readFileSync } = require('node:fs');
const { cli, readsStdin } = require('./pkg/australian_tax_calculators_wasm.js');

const args = process.argv.slice(2);
const { code, stdout, stderr } = JSON.parse(cli(args, readsStdin(args) ? readFileSync(0) : new Uint8Array()));
process.stdout.write(stdout);
process.stderr.write(stderr);
process.exitCode = code;
