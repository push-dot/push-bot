use crate::shared::utils::catalog::catalog_text;

pub fn needs_review(status: &str) -> bool {
    status == "PENDING"
}

pub fn status_label(language: &str, status: &str) -> String {
    if needs_review(status) {
        catalog_text(language, "materials.evidence.needsReview", &[])
    } else {
        String::new()
    }
}
