// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Helpers shared by the integration tests. Each test file that needs them
//! declares `mod support;` and uses only some, hence `dead_code` is allowed.
#![allow(dead_code)]

pub mod loopback;
pub mod trials;
