// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! `.github/ci/audit_locks.sh`: each dependency-audit job runs it, and a lock
//! passes only when OSV-Scanner finds nothing or unmaintained crates alone.

mod common;

use common::workflow;

const CARGO: &str =
    "        run: bash \"$GITHUB_WORKSPACE/.github/ci/audit_locks.sh\" Cargo.lock\n";

#[test]
fn every_dependency_audit_job_runs_the_release_scanner() {
    for (name, call) in [
        (
            "ci.yml",
            "        working-directory: apps/aus-accounting-mcp\n        run: bash ../../.github/ci/audit_locks.sh .\n",
        ),
        (
            "ci-package.yml",
            "        run: bash ../../.github/ci/audit_locks.sh .\n",
        ),
        ("ci-rust.yml", CARGO),
        ("aus-accounting-connector.yml", CARGO),
        ("calculators-npm.yml", CARGO),
    ] {
        let text = workflow(name);
        let (_, job) = text.split_once("\n  dependency-audit:\n").expect(name);
        let end = job.find("\n\n  ").unwrap_or(job.len());
        assert!(format!("{}\n", &job[..end]).contains(call), "{name}");
        assert!(!text.contains("pip-audit"), "{name}");
    }
    // ci.yml runs on every push; these 2 name the paths that start them.
    for name in ["aus-accounting-connector.yml", "calculators-npm.yml"] {
        let paths = "      - .github/ci/audit_locks.sh\n";
        assert!(workflow(name).contains(paths), "{name}");
    }
}

/// The script's exit status on a Cargo.lock when the scanner prints `found`
/// and exits with each of `codes` in turn.
#[cfg(unix)]
fn audit(found: &str, codes: &[i32]) -> bool {
    use std::os::unix::fs::PermissionsExt;

    let work = tempfile::tempdir().unwrap();
    common::write(work.path(), "found.json", found);
    let codes: Vec<String> = codes.iter().map(ToString::to_string).collect();
    common::write(work.path(), "codes", &(codes.join("\n") + "\n"));
    let scanner = work.path().join("osv-scanner");
    let stub =
        "#!/bin/sh\ncat found.json\nread -r code < codes\nsed -i.old 1d codes\nexit \"$code\"\n";
    std::fs::write(&scanner, stub).unwrap();
    std::fs::set_permissions(&scanner, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::process::Command::new("bash")
        .arg(common::repo().join(".github/ci/audit_locks.sh"))
        .arg("Cargo.lock")
        .current_dir(work.path())
        .env("OSV_SCANNER_BIN", &scanner)
        .status()
        .unwrap()
        .success()
}

#[cfg(unix)]
#[test]
fn only_an_unmaintained_crate_passes_with_a_finding() {
    let report = |kinds: &[&str]| {
        let found: Vec<String> = kinds
            .iter()
            .map(|kind| {
                format!(
                    r#"{{"id":"X-1","summary":"s","affected":[{{"database_specific":{{"informational":{kind}}}}}]}}"#
                )
            })
            .collect();
        format!(
            r#"{{"results":[{{"packages":[{{"package":{{"name":"demo","version":"1.0.0"}},"vulnerabilities":[{}]}}]}}]}}"#,
            found.join(",")
        )
    };
    let (unmaintained, unsound, flaw) = (r#""unmaintained""#, r#""unsound""#, "null");
    assert!(audit(&report(&[]), &[0]));
    assert!(audit(&report(&[unmaintained]), &[1]));
    assert!(!audit(&report(&[flaw]), &[1]));
    assert!(!audit(&report(&[unsound]), &[1]));
    assert!(!audit(&report(&[unmaintained, flaw]), &[1]));
    // A finding the report does not show, no package and an unreadable report.
    assert!(!audit(&report(&[]), &[1]));
    assert!(!audit(&report(&[]), &[128]));
    assert!(!audit("", &[1]));
    // Any other exit may pass, so the scan runs again, 3 times at most.
    assert!(audit(&report(&[]), &[127, 0]));
    assert!(!audit(&report(&[]), &[127, 127, 127, 0]));
}
