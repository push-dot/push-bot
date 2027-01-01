use exact_runner::{DataError, Value};

use crate::{app, features};

pub fn shape(language: &str, source: &str, reply: app::flow::Reply) -> Result<Value, DataError> {
    if features::github::SOURCES.contains(&source) {
        features::github::shape(reply)
    } else if features::bots::SOURCES.contains(&source) {
        features::bots::shape(reply)
    } else if features::my::SOURCES.contains(&source) {
        features::my::shape(reply)
    } else if features::billing::SOURCES.contains(&source) {
        features::billing::shape(reply)
    } else if features::code::SOURCES.contains(&source) {
        features::code::shape(reply)
    } else if features::vault::SOURCES.contains(&source) {
        features::vault::shape(language, reply)
    } else if features::chat::SOURCES.contains(&source) {
        features::chat::shape(reply)
    } else if app::library::owns(source) {
        app::library::shape(reply)
    } else {
        features::auth::shape(reply)
    }
}
