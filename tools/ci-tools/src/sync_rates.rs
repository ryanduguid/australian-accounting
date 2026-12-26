// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! Check or synchronise rate datasets from `packages/au-tax-rates-data/data/`
//! into `packages/payday-super-checker/data/gic_rates.json`,
//! `packages/australian-tax-calculators/src/engine/ato_interest_penalties/rates.rs`,
//! and the MCP server's bundled rate copies.
//!
//! `apps/aus-accounting-mcp` builds as a standalone PyPI sdist from its own
//! subdirectory, so the bundled copies stay committed whilst this command keeps
//! them byte-identical without manual copying.

mod gic;
mod rates_rs;

use std::collections::BTreeMap;
use std::fmt::Display;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

const RATE_DATA_SRC: &str = "packages/au-tax-rates-data/data";
const RATE_DATA_DST: &str = "apps/aus-accounting-mcp/aus_accounting_mcp/rate_records";
pub(crate) const PAYDAY_GIC_SRC: &str = "packages/payday-super-checker/data/gic_rates.json";
const PAYDAY_GIC_DST: &str = "apps/aus-accounting-mcp/aus_accounting_mcp/payday_gic_rates.json";

const USAGE: &str = "usage: ci-tools sync-rates [--check | --write | --help]";

pub(crate) fn path_err(path: &Path, err: &dyn Display) -> String {
    format!("{}: {err}", path.display())
}

fn check_io(path: &Path, res: std::io::Result<()>) -> Result<(), String> {
    res.map_err(|err| path_err(path, &err))
}

fn entry_path(dir: &Path, entry: std::io::Result<fs::DirEntry>) -> Result<PathBuf, String> {
    entry
        .map(|item| item.path())
        .map_err(|err| path_err(dir, &err))
}

pub(crate) fn refuse_symlink(path: &Path) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => {
            Err(format!("refusing symlink at {}", path.display()))
        }
        Ok(_) => Ok(()),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(path_err(path, &err)),
    }
}

pub(crate) fn list_json_paths(dir: &Path) -> Result<Vec<PathBuf>, String> {
    refuse_symlink(dir)?;
    let entries = fs::read_dir(dir).map_err(|err| path_err(dir, &err))?;
    let mut paths = Vec::new();
    for entry in entries {
        let path = entry_path(dir, entry)?;
        refuse_symlink(&path)?;
        if path.extension().and_then(|e| e.to_str()) == Some("json") {
            paths.push(path);
        }
    }
    Ok(paths)
}

pub(crate) fn read_file_bytes(path: &Path) -> Result<Vec<u8>, String> {
    refuse_symlink(path)?;
    fs::read(path).map_err(|err| path_err(path, &err))
}

fn read_json_map(dir: &Path) -> Result<BTreeMap<String, Vec<u8>>, String> {
    let mut map = BTreeMap::new();
    for path in list_json_paths(dir)? {
        let name = path
            .file_name()
            .expect("json file has name")
            .to_string_lossy()
            .into_owned();
        map.insert(name, read_file_bytes(&path)?);
    }
    Ok(map)
}

/// Compare canonical rate datasets with the MCP bundled copies; returns drift lines.
pub fn check_sync(root: &Path) -> Result<Vec<String>, String> {
    let src_map = read_json_map(&root.join(RATE_DATA_SRC))?;
    let dst_map = read_json_map(&root.join(RATE_DATA_DST))?;
    let mut drift = Vec::new();
    for (name, bytes) in &src_map {
        match dst_map.get(name) {
            None => drift.push(format!("missing bundled rate record: {name}")),
            Some(other) if other != bytes => {
                drift.push(format!("bundled rate record differs: {name}"));
            }
            Some(_) => {}
        }
    }
    for name in dst_map.keys() {
        if !src_map.contains_key(name) {
            drift.push(format!("stale bundled rate record: {name}"));
        }
    }
    let gic_src = read_file_bytes(&root.join(PAYDAY_GIC_SRC))?;
    drift.extend(gic::check_targets(root, &src_map, &gic_src)?);
    let gic_dst = read_file_bytes(&root.join(PAYDAY_GIC_DST))?;
    if gic_src != gic_dst {
        drift.push("bundled payday_gic_rates.json differs from canonical gic_rates.json".into());
    }
    Ok(drift)
}

pub(crate) fn write_file_bytes(path: &Path, bytes: &[u8]) -> Result<(), String> {
    refuse_symlink(path)?;
    check_io(path, fs::write(path, bytes))
}

/// Copy canonical rate datasets to the MCP bundle and prune stale records.
/// Returns the number of files written or removed.
pub fn write_sync(root: &Path) -> Result<usize, String> {
    let dst_dir = root.join(RATE_DATA_DST);
    refuse_symlink(&dst_dir)?;
    check_io(&dst_dir, fs::create_dir_all(&dst_dir))?;
    let src_map = read_json_map(&root.join(RATE_DATA_SRC))?;
    let dst_map = read_json_map(&dst_dir)?;
    let mut changed = 0usize;
    for (name, bytes) in &src_map {
        if dst_map.get(name) != Some(bytes) {
            write_file_bytes(&dst_dir.join(name), bytes)?;
            changed += 1;
        }
    }
    for name in dst_map.keys() {
        if !src_map.contains_key(name) {
            let stale: PathBuf = dst_dir.join(name);
            refuse_symlink(&stale)?;
            check_io(&stale, fs::remove_file(&stale))?;
            changed += 1;
        }
    }
    let gic_src = match gic::write_targets(root, &src_map)? {
        Some(plan) => {
            changed += plan.changed;
            plan.payday_bytes
        }
        None => read_file_bytes(&root.join(PAYDAY_GIC_SRC))?,
    };
    let gic_dst_path = root.join(PAYDAY_GIC_DST);
    refuse_symlink(&gic_dst_path)?;
    let existing = match fs::read(&gic_dst_path) {
        Ok(bytes) => Some(bytes),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
        Err(err) => return Err(path_err(&gic_dst_path, &err)),
    };
    if existing.as_deref() != Some(gic_src.as_slice()) {
        write_file_bytes(&gic_dst_path, &gic_src)?;
        changed += 1;
    }
    Ok(changed)
}

enum SyncMode {
    Check,
    Write,
    Help,
}

/// CLI entrypoint for `ci-tools sync-rates [--check | --write | --help]`.
pub fn run(root: &Path, args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let mode = match args {
        [] => SyncMode::Check,
        [flag] if flag == "--check" => SyncMode::Check,
        [flag] if flag == "--write" => SyncMode::Write,
        [flag] if flag == "--help" || flag == "-h" => SyncMode::Help,
        _ => {
            let _ = writeln!(err, "{USAGE}");
            return 2;
        }
    };
    match mode {
        SyncMode::Help => {
            let _ = writeln!(out, "{USAGE}");
            0
        }
        SyncMode::Write => match write_sync(root) {
            Ok(changed) => {
                let _ = writeln!(out, "sync-rates: updated {changed} file(s)");
                0
            }
            Err(msg) => {
                let _ = writeln!(err, "sync-rates: {msg}");
                1
            }
        },
        SyncMode::Check => match check_sync(root) {
            Ok(drift) if drift.is_empty() => {
                let _ = writeln!(
                    out,
                    "sync-rates: bundled rate copies match canonical sources"
                );
                0
            }
            Ok(drift) => {
                for line in drift {
                    let _ = writeln!(err, "sync-rates: {line}");
                }
                1
            }
            Err(msg) => {
                let _ = writeln!(err, "sync-rates: {msg}");
                1
            }
        },
    }
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn symlink_and_invalid_path_guards_fail_closed() {
        assert!(refuse_symlink(Path::new("bad\0path")).is_err());
        assert!(check_io(Path::new("x.json"), Err(std::io::Error::other("io"))).is_err());
        assert!(entry_path(Path::new("d"), Err(std::io::Error::other("dir"))).is_err());
    }
}
