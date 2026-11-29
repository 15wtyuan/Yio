mod common;

use yio_compiler::build::{pack_components, Component};
use yio_core::input::{KeyEvent, KEY_LEFT, KEY_RIGHT};
use yio_core::stage::Stage;

#[test]
fn first_frame_and_each_tab_key_show_only_the_active_panel() {
    let html = r#"<style>[role=tablist]{display:flex;flex-direction:row}
        button {width:80px;height:24px} [role=tabpanel]{height:20px}</style>
        <div><div role="tablist"><button id="first" role="tab" aria-controls="a">A</button>
          <button role="tab" aria-controls="b">B</button></div>
          <div id="a" role="tabpanel"></div>
          <div id="b" role="tabpanel" hidden style="display:flex"></div></div>"#;
    let packed = pack_components(&[Component {
        name: "tabs".into(),
        html_rel: "tabs.html".into(),
        src: html.into(),
    }])
    .unwrap();
    let mut stage = Stage::new((320., 180.)).unwrap();
    common::register_museum_fonts(&mut stage);
    let root = stage.create_root("div", "").unwrap();
    stage.load_package("ui", &packed.bytes).unwrap();
    let page = stage.instantiate("ui", "tabs").unwrap();
    stage.append_child(root, page).unwrap();
    let scene = stage.scene.as_ref().unwrap();
    let [first, a, b] =
        ["first", "a", "b"].map(|id| scene.find_node_by_id_in_subtree(page, id).unwrap());
    let display = |stage: &Stage| {
        [a, b].map(|id| {
            stage
                .scene
                .as_ref()
                .unwrap()
                .get(id)
                .unwrap()
                .style
                .taffy_style
                .display
        })
    };
    use taffy::Display::{Block, Flex, None};
    stage.tick_and_render();
    assert_eq!(display(&stage), [Block, None]);
    stage.request_focus(first);
    for (code, expected) in [(KEY_RIGHT, [None, Flex]), (KEY_LEFT, [Block, None])] {
        for is_down in [true, false] {
            stage.set_key_input(&[KeyEvent {
                key_code: code,
                modifiers: 0,
                is_down,
                pad: [0; 2],
            }]);
            stage.tick_and_render();
            assert_eq!(display(&stage), expected);
        }
    }
}
