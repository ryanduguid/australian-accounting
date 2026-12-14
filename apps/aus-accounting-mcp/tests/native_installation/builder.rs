// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use super::*;

fn run_builder(mut command: Command, root: &Path) -> std::process::ExitStatus {
    struct OwnedChild(Child);
    impl Drop for OwnedChild {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let mut child = OwnedChild(
        command
            .stdin(Stdio::null())
            .stdout(fs::File::create(root.join("stdout.log")).unwrap())
            .stderr(fs::File::create(root.join("stderr.log")).unwrap())
            .spawn()
            .unwrap(),
    );
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        if let Some(status) = child.0.try_wait().unwrap() {
            break status;
        }
        assert!(Instant::now() < deadline, "builder timed out");
        thread::sleep(Duration::from_millis(10));
    }
}

fn builder_run(binary: &Path, root: &Path, response: Value, out: &Path) -> i32 {
    fs::create_dir(root).unwrap();
    let script = root.join("http.json");
    let log = root.join("http.log");
    let targets = root.join("targets.json");
    fs::write(
        &script,
        json!({"today":"2099-01-01","responses":[response]}).to_string(),
    )
    .unwrap();
    fs::write(&targets, json!(["TXR/TR20991/NAT/ATO/00001"]).to_string()).unwrap();
    let mut command = Command::new(binary);
    command
        .args(["rulings"])
        .arg(&targets)
        .arg("--out")
        .arg(out)
        .current_dir(root)
        .env("PATH", "")
        .env("FADDEN_FAKE_HTTP", &script)
        .env("FADDEN_FAKE_HTTP_LOG", &log)
        .env("NO_PROXY", "")
        .env("no_proxy", "");
    // The builder's own differential harness uses this feature probe. A normal
    // build cannot pass it; proxies also keep a mistaken build off the network.
    for name in [
        "HTTP_PROXY",
        "HTTPS_PROXY",
        "ALL_PROXY",
        "http_proxy",
        "https_proxy",
        "all_proxy",
    ] {
        command.env(name, "http://127.0.0.1:9");
    }
    let status = run_builder(command, root);
    assert_eq!(
        fs::read_to_string(log).expect("fake-http build must log its scripted request"),
        "GET https://www.ato.gov.au/law/view/document?docid=TXR/TR20991/NAT/ATO/00001\n"
    );
    status.code().expect("builder exit status")
}

pub(super) fn build_corpus(directory: &Path, binary: &Path, html: &str) -> PathBuf {
    let retained = std::env::var_os("FADDEN_SETUP_OUT").map(PathBuf::from);
    if let Some(path) = &retained {
        assert!(path.is_absolute(), "FADDEN_SETUP_OUT must be absolute");
        assert!(
            matches!(fs::symlink_metadata(path), Err(error) if error.kind() == std::io::ErrorKind::NotFound),
            "FADDEN_SETUP_OUT must name an absent directory with an existing parent"
        );
    }
    let builder = std::env::var_os("FADDEN_SETUP_BINARY")
        .expect("set the exact fake-http fadden binary path");
    let builder = PathBuf::from(builder).canonicalize().unwrap();
    assert!(builder.is_file());
    let copied_builder = binary.with_file_name(format!("fadden{}", std::env::consts::EXE_SUFFIX));
    fs::copy(builder, &copied_builder).unwrap();
    // Require an observed scripted 404 before supplying the fabricated HTML.
    assert_eq!(
        builder_run(
            &copied_builder,
            &directory.join("probe"),
            json!({"status":404}),
            &directory.join("probe-run")
        ),
        1
    );
    let corpus = retained.unwrap_or_else(|| directory.join("corpus"));
    fs::create_dir(&corpus).unwrap();
    let corpus = corpus.canonicalize().unwrap();
    let run = corpus.join("run-synthetic");
    assert_eq!(
        builder_run(
            &copied_builder,
            &directory.join("build"),
            json!({"status":200,"type":"text/html; charset=utf-8","body":html}),
            &run
        ),
        0,
        "{}",
        fs::read_to_string(directory.join("build/stderr.log")).unwrap()
    );
    corpus
}

pub(super) fn check_citation(server: &mut Server, html: &str) -> (Value, Value) {
    let found = server.tool(
        "search_ato_rulings",
        json!({"query":"Synthetic setup evidence"}),
    );
    let matches = found["matches"].as_array().unwrap();
    assert_eq!(matches.len(), 1, "{found}");
    let matched = &matches[0];
    assert_eq!(matched["docid"], "TXR/TR20991/NAT/ATO/00001");
    assert_eq!(
        matched["text"],
        concat!(
            "1. Synthetic setup evidence only. ",
            "You are free to copy, adapt, modify, transmit and distribute this material as you wish ",
            "(but not in any way that suggests the ATO or the Commonwealth endorses you or any of your services or products)."
        )
    );
    assert_eq!(
        matched["source_sha256"],
        payday_super_checker::rates::hex(&Sha256::digest(html.as_bytes()))
    );
    assert_eq!(matched["fetched_on"], "2099-01-01");
    assert_eq!(
        matched["source_url"],
        "https://www.ato.gov.au/law/view/document?docid=TXR/TR20991/NAT/ATO/00001"
    );
    assert_eq!(matched["withdrawal_status"], "UNKNOWN");
    let read = server.tool("read_ato_ruling", json!({"row_ref":matched["row_ref"]}));
    assert_eq!(
        read["paragraph"], *matched,
        "search citation must resolve to the same complete paragraph"
    );
    assert!(!found["notice"].as_str().unwrap().is_empty());
    (found, read)
}
