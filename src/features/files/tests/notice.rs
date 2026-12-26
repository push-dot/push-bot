use serde_json::Value as Json;

use super::world;
use crate::app::kit::{ask, json as reply};
use crate::app::world::World;
use crate::shapes;

#[test]
fn the_attach_notice_mark_belongs_to_one_account() {
    let (mut w, _) = world(|_| reply(200, Json::Null));
    w.app.user_id = "u1".into();
    let seen = |w: &mut World| ask::<shapes::AttachNotice>(w, "attachNotice", &[]).seen;
    assert!(!seen(&mut w));
    let marked: shapes::Done = ask(&mut w, "markAttachNotice", &[]);
    assert!(marked.ok);
    assert!(seen(&mut w));
    w.app.user_id = "u2".into();
    assert!(!seen(&mut w));
}
