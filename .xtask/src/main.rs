use pb_xtask::{exact, lint, setup, test, ts_zero};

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
        ["lint"] => {
            let late = lint::late_children::run(&root());
            let settle = lint::settle::run(&root());
            if late == ExitCode::SUCCESS && settle == ExitCode::SUCCESS {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        ["exact", rest @ ..] => exact::run(&root(), rest),
        ["test"] => test::run(&root()),
        ["setup", rest @ ..] => setup::run_verb(&root(), &[&["setup"][..], rest].concat()),
        [verb @ ("install" | "check" | "bump"), rest @ ..] => {
            setup::run_verb(&root(), &[&[*verb][..], rest].concat())
        }
        ["ts-zero", flags @ ..] => ts_zero::run(&root(), flags),
        _ => {
            eprintln!("usage: xtask lint [late-children|settle] | ts-zero [--list] [--strict] | exact <exact.mjs args> | test | setup|install|check|bump");
            ExitCode::from(2)
        }
    }
}
