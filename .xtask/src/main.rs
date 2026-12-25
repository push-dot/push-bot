use pb_xtask::{
    a2ui_gen, exact, gate_proxy, licenses, lint, setup, sync_legal, sync_tokens, test, ts_zero,
};

use std::path::PathBuf;
use std::process::ExitCode;

fn root() -> PathBuf {
    std::env::var_os("XTASK_ROOT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(".."))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["lint", "late-children"] => lint::late_children::run(&root()),
        ["lint", "settle"] => lint::settle::run(&root()),
        ["lint", "fetch-guard"] => lint::fetch_guard::run(&root()),
        ["lint", "glass"] => lint::glass::run(&root()),
        ["lint", "edge"] => lint::edge::run(&root()),
        ["lint", "names"] => lint::names::run(&root()),
        ["lint", "comments"] => lint::comments::run(&root()),
        ["lint", "structure"] => lint::structure::run(&root()),
        ["lint", "branch"] => lint::branch::run(None),
        ["lint", "branch", name] => lint::branch::run(Some(name)),
        ["lint"] => {
            let late = lint::late_children::run(&root());
            let settle = lint::settle::run(&root());
            let fetch_guard = lint::fetch_guard::run(&root());
            let glass = lint::glass::run(&root());
            let edge = lint::edge::run(&root());
            let names = lint::names::run(&root());
            let comments = lint::comments::run(&root());
            let structure = lint::structure::run(&root());
            let branch = lint::branch::run(None);
            if [
                late,
                settle,
                fetch_guard,
                glass,
                edge,
                names,
                comments,
                structure,
                branch,
            ]
            .iter()
            .all(|c| *c == ExitCode::SUCCESS)
            {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        ["exact", rest @ ..] => exact::run(&root(), rest),
        ["test"] => test::run(&root()),
        ["a2ui-gen", flags @ ..] => a2ui_gen::run(&root(), flags.contains(&"--write")),
        ["licenses", rest @ ..] => licenses::run(&root(), rest).unwrap_or_else(|message| {
            eprintln!("{message}");
            ExitCode::FAILURE
        }),
        ["gate-proxy"] => gate_proxy::run(),
        ["sync", which @ ("legal" | "tokens"), flags @ ..] => {
            let write = flags.contains(&"--write");
            let done = if *which == "legal" {
                sync_legal::run(&root(), write)
            } else {
                sync_tokens::run(&root(), write)
            };
            done.unwrap_or_else(|message| {
                eprintln!("{message}");
                ExitCode::FAILURE
            })
        }
        ["setup", rest @ ..] => setup::run_verb(&root(), &[&["setup"][..], rest].concat()),
        [verb @ ("install" | "check" | "bump"), rest @ ..] => {
            setup::run_verb(&root(), &[&[*verb][..], rest].concat())
        }
        ["ts-zero", flags @ ..] => ts_zero::run(&root(), flags),
        _ => {
            eprintln!("usage: xtask lint [late-children|settle|fetch-guard|glass|edge|names|comments|structure|branch [name]] | ts-zero [--list] [--strict] | exact <exact.mjs args> | test | setup|install|check|bump | sync legal|tokens [--write] | gate-proxy | a2ui-gen [--write] | licenses <cargo-about.json>");
            ExitCode::from(2)
        }
    }
}
