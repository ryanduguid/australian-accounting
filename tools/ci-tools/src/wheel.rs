// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! `ci-tools release-wheel ARCHIVE SHA256SUMS OUT_DIR` wraps a released archive's
//! executable in a PyPI wheel.
//!
//! ARCHIVE is a release's .tar.gz or .zip for one of the 6 platforms, of a project
//! that `projects` lists. It must have the digest that SHA256SUMS, the release's
//! attested list, gives it. The wheel holds the archive's executable byte for byte
//! as its one script, with its LICENSE and NOTICE: pip and uv copy a script that
//! does not start with #!python unchanged, so the installed command has the
//! released SHA-256 aus-accounting-mcp checks. Entries carry a fixed timestamp and
//! are compressed by the zlib bundled with libz-sys, so the same archive gives the
//! same wheel. METADATA is the same in all 6 wheels of a release.
//!
//! Exit codes: 0 with the wheel's path on stdout, 1 when the arguments, the
//! archive, its digest or the output directory cannot give a wheel.

use std::ffi::OsString;
use std::io::Write;
use std::path::{Component, Path, PathBuf};

use flate2::write::DeflateEncoder;
use flate2::{Compression, Crc};
use sha2::{Digest, Sha256};

mod projects;
mod read;

use projects::{PROJECTS, Project};

const USAGE: &str = "usage: ci-tools release-wheel ARCHIVE SHA256SUMS OUT_DIR";
/// Python's zipfile writes a ZIP64 record past this; this command refuses instead.
const ZIP64_LIMIT: u64 = (1 << 31) - 1;

struct Platform {
    archive: &'static str,
    tags: &'static str,
    suffix: &'static str,
}

// The Linux executables are static (musl), so they need no particular C library:
// each takes the oldest glibc tag its architecture has, and a musl tag. The macOS
// tags are the oldest versions the executables' load commands allow. PEP 425 asks
// for a compressed tag set in sorted order.
const PLATFORMS: [Platform; 6] = [
    Platform {
        archive: "x86_64-unknown-linux-musl.tar.gz",
        tags: "manylinux2010_x86_64.manylinux_2_12_x86_64.musllinux_1_1_x86_64",
        suffix: "",
    },
    Platform {
        archive: "aarch64-unknown-linux-musl.tar.gz",
        tags: "manylinux2014_aarch64.manylinux_2_17_aarch64.musllinux_1_1_aarch64",
        suffix: "",
    },
    Platform {
        archive: "x86_64-apple-darwin.tar.gz",
        tags: "macosx_10_12_x86_64",
        suffix: "",
    },
    Platform {
        archive: "aarch64-apple-darwin.tar.gz",
        tags: "macosx_11_0_arm64",
        suffix: "",
    },
    Platform {
        archive: "x86_64-pc-windows-msvc.zip",
        tags: "win_amd64",
        suffix: ".exe",
    },
    Platform {
        archive: "aarch64-pc-windows-msvc.zip",
        tags: "win_arm64",
        suffix: ".exe",
    },
];

/// Runs `release-wheel` with `args` (after the command name). Returns the
/// exit code.
pub fn run(args: &[OsString], out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let result = match args {
        [archive, sums, dir] => build(Path::new(archive), Path::new(sums), Path::new(dir)),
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
fn build(archive: &Path, sums: &Path, dir: &Path) -> Result<PathBuf, String> {
    let name = file_name(archive);
    let (project, version, platform) =
        release(&name).ok_or_else(|| format!("not a release platform archive: {name}"))?;
    let refuse = |path: &Path, why: String| format!("ci-tools: {}: {why}", path.display());
    let bytes = std::fs::read(archive).map_err(|why| refuse(archive, why.to_string()))?;
    let sums = std::fs::read_to_string(sums).map_err(|why| refuse(sums, why.to_string()))?;
    listed(&sums, &name, &bytes).map_err(|why| refuse(archive, why))?;
    let dist = project.name.replace('-', "_");
    let command = format!("{}{}", project.binary, platform.suffix);
    let script = format!("{dist}-{version}.data/scripts/{command}");
    let info = format!("{dist}-{version}.dist-info");
    let [executable, licence, notice] = read::members(
        &bytes,
        platform.suffix == ".exe",
        [&command, "LICENSE", "NOTICE"],
    )
    .map_err(|why| refuse(archive, why))?;
    let mut files = vec![
        (script, executable, 0o100_755),
        (
            format!("{info}/METADATA"),
            projects::metadata(project, version).into_bytes(),
            0o100_644,
        ),
        (format!("{info}/WHEEL"), wheel_file(platform), 0o100_644),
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
        .join(format!("{dist}-{version}-py3-none-{}.whl", platform.tags));
    std::fs::File::create_new(&wheel)
        .and_then(|mut file| file.write_all(&bytes))
        .map_err(|why| format!("ci-tools: {}: {why}", wheel.display()))?;
    Ok(wheel)
}

/// The wheel's WHEEL file, with a line for each of the platform's tags.
fn wheel_file(platform: &Platform) -> Vec<u8> {
    let mut text =
        "Wheel-Version: 1.0\nGenerator: ci-tools release-wheel\nRoot-Is-Purelib: false\n"
            .to_owned();
    for tag in platform.tags.split('.') {
        text += &format!("Tag: py3-none-{tag}\n");
    }
    text.into_bytes()
}

/// The last component of `path` as Python's `Path.name` gives it.
fn file_name(path: &Path) -> String {
    match path.components().next_back() {
        Some(Component::Normal(name)) => name.to_string_lossy().into_owned(),
        Some(Component::ParentDir) => "..".into(),
        _ => String::new(),
    }
}

/// Refuses `bytes` unless `sums` lists `name` once, with their SHA-256.
fn listed(sums: &str, name: &str, bytes: &[u8]) -> Result<(), String> {
    let mut digests = sums
        .lines()
        .filter_map(|line| line.split_once("  "))
        .filter(|(_, listed)| *listed == name)
        .map(|(digest, _)| digest);
    let (Some(digest), None) = (digests.next(), digests.next()) else {
        return Err("SHA256SUMS does not list this archive exactly once".into());
    };
    let actual: String = Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    (actual == digest)
        .then_some(())
        .ok_or_else(|| "the archive does not have the SHA-256 in SHA256SUMS".into())
}

/// The project, version and platform of a release archive's file name:
/// `<project>-<d>.<d>.<d>-<platform archive>`.
fn release(name: &str) -> Option<(&'static Project, &str, &'static Platform)> {
    let (project, rest) = PROJECTS.iter().find_map(|project| {
        let rest = name.strip_prefix(project.name)?.strip_prefix('-')?;
        Some((project, rest))
    })?;
    PLATFORMS.iter().find_map(|platform| {
        let version = rest.strip_suffix(platform.archive)?.strip_suffix('-')?;
        let parts: Vec<&str> = version.split('.').collect();
        let digits = |part: &&str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
        (parts.len() == 3 && parts.iter().all(digits)).then_some((project, version, platform))
    })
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
