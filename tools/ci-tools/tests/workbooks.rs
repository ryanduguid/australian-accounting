// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Workbook cached-value, structure and input-protection tests for the
//! ato-benchmark-compare, div7a-loan-review and payday-super-checker Excel
//! workbooks. Moved from tests/test_ato_workbook.py, tests/test_div7a_workbook.py
//! and tests/test_payday_workbook.py.

mod common;

#[path = "workbooks/xlsx.rs"]
mod xlsx;

#[path = "workbooks/ato.rs"]
mod ato;

#[path = "workbooks/div7a.rs"]
mod div7a;

#[path = "workbooks/payday.rs"]
mod payday;
