use yio_compiler::build::{pack_components, Component, PackResult};
use yio_compiler::diag::BuildFailure;
use yio_core::input::{PointerEvent, PointerKind};
use yio_core::scroll::WheelEvent;
use yio_core::stage::Stage;
use yio_core::style::resolved::OverflowMode;

fn pack_panel(rule: &str, inline: &str) -> Result<PackResult, BuildFailure> {
    pack_components(&[Component {
        name: "panel".into(),
        html_rel: "panel.html".into(),
        src: format!(
            r#"<style>.panel {{ width:100px; height:100px; {rule} }}</style>
            <div class="panel" style="{inline}"><button style="display:block;width:300px;height:300px"></button></div>"#
        ),
    }])
}

#[test]
fn invalid_overflow_blocks_packaging_in_rules_and_inline_styles() {
    for css in [
        "overflow-y:hidden auto",
        "overflow-x:auto hidden",
        "overflow:auto scroll hidden",
        "overflow:hidden clip",
        "overflow:",
    ] {
        for (rule, inline) in [(css, ""), ("", css)] {
            let failure = pack_panel(rule, inline).expect_err(css);
            assert!(
                failure
                    .diagnostics
                    .iter()
                    .any(|d| d.code == "FenceBadCssValue"
                        && d.file == "panel.html"
                        && d.message.contains("overflow")),
                "{css}: {failure:?}"
            );
        }
    }
}

#[test]
fn overflow_hidden_auto_clips_horizontally_and_scrolls_vertically() {
    for (rule, inline) in [
        ("overflow:hidden auto", ""),
        ("overflow-x:hidden; overflow-y:auto", ""),
        ("overflow-x:scroll", "overflow:hidden auto"),
        ("overflow:scroll auto", "overflow-x:hidden"),
        (
            "--axes:scroll auto",
            "overflow:var(--axes); overflow-x:hidden",
        ),
    ] {
        let panel = pack_panel(rule, inline).unwrap();
        let mut stage = Stage::new((400.0, 400.0)).unwrap();
        let root = stage.create_root("div", "").unwrap();
        stage.load_package("ui", &panel.bytes).unwrap();
        let view = stage.instantiate("ui", "panel").unwrap();
        stage.append_child(root, view).unwrap();
        stage.tick_and_render();
        let scene = stage.scene.as_ref().unwrap();
        let node = scene.get(view).unwrap();
        assert_eq!(
            (node.style.overflow_x, node.style.overflow_y),
            (OverflowMode::Hidden, OverflowMode::Auto)
        );
        let child = node.children[0];
        assert_eq!(yio_core::hit::hit_test(scene, (40.0, 80.0)), Some(child));
        assert_ne!(yio_core::hit::hit_test(scene, (110.0, 80.0)), Some(child));

        stage.set_wheel_input(&[WheelEvent {
            x: 40.0,
            y: 80.0,
            delta_x: -1.0,
            delta_y: -1.0,
        }]);
        stage.advance_time(0.016);
        stage.tick_and_render();
        let (x, wheel_y) = stage.get_scroll_pos(view).unwrap();
        assert_eq!(x, 0.0);
        assert!(wheel_y > 0.0);

        stage.set_scroll_pos(view, 0.0, 0.0, false);
        let down = PointerEvent {
            kind: PointerKind::Down,
            button: 0,
            pad: [0; 2],
            touch_id: 1,
            x: 40.0,
            y: 80.0,
        };
        stage.set_input(&[down]);
        stage.tick_and_render();
        stage.set_input(&[PointerEvent {
            kind: PointerKind::Move,
            x: 28.0,
            y: 40.0,
            ..down
        }]);
        stage.advance_time(0.016);
        stage.tick_and_render();
        let (x, touch_y) = stage.get_scroll_pos(view).unwrap();
        assert_eq!(x, 0.0);
        assert!(touch_y > 0.0);
    }
}
