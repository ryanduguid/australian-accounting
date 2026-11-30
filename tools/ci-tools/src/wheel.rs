// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! `ci-tools calculators-wheel ARCHIVE OUT_DIR` wraps a released
//! australian-tax-calculators archive's executable in a PyPI wheel.
//!
//! ARCHIVE is a release's x86_64 Linux .tar.gz or Windows .zip, already checked
//! against its attested SHA256SUMS. The wheel holds the archive's executable byte
//! for byte as its one script, with its LICENSE and NOTICE: pip and uv copy a
//! script that does not start with #!python unchanged, so the installed command
//! has the released SHA-256 aus-accounting-mcp checks. Entries carry a fixed
//! timestamp and are compressed by the zlib bundled with libz-sys, so the same
//! archive gives the same wheel, byte for byte the one the Python script this
//! replaces wrote with the same zlib.
//!
//! Exit codes: 0 with the wheel's path on stdout, 1 when the arguments, the
//! archive or the output directory cannot give a wheel.

use std::ffi::OsString;
use std::io::Write;
use std::path::{Component, Path, PathBuf};

use flate2::write::DeflateEncoder;
use flate2::{Compression, Crc};
use sha2::{Digest, Sha256};

mod read;

const NAME: &str = "australian-tax-calculators";
const DIST: &str = "australian_tax_calculators";
const REPOSITORY: &str = "https://github.com/ryanduguid/australian-accounting";
const USAGE: &str = "usage: ci-tools calculators-wheel ARCHIVE OUT_DIR";
/// Python's zipfile writes a ZIP64 record past this; this command refuses instead.
const ZIP64_LIMIT: u64 = (1 << 31) - 1;

struct Platform {
    archive: &'static str,
    tags: &'static str,
    suffix: &'static str,
    system: &'static str,
}

// The Linux executable is static (musl), so it needs no particular C library.
const PLATFORMS: [Platform; 2] = [
    Platform {
        archive: "x86_64-unknown-linux-musl.tar.gz",
        tags: "manylinux_2_12_x86_64.manylinux2010_x86_64.musllinux_1_1_x86_64",
        suffix: "",
        system: "POSIX :: Linux",
    },
    Platform {
        archive: "x86_64-pc-windows-msvc.zip",
        tags: "win_amd64",
        suffix: ".exe",
        system: "Microsoft :: Windows",
    },
];

/// Runs `calculators-wheel` with `args` (after the command name). Returns the
/// exit code.
pub fn run(args: &[OsString], out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let result = match args {
        [archive, dir] => build(Path::new(archive), Path::new(dir)),
        _ => Err(USAGE.into()),
    };
    // A closed stream has nowhere left to report to; the exit code still says it.
    match result {
        Ok(wheel) => {
            let _ = out
                .write_all(wheel.as_os_str().as_encoded_bytes())
                .and_then(|()| out.write_all(b"\n"));
            0
        }
        Err(why) => {
            let _ = writeln!(err, "{why}");
            1
        }
    }
}

/// Writes the wheel for `archive` into `dir` and returns its path.
fn build(archive: &Path, dir: &Path) -> Result<PathBuf, String> {
    let name = file_name(archive);
    let (version, platform) =
        release(&name).ok_or_else(|| format!("not a release platform archive: {name}"))?;
    let script = format!("{DIST}-{version}.data/scripts/{NAME}{}", platform.suffix);
    let info = format!("{DIST}-{version}.dist-info");
    let [executable, licence, notice] = read::members(
        archive,
        platform.suffix == ".exe",
        [&format!("{NAME}{}", platform.suffix), "LICENSE", "NOTICE"],
    )
    .map_err(|why| format!("ci-tools: {}: {why}", archive.display()))?;
    // The generator keeps the Python script's name, so a rebuilt release's
    // wheel is byte for byte the one already on PyPI.
    let mut wheel_file =
        "Wheel-Version: 1.0\nGenerator: calculators_wheel.py\nRoot-Is-Purelib: false\n".to_owned();
    for tag in platform.tags.split('.') {
        wheel_file += &format!("Tag: py3-none-{tag}\n");
    }
    let mut files = vec![
        (script, executable, 0o100_755),
        (
            format!("{info}/METADATA"),
            metadata(version, platform.system).into_bytes(),
            0o100_644,
        ),
        (format!("{info}/WHEEL"), wheel_file.into_bytes(), 0o100_644),
        (format!("{info}/licenses/LICENSE"), licence, 0o100_644),
        (format!("{info}/licenses/NOTICE"), notice, 0o100_644),
    ];
    let mut record = String::new();
    for (path, data, _) in &files {
        record += &format!("{path},sha256={},{}\n", digest(data), data.len());
    }
    record += &format!("{info}/RECORD,,\n");
    files.push((format!("{info}/RECORD"), record.into_bytes(), 0o100_644));
    let bytes = zip(&files)?;
    // Python's pathlib drops `.` components; the wheel goes where it would have.
    let wheel = dir
        .components()
        .filter(|part| *part != Component::CurDir)
        .collect::<PathBuf>()
        .join(format!("{DIST}-{version}-py3-none-{}.whl", platform.tags));
    std::fs::File::create_new(&wheel)
        .and_then(|mut file| file.write_all(&bytes))
        .map_err(|why| format!("ci-tools: {}: {why}", wheel.display()))?;
    Ok(wheel)
}

/// The last component of `path` as Python's `Path.name` gives it.
fn file_name(path: &Path) -> String {
    match path.components().next_back() {
        Some(Component::Normal(name)) => name.to_string_lossy().into_owned(),
        Some(Component::ParentDir) => "..".into(),
        _ => String::new(),
    }
}

/// The version and platform of a release archive's file name:
/// `australian-tax-calculators-<d>.<d>.<d>-<platform archive>`.
fn release(name: &str) -> Option<(&str, &'static Platform)> {
    let rest = name.strip_prefix(NAME)?.strip_prefix('-')?;
    PLATFORMS.iter().find_map(|platform| {
        let version = rest.strip_suffix(platform.archive)?.strip_suffix('-')?;
        let parts: Vec<&str> = version.split('.').collect();
        let digits = |part: &&str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
        (parts.len() == 3 && parts.iter().all(digits)).then_some((version, platform))
    })
}

fn metadata(version: &str, system: &str) -> String {
    let release = format!("{REPOSITORY}/releases/tag/{NAME}/v{version}");
    let source = format!("{REPOSITORY}/tree/main/packages/{NAME}");
    let os = system.rsplit(" :: ").next().unwrap_or(system);
    format!(
        "Metadata-Version: 2.4
Name: {NAME}
Version: {version}
Summary: Bounded Australian tax calculation worksheets with explicit scope and sources
Author: Ryan Duguid
License-Expression: AGPL-3.0-or-later
License-File: LICENSE
License-File: NOTICE
Classifier: Environment :: Console
Classifier: Intended Audience :: Financial and Insurance Industry
Classifier: Operating System :: {system}
Classifier: Programming Language :: Rust
Classifier: Topic :: Office/Business :: Financial :: Accounting
Project-URL: Homepage, https://duguid.com.au/tools/australian-tax-ai-agents/
Project-URL: Source, {source}
Project-URL: Release, {release}
Description-Content-Type: text/markdown

# Australian Tax Calculators

Bounded Australian tax calculation worksheets with explicit scope and sources, as
one standalone Rust executable. Each worksheet is a subcommand that reads one JSON
object on stdin and writes one JSON result on stdout, with its amounts, scope
exclusions, official source URLs and engine version. It makes no network calls and
writes no files.

```sh
uvx australian-tax-calculators --version
```

This wheel holds, unchanged, the x86_64 {os} executable attested in the GitHub
release [australian-tax-calculators/v{version}]({release}). Other platforms build it
from source; the [README]({source}) gives the worksheets, their inputs and the build.

Versions 0.2.0 and earlier were a Python package with an `austaxcalc` import API.
"
    )
}

/// The URL-safe, unpadded base64 SHA-256 a wheel's RECORD lists.
fn digest(data: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut text = String::new();
    for chunk in Sha256::digest(data).chunks(3) {
        let bits =
            chunk.iter().fold(0u32, |n, &b| n << 8 | u32::from(b)) << (8 * (3 - chunk.len()));
        for i in 0..=chunk.len() {
            text.push(char::from(ALPHABET[(bits >> (18 - 6 * i) & 63) as usize]));
        }
    }
    text
}

/// Refuses `size` where Python's zipfile would write a ZIP64 record for `what`
/// (it checks a member's size with 5% headroom, as compression can grow it).
fn fits(size: u64, headroom: bool, what: &str) -> Result<(), String> {
    let room = if headroom {
        size as f64 * 1.05
    } else {
        size as f64
    };
    (room <= ZIP64_LIMIT as f64)
        .then_some(())
        .ok_or_else(|| format!("ci-tools: {what} needs ZIP64"))
}

/// The archive Python's zipfile writes for `files` (path, data, Unix mode):
/// each member deflated at the default level, dated 1980-01-01 00:00, made on
/// Unix by version 2.0, with no extra field or comment.
fn zip(files: &[(String, Vec<u8>, u32)]) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    let mut directory = Vec::new();
    for (path, data, mode) in files {
        fits(data.len() as u64, true, path)?;
        let mut crc = Crc::new();
        crc.update(data);
        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
        let packed = encoder
            .write_all(data)
            .and_then(|()| encoder.finish())
            .expect("writes to memory");
        let mut common = vec![20, 0];
        for half in [0u16, 8, 0, 0x21] {
            common.extend(half.to_le_bytes());
        }
        for word in [crc.sum(), packed.len() as u32, data.len() as u32] {
            common.extend(word.to_le_bytes());
        }
        common.extend((path.len() as u16).to_le_bytes());
        common.extend(0u16.to_le_bytes());
        directory.extend(b"PK\x01\x02\x14\x03");
        directory.extend(&common);
        directory.extend([0; 6]);
        directory.extend((mode << 16).to_le_bytes());
        directory.extend((body.len() as u32).to_le_bytes());
        directory.extend(path.as_bytes());
        body.extend(b"PK\x03\x04");
        body.extend(&common);
        body.extend(path.as_bytes());
        body.extend(packed);
    }
    fits(body.len() as u64, false, "the wheel's central directory")?;
    let mut end = b"PK\x05\x06\0\0\0\0".to_vec();
    end.extend((files.len() as u16).to_le_bytes());
    end.extend((files.len() as u16).to_le_bytes());
    end.extend((directory.len() as u32).to_le_bytes());
    end.extend((body.len() as u32).to_le_bytes());
    end.extend(0u16.to_le_bytes());
    body.extend(directory);
    body.extend(end);
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_member_past_the_zip64_threshold_is_refused() {
        assert_eq!(fits(2_045_222_520, true, "x"), Ok(()));
        assert_eq!(
            fits(2_045_222_521, true, "x"),
            Err("ci-tools: x needs ZIP64".into())
        );
        assert_eq!(fits(ZIP64_LIMIT, false, "x"), Ok(()));
        assert!(fits(ZIP64_LIMIT + 1, false, "x").is_err());
    }
}
