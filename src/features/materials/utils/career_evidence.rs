pub const NEEDS_REVIEW: &str = "확인 필요";

pub fn needs_review(status: &str) -> bool {
    status == "PENDING"
}

pub fn status_label(status: &str) -> &'static str {
    if needs_review(status) {
        NEEDS_REVIEW
    } else {
        ""
    }
}
