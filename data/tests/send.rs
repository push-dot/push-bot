use push_bot_data::PushBot;

fn placed_on_a_native_host<D: Send + 'static>() {}

#[test]
fn push_bot_can_be_placed_on_a_native_host() {
    placed_on_a_native_host::<PushBot>();
}
