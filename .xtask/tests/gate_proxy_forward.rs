use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread::{sleep, spawn};
use std::time::Duration;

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
            log.lock().unwrap().push(format!("{line} auth={auth}"));
            let body = if line.starts_with("HEAD") { "" } else { "ok" };
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{body}"
            );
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
    let port = free_port();
    let child = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("gate-proxy")
        .env("PORT", port.to_string())
        .env("UPSTREAM", format!("http://127.0.0.1:{upstream_port}"))
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    for _ in 0..100 {
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            break;
        }
        sleep(Duration::from_millis(50));
    }
    (Proxy(child), port)
}

fn ask(port: u16, request: &str) -> String {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    stream.write_all(request.as_bytes()).unwrap();
    let mut out = String::new();
    let _ = stream.read_to_string(&mut out);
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
            "GET /api/v1/x[1-200] HTTP/1.1 auth=true",
            "GET /api/v1/y?ids[]=1&a={b} HTTP/1.1 auth=false",
            "HEAD /api/v1/z HTTP/1.1 auth=false"
        ]
    );
}
