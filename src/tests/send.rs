use push_bot_data::PushBot;

fn placed_on_a_native_host<D: Send + 'static>() {}

#[test]
fn push_bot_can_be_placed_on_a_native_host() {
    placed_on_a_native_host::<PushBot>();
}

#[test]
fn the_app_state_and_every_flow_a_source_starts_can_go_with_it() {
    placed_on_a_native_host::<push_bot_data::app::App>();
    placed_on_a_native_host::<Box<dyn push_bot_data::infra::flow::Flow>>();
    placed_on_a_native_host::<push_bot_data::features::chat::Chat>();
}
