mod common;

use yio_compiler::build::{pack_components, Component};
use yio_core::input::{KeyEvent, KEY_RETURN};
use yio_core::scene::{dialog, NodeId};
use yio_core::stage::Stage;

fn press(stage: &mut Stage, code: u32) {
    for is_down in [true, false] {
        stage.set_key_input(&[KeyEvent {
            key_code: code,
            modifiers: 0,
            is_down,
            pad: [0; 2],
        }]);
        stage.tick_and_render();
    }
}

#[test]
fn nested_dialogs_restore_the_opener_even_when_the_inner_dialog_is_removed() {
    let source = r#"<style>div {display:flex; flex-direction:column;} button {width:72px; height:24px;}</style><div>
        <button id="launcher" data-open-dialog="first">Open</button>
        <button id="background">Other</button>
        <div role="dialog" id="first" aria-modal="true" hidden>
          <button id="second-opener" data-open-dialog="second">Next</button>
          <button id="close-first" data-close-dialog>Back</button>
        </div>
        <div role="dialog" id="second" aria-modal="true" hidden><span>Empty dialog</span></div>
    </div>"#;
    let packed = pack_components(&[Component {
        name: "card".into(),
        html_rel: "card.html".into(),
        src: source.into(),
    }])
    .unwrap();
    let mut stage = Stage::new((320., 200.)).unwrap();
    common::register_museum_fonts(&mut stage);
    let root = stage.create_root("div", "").unwrap();
    stage.load_package("set", &packed.bytes).unwrap();
    let page = stage.instantiate("set", "card").unwrap();
    stage.append_child(root, page).unwrap();
    stage.tick_and_render();
    let find = |id| {
        stage
            .scene
            .as_ref()
            .unwrap()
            .find_node_by_id_in_subtree(page, id)
            .unwrap()
    };
    let (launcher, first, second_opener, second, background) = (
        find("launcher"),
        find("first"),
        find("second-opener"),
        find("second"),
        find("background"),
    );
    let state = |stage: &Stage| -> (Option<NodeId>, Option<NodeId>) {
        let scene = stage.scene.as_ref().unwrap();
        (dialog::active(scene), scene.focused_node)
    };
    stage.request_focus(launcher);
    stage.tick_and_render();
    press(&mut stage, KEY_RETURN);
    assert_eq!(state(&stage), (Some(first), Some(second_opener)));
    press(&mut stage, KEY_RETURN);
    assert_eq!(state(&stage), (Some(second), Some(second)));
    stage.request_focus(background);
    stage.tick_and_render();
    assert_eq!(state(&stage), (Some(second), Some(second)));
    stage.remove_node(second);
    stage.tick_and_render();
    assert_eq!(state(&stage), (Some(first), Some(second_opener)));
    stage.remove_node(first);
    stage.tick_and_render();
    assert_eq!(state(&stage), (None, Some(launcher)));
}

#[test]
fn invalid_dialog_relations_stop_packaging_at_the_author_attribute() {
    for markup in [
        r#"<button data-open-dialog="missing">open</button>"#,
        r#"<div id="wrong"></div><button data-open-dialog="wrong">open</button>"#,
        r#"<button data-close-dialog>close</button>"#,
        r#"<div role="dialog" aria-modal="yes"></div>"#,
    ] {
        let error = pack_components(&[Component {
            name: "card".into(),
            html_rel: "ui/card.html".into(),
            src: format!("\n{markup}"),
        }])
        .expect_err("invalid modal relation built");
        let diag = error
            .diagnostics
            .iter()
            .find(|d| d.code == "InvalidAriaRelation")
            .unwrap();
        assert_eq!((diag.file.as_str(), diag.line), ("ui/card.html", 2));
        assert!(diag.column > 1);
    }
}
