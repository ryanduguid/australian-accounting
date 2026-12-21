// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! The LodgeiT calculator adapter, ported from `lodgeitadapter` with its
//! output, exit codes, evidence bytes and wire bytes. The `py*` modules
//! reproduce the Python behaviour it relied on.
pub mod argparse;
pub mod argtheme;
pub mod cli;
pub mod client;
pub mod config;
pub mod contract;
pub mod core;
pub mod decimal;
pub mod dial;
pub mod errors;
pub mod evidence;
pub mod https;
#[expect(
    clippy::too_many_lines,
    reason = "shared Python compatibility module kept byte-identical across crates"
)]
pub mod py;
pub mod pycase;
pub mod pydatetime;
pub mod pyencode;
#[expect(
    clippy::too_many_lines,
    reason = "shared CPython JSON decoder copy kept byte-identical across crates"
)]
pub mod pyjson;
pub mod pyops;
pub mod pyos;
pub mod pypath;
pub mod pytext;
pub mod pyunicode;
pub mod pyurl;
pub mod pyvalue;
pub mod strptime;
pub mod termsize;
pub mod textwrap;
pub mod transport;
pub mod trials;
pub mod wire;

#[cfg(feature = "differential")]
pub mod vectors;
