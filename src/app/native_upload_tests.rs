use exact_kernel::PropId;
use exact_runner::{ControlValue, Picked, Runner};
use serde_json::json;

use super::native_tests::{chat_boot, input, press, pump, Wire};
use crate::shared::testing::reply;
use crate::PushBot;

fn file(path: &str, name: &str) -> Picked {
    Picked {
        path: path.into(),
        name: name.into(),
        mime: "application/pdf".into(),
        size: 52.0,
        width: None,
        height: None,
        duration: None,
    }
}

fn plain(runner: &Runner<PushBot>, id: &str) -> String {
    let key = *runner.kernel().find_by_test_id(id).last().unwrap_or_else(|| panic!("no {id}"));
    let mut text = String::new();
    write_text(runner.kernel().node_by_key(key).unwrap(), &mut text);
    text.replace('\u{2060}', "")
}

fn write_text(node: exact_kernel::NodeRef<'_>, text: &mut String) {
    if let Some(part) = node.props.str(PropId::Text) {
        text.push_str(part);
    }
    for child in node.child_nodes() {
        write_text(child, text);
    }
}

fn pick(runner: &mut Runner<PushBot>, wire: &mut Wire, picked: Picked) {
    press(runner, "materials-empty-action");
    pump(runner, wire);
    press(runner, "import-file");
    pump(runner, wire);
    input(runner, "material-input", ControlValue::Files(vec![picked]), true);
    pump(runner, wire);
}

fn release(runner: &mut Runner<PushBot>, wire: &mut Wire) {
    let ticket = wire.held.remove(0);
    runner
        .fulfill(
            ticket,
            reply(
                201,
                json!({ "data": { "id": "s9", "fileName": "이력서.pdf", "mimeType": "application/pdf", "size": 45, "status": "STORED", "jobId": "j9" } }),
            ),
        )
        .unwrap();
    pump(runner, wire);
}

#[test]
fn a_file_picked_while_another_uploads_waits_and_all_go_out_in_pick_order() {
    let paths = ["app:/tmp/picked/1-1.pdf", "app:/tmp/picked/1-2.pdf", "app:/tmp/picked/1-3.pdf"];
    let mut runner = chat_boot();
    runner.set_place("ko-KR", "Asia/Seoul", None).unwrap();
    let mut wire = Wire::default();
    pump(&mut runner, &mut wire);
    press(&mut runner, "tab-materials");
    pump(&mut runner, &mut wire);
    pick(&mut runner, &mut wire, file(paths[0], "resume.pdf"));
    assert_eq!(wire.uploads, 1, "the first upload is the one being held");
    assert_eq!(runner.kernel().find_by_test_id("upload-toast").len(), 1);
    pick(&mut runner, &mut wire, file(paths[1], "notes.pdf"));
    assert_eq!((wire.uploads, wire.held.len()), (1, 1));
    assert_eq!(plain(&runner, "toast"), "올리는 중");
    pick(&mut runner, &mut wire, file(paths[2], "cover.pdf"));
    assert_eq!((wire.uploads, wire.held.len()), (1, 1));
    release(&mut runner, &mut wire);
    release(&mut runner, &mut wire);
    release(&mut runner, &mut wire);
    assert_eq!(wire.uploads, 3);
    assert_eq!(wire.paths, paths.map(str::to_string));
    assert!(wire.held.is_empty());
}
