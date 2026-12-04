pub mod app;
pub mod auth;
pub mod contract;
pub mod domain;
pub mod infra;
pub mod terms;
#[cfg(test)]
mod testing;
#[cfg(test)]
mod tests;

#[allow(dead_code, clippy::all)]
mod shapes {
    include!(concat!(env!("OUT_DIR"), "/shapes.rs"));
}

use exact_runner::{DataError, DataSource, Value};

pub const RUST_SOURCES: &[&str] = &["termsDocument"];

#[derive(Default)]
pub struct PushBot;

impl DataSource for PushBot {
    fn grants(&self) -> &str {
        concat!("net.fetch ", env!("PUSH_BOT_API_ORIGIN"))
    }

    fn query(&mut self, source: &str, args: &[Value]) -> Result<Value, DataError> {
        match source {
            "termsDocument" => Ok(terms::terms_document(args)),
            _ => Err(DataError::UnknownSource(source.into())),
        }
    }
}
