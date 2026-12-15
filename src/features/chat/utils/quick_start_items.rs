use serde_json::Value as Json;

use crate::features::applications::{brand_color, stage_badge, stage_solid, Application, ApplicationStage};
use crate::features::bots::{career_line, time_label};
use crate::shared::utils::constants::ZERO_WIDTH_JOINER;
use crate::shared::utils::names::display_name;
use crate::shared::utils::text::{initial_of, last_graphemes};
use crate::shared::utils::time::Local;

pub const HUB_DOC: &str = "기본 프로필";
pub const HUB_DOC_ID: &str = "hub-profile";
const NEW_OFFER: &str = "새 제안";

#[derive(Debug, Clone, PartialEq)]
pub struct QsPosting {
    pub id: String,
    pub company: String,
    pub title: String,
    pub location: String,
    pub career_min: f64,
    pub career_max: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QsOffer {
    pub id: String,
    pub status: String,
    pub message: String,
    pub created_at: String,
    pub sender_name: String,
    pub posting: Option<(String, String)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QsPerson {
    pub user_id: String,
    pub display_name: String,
    pub headline: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QsDoc {
    pub id: String,
    pub file_name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct QsProfile {
    pub careers: Vec<Json>,
    pub skills: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct QsItem {
    pub id: String,
    pub over: String,
    pub title: String,
    pub sub: String,
    pub meta: String,
    pub body: String,
    pub badge: String,
    pub solid: bool,
    pub mark: String,
    pub mark_icon: String,
    pub color: String,
    pub seg: usize,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct QsSources {
    pub bookmarks: Option<Vec<QsPosting>>,
    pub recent: Option<Vec<QsPosting>>,
    pub applications: Option<Vec<Application>>,
    pub offers: Option<Vec<QsOffer>>,
    pub follows: Option<Vec<QsPerson>>,
    pub profile: Option<QsProfile>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct QsData {
    pub segments: Vec<String>,
    pub items: Vec<QsItem>,
    pub empties: Vec<String>,
}

pub const NEEDS: [(&str, &[&str]); 7] = [
    ("gap", &["bookmarks", "recent"]),
    ("fit", &["bookmarks", "recent"]),
    ("boost", &["bookmarks"]),
    ("status", &["applications"]),
    ("reply", &["offers"]),
    ("coffee", &["follows"]),
    ("hub", &["profile"]),
];

fn item(id: &str, title: &str) -> QsItem {
    QsItem {
        id: id.into(),
        title: title.into(),
        ..QsItem::default()
    }
}

fn job(id: &str, company: &str, title: &str) -> QsItem {
    let mark = initial_of(company);
    QsItem {
        over: company.into(),
        mark_icon: if mark.is_empty() { "building".into() } else { String::new() },
        mark,
        color: brand_color(company).into(),
        ..item(id, title)
    }
}

fn person(id: &str, name: &str) -> QsItem {
    let mark = last_graphemes(name, 2);
    let mark = if mark.contains(ZERO_WIDTH_JOINER) { String::new() } else { mark };
    QsItem {
        mark_icon: if mark.is_empty() { "person".into() } else { String::new() },
        mark,
        color: "#1B1F26".into(),
        ..item(id, name)
    }
}

fn place(p: &QsPosting) -> String {
    [Some(p.location.clone()), career_line(Some(p.career_min), p.career_max)]
        .into_iter()
        .flatten()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

fn posting_items(postings: &[QsPosting], preselect: bool) -> Vec<QsItem> {
    postings
        .iter()
        .enumerate()
        .map(|(i, p)| QsItem {
            sub: place(p),
            selected: preselect && i == 0,
            ..job(&p.id, &p.company, &p.title)
        })
        .collect()
}

fn with_seg(items: Vec<QsItem>, seg: usize) -> Vec<QsItem> {
    items.into_iter().map(|i| QsItem { seg, selected: false, ..i }).collect()
}

fn fit_data(s: &QsSources) -> QsData {
    let items = posting_items(s.bookmarks.as_deref().unwrap_or_default(), true);
    let first = format!("북마크 {}", items.len());
    let Some(recent) = &s.recent else {
        return QsData {
            segments: vec![first],
            items,
            empties: vec![String::new()],
        };
    };
    QsData {
        segments: vec![first, "최근 본 공고".into()],
        items: items.into_iter().chain(with_seg(posting_items(recent, false), 1)).collect(),
        empties: vec![String::new(), "최근 본 공고가 없어요.".into()],
    }
}

fn is_active(stage: ApplicationStage) -> bool {
    use ApplicationStage::*;
    matches!(stage, Applied | Screening | Interview | Offer)
}

fn is_preselected(stage: ApplicationStage) -> bool {
    use ApplicationStage::*;
    matches!(stage, Applied | Screening | Interview)
}

fn status_data(s: &QsSources) -> QsData {
    let all: Vec<(bool, QsItem)> = s
        .applications
        .iter()
        .flatten()
        .map(|a| {
            let row = QsItem {
                badge: stage_badge(a.stage).into(),
                solid: stage_solid(a.stage),
                selected: is_preselected(a.stage),
                ..job(&a.id, &a.company, &a.title)
            };
            (is_active(a.stage), row)
        })
        .collect();
    let active: Vec<QsItem> = all.iter().filter(|(active, _)| *active).map(|(_, row)| row.clone()).collect();
    QsData {
        segments: vec![format!("진행 중 {}", active.len()), format!("전체 {}", all.len())],
        empties: vec![String::new(), String::new()],
        items: active.into_iter().chain(with_seg(all.into_iter().map(|(_, row)| row).collect(), 1)).collect(),
    }
}

fn reply_data(s: &QsSources, now: &Local) -> QsData {
    let items = s
        .offers
        .iter()
        .flatten()
        .filter(|o| o.status == "SENT" || o.status == "READ")
        .map(|o| QsItem {
            sub: o.posting.as_ref().map(|(company, title)| format!("{company} · {title}")).unwrap_or_default(),
            badge: if o.status == "SENT" { NEW_OFFER.into() } else { String::new() },
            meta: time_label(&o.created_at, now),
            body: o.message.clone(),
            ..person(&o.id, &o.sender_name)
        })
        .collect();
    QsData { items, ..QsData::default() }
}

fn hub_data(s: &QsSources) -> QsData {
    let count = |text: Option<String>| text.unwrap_or_default();
    QsData {
        items: vec![
            QsItem {
                sub: "한 줄 소개".into(),
                selected: true,
                ..item("headline", "헤드라인")
            },
            QsItem {
                sub: "3~4문장".into(),
                selected: true,
                ..item("intro", "소개")
            },
            QsItem {
                sub: count(s.profile.as_ref().map(|p| format!("{}건", p.careers.len()))),
                ..item("careers", "경력")
            },
            QsItem {
                sub: count(s.profile.as_ref().map(|p| format!("{}개", p.skills.len()))),
                ..item("skills", "기술 스택")
            },
        ],
        ..QsData::default()
    }
}

pub fn items_of(key: &str, s: &QsSources, now: &Local) -> QsData {
    match key {
        "gap" | "fit" => fit_data(s),
        "boost" => QsData {
            items: posting_items(s.bookmarks.as_deref().unwrap_or_default(), true),
            ..QsData::default()
        },
        "status" => status_data(s),
        "reply" => reply_data(s, now),
        "coffee" => QsData {
            items: s
                .follows
                .iter()
                .flatten()
                .enumerate()
                .map(|(i, p)| QsItem {
                    sub: p.headline.clone(),
                    selected: i == 0,
                    ..person(&p.user_id, &p.display_name)
                })
                .collect(),
            ..QsData::default()
        },
        "hub" => hub_data(s),
        _ => QsData::default(),
    }
}

pub fn picked_of(items: &[QsItem], ids: &[String]) -> Vec<QsItem> {
    ids.iter().filter_map(|id| items.iter().find(|i| i.id == *id).cloned()).collect()
}

pub fn doc_choices(docs: &[QsDoc]) -> Vec<(String, String)> {
    std::iter::once((HUB_DOC_ID.to_string(), HUB_DOC.to_string()))
        .chain(docs.iter().map(|d| (d.id.clone(), display_name(&d.file_name).to_string())))
        .collect()
}
