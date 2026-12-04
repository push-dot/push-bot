use super::text::encode_uri_component;

pub const PUSH_WEB_URL: &str = "https://push-fo-web.youngjoon568.workers.dev";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PostingLinks {
    pub app: String,
    pub web: String,
}

pub fn posting_links(posting_id: &str) -> PostingLinks {
    let id = encode_uri_component(posting_id);
    PostingLinks {
        app: format!("push://postings/{id}"),
        web: format!("{PUSH_WEB_URL}/postings/{id}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_posting_opens_in_the_push_app_first_and_its_web_page_after() {
        assert_eq!(
            posting_links("p 1"),
            PostingLinks {
                app: "push://postings/p%201".into(),
                web: "https://push-fo-web.youngjoon568.workers.dev/postings/p%201".into()
            }
        );
    }
}
