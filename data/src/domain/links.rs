use super::constants::PUSH_WEB_URL;
use super::docs::PostingLinks;
use super::text::encode_uri_component;

pub fn posting_links(posting_id: &str) -> PostingLinks {
    let id = encode_uri_component(posting_id);
    PostingLinks {
        app: format!("push://postings/{id}"),
        web: format!("{PUSH_WEB_URL}/postings/{id}"),
    }
}

pub fn jobs_links() -> PostingLinks {
    PostingLinks {
        app: "push://jobs".into(),
        web: format!("{PUSH_WEB_URL}/jobs"),
    }
}

pub fn postings_links() -> PostingLinks {
    PostingLinks {
        app: "push://postings".into(),
        web: format!("{PUSH_WEB_URL}/postings"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn links(app: &str, web: &str) -> PostingLinks {
        PostingLinks {
            app: app.into(),
            web: web.into(),
        }
    }

    #[test]
    fn a_posting_opens_in_the_push_app_first_and_on_the_web_as_a_fallback() {
        assert_eq!(
            posting_links("p1"),
            links("push://postings/p1", "https://push-fo-web.youngjoon568.workers.dev/postings/p1")
        );
    }

    #[test]
    fn a_posting_id_stays_one_path_segment_so_a_card_cannot_point_the_link_at_another_page_or_query() {
        assert_eq!(
            posting_links("../me?x=1#y"),
            links(
                "push://postings/..%2Fme%3Fx%3D1%23y",
                "https://push-fo-web.youngjoon568.workers.dev/postings/..%2Fme%3Fx%3D1%23y"
            )
        );
    }

    #[test]
    fn the_jobs_list_opens_in_the_push_app_first_and_on_the_web_as_a_fallback() {
        assert_eq!(jobs_links(), links("push://jobs", "https://push-fo-web.youngjoon568.workers.dev/jobs"));
    }

    #[test]
    fn the_posting_list_opens_in_the_push_app_first_and_on_the_web_as_a_fallback() {
        assert_eq!(
            postings_links(),
            links("push://postings", "https://push-fo-web.youngjoon568.workers.dev/postings")
        );
    }
}
