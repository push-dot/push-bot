use url::Url;

pub type ApiPath = (String, Vec<(String, String)>);

fn has_scheme(url: &str) -> bool {
    let Some(colon) = url.find(':') else { return false };
    let mut chars = url[..colon].chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic()) && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
}

pub fn api_path_of(download_url: &str, api_base: &str) -> Option<ApiPath> {
    if download_url.trim().is_empty() {
        return None;
    }
    let base = Url::parse(api_base).ok()?;
    let base_path = base.path().trim_end_matches('/');
    let root = Url::parse(&format!("{}{base_path}/", base.origin().ascii_serialization())).ok()?;
    let url = if has_scheme(download_url) {
        Url::parse(download_url)
    } else {
        root.join(download_url.trim_start_matches('/'))
    }
    .ok()?;
    let prefix = format!("{base_path}/");
    if url.origin() != base.origin() || !url.path().starts_with(&prefix) {
        return None;
    }
    let mut query: Vec<(String, String)> = vec![];
    for (k, v) in url.query_pairs() {
        match query.iter_mut().find(|(key, _)| *key == k) {
            Some(kept) => kept.1 = v.into_owned(),
            None => query.push((k.into_owned(), v.into_owned())),
        }
    }
    Some((url.path()[prefix.len()..].to_string(), query))
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "https://api.test/api/v1";

    #[test]
    fn a_download_url_resolves_under_the_api_relative_or_absolute_and_nowhere_else() {
        assert_eq!(
            api_path_of("/conversations/c1/artifacts/a.pdf?v=2", BASE),
            Some(("conversations/c1/artifacts/a.pdf".into(), vec![("v".into(), "2".into())]))
        );
        assert_eq!(
            api_path_of("https://api.test/api/v1/conversations/c1/artifacts/a.pdf", BASE).unwrap().0,
            "conversations/c1/artifacts/a.pdf"
        );
        assert_eq!(api_path_of("https://cdn.example/a.pdf", BASE), None);
        assert_eq!(api_path_of("https://api.test/other/a.pdf", BASE), None);
        assert_eq!(api_path_of("  ", BASE), None);
    }
}
