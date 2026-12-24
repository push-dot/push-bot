use crate::app::App;
use crate::shared::utils::catalog::catalog_text;

pub fn app_language(app: &App) -> &str {
    &app.language
}

pub fn app_text(app: &App, key: &str, values: &[(&str, &str)]) -> String {
    catalog_text(app_language(app), key, values)
}
