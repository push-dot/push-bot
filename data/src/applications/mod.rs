mod constants;
mod feed;
#[cfg(test)]
mod tests;
pub mod wire;

use exact_runner::Value;

pub use feed::Feed;

use crate::infra::flow::Flow;

pub const SOURCES: [&str; 2] = ["applications", "moreApplications"];

pub fn flow(source: &str, args: &[Value]) -> Option<Box<dyn Flow>> {
    let epoch = args.first().and_then(Value::as_number).unwrap_or_default();
    Some(match source {
        "applications" => Box::new(feed::Load::new(epoch)),
        "moreApplications" => Box::new(feed::More::new(epoch)),
        _ => return None,
    })
}
