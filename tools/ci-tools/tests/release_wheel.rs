// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! `ci-tools release-wheel`, with the cases of the Python script it replaced.

mod common;

use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::Command;

use ci_tools::wheel::run;
use flate2::read::DeflateDecoder;
use flate2::write::{DeflateEncoder, GzEncoder};
use flate2::{Compress, Compression, FlushCompress};
use sha2::{Digest, Sha256};
use tempfile::TempDir;

const LINUX: &str = "australian-tax-calculators-1.2.3-x86_64-unknown-linux-musl.tar.gz";
const WINDOWS: &str = "australian-tax-calculators-1.2.3-x86_64-pc-windows-msvc.zip";
const LINUX_WHEEL: &str = "australian_tax_calculators-1.2.3-py3-none-manylinux2010_x86_64.manylinux_2_12_x86_64.musllinux_1_1_x86_64.whl";
const WINDOWS_WHEEL: &str = "australian_tax_calculators-1.2.3-py3-none-win_amd64.whl";
/// SHA-256 of this command's wheels for archives holding `executable()`, `LICENCE`
/// and `NOTICE`, so that a change to any byte of a wheel is deliberate.
const LINUX_SHA256: &str = "6f0cc1fdc31a45e03726eb92b19b71c9766efe377fcf691513500e030deaf3c4";
const WINDOWS_SHA256: &str = "13e8587ac7598d5f6cd9c9de5a2e1709dc2b90506d0c1edf144ea39af885e58e";
/// The Linux wheel with only the first 3 bytes of `NOTICE`.
const SHORT_NOTICE_SHA256: &str =
    "1d27683db240b870589be16f3cbf615a376d794dac21ebc44a0e20fff19563a5";
const LICENCE: &[u8] = b"GNU AFFERO GENERAL PUBLIC LICENSE\nVersion 3\n";
const NOTICE: &[u8] = b"Copyright 2026 Ryan Duguid\n";

/// 300,000 bytes, part text and part noise, so deflate uses several blocks.
fn executable() -> Vec<u8> {
    let mut data = b"\x7fELF".repeat(1000);
    data.extend((0..200_000u64).map(|i| ((i * 2_654_435_761) >> 13) as u8));
    data.extend(b"worksheet ".repeat(9600));
    data
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

// ---------------------------------------------------------------- tar.gz

/// One ustar header and its padded data. `edit` changes the header before
/// its checksum is set.
fn tar_member(name: &str, kind: u8, data: &[u8], edit: impl Fn(&mut [u8])) -> Vec<u8> {
    let mut header = vec![0u8; 512];
    header[..name.len()].copy_from_slice(name.as_bytes());
    for (at, value) in [(100, 0o644), (108, 0), (116, 0), (136, 0)] {
        header[at..at + 8].copy_from_slice(format!("{value:07o}\0").as_bytes());
    }
    header[124..136].copy_from_slice(format!("{:011o}\0", data.len()).as_bytes());
    header[156] = kind;
    header[257..265].copy_from_slice(b"ustar\x0000");
    edit(&mut header);
    header[148..156].copy_from_slice(b"        ");
    let sum: u32 = header.iter().map(|&b| u32::from(b)).sum();
    header[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    header.extend(data);
    header.resize(header.len().div_ceil(512) * 512, 0);
    header
}

fn file(name: &str, data: &[u8]) -> Vec<u8> {
    tar_member(name, b'0', data, |_| {})
}

fn gzip(tar: &[u8]) -> Vec<u8> {
    let mut gz = GzEncoder::new(Vec::new(), Compression::default());
    gz.write_all(tar).unwrap();
    gz.finish().unwrap()
}

/// A release tar.gz: `members` then the 2 end blocks.
fn targz(members: &[Vec<u8>]) -> Vec<u8> {
    let mut tar = members.concat();
    tar.extend([0; 1024]);
    gzip(&tar)
}

fn release_tar() -> Vec<Vec<u8>> {
    vec![
        file("australian-tax-calculators", &executable()),
        file("LICENSE", LICENCE),
        file("NOTICE", NOTICE),
    ]
}

// ---------------------------------------------------------------- zip

struct Member {
    name: Vec<u8>,
    data: Vec<u8>,
    method: u16,
    flags: u16,
    crc: Option<u32>,
    local_name: Option<Vec<u8>>,
    extra: Vec<u8>,
    version: u8,
}

fn member(name: &str, data: &[u8]) -> Member {
    Member {
        name: name.into(),
        data: data.into(),
        method: 8,
        flags: 0,
        crc: None,
        local_name: None,
        extra: Vec::new(),
        version: 20,
    }
}

fn release_zip() -> Vec<Member> {
    vec![
        member("australian-tax-calculators.exe", &executable()),
        member("LICENSE", LICENCE),
        member("NOTICE", NOTICE),
    ]
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = flate2::Crc::new();
    crc.update(data);
    crc.sum()
}

/// The local headers and data, the central directory and its position.
fn zip_parts(members: &[Member]) -> (Vec<u8>, Vec<u8>) {
    let (mut body, mut directory) = (Vec::new(), Vec::new());
    for m in members {
        let packed = if m.method == 8 {
            let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
            encoder.write_all(&m.data).unwrap();
            encoder.finish().unwrap()
        } else {
            m.data.clone()
        };
        let mut common = vec![m.version, 0];
        common.extend(m.flags.to_le_bytes());
        common.extend(m.method.to_le_bytes());
        common.extend([0, 0, 0x21, 0]);
        common.extend(m.crc.unwrap_or_else(|| crc32(&m.data)).to_le_bytes());
        common.extend((packed.len() as u32).to_le_bytes());
        common.extend((m.data.len() as u32).to_le_bytes());
        let local = m.local_name.as_ref().unwrap_or(&m.name);
        directory.extend(b"PK\x01\x02\x14\x03");
        directory.extend(&common);
        directory.extend((m.name.len() as u16).to_le_bytes());
        directory.extend((m.extra.len() as u16).to_le_bytes());
        directory.extend([0; 6]);
        directory.extend(0o100_644u32.to_le_bytes());
        directory.extend((body.len() as u32).to_le_bytes());
        directory.extend(&m.name);
        directory.extend(&m.extra);
        body.extend(b"PK\x03\x04");
        body.extend(&common);
        body.extend((local.len() as u16).to_le_bytes());
        body.extend([0, 0]);
        body.extend(local);
        body.extend(packed);
    }
    (body, directory)
}

fn end_record(count: usize, directory: usize, offset: usize, comment: &[u8]) -> Vec<u8> {
    let mut end = b"PK\x05\x06\0\0\0\0".to_vec();
    end.extend((count as u16).to_le_bytes());
    end.extend((count as u16).to_le_bytes());
    end.extend((directory as u32).to_le_bytes());
    end.extend((offset as u32).to_le_bytes());
    end.extend((comment.len() as u16).to_le_bytes());
    end.extend(comment);
    end
}

fn zip(members: &[Member]) -> Vec<u8> {
    let (mut body, directory) = zip_parts(members);
    let end = end_record(members.len(), directory.len(), body.len(), b"");
    body.extend(directory);
    body.extend(end);
    body
}

// ---------------------------------------------------------------- running

struct Run {
    code: u8,
    out: String,
    err: String,
    dir: TempDir,
}

impl Run {
    fn wheel(&self, name: &str) -> PathBuf {
        self.dir.path().join("dist").join(name)
    }

    fn wrote_nothing(&self) -> bool {
        std::fs::read_dir(self.dir.path().join("dist"))
            .unwrap()
            .next()
            .is_none()
    }
}

/// Runs the command on `archive` saved as `name`, listed with its own digest.
fn wrap(name: &str, archive: &[u8]) -> Run {
    wrap_listed(name, archive, &format!("{}  {name}\n", sha256(archive)))
}

/// Runs the command on `archive` saved as `name` beside a SHA256SUMS holding
/// `sums`, with an empty `dist`.
fn wrap_listed(name: &str, archive: &[u8], sums: &str) -> Run {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("dist")).unwrap();
    std::fs::write(dir.path().join(name), archive).unwrap();
    std::fs::write(dir.path().join("SHA256SUMS"), sums).unwrap();
    let args = arguments(&dir, name, dir.path().join("dist"));
    run_with(&args, dir)
}

/// The command's arguments for the archive `name` in `dir`.
fn arguments(dir: &TempDir, name: &str, out: PathBuf) -> [OsString; 3] {
    [
        dir.path().join(name).into(),
        dir.path().join("SHA256SUMS").into(),
        out.into(),
    ]
}

/// Saves the Linux release archive and its SHA256SUMS in a new directory
/// with an empty `dist`.
fn linux_release() -> TempDir {
    let dir = tempfile::tempdir().unwrap();
    let archive = targz(&release_tar());
    std::fs::write(dir.path().join(LINUX), &archive).unwrap();
    let sums = format!("{}  {LINUX}\n", sha256(&archive));
    std::fs::write(dir.path().join("SHA256SUMS"), sums).unwrap();
    std::fs::create_dir(dir.path().join("dist")).unwrap();
    dir
}

fn run_with(args: &[OsString], dir: TempDir) -> Run {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = run(args, &mut out, &mut err);
    let text = |bytes| String::from_utf8(bytes).unwrap();
    Run {
        code,
        out: text(out),
        err: text(err),
        dir,
    }
}

fn refused(run: &Run, why: &str) {
    assert_eq!((run.code, run.out.as_str()), (1, ""), "{}", run.err);
    assert!(run.err.contains(why), "{:?} lacks {why:?}", run.err);
    assert!(run.wrote_nothing());
}

#[test]
fn writes_the_same_wheel_from_the_same_archive() {
    for (name, archive, wheel, digest) in [
        (LINUX, targz(&release_tar()), LINUX_WHEEL, LINUX_SHA256),
        (WINDOWS, zip(&release_zip()), WINDOWS_WHEEL, WINDOWS_SHA256),
    ] {
        let run = wrap(name, &archive);
        assert_eq!((run.code, run.err.as_str()), (0, ""));
        assert_eq!(run.out, format!("{}\n", run.wheel(wheel).display()));
        assert_eq!(
            sha256(&std::fs::read(run.wheel(wheel)).unwrap()),
            digest,
            "{name}"
        );
    }
}

/// Each file in a wheel this command wrote.
fn wheel_files(wheel: &[u8]) -> Vec<(String, Vec<u8>)> {
    let word = |at: usize| u32::from_le_bytes(wheel[at..at + 4].try_into().unwrap()) as usize;
    let (mut files, mut at) = (Vec::new(), 0);
    while wheel[at..].starts_with(b"PK\x03\x04") {
        let name = at + 30..at + 30 + (word(at + 26) & 0xffff);
        let packed = &wheel[name.end..name.end + word(at + 18)];
        let mut data = Vec::new();
        DeflateDecoder::new(packed).read_to_end(&mut data).unwrap();
        files.push((String::from_utf8(wheel[name.clone()].into()).unwrap(), data));
        at = name.end + packed.len();
    }
    files
}

/// Each project, its command and the last Python version of one PyPI retires.
const PROJECTS: [(&str, &str, Option<&str>); 9] = [
    (
        "australian-tax-calculators",
        "australian-tax-calculators",
        None,
    ),
    ("payday-super-checker", "payday-super-check", Some("0.2.3")),
    ("gst-review", "gst-review", Some("0.1.0")),
    ("the-exchequer-tally", "the-exchequer-tally", Some("0.2.0")),
    ("the-wip-tally", "wip-tally", Some("0.2.0")),
    ("lodgment-calendar", "lodgment-calendar", Some("0.2.0")),
    ("div7a-loan-review", "div7a-loan-review", Some("0.3.2")),
    (
        "ato-benchmark-compare",
        "ato-benchmark-compare",
        Some("0.2.2"),
    ),
    ("solomons-sword", "solomons-sword", Some("0.3.2")),
];
const TARGETS: [(&str, &str); 6] = [
    (
        "x86_64-unknown-linux-musl.tar.gz",
        "manylinux2010_x86_64.manylinux_2_12_x86_64.musllinux_1_1_x86_64",
    ),
    (
        "aarch64-unknown-linux-musl.tar.gz",
        "manylinux2014_aarch64.manylinux_2_17_aarch64.musllinux_1_1_aarch64",
    ),
    ("x86_64-apple-darwin.tar.gz", "macosx_10_12_x86_64"),
    ("aarch64-apple-darwin.tar.gz", "macosx_11_0_arm64"),
    ("x86_64-pc-windows-msvc.zip", "win_amd64"),
    ("aarch64-pc-windows-msvc.zip", "win_arm64"),
];

#[test]
fn wraps_each_projects_executable_for_each_target() {
    for (project, command, retired) in PROJECTS {
        let mut pages = Vec::new();
        for (target, tags) in TARGETS {
            let (suffix, archive) = if target.ends_with(".zip") {
                let mut members = release_zip();
                members[0].name = format!("{command}.exe").into();
                (".exe", zip(&members))
            } else {
                let mut members = release_tar();
                members[0] = file(command, &executable());
                ("", targz(&members))
            };
            let run = wrap(&format!("{project}-1.2.3-{target}"), &archive);
            assert_eq!((run.code, run.err.as_str()), (0, ""), "{project} {target}");
            let dist = project.replace('-', "_");
            let wheel = run.wheel(&format!("{dist}-1.2.3-py3-none-{tags}.whl"));
            let files = wheel_files(&std::fs::read(wheel).unwrap());
            let script = format!("{dist}-1.2.3.data/scripts/{command}{suffix}");
            assert_eq!(files[0], (script, executable()), "{project} {target}");
            assert_eq!(files[1].0, format!("{dist}-1.2.3.dist-info/METADATA"));
            assert!(tags.split('.').is_sorted(), "PEP 425: {tags}");
            for tag in tags.split('.') {
                let line = format!("Tag: py3-none-{tag}\n");
                assert!(String::from_utf8_lossy(&files[2].1).contains(&line));
            }
            pages.push(String::from_utf8(files[1].1.clone()).unwrap());
        }
        // PyPI shows the first uploaded wheel's page for the whole release.
        assert!(pages.iter().all(|page| page == &pages[0]), "{project}");
        page_says_what_it_installs(&pages[0], project, command, retired);
    }
}

fn page_says_what_it_installs(page: &str, project: &str, command: &str, retired: Option<&str>) {
    let manifest: toml::Table =
        toml::from_str(&common::read(&format!("packages/{project}/Cargo.toml"))).unwrap();
    let summary = manifest["package"]["description"].as_str().unwrap();
    for line in [
        format!("Name: {project}\nVersion: 1.2.3\nSummary: {summary}\n"),
        "contains the Rust program, not Python code".into(),
        format!("installs one command,\n`{command}`. Install it"),
        format!(
            "\npip install {project}==1.2.3\nuvx --from {project}==1.2.3 {command} --version\n"
        ),
        "wheels for Windows, macOS (10.12 or".into(),
        "Keep the `==1.2.3`: on any other platform, or\nwith a 32-bit Python".into(),
        format!("a plain `pip install {project}` can install an old\nPython version without"),
    ] {
        assert!(page.contains(&line), "{project} lacks {line:?}:\n{page}");
    }
    let last = format!("**This is the final PyPI release of `{project}`.** New versions are on");
    assert_eq!(page.contains(&last), retired.is_some(), "{project}");
    if let Some(python) = retired {
        for line in [
            format!("(https://crates.io/crates/{project})"),
            "(https://github.com/ryanduguid/australian-accounting/releases)".into(),
            "are gone".into(),
            format!("`{project}=={python}`"),
            format!("use `cargo install --locked {project}`"),
        ] {
            assert!(page.contains(&line), "{project} lacks {line:?}:\n{page}");
        }
    }
}

/// Every install command in `text` for `project` that pins none of `versions`,
/// except the plain one that the text warns about.
fn unpinned(text: &str, project: &str, versions: &[&str]) -> Vec<String> {
    let installers = r"\b(?:pip3? install|uvx|uv tool (?:install|run)|pipx (?:install|run))\b";
    let command = format!(r#"(a\s+plain\s+`)?{installers}[^`]*?\b{project}\b([^\s`'"]*)"#);
    regex::Regex::new(&command)
        .unwrap()
        .captures_iter(text)
        .filter(|found| found.get(1).is_none())
        .filter(|found| !versions.iter().any(|v| found[2] == format!("=={v}")))
        .map(|found| found[0].to_owned())
        .collect()
}

/// On a platform without a wheel, a plain `pip install` takes the old Python version.
#[test]
fn install_commands_pin_the_final_pypi_version() {
    let mut faults = Vec::new();
    for (project, command, retired) in PROJECTS {
        let Some(python) = retired else { continue };
        let read = |file: &str| common::read(&format!("packages/{project}/{file}"));
        let version = read("VERSION").trim().to_owned();
        let mut members = release_tar();
        members[0] = file(command, &executable());
        let (target, tags) = TARGETS[0];
        let run = wrap(&format!("{project}-{version}-{target}"), &targz(&members));
        let dist = project.replace('-', "_");
        let wheel = run.wheel(&format!("{dist}-{version}-py3-none-{tags}.whl"));
        let page = String::from_utf8(wheel_files(&std::fs::read(wheel).unwrap())[1].1.clone());
        let notes = read("RELEASE_NOTES.md");
        let newest = notes.split("\n# v").next().unwrap();
        // The README also has commands for the last Python version.
        for (place, text, versions) in [
            ("PyPI page", page.unwrap().as_str(), &[version.as_str()][..]),
            ("release note", newest, &[&version]),
            ("README", &read("README.md"), &[&version, python]),
        ] {
            let pinned = format!("pip install {project}=={version}");
            if !text.contains(&pinned) {
                faults.push(format!("{project} {place} lacks {pinned:?}"));
            }
            for found in unpinned(text, project, versions) {
                faults.push(format!("{project} {place}: {found:?}"));
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

#[test]
fn refuses_an_archive_without_its_listed_digest() {
    let archive = targz(&release_tar());
    let right = sha256(&archive);
    let wrong = sha256(b"another archive");
    let differs = "the archive does not have the SHA-256 in SHA256SUMS";
    let unlisted = "SHA256SUMS does not list this archive exactly once";
    for (sums, why) in [
        (format!("{wrong}  {LINUX}\n"), differs),
        (format!("{}  {LINUX}\n", &right[..63]), differs),
        (format!("{wrong}  {WINDOWS}\n"), unlisted),
        (format!("{right}  {LINUX}.sig\n"), unlisted),
        (format!("{right}  {LINUX}\n{wrong}  {LINUX}\n"), unlisted),
        (String::new(), unlisted),
    ] {
        refused(&wrap_listed(LINUX, &archive, &sums), why);
    }
    let others = format!("{wrong}  {WINDOWS}\n{right}  {LINUX}\n");
    assert_eq!(wrap_listed(LINUX, &archive, &others).code, 0);
}

#[test]
fn refuses_a_name_held_twice() {
    // Python took the last of the two.
    let mut tar = vec![file("LICENSE", b"an earlier licence")];
    tar.extend(release_tar());
    let mut zipped = vec![member("NOTICE", b"an earlier notice")];
    zipped.extend(release_zip());
    refused(
        &wrap(LINUX, &targz(&tar)),
        "more than one member named LICENSE",
    );
    refused(
        &wrap(WINDOWS, &zip(&zipped)),
        "more than one member named NOTICE",
    );
}

#[test]
fn refuses_an_unsafe_member_name() {
    // Python ignored these names, as no path is built from one.
    for name in ["/LICENSE", "../LICENSE", "docs/../../x", "docs/..", "..\\x"] {
        let mut tar = release_tar();
        tar.push(file(name, b""));
        refused(&wrap(LINUX, &targz(&tar)), "unsafe member name");
    }
    for name in ["/x", "\\x", "C:x", "../x", "a\\..\\x"] {
        let mut zipped = release_zip();
        zipped.push(member(name, b""));
        refused(&wrap(WINDOWS, &zip(&zipped)), "unsafe member name");
    }
}

#[test]
fn refuses_an_archive_that_expands_past_256_mib() {
    // 257 gzip members of 1 MiB each, which Python read whole.
    let bomb = gzip(&vec![0; 1 << 20]).repeat(257);
    refused(&wrap(LINUX, &bomb), "the tar is larger than 256 MiB");
    let (body, mut directory) = zip_parts(&release_zip());
    set(&mut directory, 0, 24, (256 << 20) + 1);
    refused(
        &wrap(WINDOWS, &with_directory(&body, &directory, 3)),
        "a member is larger than 256 MiB",
    );
    // As in Python, a whole deflate stream is read and then cut to the
    // member's declared size: a valid stream longer than declared is taken.
    let start = &executable()[..1000];
    let run = deflated(&sync_deflate(&executable()), start);
    assert_eq!(run.code, 0, "{}", run.err);
    // A fault after the declared size is still found (block type 3).
    let mut stream = sync_deflate(&executable());
    stream.push(0x07);
    refused(
        &deflated(&stream, start),
        "Error -3 while decompressing data",
    );
    // A small declared size does not let a stream expand past the limit.
    let mut stream = sync_deflate(&vec![0; 1 << 20]).repeat(257);
    stream.extend([0x03, 0x00]);
    refused(
        &deflated(&stream, &[0; 1000]),
        "a member is larger than 256 MiB",
    );
}

/// `data` as raw deflate ending in a sync flush: no final block, so copies
/// can be joined.
fn sync_deflate(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() + 4096);
    let mut compress = Compress::new(Compression::default(), false);
    compress
        .compress_vec(data, &mut out, FlushCompress::Sync)
        .unwrap();
    assert_eq!(compress.total_in(), data.len() as u64);
    out
}

/// A Windows archive whose executable is the raw deflate `stream`, declared
/// as `start`'s size with `start`'s CRC.
fn deflated(stream: &[u8], start: &[u8]) -> Run {
    let mut members = release_zip();
    members[0].data = stream.to_vec();
    members[0].method = 0;
    let (mut body, mut directory) = zip_parts(&members);
    body[8] = 8;
    set(&mut directory, 0, 10, 8);
    set(&mut directory, 0, 16, crc32(start));
    set(&mut directory, 0, 24, start.len() as u32);
    wrap(WINDOWS, &with_directory(&body, &directory, 3))
}

#[test]
fn reads_the_header_forms_python_read() {
    let base256 = |h: &mut [u8]| {
        h[124..136].fill(0);
        h[124] = 0o200;
        h[135] = 3;
    };
    let tar = vec![
        tar_member("docs", b'5', b"", |_| {}),
        tar_member("bin/tool", b'Z', b"an unknown type is a file", |_| {}),
        // A link's size is not data: the next header follows at once.
        tar_member("lib", b'2', b"", |h| {
            h[124..136].copy_from_slice(b" 1777      \0")
        }),
        tar_member("australian-tax-calculators", b'7', &executable(), |h| {
            h[100..108].copy_from_slice(b" 644   \0");
        }),
        tar_member("LICENSE", 0, LICENCE, |_| {}),
        // A ustar prefix makes this docs/LICENSE.
        tar_member("LICENSE", b'0', b"not this one", |h| {
            h[345..349].copy_from_slice(b"docs")
        }),
        tar_member("NOTICE", b'0', &NOTICE[..3], base256),
    ];
    let run = wrap(LINUX, &targz(&tar));
    assert_eq!(run.code, 0, "{}", run.err);
    let digest = sha256(&std::fs::read(run.wheel(LINUX_WHEEL)).unwrap());
    assert_eq!(digest, SHORT_NOTICE_SHA256);
}

#[test]
fn needs_an_archive_and_an_output_directory() {
    for count in [0, 1, 2, 4] {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("dist")).unwrap();
        let args = vec![OsString::from(LINUX); count];
        let run = run_with(&args, dir);
        assert_eq!(
            run.err,
            "usage: ci-tools release-wheel ARCHIVE SHA256SUMS OUT_DIR\n"
        );
        refused(&run, "usage");
    }
}

#[test]
fn refuses_a_name_that_is_not_a_release_archive() {
    for name in [
        "australian-tax-calculators-1.2.3-riscv64gc-unknown-linux-musl.tar.gz",
        "payday-super-checker-1.2.3-x86_64-unknown-linux-gnu.tar.gz",
        "payday-super-checker-1.2.3-aarch64-apple-darwin.zip",
        "payday-super-check-1.2.3-aarch64-apple-darwin.tar.gz",
        "payday-super-checker-1.2.3.tar.gz",
        "australian-tax-calculators-1.2-x86_64-pc-windows-msvc.zip",
        "australian-tax-calculators-1.2.3.4-x86_64-pc-windows-msvc.zip",
        "australian-tax-calculators-1..3-x86_64-pc-windows-msvc.zip",
        "australian-tax-calculators-v1.2.3-x86_64-pc-windows-msvc.zip",
        "australian-tax-calculators-1.2.\u{663}-x86_64-pc-windows-msvc.zip",
        "australian-tax-calculators-1.2.3-x86_64-pc-windows-msvc.zip.sig",
        "australian-tax-calculators1.2.3-x86_64-pc-windows-msvc.zip",
        "australian-tax-calculators-1.2.3x86_64-pc-windows-msvc.zip",
        "tax-calculators-1.2.3-x86_64-pc-windows-msvc.zip",
    ] {
        let run = wrap(name, b"");
        assert_eq!(run.err, format!("not a release platform archive: {name}\n"));
        refused(&run, name);
    }
    for (path, name) in [(".", ""), ("..", ".."), ("dist/..", ".."), ("/", "")] {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("dist")).unwrap();
        let dist = dir.path().join("dist").into();
        let run = run_with(&[path.into(), "SHA256SUMS".into(), dist], dir);
        refused(&run, &format!("not a release platform archive: {name}\n"));
    }
}

#[test]
fn refuses_an_archive_it_cannot_read() {
    for (missing, held) in [(LINUX, "SHA256SUMS"), ("SHA256SUMS", LINUX)] {
        let dir = linux_release();
        std::fs::remove_file(dir.path().join(missing)).unwrap();
        assert!(dir.path().join(held).exists());
        let args = arguments(&dir, LINUX, dir.path().join("dist"));
        refused(&run_with(&args, dir), missing);
    }
    refused(&wrap(LINUX, b"not gzip"), "not a gzip file");
    refused(&wrap(LINUX, &gzip(b"")), "empty or truncated tar header");
    refused(
        &wrap(LINUX, &gzip(&[1; 100])),
        "empty or truncated tar header",
    );
    let mut corrupt = targz(&release_tar());
    let at = corrupt.len() - 8;
    corrupt[at] ^= 1;
    refused(&wrap(LINUX, &corrupt), "not a gzip file");
    for archive in [b"".to_vec(), b"PK\x03\x04 not a zip".to_vec()] {
        refused(&wrap(WINDOWS, &archive), "File is not a zip file");
    }
}

#[test]
fn refuses_an_archive_without_each_member() {
    for missing in 0..3 {
        let mut tar = release_tar();
        tar.remove(missing);
        let mut zipped = release_zip();
        let name = String::from_utf8(zipped.remove(missing).name).unwrap();
        refused(
            &wrap(WINDOWS, &zip(&zipped)),
            &format!("no member named {name}"),
        );
        let name = name.trim_end_matches(".exe");
        refused(
            &wrap(LINUX, &targz(&tar)),
            &format!("no member named {name}"),
        );
    }
}

#[test]
fn refuses_an_output_directory_it_cannot_write() {
    let dir = linux_release();
    let args = arguments(&dir, LINUX, dir.path().join("missing"));
    refused(&run_with(&args, dir), "missing");
    // An existing wheel is left as it was.
    let dir = linux_release();
    std::fs::write(dir.path().join("dist").join(LINUX_WHEEL), "kept").unwrap();
    let args = arguments(&dir, LINUX, dir.path().join("dist"));
    let run = run_with(&args, dir);
    assert_eq!((run.code, run.out.as_str()), (1, ""));
    assert!(run.err.contains(LINUX_WHEEL), "{}", run.err);
    assert_eq!(std::fs::read(run.wheel(LINUX_WHEEL)).unwrap(), b"kept");
}

#[test]
fn writes_into_the_directory_python_normalised() {
    let dir = linux_release();
    let out = dir.path().join(".").join("dist").join(".");
    let args = arguments(&dir, LINUX, out);
    let run = run_with(&args, dir);
    assert_eq!(run.out, format!("{}\n", run.wheel(LINUX_WHEEL).display()));
}

/// Two differences of no consequence to the release job: a leading `//` is
/// printed as `/` (Python kept it), and a name that is not UTF-8 is shown with
/// U+FFFD (Python showed surrogate escapes).
#[cfg(unix)]
#[test]
fn prints_paths_as_rust_spells_them() {
    use std::os::unix::ffi::OsStringExt;
    let dir = linux_release();
    let out = format!("/{}", dir.path().join("dist").display());
    let args = arguments(&dir, LINUX, out.into());
    let run = run_with(&args, dir);
    assert_eq!(run.out, format!("{}\n", run.wheel(LINUX_WHEEL).display()));
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("dist")).unwrap();
    let name = OsString::from_vec(b"archive-\xff.zip".to_vec());
    let dist = dir.path().join("dist").into();
    let run = run_with(&[name, "SHA256SUMS".into(), dist], dir);
    refused(
        &run,
        "not a release platform archive: archive-\u{fffd}.zip\n",
    );
}

#[test]
fn refuses_a_tar_member_it_cannot_take() {
    let release = release_tar();
    let with = |member: Vec<u8>| {
        let mut tar = release.clone();
        tar[1] = member;
        targz(&tar)
    };
    for (kind, why) in [
        (b'1', "LICENSE is a link"),
        (b'2', "LICENSE is a link"),
        (b'5', "LICENSE holds no data"),
        (b'3', "LICENSE holds no data"),
    ] {
        refused(
            &wrap(LINUX, &with(tar_member("LICENSE", kind, b"", |_| {}))),
            why,
        );
    }
    // Old tar marks a directory by a trailing slash on a regular file.
    refused(
        &wrap(LINUX, &with(tar_member("LICENSE//", 0, b"", |_| {}))),
        "LICENSE holds no data",
    );
    for kind in *b"LKSxXg" {
        refused(
            &wrap(LINUX, &with(tar_member("x", kind, b"", |_| {}))),
            "unsupported tar header type",
        );
    }
    // The last member's data or padding cut short, inside a whole gzip
    // stream, whether the member is wanted or not.
    // A header, 2,000 bytes of data and 48 of padding.
    let notice = file("NOTICE", &[b'n'; 2000]);
    let readme = file("README.md", &[b'r'; 2000]);
    for tar in [
        [&release[..2].concat()[..], &notice[..1024]].concat(),
        [&release.concat()[..], &readme[..1024]].concat(),
        [&release.concat()[..], &readme[..2520]].concat(),
    ] {
        refused(&wrap(LINUX, &gzip(&tar)), "unexpected end of data");
    }
}

#[test]
fn refuses_a_bad_first_header_and_ends_at_a_later_one() {
    // Each edit goes in before the checksum is set, except the first.
    let cases: [(&str, usize, &[u8]); 4] = [
        ("bad tar header checksum", 0, b"a"),
        ("invalid tar header number", 100, b"0o644\0\0\0"),
        ("invalid tar header number", 108, b"\xff\0\0\0\0\0\0\0"),
        ("invalid tar header number", 136, b"\xc3\xa9\0"),
    ];
    for (why, at, bytes) in cases {
        let edit = |h: &mut [u8]| h[at..at + bytes.len()].copy_from_slice(bytes);
        let mut header = tar_member("LICENSE", b'0', b"", |h| {
            if at > 0 {
                edit(h);
            }
        });
        if at == 0 {
            edit(&mut header);
        }
        let mut first = vec![header.clone()];
        first.extend(release_tar());
        refused(&wrap(LINUX, &targz(&first)), why);
        // After a good member the same header ends the archive, so NOTICE is missing.
        let mut later = release_tar();
        later.insert(2, header);
        refused(&wrap(LINUX, &targz(&later)), "no member named NOTICE");
    }
    let mut huge = tar_member("x", b'0', b"", |h| {
        h[124..136].fill(0);
        h[124] = 0o200;
        h[125] = 1;
    });
    huge.extend(release_tar().concat());
    refused(&wrap(LINUX, &targz(&[huge])), "invalid tar header number");
    // Python takes the signed sum of the header bytes as well as the unsigned.
    let mut signed = tar_member("LICENSE", b'0', LICENCE, |h| h[265] = 0xff);
    signed[148..156].copy_from_slice(b"        ");
    let sum: i64 = signed[..512].iter().map(|&b| i64::from(b as i8)).sum();
    signed[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    let mut tar = release_tar();
    tar[1] = signed;
    assert_eq!(wrap(LINUX, &targz(&tar)).code, 0);
}

#[test]
fn reads_a_zip_python_read() {
    let mut stored = release_zip();
    stored[0].method = 0;
    stored[1].flags = 0x800;
    stored[2].name = b"NOTICE\0ignored".to_vec();
    let (mut body, directory) = zip_parts(&stored);
    // Bytes before the archive and a comment after it, as a self-extractor has.
    let mut archive = b"MZ stub".to_vec();
    let end = end_record(3, directory.len(), body.len(), b"a comment");
    archive.append(&mut body);
    archive.extend(directory);
    archive.extend(end);
    let run = wrap(WINDOWS, &archive);
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(
        sha256(&std::fs::read(run.wheel(WINDOWS_WHEEL)).unwrap()),
        WINDOWS_SHA256
    );
}

#[test]
fn refuses_a_zip_directory_it_cannot_read() {
    let (body, directory) = zip_parts(&release_zip());
    let archive = |directory: &[u8], size: usize, offset: usize, before: &[u8]| {
        let mut bytes = body.clone();
        bytes.extend(directory);
        bytes.extend(before);
        bytes.extend(end_record(3, size, offset, b""));
        bytes
    };
    let mut locator = b"PK\x06\x07".to_vec();
    locator.resize(20, 0);
    refused(
        &wrap(
            WINDOWS,
            &archive(&directory, directory.len(), body.len(), &locator),
        ),
        "ZIP64",
    );
    refused(
        &wrap(
            WINDOWS,
            &archive(&directory, body.len() + directory.len() + 1, 0, b""),
        ),
        "Bad offset for central directory",
    );
    refused(
        &wrap(WINDOWS, &archive(&directory[..40], 40, body.len(), b"")),
        "Truncated central directory",
    );
    let mut bad = directory.clone();
    bad[0] = b'X';
    refused(
        &wrap(WINDOWS, &archive(&bad, bad.len(), body.len(), b"")),
        "Bad magic number for central directory",
    );
    let mut with_extra = release_zip();
    with_extra[1].extra = b"UT\x01\x00\x01".to_vec();
    refused(&wrap(WINDOWS, &zip(&with_extra)), "extra field");
    let mut newer = release_zip();
    newer[2].version = 64;
    refused(&wrap(WINDOWS, &zip(&newer)), "zip version");
    let mut latin = release_zip();
    latin.push(member("caf\u{e9}", b""));
    latin[3].name = b"caf\xe9".to_vec();
    latin[3].flags = 0x800;
    refused(&wrap(WINDOWS, &zip(&latin)), "not UTF-8");
}

#[test]
fn refuses_a_zip_member_it_cannot_take() {
    let edited = |edit: &dyn Fn(&mut Member)| {
        let mut members = release_zip();
        edit(&mut members[1]);
        zip(&members)
    };
    for (why, archive) in [
        (
            "differ",
            edited(&|m| m.local_name = Some(b"LICENCE".to_vec())),
        ),
        (
            "not UTF-8",
            edited(&|m| {
                m.local_name = Some(b"LICENS\xe9".to_vec());
                m.flags = 0x800;
                m.name = b"LICENSE".to_vec();
            }),
        ),
        ("encrypted or patched", edited(&|m| m.flags = 1)),
        ("encrypted or patched", edited(&|m| m.flags = 0x20)),
        ("encrypted or patched", edited(&|m| m.flags = 0x40)),
        (
            "compression method 12 is not read",
            edited(&|m| m.method = 12),
        ),
        ("Bad CRC-32 for file LICENSE", edited(&|m| m.crc = Some(1))),
    ] {
        refused(&wrap(WINDOWS, &archive), why);
    }
    // A name that matches as UTF-8 in the directory but not as code page 437
    // in the local header.
    let mut members = release_zip();
    members[1].name = b"LICENSE\0\xc3\xa9".to_vec();
    members[1].flags = 0x800;
    let mut archive = zip(&members);
    let local = archive
        .windows(9)
        .position(|w| w == b"LICENSE\0\xc3")
        .unwrap();
    archive[local - 30 + 7] = 0;
    refused(&wrap(WINDOWS, &archive), "differ");
    // Different bytes that decode to the same text (code page 437 0x82 and
    // UTF-8 C3 A9 are both e acute): Python took the member, this refuses it.
    let mut members = release_zip();
    members[1].name = b"LICENSE\0\x82".to_vec();
    members[1].local_name = Some(b"LICENSE\0\xc3\xa9".to_vec());
    let mut archive = zip(&members);
    let local = archive
        .windows(9)
        .position(|w| w == b"LICENSE\0\xc3")
        .unwrap();
    archive[local - 30 + 7] = 0x08; // The local header's UTF-8 flag.
    refused(&wrap(WINDOWS, &archive), "differ");
}

/// Where the 4-byte field at `at` in central directory record `member` is.
fn field(directory: &[u8], member: usize, at: usize) -> std::ops::Range<usize> {
    let mut start = 0;
    for _ in 0..member {
        start += 46 + u16::from_le_bytes([directory[start + 28], directory[start + 29]]) as usize;
    }
    start + at..start + at + 4
}

fn set(directory: &mut [u8], member: usize, at: usize, value: u32) {
    let range = field(directory, member, at);
    directory[range].copy_from_slice(&value.to_le_bytes());
}

fn with_directory(body: &[u8], directory: &[u8], count: usize) -> Vec<u8> {
    let mut bytes = body.to_vec();
    bytes.extend(directory);
    bytes.extend(end_record(count, directory.len(), body.len(), b""));
    bytes
}

#[test]
#[expect(
    clippy::too_many_lines,
    reason = "table-driven malformed wheel archive test"
)]
fn refuses_zip_data_it_cannot_read() {
    let (body, directory) = zip_parts(&release_zip());
    let edited = |member: usize, at: usize, value: usize| {
        let mut directory = directory.clone();
        set(&mut directory, member, at, value as u32);
        with_directory(&body, &directory, 3)
    };
    let end = body.len() + directory.len() + 22;
    refused(
        &wrap(WINDOWS, &edited(1, 42, end - 5)),
        "Truncated file header",
    );
    let notice = u32::from_le_bytes(directory[field(&directory, 2, 42)].try_into().unwrap());
    let inside = notice as usize + 10;
    refused(
        &wrap(WINDOWS, &edited(1, 42, inside)),
        "Bad magic number for file header",
    );
    refused(
        &wrap(WINDOWS, &edited(1, 20, 100_000)),
        "Overlapped entries",
    );
    // A second record, with another name, for the wanted member's header,
    // after it and before it: Python took the member in both orders.
    let mut twin = directory[..46 + 30].to_vec();
    twin[46..].fill(b'x');
    for twice in [
        [&directory[..], &twin[..]].concat(),
        [&twin[..], &directory[..]].concat(),
    ] {
        refused(
            &wrap(WINDOWS, &with_directory(&body, &twice, 4)),
            "two directory records share one member header",
        );
    }
    // Bytes missing before the archive put the first member before the file.
    let mut bytes = body[10..].to_vec();
    bytes.extend(&directory);
    bytes.extend(end_record(3, directory.len(), body.len(), b""));
    refused(&wrap(WINDOWS, &bytes), "negative member offset");
    // A stored member said to run past the end of the file; a record for an
    // entry far beyond leaves it room.
    let mut members = release_zip();
    members[2].method = 0;
    members.push(member("zzz", b""));
    let (body, mut directory) = zip_parts(&members);
    set(&mut directory, 3, 42, u32::MAX - 1);
    for at in [20, 24] {
        set(&mut directory, 2, at, 100_000);
    }
    refused(
        &wrap(WINDOWS, &with_directory(&body, &directory, 4)),
        "unexpected end of data",
    );
    let mut bytes = zip(&release_zip());
    let at = bytes.windows(7).position(|w| w == b"LICENSE").unwrap() + 7;
    bytes[at..at + 2].copy_from_slice(&[0xff, 0xff]);
    refused(&wrap(WINDOWS, &bytes), "Error -3 while decompressing data");
    // A deflate stream cut short gives part of the data, which fails its CRC.
    let (body, mut directory) = zip_parts(&release_zip());
    let packed = u32::from_le_bytes(directory[field(&directory, 1, 20)].try_into().unwrap());
    set(&mut directory, 1, 20, packed - 3);
    let cut = with_directory(&body, &directory, 3);
    refused(&wrap(WINDOWS, &cut), "Bad CRC-32 for file LICENSE");
}

#[test]
fn refuses_an_empty_member_whose_data_is_missing() {
    // NOTICE's local header ends the file, inside the end record's comment;
    // its record says 1 byte of data holds 0 bytes.
    let mut members = release_zip();
    members.push(member("zzz", b""));
    let (body, mut directory) = zip_parts(&members);
    let mut local = b"PK\x03\x04\x14\0\0\0\0\0\0\0\x21\0".to_vec();
    local.extend([0; 12]);
    local.extend(b"\x06\0\0\0NOTICE");
    let comment = body.len() + directory.len() + 22;
    for (at, value) in [(42, comment as u32), (20, 1), (24, 0)] {
        set(&mut directory, 2, at, value);
    }
    set(&mut directory, 3, 42, u32::MAX - 1);
    let mut bytes = body.clone();
    bytes.extend(&directory);
    bytes.extend(end_record(4, directory.len(), body.len(), &local));
    refused(&wrap(WINDOWS, &bytes), "unexpected end of data");
}

#[test]
fn the_command_runs_from_its_name() {
    let dir = linux_release();
    let out = Command::new(env!("CARGO_BIN_EXE_ci-tools"))
        .arg("release-wheel")
        .args(arguments(&dir, LINUX, dir.path().into()))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let wheel = dir.path().join(LINUX_WHEEL);
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        format!("{}\n", wheel.display())
    );
}
