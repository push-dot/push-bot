use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread::spawn;
use std::time::Duration;

const CLIENTS: usize = 20;

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn upstream() -> (u16, Arc<Mutex<Vec<String>>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let seen = Arc::new(Mutex::new(Vec::new()));
    let log = seen.clone();
    spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let log = log.clone();
            spawn(move || {
                let mut head = Vec::new();
                let mut byte = [0u8; 1];
                while !head.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap_or(0) == 1 {
                    head.push(byte[0]);
                }
                let text = String::from_utf8_lossy(&head).into_owned();
                let line = text.lines().next().unwrap_or("").to_string();
                let auth = text
                    .lines()
                    .any(|l| l.eq_ignore_ascii_case("authorization: Bearer secret"));
                let length = text
                    .lines()
                    .find_map(|l| {
                        l.to_ascii_lowercase()
                            .strip_prefix("content-length:")
                            .and_then(|v| v.trim().parse::<usize>().ok())
                    })
                    .unwrap_or(0);
                let mut body = vec![0u8; length];
                let _ = stream.read_exact(&mut body);
                log.lock().unwrap().push(format!(
                    "{line} auth={auth} body={}",
                    String::from_utf8_lossy(&body)
                ));
                if line.contains(" /echo") {
                    let _ = write!(
                        stream,
                        "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = stream.write_all(&body);
                    return;
                }
                let reply = if line.starts_with("HEAD") { "" } else { "ok" };
                let _ = write!(
                    stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{reply}"
                );
            });
        }
    });
    (port, seen)
}

struct Proxy(Child);

impl Drop for Proxy {
    fn drop(&mut self) {
        let _ = self.0.kill();
    }
}

fn start(upstream_port: u16) -> (Proxy, u16) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("gate-proxy")
        .env("PORT", "0")
        .env("UPSTREAM", format!("http://127.0.0.1:{upstream_port}"))
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut first = String::new();
    out.read_line(&mut first).unwrap();
    let port = first
        .split("http://127.0.0.1:")
        .nth(1)
        .and_then(|rest| rest.split(' ').next())
        .and_then(|p| p.parse::<u16>().ok())
        .unwrap_or_else(|| {
            panic!(
                "gate-proxy did not say its port: {first:?}, {:?}",
                child.try_wait()
            )
        });
    spawn(move || io::copy(&mut out, &mut io::sink()));
    (Proxy(child), port)
}

fn ask(port: u16, request: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(30)))
        .unwrap();
    stream.write_all(request.as_bytes()).unwrap();
    let mut out = String::new();
    stream.read_to_string(&mut out).unwrap();
    out
}

#[test]
fn urls_with_brackets_and_braces_are_one_request_and_a_head_request_returns() {
    let (up, seen) = upstream();
    let (_proxy, port) = start(up);
    let one = ask(
        port,
        "GET /api/v1/x[1-200] HTTP/1.1\r\nHost: h\r\nAuthorization: Bearer secret\r\n\r\n",
    );
    assert!(one.starts_with("HTTP/1.1 200"), "{one}");
    let ids = ask(
        port,
        "GET /api/v1/y?ids[]=1&a={b} HTTP/1.1\r\nHost: h\r\n\r\n",
    );
    assert!(ids.starts_with("HTTP/1.1 200"), "{ids}");
    let head = ask(port, "HEAD /api/v1/z HTTP/1.1\r\nHost: h\r\n\r\n");
    assert!(head.starts_with("HTTP/1.1 200"), "{head}");
    let seen = seen.lock().unwrap().clone();
    assert_eq!(
        seen,
        [
            "GET /api/v1/x[1-200] HTTP/1.1 auth=true body=",
            "GET /api/v1/y?ids[]=1&a={b} HTTP/1.1 auth=false body=",
            "HEAD /api/v1/z HTTP/1.1 auth=false body="
        ]
    );
}

#[test]
fn three_hundred_requests_over_twenty_concurrent_connections_all_carry_their_headers_and_leave_no_file(
) {
    let before = std::fs::read_dir(std::env::temp_dir())
        .map(|d| d.count())
        .unwrap_or(0);
    let (up, seen) = upstream();
    let (_proxy, port) = start(up);
    let handles: Vec<_> = (0..CLIENTS)
        .map(|client| {
            spawn(move || {
                (client..300)
                    .step_by(CLIENTS)
                    .map(|i| {
                        let body = format!("{{\"n\":{i}}}");
                        let request = format!("POST /api/v1/c{i} HTTP/1.1\r\nHost: h\r\nAuthorization: Bearer secret\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}", body.len());
                        ask(port, &request)
                    })
                    .collect::<Vec<_>>()
            })
        })
        .collect();
    for h in handles {
        for reply in h.join().unwrap() {
            assert!(reply.starts_with("HTTP/1.1 200"), "{reply}");
        }
    }
    let seen = seen.lock().unwrap().clone();
    assert_eq!(seen.len(), 300);
    assert!(
        seen.iter().all(|l| l.contains("auth=true")),
        "{:?}",
        seen.iter()
            .filter(|l| !l.contains("auth=true"))
            .collect::<Vec<_>>()
    );
    for i in 0..300 {
        assert!(
            seen.iter().any(|l| l.contains(&format!("/api/v1/c{i} "))
                && l.ends_with(&format!("body={{\"n\":{i}}}"))),
            "{i}"
        );
    }
    let after = std::fs::read_dir(std::env::temp_dir())
        .map(|d| d.count())
        .unwrap_or(0);
    assert!(after <= before + 5, "{before} -> {after}");
}

#[test]
fn a_body_that_starts_with_at_is_sent_as_text_not_read_as_a_file() {
    let (up, seen) = upstream();
    let (_proxy, port) = start(up);
    let body = "@/etc/hosts";
    let request = format!(
        "POST /api/v1/f HTTP/1.1\r\nHost: h\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    );
    assert!(ask(port, &request).starts_with("HTTP/1.1 200"));
    assert_eq!(
        seen.lock().unwrap().clone(),
        ["POST /api/v1/f HTTP/1.1 auth=false body=@/etc/hosts"]
    );
}

fn ask_bytes(port: u16, head: &str, body: &[u8]) -> Vec<u8> {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    stream.write_all(head.as_bytes()).unwrap();
    stream.write_all(body).unwrap();
    let mut out = Vec::new();
    let _ = stream.read_to_end(&mut out);
    out
}

fn payload(out: &[u8]) -> &[u8] {
    let at = out
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map_or(out.len(), |i| i + 4);
    &out[at..]
}

#[test]
fn a_binary_body_such_as_a_pdf_arrives_byte_for_byte_and_comes_back_the_same() {
    let (up, _seen) = upstream();
    let (_proxy, port) = start(up);
    let mut pdf = b"%PDF-1.7\n\0\xff\xfe".to_vec();
    pdf.extend((0..2_000_000u32).map(|i| (i % 251) as u8 ^ (i >> 8) as u8));
    pdf.extend(b"\r\n\r\n%%EOF\0");
    let head = format!("POST /echo HTTP/1.1\r\nHost: h\r\nContent-Type: application/pdf\r\nContent-Length: {}\r\n\r\n", pdf.len());
    let out = ask_bytes(port, &head, &pdf);
    assert!(out.starts_with(b"HTTP/1.1 200"));
    assert_eq!(payload(&out).len(), pdf.len());
    assert!(payload(&out) == pdf.as_slice());
}

#[test]
fn a_path_that_could_name_another_host_or_carries_control_bytes_is_refused_before_curl() {
    let (up, seen) = upstream();
    let (_proxy, port) = start(up);
    for head in [
        "GET @evil.example/x HTTP/1.1\r\nHost: h\r\n\r\n",
        "GET evil.example/x HTTP/1.1\r\nHost: h\r\n\r\n",
        "GET /a\0b HTTP/1.1\r\nHost: h\r\n\r\n",
        "GET /a?x=\0 HTTP/1.1\r\nHost: h\r\n\r\n",
        "GET /a HTTP/1.1\r\nHost: h\r\n@x: y\r\n\r\n",
        "GET /a HTTP/1.1\r\nHost: h\r\nX-A: a\0b\r\n\r\n",
    ] {
        let out = ask_bytes(port, head, b"");
        assert!(
            out.starts_with(b"HTTP/1.1 400"),
            "{head:?}: {}",
            String::from_utf8_lossy(&out)
        );
    }
    assert!(seen.lock().unwrap().is_empty());
}

#[test]
fn a_body_over_128_mib_is_refused_without_being_read() {
    let (up, seen) = upstream();
    let (_proxy, port) = start(up);
    let out = ask_bytes(
        port,
        "POST /echo HTTP/1.1\r\nHost: h\r\nContent-Length: 200000000\r\n\r\n",
        b"",
    );
    assert!(out.starts_with(b"HTTP/1.1 413"));
    assert!(seen.lock().unwrap().is_empty());
}

#[test]
fn a_wrong_or_duplicate_content_length_is_a_400_and_nothing_is_forwarded() {
    let (up, seen) = upstream();
    let (_proxy, port) = start(up);
    for length in [
        "abc",
        "-1",
        "+5",
        "",
        "99999999999999999999999999",
        "5, 5",
        "1\r\nContent-Length: 2",
    ] {
        let head =
            format!("POST /echo HTTP/1.1\r\nHost: h\r\nContent-Length: {length}\r\n\r\nhello");
        let out = ask_bytes(port, &head, b"");
        assert!(
            out.starts_with(b"HTTP/1.1 400"),
            "{length:?}: {}",
            String::from_utf8_lossy(&out)
        );
    }
    assert!(seen.lock().unwrap().is_empty());
}

#[test]
fn a_huge_body_sent_without_expect_gets_its_413_and_not_a_reset() {
    let (up, seen) = upstream();
    let (_proxy, port) = start(up);
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let mut writer = stream.try_clone().unwrap();
    let sender = spawn(move || {
        let _ = writer
            .write_all(b"POST /echo HTTP/1.1\r\nHost: h\r\nContent-Length: 200000000\r\n\r\n");
        let chunk = vec![7u8; 1 << 20];
        for _ in 0..16 {
            if writer.write_all(&chunk).is_err() {
                break;
            }
        }
    });
    let mut out = Vec::new();
    let result = stream.read_to_end(&mut out);
    sender.join().unwrap();
    assert!(result.is_ok(), "{result:?}");
    assert!(
        out.starts_with(b"HTTP/1.1 413"),
        "{}",
        String::from_utf8_lossy(&out)
    );
    assert!(seen.lock().unwrap().is_empty());
}

#[test]
fn control_bytes_in_a_path_or_header_are_400_but_a_tab_in_a_header_value_is_fine() {
    let (up, _seen) = upstream();
    let (_proxy, port) = start(up);
    for head in [
        "GET /a\u{1}b HTTP/1.1\r\nHost: h\r\n\r\n",
        "GET /a\u{7f} HTTP/1.1\r\nHost: h\r\n\r\n",
        "GET /a HTTP/1.1\r\nHost: h\r\nX-A: a\u{1b}b\r\n\r\n",
    ] {
        let out = ask_bytes(port, head, b"");
        assert!(out.starts_with(b"HTTP/1.1 400"), "{head:?}");
    }
    let ok = ask_bytes(port, "GET /a HTTP/1.1\r\nHost: h\r\nX-A: a\tb\r\n\r\n", b"");
    assert!(
        ok.starts_with(b"HTTP/1.1 200"),
        "{}",
        String::from_utf8_lossy(&ok)
    );
}

#[test]
fn an_unreachable_upstream_is_a_502_that_names_curls_exit_code() {
    let dead = free_port();
    let (_proxy, port) = start(dead);
    let out = String::from_utf8_lossy(&ask_bytes(port, "GET /x HTTP/1.1\r\nHost: h\r\n\r\n", b""))
        .into_owned();
    assert!(out.starts_with("HTTP/1.1 502"), "{out}");
    assert!(
        out.contains("curl exit 7: could not connect to the upstream"),
        "{out}"
    );
}

#[test]
fn a_client_that_waits_for_100_continue_gets_it_and_then_its_body_arrives() {
    let (up, seen) = upstream();
    let (_proxy, port) = start(up);
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    stream
        .write_all(
            b"POST /echo HTTP/1.1\r\nHost: h\r\nExpect: 100-continue\r\nContent-Length: 5\r\n\r\n",
        )
        .unwrap();
    let mut first = [0u8; 25];
    stream.read_exact(&mut first).unwrap();
    assert_eq!(&first, b"HTTP/1.1 100 Continue\r\n\r\n");
    stream.write_all(b"hello").unwrap();
    let mut out = String::new();
    let _ = stream.read_to_string(&mut out);
    assert!(
        out.starts_with("HTTP/1.1 200") && out.ends_with("hello"),
        "{out}"
    );
    assert_eq!(seen.lock().unwrap().len(), 1);
}
