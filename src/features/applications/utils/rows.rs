use crate::features::applications::constants::BOARD_PALETTE;
use crate::features::materials::is_web_url;
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::number::js_number;
use crate::shared::utils::text::initial_of;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApplicationStage {
    Discovered,
    Preparing,
    Ready,
    Applied,
    Screening,
    Interview,
    Offer,
    Accepted,
    Rejected,
    Withdrawn,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Application {
    pub id: String,
    pub job_id: String,
    pub posting_id: Option<Option<String>>,
    pub source_url: Option<String>,
    pub company: String,
    pub title: String,
    pub stage: ApplicationStage,
    pub applied_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ApplicationRow {
    pub id: String,
    pub source_url: String,
    pub initial: String,
    pub brand: String,
    pub title: String,
    pub meta: String,
    pub badge: String,
    pub solid: bool,
    pub label: String,
}

pub fn posting_id_of(a: &Application) -> String {
    match &a.posting_id {
        None => a.job_id.clone(),
        Some(id) => id.clone().unwrap_or_default(),
    }
}

pub fn source_url_of(a: &Application) -> String {
    a.source_url.clone().filter(|url| !url.is_empty() && is_web_url(url)).unwrap_or_default()
}

pub fn stage_badge_in(language: &str, stage: ApplicationStage) -> String {
    use ApplicationStage::*;
    let key = match stage {
        Discovered | Preparing | Ready => "applications.stage.preparing",
        Applied => "applications.stage.applied",
        Screening => "applications.stage.screening",
        Interview => "applications.stage.interview",
        Offer | Accepted => "applications.stage.passed",
        Rejected => "applications.stage.rejected",
        Withdrawn => "applications.stage.withdrawn",
    };
    catalog_text(language, key, &[])
}

pub fn stage_solid(stage: ApplicationStage) -> bool {
    matches!(stage, ApplicationStage::Offer | ApplicationStage::Accepted)
}

fn not_sent(stage: ApplicationStage) -> bool {
    matches!(stage, ApplicationStage::Discovered | ApplicationStage::Preparing | ApplicationStage::Ready)
}

pub fn applied_only(list: &[Application]) -> Vec<Application> {
    list.iter().filter(|a| a.applied_at.is_some() || !not_sent(a.stage)).cloned().collect()
}

pub fn brand_color(name: &str) -> &'static str {
    let sum: usize = name.chars().map(|c| usize::from(c.encode_utf16(&mut [0; 2])[0])).sum();
    BOARD_PALETTE[sum % BOARD_PALETTE.len()]
}

pub fn month_day(iso: Option<&str>) -> String {
    month_day_in("ko", iso)
}

pub fn month_day_in(language: &str, iso: Option<&str>) -> String {
    let Some(iso) = iso.filter(|i| !i.is_empty()) else { return String::new() };
    let head = String::from_utf16_lossy(&iso.encode_utf16().take(10).collect::<Vec<_>>());
    let mut parts = head.split('-').skip(1).map(js_number);
    let truthy = |n: Option<f64>| n.filter(|n| *n != 0.0 && !n.is_nan());
    match (truthy(parts.next()), truthy(parts.next())) {
        (Some(month), Some(day)) => catalog_text(language, "applications.date", &[("month", &month.to_string()), ("day", &day.to_string())]),
        _ => String::new(),
    }
}

pub fn row_of(a: &Application) -> ApplicationRow {
    row_of_in("ko", a)
}

pub fn row_of_in(language: &str, a: &Application) -> ApplicationRow {
    let badge = stage_badge_in(language, a.stage);
    ApplicationRow {
        id: a.id.clone(),
        source_url: source_url_of(a),
        initial: initial_of(&a.company),
        brand: brand_color(&a.company).into(),
        title: a.title.clone(),
        meta: format!(
            "{} · {}",
            a.company,
            month_day_in(language, Some(a.applied_at.as_deref().unwrap_or(&a.created_at)))
        ),
        badge: badge.clone(),
        solid: stage_solid(a.stage),
        label: format!("{} {} {badge}", a.company, a.title),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ApplicationStage::*;

    fn app(id: &str, stage: ApplicationStage, applied_at: Option<&str>) -> Application {
        Application {
            id: id.into(),
            job_id: "j1".into(),
            posting_id: None,
            source_url: None,
            company: "푸시".into(),
            title: "백엔드".into(),
            stage,
            applied_at: applied_at.map(str::to_string),
            created_at: "2026-10-01T00:00:00Z".into(),
        }
    }

    const APPLIED_AT: Option<&str> = Some("2026-10-14T00:00:00Z");

    #[test]
    fn a_row_initial_takes_a_whole_grapheme_and_falls_back_for_a_zwj_emoji() {
        let mut application = app("emoji", Applied, APPLIED_AT);
        application.company = "🦊 토스".into();
        assert_eq!(row_of(&application).initial, "🦊");
        application.company = "👩‍💻 토스".into();
        assert_eq!(row_of(&application).initial, "");
    }

    #[test]
    fn stage_badges_use_the_push_fe_labels() {
        let stages = [Applied, Screening, Interview, Offer, Accepted, Rejected, Withdrawn, Ready];
        assert_eq!(
            stages.map(|stage| stage_badge_in("ko", stage)),
            ["지원함", "서류", "면접", "합격", "합격", "불합격", "지원 취소", "준비 중"]
        );
        assert_eq!(stage_badge_in("en", Rejected), "Rejected");
        assert_eq!(stage_badge_in("en", Withdrawn), "Withdrawn");
    }

    #[test]
    fn a_withdrawn_badge_is_neutral_and_reads_differently_from_a_rejection() {
        let rejected = row_of_in("ko", &app("r", Rejected, APPLIED_AT));
        let withdrawn = row_of_in("ko", &app("w", Withdrawn, APPLIED_AT));
        assert_eq!((rejected.badge.as_str(), withdrawn.badge.as_str()), ("불합격", "지원 취소"));
        assert_eq!((rejected.solid, withdrawn.solid), (false, false));
        let rejected = row_of_in("en", &app("r", Rejected, APPLIED_AT));
        let withdrawn = row_of_in("en", &app("w", Withdrawn, APPLIED_AT));
        assert_eq!((rejected.badge.as_str(), withdrawn.badge.as_str()), ("Rejected", "Withdrawn"));
        assert_eq!((rejected.solid, withdrawn.solid), (false, false));
    }

    #[test]
    fn only_an_offer_or_an_acceptance_is_a_solid_badge() {
        assert_eq!([Offer, Accepted, Interview].map(stage_solid), [true, true, false]);
    }

    #[test]
    fn keeps_a_sent_application_and_drops_a_draft_that_was_never_applied() {
        let list = [app("sent", Applied, APPLIED_AT), app("draft", Ready, None), app("moved", Interview, None)];
        let ids: Vec<String> = applied_only(&list).into_iter().map(|a| a.id).collect();
        assert_eq!(ids, ["sent", "moved"]);
    }

    #[test]
    fn month_and_day_read_like_fo_mobile_empty_when_the_date_is_missing() {
        assert_eq!(
            [month_day(Some("2026-10-04T00:00:00Z")), month_day(None), month_day(Some("x"))],
            ["10월 4일", "", ""]
        );
    }

    #[test]
    fn a_company_always_gets_the_same_brand_color_from_the_board_palette() {
        assert_eq!(brand_color("푸시"), brand_color("푸시"));
        assert_eq!(
            ["모아페이", "도토리증권", "푸시", "😀랩스"].map(brand_color),
            ["#1864AB", "#343A40", "#D9480F", "#3B5BDB"]
        );
    }

    #[test]
    fn the_row_falls_back_to_the_creation_date_and_reads_as_one_label() {
        let row = row_of(&app("a1", Offer, None));
        assert_eq!(
            (row.meta.as_str(), row.label.as_str(), row.initial.as_str(), row.solid),
            ("푸시 · 10월 1일", "푸시 백엔드 합격", "푸", true)
        );
    }

    #[test]
    fn a_posting_id_is_read_by_job_id_only_from_a_server_that_sends_none() {
        let mut a = app("a1", Applied, APPLIED_AT);
        assert_eq!(posting_id_of(&a), "j1");
        a.posting_id = Some(None);
        assert_eq!(posting_id_of(&a), "");
        a.posting_id = Some(Some("p1".into()));
        assert_eq!(posting_id_of(&a), "p1");
    }

    #[test]
    fn a_stored_address_that_is_not_http_is_no_link() {
        let mut a = app("a1", Applied, APPLIED_AT);
        a.source_url = Some("ftp://x.dev".into());
        assert_eq!(source_url_of(&a), "");
        a.source_url = Some("https://x.dev/jobs/1".into());
        assert_eq!(row_of(&a).source_url, "https://x.dev/jobs/1");
    }
}
