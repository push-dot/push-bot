use std::collections::HashMap;

use crate::features::files::{is_picked, Picked, ScannedUpload};
use crate::features::materials::constants::MAX_ATTACHMENTS;

#[derive(Debug, Clone, PartialEq)]
pub struct Staged {
    pub kind: String,
    pub id: String,
    pub title: String,
    pub file: Option<Picked>,
    pub scan: Option<ScannedUpload>,
}

#[derive(Debug, Default)]
pub struct Stage {
    by_bot: HashMap<String, Vec<Staged>>,
    pub leftover: Vec<String>,
}

impl Stage {
    pub fn stage(&mut self, bot_id: &str, attachment: Staged) {
        let (mut kept, replaced): (Vec<Staged>, Vec<Staged>) = self
            .take(bot_id)
            .into_iter()
            .partition(|a| attachment.file.is_none() && a.file.is_none() && !(a.kind == attachment.kind && a.id == attachment.id));
        self.discard(replaced);
        kept.push(attachment);
        let drop = kept.len().saturating_sub(MAX_ATTACHMENTS);
        let pushed_out: Vec<Staged> = kept.drain(..drop).collect();
        self.discard(pushed_out);
        self.by_bot.insert(bot_id.into(), kept);
    }

    pub fn discard(&mut self, items: impl IntoIterator<Item = Staged>) {
        for item in items {
            self.leftover.extend(item.scan.map(|scan| scan.body_path));
            if let Some(file) = item.file {
                self.forget_file(&file.path);
            }
        }
    }

    pub fn forget_file(&mut self, path: &str) {
        if is_picked(path) {
            self.leftover.push(path.into());
        }
    }

    pub fn unstage(&mut self, bot_id: &str, removed: impl Fn(&Staged) -> bool) {
        let (gone, kept): (Vec<Staged>, Vec<Staged>) = self.take(bot_id).into_iter().partition(removed);
        self.discard(gone);
        if !kept.is_empty() {
            self.by_bot.insert(bot_id.into(), kept);
        }
    }

    pub fn peek(&self, bot_id: &str) -> &[Staged] {
        self.by_bot.get(bot_id).map_or(&[], Vec::as_slice)
    }

    pub fn take(&mut self, bot_id: &str) -> Vec<Staged> {
        self.by_bot.remove(bot_id).unwrap_or_default()
    }

    pub fn clear(&mut self) {
        let staged = std::mem::take(&mut self.by_bot);
        self.discard(staged.into_values().flatten());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn staged(kind: &str, id: &str, title: &str) -> Staged {
        Staged {
            kind: kind.into(),
            id: id.into(),
            title: title.into(),
            file: None,
            scan: None,
        }
    }

    #[test]
    fn a_staged_material_waits_for_its_bot_once_and_is_dropped_on_clear() {
        let mut stage = Stage::default();
        stage.stage("b1", staged("file", "f1", "a"));
        stage.stage("b1", staged("file", "f1", "a2"));
        stage.stage("b1", staged("link", "l1", "b"));
        assert_eq!(stage.peek("b1").iter().map(|a| a.title.as_str()).collect::<Vec<_>>(), ["a2", "b"]);
        assert_eq!(stage.take("b1").len(), 2);
        assert!(stage.peek("b1").is_empty());
        stage.stage("b2", staged("file", "f1", "a"));
        stage.clear();
        assert!(stage.peek("b2").is_empty());
    }

    #[test]
    fn a_picked_file_replaces_the_staged_materials_and_a_material_put_after_it_drops_the_file() {
        let mut stage = Stage::default();
        let file = Picked {
            path: "app:/tmp/picked/1.pdf".into(),
            name: "a.pdf".into(),
            mime_type: "application/pdf".into(),
            size: 3.0,
        };
        stage.stage("b1", staged("link", "l1", "b"));
        stage.stage(
            "b1",
            Staged {
                file: Some(file.clone()),
                ..staged("picked", &file.path, "a.pdf")
            },
        );
        assert_eq!(stage.peek("b1").iter().map(|a| a.kind.as_str()).collect::<Vec<_>>(), ["picked"]);
        stage.stage("b1", staged("posting", "p1", "c"));
        assert_eq!(stage.peek("b1").iter().map(|a| a.kind.as_str()).collect::<Vec<_>>(), ["posting"]);
    }

    #[test]
    fn the_stage_keeps_the_newest_10_materials_as_push_be_refuses_a_message_with_more() {
        let mut stage = Stage::default();
        for i in 1..=11 {
            stage.stage("b1", staged("link", &format!("l{i}"), &i.to_string()));
        }
        let ids: Vec<String> = stage.peek("b1").iter().map(|a| a.id.clone()).collect();
        assert_eq!(ids, (2..=11).map(|i| format!("l{i}")).collect::<Vec<_>>());
    }
}
