use crate::app::App;
use crate::shared::utils::catalog::catalog_text;

/// The app language Accept-Language uses: the same value `App::set_language` stored.
pub fn app_language(app: &App) -> &str {
    &app.language
}

/// Catalog text in the app's language, for Rust view models that build screen copy.
pub fn app_text(app: &App, key: &str, values: &[(&str, &str)]) -> String {
    catalog_text(app_language(app), key, values)
}
