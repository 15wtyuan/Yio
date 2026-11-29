use yio_compiler::build::{pack_components, Component};
use yio_core::asset::{read_package, ControlInit};
use yio_core::scene::NodeKind;

fn page(form: &str) -> Component {
    Component {
        name: "profile".into(),
        html_rel: "profile.html".into(),
        src: format!("<style>.fields{{display:flex}} input,textarea{{width:100px;height:40px}}</style>\n<div class='fields'>{form}</div>"),
    }
}

#[test]
fn native_inputs_round_trip_values_without_extra_paint_nodes() {
    let packed = pack_components(&[page(
        "<input type='text' value='A&#10;中' maxlength='0' readonly='false' placeholder='名字'>\
         <textarea>\n A  &amp; 中\n&lt;b&gt; </textarea>",
    )])
    .unwrap();
    let package = read_package(&packed.bytes).unwrap();
    let nodes = &package.components["profile"].nodes;
    assert_eq!(nodes.len(), 3);
    assert_eq!(nodes[1].kind, NodeKind::TextField);
    let Some(ControlInit::TextField(one)) = &nodes[1].control_init else {
        panic!()
    };
    assert_eq!(one.value, "A中");
    assert_eq!(one.placeholder, "名字");
    assert_eq!(one.max_length, Some(0));
    assert!(one.readonly);
    let Some(ControlInit::TextArea(many)) = &nodes[2].control_init else {
        panic!()
    };
    assert_eq!(many.value, " A  & 中\n<b> ");
    assert_eq!(many.max_length, None);
    assert!(!many.readonly && !nodes[2].rich_text_block);
}

#[test]
fn unsupported_text_field_forms_identify_the_source() {
    for form in [
        "<input type='file'>",
        "<input maxlength='-1'>",
        "<textarea value='x'></textarea>",
        "<div role='textbox'></div>",
    ] {
        let diagnostic = pack_components(&[page(form)]).unwrap_err();
        assert!(
            diagnostic
                .diagnostics
                .iter()
                .any(|d| d.file == "profile.html" && d.line == 2),
            "{form}: {diagnostic:?}"
        );
    }
}
