// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

use std::net::TcpListener;
use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_glama-badge-server"))
        .args(args)
        .output()
        .unwrap()
}

fn refused(args: &[&str]) -> String {
    let output = run(args);
    assert_eq!(output.status.code(), Some(1), "{args:?}");
    assert!(output.stdout.is_empty());
    String::from_utf8(output.stderr).unwrap()
}

#[test]
fn unknown_arguments_print_the_usage() {
    for args in [&["--bogus"][..], &["--listen"], &["--port", "127.0.0.1:1"]] {
        assert_eq!(
            refused(args),
            "Error: \"Usage: glama-badge-server [--listen IP:PORT]\"\n"
        );
    }
}

#[test]
fn an_address_that_is_not_a_socket_address_is_refused() {
    assert_eq!(
        refused(&["--listen", "localhost"]),
        "Error: AddrParseError(Socket)\n"
    );
}

#[test]
fn a_taken_address_is_refused_before_serving() {
    let taken = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = taken.local_addr().unwrap().to_string();
    assert!(refused(&["--listen", &address]).starts_with("Error: Os {"));
}

#[cfg(unix)]
mod interrupt {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::{Ipv4Addr, SocketAddr, TcpStream};
    use std::os::fd::OwnedFd;
    use std::os::unix::net::UnixStream;
    use std::process::{Child, Command};
    use std::time::{Duration, Instant};

    struct Server(Child);

    impl Drop for Server {
        fn drop(&mut self) {
            // A failed address or response assertion must not leave a listener behind.
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    fn connect(address: SocketAddr, child: &mut Child) -> TcpStream {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            if let Ok(stream) = TcpStream::connect(address) {
                return stream;
            }
            assert!(child.try_wait().unwrap().is_none(), "server exited early");
            assert!(Instant::now() < deadline, "server never listened");
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    // SIGINT is the shutdown signal tokio::signal::ctrl_c waits for; Windows has no
    // portable way to send a child its console control event.
    fn serves_then_stops_on_interrupt(args: &[&str]) {
        let (output, stderr) = UnixStream::pair().unwrap();
        let mut server = Server(
            Command::new(env!("CARGO_BIN_EXE_glama-badge-server"))
                .args(args)
                .stderr(OwnedFd::from(stderr))
                .spawn()
                .unwrap(),
        );
        output
            .set_read_timeout(Some(Duration::from_secs(20)))
            .unwrap();
        let mut output = BufReader::new(output);
        let address = if args.is_empty() {
            "127.0.0.1:8080".parse().unwrap()
        } else {
            let mut line = String::new();
            output.read_line(&mut line).unwrap();
            let address: SocketAddr = line.trim_end().parse().unwrap();
            assert_eq!(address.ip(), Ipv4Addr::LOCALHOST);
            assert_ne!(address.port(), 0);
            address
        };
        let child = &mut server.0;
        let mut stream = connect(address, child);
        stream
            .write_all(
                b"GET /glama/unknown.svg HTTP/1.1\r\nHost: badge\r\nConnection: close\r\n\r\n",
            )
            .unwrap();
        let mut response = String::new();
        stream.read_to_string(&mut response).unwrap();
        assert!(
            response.starts_with("HTTP/1.1 404 Not Found\r\n"),
            "{response}"
        );
        assert!(response.ends_with("Unknown badge"), "{response}");
        let status = Command::new("kill")
            .args(["-INT", &child.id().to_string()])
            .status()
            .unwrap();
        assert!(status.success());
        assert!(child.wait().unwrap().success());
        assert!(output.fill_buf().unwrap().is_empty());
    }

    #[test]
    fn an_explicit_address_serves_and_stops_cleanly() {
        serves_then_stops_on_interrupt(&["--listen", "127.0.0.1:0"]);
    }

    #[test]
    fn no_arguments_serve_on_the_loopback_default() {
        serves_then_stops_on_interrupt(&[]);
    }
}
