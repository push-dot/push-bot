use std::path::Path;

use exact_kernel::{Kernel, PropId};
use exact_runner::Runner;

#[test]
fn the_app_root_ends_its_layout_at_the_keyboard_so_bottom_bars_ride_it() {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../app.contract");
    let plan = contract::compile_path(&file).expect("app.contract compiles");
    let r = Runner::boot(plan, push_bot_data::PushBot::default(), Kernel::with_monospace(), Default::default(), "/").expect("the app boots");
    let key = r.kernel().find_by_test_id("root")[0];
    assert_eq!(
        r.kernel().node_by_key(key).unwrap().props.str(PropId::InteractiveWidget),
        Some("resizes-content")
    );
}
