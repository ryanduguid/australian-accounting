// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

#![cfg_attr(not(feature = "full"), allow(dead_code, unused_imports))]

pub mod api;
#[cfg(feature = "full")]
mod charity;
#[cfg(feature = "full")]
mod contract_register;
#[cfg(all(test, feature = "full"))]
mod dated_worksheets;
#[cfg(feature = "full")]
mod dates;
pub mod decimal;
#[cfg(feature = "full")]
mod dgr;
pub mod engine;
#[cfg(feature = "full")]
mod estimate;
#[cfg(feature = "full")]
mod fbt_return;
pub mod metadata;
mod pytext;
mod tables;
mod texts;
