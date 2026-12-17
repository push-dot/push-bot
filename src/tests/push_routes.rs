use std::path::Path;

use exact_kernel::Kernel;
use exact_runner::Runner;

#[test]
fn direct_code_and_chat_push_paths_are_admitted_unchanged() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../app.contract");
    let plan = contract::compile_path(&file).expect("app.contract compiles");
    let r = Runner::boot(plan, push_bot_data::PushBot::default(), Kernel::with_monospace(), Default::default(), "/").expect("the app boots");
    assert_eq!(r.admitted_external("/code/s1"), Some("/code/s1".to_owned()));
    assert_eq!(r.admitted_external("/bots/b1"), Some("/bots/b1".to_owned()));
    assert_eq!(r.admitted_external("/code/s1?from=push#top"), Some("/code/s1?from=push".to_owned()));
}
