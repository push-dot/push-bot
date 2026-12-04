use std::env;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Command, ExitCode, Stdio};
use std::sync::{Arc, Mutex};
use std::thread::{sleep, spawn};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::json_out::string;

const FIRST_SEQ: u64 = 1000;

// macOS has no pipe2, so std makes a pipe and then sets CLOEXEC: a curl spawned in that gap would inherit the write end and the body would never end.
static SPAWN: Mutex<()> = Mutex::new(());

pub const ANSWER: &str = "## 마크다운 확인\n\n**굵은 글씨**와 `인라인 코드`를 한 줄에 써요. 이 답은 초당 20번 조금씩 늘어나요.\n\n- 첫째 항목\n- 둘째 항목\n- 셋째 항목\n- 넷째 항목\n- 다섯째 항목\n\n| 항목 | 값 |\n|---|---|\n| 플랜 | PRO |\n| 크레딧 | 120 |\n\n> 인용 한 줄로 끝나요.";

#[derive(Clone)]
pub struct Frame {
    pub seq: u64,
    pub json: String,
}

fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

pub fn iso_now() -> String {
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64);
    let (secs, ms) = (millis.div_euclid(1000), millis.rem_euclid(1000));
    let (y, m, d) = civil(secs.div_euclid(86_400));
    let rem = secs.rem_euclid(86_400);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{ms:03}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

fn chunks(text: &str, step: usize) -> Vec<String> {
    let units: Vec<u16> = text.encode_utf16().collect();
    units
        .chunks(step.max(1))
        .map(String::from_utf16_lossy)
        .collect()
}

pub fn turn_frames(turn: &str, text: &str, step: usize) -> Vec<Frame> {
    let since = iso_now();
    let mut bodies = vec![
        format!(
            "\"type\":\"status\",\"text\":{},\"phase\":\"queued\",\"since\":{},\"ahead\":0",
            string("대기 중"),
            string(&since)
        ),
        format!(
            "\"type\":\"status\",\"text\":{},\"phase\":\"thinking\",\"since\":{}",
            string("생각 중"),
            string(&since)
        ),
    ];
    bodies.extend(
        chunks(text, step)
            .iter()
            .map(|c| format!("\"type\":\"token\",\"text\":{}", string(c))),
    );
    bodies.push("\"type\":\"done\"".into());
    bodies
        .into_iter()
        .enumerate()
        .map(|(i, body)| {
            let seq = FIRST_SEQ + i as u64;
            Frame {
                seq,
                json: format!(
                    "{{{body},\"seq\":{seq},\"at\":{},\"turn\":{}}}",
                    string(&iso_now()),
                    string(turn)
                ),
            }
        })
        .collect()
}

fn uuid() -> String {
    let mut bytes = [0u8; 16];
    if let Ok(mut f) = File::open("/dev/urandom") {
        let _ = f.read_exact(&mut bytes);
    }
    bytes[6] = bytes[6] & 0x0f | 0x40;
    bytes[8] = bytes[8] & 0x3f | 0x80;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Full,
    Drop,
    Unauthorized,
}

impl Mode {
    fn name(self) -> &'static str {
        match self {
            Mode::Full => "full",
            Mode::Drop => "drop",
            Mode::Unauthorized => "401",
        }
    }
}

struct Config {
    upstream: String,
    tick: Duration,
    step: usize,
    text: String,
}

struct State {
    turns: Vec<Vec<Frame>>,
    next: Mode,
}

pub struct Request {
    pub method: String,
    pub path: String,
    pub query: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

const MAX_BODY: usize = 128 * 1024 * 1024;

fn is_token(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
}

fn has_control(text: &str, allow_tab: bool) -> bool {
    text.bytes()
        .any(|b| (b < 0x20 && !(allow_tab && b == b'\t')) || b == 0x7f)
}

type Reject = Option<(&'static str, &'static str)>;

/// Err(None): drop the connection. Err(Some): answer with that status and text.
fn read_request(stream: &TcpStream) -> Result<Request, Reject> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).map_err(|_| None)?;
    let mut parts = line.split_whitespace();
    let (Some(method), Some(target)) = (parts.next(), parts.next()) else {
        return Err(None);
    };
    let (method, target) = (method.to_string(), target.to_string());
    let mut headers = Vec::new();
    loop {
        let mut header = String::new();
        reader.read_line(&mut header).map_err(|_| None)?;
        let header = header.trim_end();
        if header.is_empty() {
            break;
        }
        let (k, v) = header.split_once(':').ok_or(None)?;
        let (k, v) = (k.trim().to_string(), v.trim().to_string());
        if !is_token(&k) || has_control(&v, true) {
            return Err(Some(("400 Bad Request", "bad header\n")));
        }
        headers.push((k, v));
    }
    let (path, query) = target
        .split_once('?')
        .map_or((target.clone(), String::new()), |(p, q)| {
            (p.to_string(), q.to_string())
        });
    if !path.starts_with('/') || has_control(&path, false) || has_control(&query, false) {
        return Err(Some(("400 Bad Request", "bad path\n")));
    }
    let lengths: Vec<&str> = headers
        .iter()
        .filter(|(k, _)| k.eq_ignore_ascii_case("content-length"))
        .map(|(_, v)| v.as_str())
        .collect();
    let bad_length = Err(Some(("400 Bad Request", "bad Content-Length\n")));
    if lengths.windows(2).any(|w| w[0] != w[1]) {
        return bad_length;
    }
    let length = match lengths.first() {
        None => 0,
        Some(v) if !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()) => {
            match v.parse::<usize>() {
                Ok(n) => n,
                Err(_) => return bad_length,
            }
        }
        Some(_) => return bad_length,
    };
    if length > MAX_BODY {
        return Err(Some((
            "413 Payload Too Large",
            "the body is over 128 MiB\n",
        )));
    }
    let expects = headers
        .iter()
        .any(|(k, v)| k.eq_ignore_ascii_case("expect") && v.eq_ignore_ascii_case("100-continue"));
    if length > 0 && expects {
        let mut writer = stream;
        let _ = writer.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
    }
    let mut body = Vec::new();
    reader
        .take(length as u64)
        .read_to_end(&mut body)
        .map_err(|_| None)?;
    if body.len() != length {
        return Err(None);
    }
    Ok(Request {
        method,
        path,
        query,
        headers,
        body,
    })
}

/// Answer and close, but first read what the client is still sending: closing on unread data resets the connection and the client never sees the status.
fn reject(stream: &mut TcpStream, status: &str, text: &str) {
    respond(stream, status, "text/plain", text);
    let _ = stream.shutdown(std::net::Shutdown::Write);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let (mut total, mut buf) = (0usize, [0u8; 65536]);
    while let Ok(n) = stream.read(&mut buf) {
        total += n;
        if n == 0 || total > 256 * 1024 * 1024 {
            break;
        }
    }
}

fn respond(stream: &mut TcpStream, status: &str, content_type: &str, body: &str) {
    let kind = if content_type.is_empty() {
        String::new()
    } else {
        format!("Content-Type: {content_type}\r\n")
    };
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\n{kind}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

fn sse(stream: &mut TcpStream, frames: &[Frame], drop_after: Option<usize>, tick: Duration) {
    let _ = write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-store\r\nConnection: close\r\n\r\nretry: 400\n\n");
    for (i, frame) in frames.iter().enumerate() {
        if drop_after == Some(i) {
            println!("  drop after seq {}", frame.seq - 1);
            return;
        }
        if write!(stream, "id: {}\ndata: {}\n\n", frame.seq, frame.json)
            .and_then(|()| stream.flush())
            .is_err()
        {
            return;
        }
        sleep(tick);
    }
}

fn bot_route<'a>(path: &'a str, tail: &str) -> Option<&'a str> {
    let id = path.strip_prefix("/api/v1/bots/")?.strip_suffix(tail)?;
    (!id.is_empty() && !id.contains('/')).then_some(id)
}

const HIDDEN_HEADERS: [&str; 4] = ["host", "content-length", "accept-encoding", "connection"];

fn forwarded_headers(request: &Request) -> Vec<String> {
    request
        .headers
        .iter()
        .filter(|(k, _)| !HIDDEN_HEADERS.contains(&k.to_ascii_lowercase().as_str()))
        .map(|(k, v)| format!("{k}: {v}"))
        .collect()
}

fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{b}' => out.push_str("\\v"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn curl_args(request: &Request) -> Vec<String> {
    let mut args: Vec<String> = [
        "-q",
        "-sS",
        "-i",
        "--no-buffer",
        "--compressed",
        "--globoff",
        "-K",
        "-",
    ]
    .map(String::from)
    .to_vec();
    if request.method == "HEAD" {
        args.push("-I".into());
    }
    if !request.body.is_empty() {
        args.extend(["--data-binary".into(), "@/dev/fd/2".into()]);
    }
    args
}

/// The curl config read from stdin: the url, the method and every forwarded header, so no argument and no file holds them.
pub fn curl_config(request: &Request, upstream: &str) -> String {
    let query = if request.query.is_empty() {
        String::new()
    } else {
        format!("?{}", request.query)
    };
    let mut lines = vec![format!(
        "url = {}",
        quoted(&format!("{upstream}{}{query}", request.path))
    )];
    if request.method != "HEAD" {
        lines.push(format!("request = {}", quoted(&request.method)));
    }
    lines.extend(
        forwarded_headers(request)
            .iter()
            .map(|h| format!("header = {}", quoted(h))),
    );
    lines.join("\n") + "\n"
}

/// What a curl that gave no HTTP response says by its exit code (curl's own list, the ones a gate run meets).
pub fn curl_failure(code: Option<i32>) -> String {
    let reason = match code {
        Some(3) => "the URL is malformed",
        Some(6) => "could not resolve the host",
        Some(7) => "could not connect to the upstream",
        Some(18 | 56) => "the connection broke while receiving",
        Some(28) => "the upstream timed out",
        Some(35 | 60) => "the TLS handshake failed",
        Some(52) => "the upstream sent an empty reply",
        Some(0) => "curl exited 0 without an HTTP response",
        Some(_) => "curl failed",
        None => "curl was stopped by a signal",
    };
    match code {
        Some(code) => format!("curl exit {code}: {reason}"),
        None => format!("curl exit signal: {reason}"),
    }
}

fn forward(stream: &mut TcpStream, request: &Request, config: &Config) -> String {
    let setup = curl_config(request, &config.upstream);
    let mut curl = Command::new("curl");
    curl.args(curl_args(request));
    // The body travels on a pipe that curl sees as fd 2 (`--data-binary @/dev/fd/2`): bytes as they are, no file, no argument.
    let spawn_guard = SPAWN.lock().unwrap_or_else(|e| e.into_inner());
    let (body_reader, body_writer) = match (!request.body.is_empty()).then(std::io::pipe) {
        Some(Ok((reader, writer))) => (Some(reader), Some(writer)),
        Some(Err(_)) => {
            respond(
                stream,
                "502 Bad Gateway",
                "text/plain",
                "no pipe for the body\n",
            );
            return "502".into();
        }
        None => (None, None),
    };
    curl.stderr(body_reader.map_or_else(Stdio::null, Stdio::from));
    let spawned = curl.stdin(Stdio::piped()).stdout(Stdio::piped()).spawn();
    drop(curl);
    drop(spawn_guard);
    let Ok(mut child) = spawned else {
        respond(
            stream,
            "502 Bad Gateway",
            "text/plain",
            "curl is not available\n",
        );
        return "502".into();
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(setup.as_bytes());
    }
    if let Some(mut writer) = body_writer {
        let body = request.body.clone();
        std::thread::spawn(move || {
            let _ = writer.write_all(&body);
        });
    }
    let mut out = BufReader::new(child.stdout.take().expect("piped"));
    let parsed: Option<(String, Vec<String>)> = loop {
        let mut head = String::new();
        let mut block = Vec::new();
        while out.read_line(&mut head).unwrap_or(0) > 0 {
            if head.trim().is_empty() {
                break;
            }
            block.push(head.trim_end().to_string());
            head.clear();
        }
        let first = block.first().cloned().unwrap_or_default();
        if first.starts_with("HTTP/") && first.contains(" 100") {
            continue;
        }
        if !first.starts_with("HTTP/") {
            break None;
        }
        let status = first
            .splitn(2, ' ')
            .nth(1)
            .unwrap_or("502 Bad Gateway")
            .to_string();
        break Some((status, block.into_iter().skip(1).collect()));
    };
    let Some((status, headers)) = parsed else {
        let message = curl_failure(child.wait().ok().and_then(|s| s.code()));
        respond(
            stream,
            "502 Bad Gateway",
            "text/plain",
            &format!("{message}\n"),
        );
        return "502".into();
    };
    let _ = write!(stream, "HTTP/1.1 {status}\r\n");
    for header in &headers {
        let name = header.split(':').next().unwrap_or("").to_ascii_lowercase();
        if ![
            "content-encoding",
            "content-length",
            "transfer-encoding",
            "connection",
        ]
        .contains(&name.as_str())
        {
            let _ = write!(stream, "{header}\r\n");
        }
    }
    let _ = write!(stream, "Connection: close\r\n\r\n");
    let mut buf = [0u8; 8192];
    while let Ok(n) = out.read(&mut buf) {
        if n == 0
            || stream
                .write_all(&buf[..n])
                .and_then(|()| stream.flush())
                .is_err()
        {
            break;
        }
    }
    let _ = child.wait();
    status.split(' ').next().unwrap_or("").to_string()
}

fn handle(mut stream: TcpStream, config: Arc<Config>, state: Arc<Mutex<State>>) {
    let request = match read_request(&stream) {
        Ok(request) => request,
        Err(Some((status, text))) => return reject(&mut stream, status, text),
        Err(None) => return,
    };
    let auth = if request.header("authorization").is_some() {
        "bearer"
    } else {
        "none"
    };
    let gate = request
        .path
        .strip_prefix("/__gate/next/")
        .and_then(|m| match m {
            "full" => Some(Mode::Full),
            "drop" => Some(Mode::Drop),
            "401" => Some(Mode::Unauthorized),
            _ => None,
        });
    if let Some(mode) = gate {
        state.lock().expect("state").next = mode;
        return respond(
            &mut stream,
            "200 OK",
            "text/plain;charset=utf-8",
            &format!("next send: {}\n", mode.name()),
        );
    }
    if request.method == "POST" && bot_route(&request.path, "/messages/stream").is_some() {
        let body = String::from_utf8_lossy(&request.body).into_owned();
        let mode = std::mem::replace(&mut state.lock().expect("state").next, Mode::Full);
        let content_type = request.header("content-type").unwrap_or("null");
        println!(
            "{} POST {} auth={auth} type={content_type} mode={} body={}",
            iso_now(),
            request.path,
            mode.name(),
            body.chars().take(120).collect::<String>()
        );
        if mode == Mode::Unauthorized {
            return respond(
                &mut stream,
                "401 Unauthorized",
                "application/json;charset=utf-8",
                "{\"error\":{\"code\":\"UNAUTHORIZED\",\"message\":\"gate 401\"}}",
            );
        }
        let frames = turn_frames(&uuid(), &config.text, config.step);
        state.lock().expect("state").turns.push(frames.clone());
        let drop_after = (mode == Mode::Drop).then_some(frames.len() / 2);
        return sse(&mut stream, &frames, drop_after, config.tick);
    }
    if request.method == "GET" && bot_route(&request.path, "/stream").is_some() {
        let after = request
            .query
            .split('&')
            .find_map(|p| p.strip_prefix("after="))
            .and_then(|v| v.parse::<u64>().ok());
        let rest: Vec<Frame> = state
            .lock()
            .expect("state")
            .turns
            .iter()
            .find(|list| after.is_some_and(|a| list.iter().any(|f| f.seq == a)))
            .map(|list| {
                list.iter()
                    .filter(|f| Some(f.seq) > after)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        let query = if request.query.is_empty() {
            String::new()
        } else {
            format!("?{}", request.query)
        };
        let outcome = if rest.is_empty() {
            "204".to_string()
        } else {
            format!("{} frames", rest.len())
        };
        println!(
            "{} GET {}{query} auth={auth} -> {outcome}",
            iso_now(),
            request.path
        );
        if rest.is_empty() {
            return respond(&mut stream, "204 No Content", "", "");
        }
        return sse(&mut stream, &rest, None, config.tick);
    }
    let query = if request.query.is_empty() {
        String::new()
    } else {
        format!("?{}", request.query)
    };
    let status = forward(&mut stream, &request, &config);
    println!(
        "{} {} {}{query} auth={auth} -> {status} (staging)",
        iso_now(),
        request.method,
        request.path
    );
}

pub fn run() -> ExitCode {
    let var = |name: &str, default: &str| {
        env::var(name)
            .ok()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| default.to_string())
    };
    let port = var("PORT", "4799");
    let config = Arc::new(Config {
        upstream: var(
            "UPSTREAM",
            "https://push-be-staging.youngjoon568.workers.dev",
        ),
        tick: Duration::from_millis(var("TICK_MS", "50").parse().unwrap_or(50)),
        step: var("STEP", "3").parse().unwrap_or(3),
        text: var("TEXT", ANSWER),
    });
    let listener = match TcpListener::bind(format!("127.0.0.1:{port}")) {
        Ok(l) => l,
        Err(error) => {
            eprintln!("127.0.0.1:{port}: {error}");
            return ExitCode::FAILURE;
        }
    };
    println!(
        "gate stream proxy on http://127.0.0.1:{port} -> {}",
        config.upstream
    );
    let state = Arc::new(Mutex::new(State {
        turns: Vec::new(),
        next: Mode::Full,
    }));
    for stream in listener.incoming().flatten() {
        let (config, state) = (config.clone(), state.clone());
        spawn(move || handle(stream, config, state));
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turn_is_queued_thinking_the_answer_a_few_characters_at_a_time_then_done() {
        let frames = turn_frames("t1", ANSWER, 3);
        let units = ANSWER.encode_utf16().count();
        assert_eq!(frames.len(), 2 + units.div_ceil(3) + 1);
        assert_eq!(
            frames.iter().map(|f| f.seq).collect::<Vec<_>>(),
            (1000..1000 + frames.len() as u64).collect::<Vec<_>>()
        );
        assert!(
            frames[0].json.contains("\"phase\":\"queued\"")
                && frames[0].json.contains("\"ahead\":0")
        );
        assert!(frames[1].json.contains("\"phase\":\"thinking\""));
        assert!(frames
            .last()
            .unwrap()
            .json
            .starts_with("{\"type\":\"done\",\"seq\":"));
        assert!(frames.iter().all(|f| f.json.ends_with("\"turn\":\"t1\"}")));
    }

    #[test]
    fn the_tokens_join_back_to_the_answer() {
        let joined: String = chunks(ANSWER, 3).concat();
        assert_eq!(joined, ANSWER);
        assert_eq!(chunks("abcdefg", 3), ["abc", "def", "g"]);
    }

    #[test]
    fn the_clock_prints_iso_with_milliseconds() {
        let now = iso_now();
        assert_eq!(
            (now.len(), &now[10..11], now.ends_with('Z')),
            (24, "T", true)
        );
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(20_454), (2026, 1, 1));
    }

    #[test]
    fn a_bot_route_names_one_bot() {
        assert_eq!(
            bot_route("/api/v1/bots/b1/messages/stream", "/messages/stream"),
            Some("b1")
        );
        assert_eq!(bot_route("/api/v1/bots//stream", "/stream"), None);
        assert_eq!(bot_route("/api/v1/bots/a/b/stream", "/stream"), None);
    }

    fn request(
        method: &str,
        path: &str,
        query: &str,
        headers: &[(&str, &str)],
        body: &str,
    ) -> Request {
        Request {
            method: method.into(),
            path: path.into(),
            query: query.into(),
            headers: headers
                .iter()
                .map(|(k, v)| (k.to_string(), v.to_string()))
                .collect(),
            body: body.as_bytes().to_vec(),
        }
    }

    #[test]
    fn curl_ignores_its_rc_file_and_never_globs_the_url() {
        let req = request("GET", "/api/v1/x[1-200]", "ids[]=1&a={b}", &[], "");
        let args = curl_args(&req);
        assert_eq!(args[0], "-q");
        assert!(args.contains(&"--globoff".to_string()));
        let config = curl_config(&req, "https://up");
        assert!(config.contains("url = \"https://up/api/v1/x[1-200]?ids[]=1&a={b}\""));
    }

    #[test]
    fn the_token_travels_in_the_stdin_config_and_the_body_on_its_own_pipe() {
        let req = request(
            "POST",
            "/p",
            "",
            &[
                ("Authorization", "Bearer secret"),
                ("Host", "h"),
                ("Content-Type", "application/json"),
            ],
            "@/etc/passwd",
        );
        let args = curl_args(&req);
        assert!(!args.join(" ").contains("secret") && !args.join(" ").contains("passwd"));
        assert!(args
            .windows(2)
            .any(|w| w == ["--data-binary", "@/dev/fd/2"]));
        let config = curl_config(&req, "https://up");
        assert!(config.contains("header = \"Authorization: Bearer secret\"\n"));
        assert!(!config.contains("Host") && !config.contains("passwd"));
        assert!(config.contains("request = \"POST\"\n"));
    }

    #[test]
    fn a_request_without_a_body_asks_curl_for_none() {
        assert!(
            !curl_args(&request("GET", "/p", "", &[], "")).contains(&"--data-binary".to_string())
        );
    }

    #[test]
    fn header_names_are_tokens_and_cannot_start_a_curl_file_read() {
        assert!(is_token("Authorization") && is_token("X-Custom_1"));
        assert!(!is_token("@x") && !is_token("") && !is_token("a b") && !is_token("a:b"));
        assert!(has_control("a\0b", true) && has_control("a\nb", true) && !has_control("ab", true));
    }

    #[test]
    fn a_head_request_asks_for_headers_only() {
        let req = request("HEAD", "/p", "", &[], "");
        assert!(curl_args(&req).contains(&"-I".to_string()));
        assert!(!curl_config(&req, "https://up").contains("request ="));
    }

    #[test]
    fn a_curl_without_a_response_is_named_by_its_exit_code() {
        assert_eq!(
            curl_failure(Some(7)),
            "curl exit 7: could not connect to the upstream"
        );
        assert_eq!(
            curl_failure(Some(6)),
            "curl exit 6: could not resolve the host"
        );
        assert_eq!(curl_failure(Some(99)), "curl exit 99: curl failed");
        assert!(curl_failure(None).contains("signal"));
    }

    #[test]
    fn control_bytes_other_than_a_header_tab_are_refused() {
        assert!(
            has_control("a\u{1}b", true)
                && has_control("a\u{7f}", false)
                && has_control("a\tb", false)
        );
        assert!(!has_control("a\tb", true) && !has_control("a b", true));
    }
}
