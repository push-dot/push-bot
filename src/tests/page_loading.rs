use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use exact_kernel::Kernel;
use exact_plan::Plan;
use exact_runner::{Dispatch, Event, HttpScheduling, Outcome, RequestClass, RequestOut, Response, Runner};
use push_bot_data::PushBot;
use serde_json::json;

#[path = "page_loading/pages.rs"]
mod pages;
#[path = "page_loading/phone.rs"]
mod phone;
#[path = "page_loading/server.rs"]
mod server;

use pages::{Kept, Page, PAGES};

const READ_MS: f64 = 550.0;
const FILE_MS: f64 = 3.0;
const PHONE_MS: f64 = 30.0;
const TOGETHER: usize = 6;
const QUIET_MS: f64 = 300.0;
const SAVE_MS: f64 = 1000.0;
const LIMIT_MS: f64 = 6000.0;
const HELD_MS: f64 = 100.0;
const THREADS: usize = 6;
const A_PAGE_OPENS_BY: &str = "Event::Navigate(path) to the root view, in the running app";

type Saved = BTreeMap<String, Vec<u8>>;

#[derive(Clone, Copy, PartialEq)]
enum State {
    Waiting,
    Held,
    Running(f64),
}

struct Job {
    out: RequestOut,
    state: State,
    behind_phone_since: Option<f64>,
}

#[derive(Debug, Clone)]
struct Asked {
    ticket: String,
    start: f64,
    end: f64,
    http: bool,
    what: String,
}

struct Phone {
    r: Runner<PushBot>,
    jobs: Vec<Job>,
    now: f64,
    log: Vec<Asked>,
    files: Saved,
    store: Saved,
    silent: bool,
    unknown: BTreeSet<String>,
    held_too_long: Vec<String>,
}

fn plan() -> Plan {
    static PLAN: OnceLock<Plan> = OnceLock::new();
    PLAN.get_or_init(|| contract::compile_path(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../app.contract")).expect("app.contract compiles"))
        .clone()
}

fn class(job: &RequestOut) -> RequestClass {
    match job.class {
        RequestClass::Local => RequestClass::Local,
        RequestClass::Read | RequestClass::Parallel(_) if job.request.is_plain_http() => job.class,
        _ => RequestClass::Ordered,
    }
}

fn waits_for(own: RequestClass, before: RequestClass) -> bool {
    match own {
        RequestClass::Read => !matches!(before, RequestClass::Read | RequestClass::Local),
        RequestClass::Local => before != RequestClass::Read,
        RequestClass::Parallel(m) => before != RequestClass::Parallel(m),
        RequestClass::Ordered => true,
    }
}

fn beside(job: &Job) -> bool {
    !matches!(job.out.request.http, HttpScheduling::Ordered) || job.out.request.independent_continuation.is_some()
}

fn is_http(job: &Job) -> bool {
    job.out.request.url.starts_with("http")
}

fn printing() -> bool {
    std::env::var_os("PAGE_LOADING_PRINT").is_some()
}

fn print(title: &str, log: &[Asked], texts: &str) {
    let mut out = format!("== {title}\n");
    for a in log {
        out += &format!("{:>7} {:>7} {}\n", a.start, a.end, a.what);
    }
    println!("{out}   shows: {texts}");
}

fn session(user: &str) -> Saved {
    let session = format!(r#"{{"accessToken":"a","refreshToken":"r","accessExpiresAt":9999999999999{user}}}"#);
    [("session".to_string(), session.into_bytes())].into_iter().collect()
}

fn signed_in() -> Saved {
    session(r#","userId":"u1""#)
}

fn home(store: Saved, files: Saved) -> Phone {
    let mut p = Phone::start(store, files);
    p.settle();
    assert!(p.shown("bots-home-scroll"), "home is full");
    p.log.clear();
    p
}

fn each<T: Send>(pages: &[&'static Page], work: impl Fn(&'static Page) -> T + Sync) -> Vec<(&'static Page, T)> {
    let next = AtomicUsize::new(0);
    let done = Mutex::new(vec![]);
    std::thread::scope(|scope| {
        for _ in 0..THREADS {
            scope.spawn(|| {
                while let Some(page) = pages.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let result = work(page);
                    done.lock().expect("no panic held it").push((*page, result));
                }
            });
        }
    });
    let mut done = done.into_inner().expect("no panic held it");
    done.sort_by_key(|(page, _)| page.name);
    done
}

struct Opening {
    log: Vec<Asked>,
    unknown: BTreeSet<String>,
    held_too_long: Vec<String>,
}

fn openings() -> &'static [(&'static Page, Opening)] {
    static OPENINGS: OnceLock<Vec<(&'static Page, Opening)>> = OnceLock::new();
    OPENINGS.get_or_init(|| {
        each(&PAGES.iter().collect::<Vec<_>>(), |page| {
            let mut p = home(signed_in(), Saved::new());
            p.open(page.path);
            p.settle();
            if printing() {
                print(&format!("{} {} rounds={}", page.name, page.path, chain(&p.log).len()), &p.log, &p.texts());
            }
            Opening {
                log: p.log,
                unknown: p.unknown,
                held_too_long: p.held_too_long,
            }
        })
    })
}

fn twice(log: &[Asked]) -> Vec<&str> {
    let mut seen = BTreeSet::new();
    let mut twice = vec![];
    for a in log.iter().filter(|a| a.what.starts_with("GET ")) {
        if !seen.insert(a.what.as_str()) {
            twice.push(a.what.as_str());
        }
    }
    twice
}
fn chain(log: &[Asked]) -> Vec<&Asked> {
    let http: Vec<&Asked> = log.iter().filter(|a| a.http).collect();
    let mut chains: Vec<Vec<&Asked>> = vec![];
    for a in &http {
        let mut chain = chains
            .iter()
            .filter(|c| c.last().is_some_and(|b| b.end <= a.start))
            .max_by_key(|c| c.len())
            .cloned()
            .unwrap_or_default();
        chain.push(a);
        chains.push(chain);
    }
    chains.into_iter().max_by_key(Vec::len).unwrap_or_default()
}

fn none(failures: Vec<String>) {
    assert!(failures.is_empty(), "\n{}\n", failures.join("\n"));
}

#[test]
fn every_route_has_an_entry() {
    let contract = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../app.contract")).expect("app.contract");
    let routes = contract
        .split("\nroutes nav\n")
        .nth(1)
        .and_then(|rest| rest.split("\ncomponent ").next())
        .expect("routes");
    let declared: BTreeSet<&str> = routes
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            match words.next()? {
                "tab" => words.next(),
                name => Some(name),
            }
        })
        .collect();
    let listed: BTreeSet<&str> = PAGES.iter().map(|page| page.name).collect();
    assert_eq!(declared, listed, "app.contract routes and tests/page_loading/pages.rs");
    assert_eq!(listed.len(), PAGES.len(), "a page stands twice");
}

#[test]
fn one_opening_asks_each_address_once() {
    let mut failures = vec![];
    for (page, opening) in openings() {
        failures.extend(opening.unknown.iter().map(|url| format!("{}: server.rs has no answer for {url}", page.name)));
        failures.extend(twice(&opening.log).into_iter().map(|what| format!("{}: asked twice: {what}", page.name)));
    }
    none(failures);
}

#[test]
fn no_page_needs_more_rounds_than_written() {
    let mut failures = vec![];
    for (page, opening) in openings() {
        let chain = chain(&opening.log);
        if chain.len() > page.rounds {
            let waits: Vec<&str> = chain.iter().map(|a| a.what.as_str()).collect();
            failures.push(format!(
                "{}: {} rounds, written {}: {}",
                page.name,
                chain.len(),
                page.rounds,
                waits.join(" then ")
            ));
        }
        failures.extend(
            opening
                .held_too_long
                .iter()
                .map(|what| format!("{}: held over 100 ms behind a phone call or a file: {what}", page.name)),
        );
    }
    none(failures);
}

#[test]
fn a_page_opened_before_shows_its_kept_view() {
    let kept: Vec<&Page> = PAGES.iter().filter(|page| matches!(page.kept, Kept::Yes)).collect();
    let results = each(&kept, |page| {
        let mut first = home(signed_in(), Saved::new());
        for path in page.from.into_iter().chain([page.path]) {
            first.open(path);
            first.settle();
        }
        first.run(SAVE_MS);
        let mut p = home(first.store, first.files);
        p.silent = true;
        p.open(page.path);
        p.run(50.0);
        if printing() {
            print(&format!("kept {}", page.name), &p.log, &p.texts());
        }
        page.spinner.iter().filter(|id| p.shown(id)).copied().collect::<Vec<_>>()
    });
    none(
        results
            .into_iter()
            .filter(|(_, ids)| !ids.is_empty())
            .map(|(page, ids)| format!("{}: spinner {ids:?}", page.name))
            .collect(),
    );
}

#[test]
fn the_second_start_shows_home_at_once() {
    for user in [r#","userId":"u1""#, ""] {
        let mut first = home(session(user), Saved::new());
        if user.is_empty() {
            first = home(first.store, first.files);
        }
        let mut p = Phone::start(first.store, first.files);
        p.silent = true;
        p.run(100.0);
        assert!(p.shown("bots-home-scroll"), "session {user:?}: home is not there after 100 ms: {}", p.texts());
    }
}

#[test]
fn coming_back_to_a_tab_reads_it_once() {
    let mut failures = vec![];
    for (tab, other) in [("tab-my", "tab-bots"), ("tab-bots", "tab-my")] {
        let mut p = home(signed_in(), Saved::new());
        for press in [tab, other] {
            p.tap(press);
            p.settle();
        }
        p.log.clear();
        p.tap(tab);
        p.settle();
        if printing() {
            print(&format!("back to {tab}"), &p.log, &p.texts());
        }
        failures.extend(twice(&p.log).into_iter().map(|what| format!("{tab}: asked twice: {what}")));
    }
    none(failures);
}

const AHEAD: [&str; 7] = [
    "/me/profile",
    "/me/settings",
    "/me/memories",
    "/me/memory-topics",
    "/billing",
    "/materials",
    "/code/sessions",
];

fn reads<'a>(log: &'a [Asked], address: &str) -> Vec<&'a str> {
    let wanted = format!("GET {address}");
    log.iter()
        .map(|a| a.what.as_str())
        .filter(|what| what.split('?').next() == Some(wanted.as_str()))
        .collect()
}

#[test]
fn the_tabs_are_read_once_and_quietly_after_home_is_full() {
    let mut first = Phone::start(signed_in(), Saved::new());
    while !first.shown("bots-home-scroll") {
        first.run(50.0);
    }
    for address in AHEAD.iter().filter(|address| **address != "/me/profile") {
        assert!(reads(&first.log, address).is_empty(), "{address} before home is full");
    }

    let mut p = home(signed_in(), Saved::new());
    p.run(5000.0);
    if printing() {
        print("ahead", &p.log, &p.texts());
    }
    for address in AHEAD {
        assert_eq!(reads(&p.log, address).len(), 1, "{address}: {:?}", p.log);
    }

    p.log.clear();
    for press in ["tab-my", "tab-bots"] {
        p.tap(press);
        p.settle();
    }
    p.run(5000.0);
    for address in ["/materials", "/code/sessions"] {
        assert!(reads(&p.log, address).is_empty(), "{address} again");
    }
    assert!(twice(&p.log).is_empty(), "asked twice: {:?}", twice(&p.log));

    let mut p = home(signed_in(), Saved::new());
    p.run(5000.0);
    p.silent = true;
    for (tab, spinner) in [
        ("tab-my", "home-loading"),
        ("tab-code", "code-sessions-loading"),
        ("tab-materials", "materials-loading"),
    ] {
        p.tap(tab);
        p.run(50.0);
        assert!(!p.shown(spinner), "{tab}: spinner {spinner}: {}", p.texts());
    }
}
