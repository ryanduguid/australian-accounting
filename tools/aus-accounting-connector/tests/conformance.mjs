// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

// Keep local, timing and post-deployment checks on the same fabricated cases.
import { createRequire } from 'node:module';

const require = createRequire(import.meta.url);
export const cases = [
  ...require('../../../apps/aus-accounting-mcp/conformance/cases.json').cases,
  ...require('../../../apps/aus-accounting-mcp/conformance/hosted-stateless.json').cases,
];
