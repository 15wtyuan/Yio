use super::*;
use crate::scene::node::{NodeKind, Rect};
use crate::style::resolved::ResolvedStyle;

fn build_scroll_scene() -> Scene {
    let mut scroll_style = ResolvedStyle::default();
    scroll_style.overflow_y = OverflowMode::Scroll;
    let entries: Vec<(
        Option<usize>,
        NodeKind,
        ResolvedStyle,
        Vec<String>,
        Option<String>,
        bool,
        Option<i32>,
        Option<String>,
        Option<String>,
        Option<String>,
    )> = vec![
        (
            None,
            NodeKind::Container,
            scroll_style.clone(),
            vec![],
            None,
            false,
            None,
            None,
            None,
            None,
        ),
        (
            Some(0),
            NodeKind::Container,
            ResolvedStyle::default(),
            vec![],
            None,
            false,
            None,
            None,
            None,
            None,
        ),
        (
            Some(0),
            NodeKind::Container,
            ResolvedStyle::default(),
            vec![],
            None,
            false,
            None,
            None,
            None,
            None,
        ),
        (
            None,
            NodeKind::Container,
            ResolvedStyle::default(),
            vec![],
            None,
            false,
            None,
            None,
            None,
            None,
        ),
    ];
    let mut s = Scene::build(&entries);
    let root0 = s.roots[0];
    let root1 = s.roots[1];
    let (c0, c1) = {
        let n = s.get(root0).unwrap();
        (n.children[0], n.children[1])
    };
    s.get_mut(root0).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 100.0,
    };
    s.get_mut(c0).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 40.0,
        h: 40.0,
    };
    s.get_mut(c1).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 50.0,
        w: 30.0,
        h: 30.0,
    };
    s.get_mut(root1).unwrap().layout_rect = Rect {
        x: 200.0,
        y: 200.0,
        w: 50.0,
        h: 50.0,
    };
    s
}

fn scroll_container_id(s: &Scene) -> NodeId {
    s.roots[0]
}
fn child_ids(s: &Scene) -> (NodeId, NodeId) {
    let n = s.get(s.roots[0]).unwrap();
    (n.children[0], n.children[1])
}
fn non_scroll_id(s: &Scene) -> NodeId {
    s.roots[1]
}

#[test]
fn content_size_is_children_aabb() {
    let mut s = build_scroll_scene();
    let root0 = scroll_container_id(&s);
    refresh_content_sizes(&mut s);
    let st = s.scroll.get(root0).expect("scroll 容器有 state");
    assert!(
        (st.content_size.0 - 40.0).abs() < 1e-3 && (st.content_size.1 - 80.0).abs() < 1e-3,
        "content_size = (40, 80)，got {:?}",
        st.content_size
    );
}

#[test]
fn content_aabb_skips_zero_size_whitespace_kids() {
    let mut s = build_scroll_scene();
    let root0 = scroll_container_id(&s);
    let (c0, c1) = child_ids(&s);
    s.get_mut(root0).unwrap().style.overflow_x = OverflowMode::Auto;
    s.get_mut(root0).unwrap().style.overflow_y = OverflowMode::Visible;
    s.get_mut(c0).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 10.0,
        w: 150.0,
        h: 40.0,
    };
    s.get_mut(c1).unwrap().layout_rect = Rect {
        x: 150.0,
        y: 10.0,
        w: 150.0,
        h: 40.0,
    };
    let ws_scene = Scene::build(&[(
        None,
        NodeKind::TextNode,
        ResolvedStyle::default(),
        vec![],
        None,
        false,
        None,
        None,
        None,
        None,
    )]);
    let ws_kid = ws_scene.roots[0];
    s.get_mut(root0).unwrap().children.push(ws_kid);
    s.get_mut(ws_kid).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 0.0,
        h: 0.0,
    };
    refresh_content_sizes(&mut s);
    let st = s.scroll.get(root0).unwrap();
    assert!(
        (st.content_size.1 - 40.0).abs() < 1e-3,
        "零尺寸子节点不应进 content AABB：content.h 应=40，got {}",
        st.content_size.1
    );
}

#[test]
fn viewport_and_overlap_from_geometry() {
    let mut s = build_scroll_scene();
    let root0 = scroll_container_id(&s);
    refresh_content_sizes(&mut s);
    let st = s.scroll.get(root0).unwrap();
    assert!((st.viewport_size.0 - 100.0).abs() < 1e-3);
    assert!((st.viewport_size.1 - 100.0).abs() < 1e-3);
    assert_eq!(st.overlap, (0.0, 0.0));
}

#[test]
fn overlap_clamps_negative_to_zero() {
    let mut s = build_scroll_scene();
    let root0 = scroll_container_id(&s);
    refresh_content_sizes(&mut s);
    let st = s.scroll.get(root0).unwrap();
    assert_eq!(st.overlap, (0.0, 0.0));
}

#[test]
fn overlap_positive_when_content_exceeds_viewport() {
    let mut s = build_scroll_scene();
    let root0 = scroll_container_id(&s);
    let (c0, c1) = child_ids(&s);
    s.get_mut(c0).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 40.0,
        h: 40.0,
    };
    s.get_mut(c1).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 30.0,
        h: 200.0,
    };
    refresh_content_sizes(&mut s);
    let st = s.scroll.get(root0).unwrap();
    assert!(
        (st.overlap.0 - 0.0).abs() < 1e-3 && (st.overlap.1 - 100.0).abs() < 1e-3,
        "overlap y = 100，got {:?}",
        st.overlap
    );
}

#[test]
fn non_scroll_node_has_no_state() {
    let mut s = build_scroll_scene();
    let root1 = non_scroll_id(&s);
    refresh_content_sizes(&mut s);
    assert!(s.scroll.get(root1).is_none(), "非 scroll 节点无 state");
}

#[test]
fn capable_and_effective_semantics() {
    assert!(capable(OverflowMode::Scroll));
    assert!(capable(OverflowMode::Auto));
    assert!(!capable(OverflowMode::Visible));
    assert!(!capable(OverflowMode::Hidden));
    assert!(
        effective(OverflowMode::Scroll, 10.0, 100.0),
        "Scroll 即使 content<viewport 仍可滚"
    );
    assert!(
        effective(OverflowMode::Auto, 200.0, 100.0),
        "Auto content>viewport 可滚"
    );
    assert!(
        !effective(OverflowMode::Auto, 50.0, 100.0),
        "Auto content<viewport 不可滚"
    );
    assert!(
        !effective(OverflowMode::Visible, 200.0, 100.0),
        "Visible 不可滚"
    );
}

#[test]
fn scrolltable_hashmap_get_mut_ensure_clear() {
    let mk = |idx: u32| NodeId((idx as u64) | (1 << 32));
    let mut t = ScrollTable::default();
    assert!(t.get(mk(2)).is_none(), "空表 get → None");
    let st = t.ensure(mk(2));
    st.scroll_pos = (5.0, 7.0);
    assert_eq!(t.0.len(), 1, "ensure(mk(2)) → 1 个条目");
    let got = t.get(mk(2)).unwrap();
    assert_eq!(got.scroll_pos, (5.0, 7.0));
    {
        let m = t.get_mut(mk(2)).unwrap();
        m.scroll_pos = (1.0, 2.0);
    }
    assert_eq!(t.get(mk(2)).unwrap().scroll_pos, (1.0, 2.0));
    let st2 = t.ensure(mk(2));
    assert_eq!(st2.scroll_pos, (1.0, 2.0), "二次 ensure 不重置已有值");
    t.ensure(mk(5)).scroll_pos = (9.0, 9.0);
    assert_eq!(t.0.len(), 2, "ensure 不同 id → 2 个条目");
    assert!(t.get(mk(5)).is_some());
    assert!(t.get(mk(99)).is_none(), "未 ensure 的 id → None");
    t.clear();
    assert!(t.0.is_empty(), "clear 清空");
    assert!(t.get(mk(2)).is_none(), "clear 后 get None");
}

#[test]
fn content_size_dirty_flag_when_changes() {
    let mut s = build_scroll_scene();
    let root0 = scroll_container_id(&s);
    refresh_content_sizes(&mut s);
    let st = s.scroll.get(root0).unwrap();
    assert!(st.content_size_dirty, "首次填入非零 content → dirty");
    refresh_content_sizes(&mut s);
    let st2 = s.scroll.get(root0).unwrap();
    assert!(!st2.content_size_dirty, "content 未变 → dirty false");
    let (_, c1) = child_ids(&s);
    s.get_mut(c1).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 30.0,
        h: 200.0,
    };
    refresh_content_sizes(&mut s);
    let st3 = s.scroll.get(root0).unwrap();
    assert!(st3.content_size_dirty, "content 变 → dirty true");
}

#[test]
fn empty_children_content_is_zero() {
    let mut style = ResolvedStyle::default();
    style.overflow_y = OverflowMode::Scroll;
    let entries = vec![(
        None,
        NodeKind::Container,
        style,
        vec![],
        None,
        false,
        None,
        None,
        None,
        None,
    )];
    let mut s = Scene::build(&entries);
    let root0 = s.roots[0];
    s.get_mut(root0).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 100.0,
    };
    refresh_content_sizes(&mut s);
    let st = s.scroll.get(root0).unwrap();
    assert_eq!(st.content_size, (0.0, 0.0), "无子 content = (0,0)");
    assert_eq!(st.overlap, (0.0, 0.0));
}

#[test]
fn drag_follow_one_to_one_within_bounds() {
    let mut st = ScrollPaneState::default();
    st.overlap = (0.0, 100.0);
    st.viewport_size = (100.0, 50.0);
    st.drag_follow((0.0, 10.0), 0.016);
    assert!(
        (st.scroll_pos.1 - 10.0).abs() < 1e-2,
        "跟手 1:1 界内无打折，got {}",
        st.scroll_pos.1
    );
}

#[test]
fn drag_follow_beyond_bound_damped_by_pull_ratio() {
    let mut st = ScrollPaneState::default();
    st.overlap = (0.0, 100.0);
    st.viewport_size = (100.0, 100.0);
    st.scroll_pos = (0.0, 0.0);
    st.drag_follow((0.0, -30.0), 0.016);
    assert!(
        (st.scroll_pos.1 - (-15.0)).abs() < 1e-1,
        "越界 PULL_RATIO 打折，got {}",
        st.scroll_pos.1
    );
}

#[test]
fn elastic_drag_tracks_pointer_distance_across_motion_samples() {
    for (start, drag, expected) in [(0.0, -40.0, -20.0), (100.0, 40.0, 120.0)] {
        let mut entire = ScrollPaneState {
            overlap: (100.0, 100.0),
            viewport_size: (100.0, 100.0),
            scroll_pos: (0.0, start),
            ..Default::default()
        };
        let mut split = entire.clone();
        entire.drag_follow((0.0, drag), 0.02);
        split.drag_follow((0.0, drag * 0.5), 0.01);
        split.drag_follow((0.0, drag * 0.5), 0.01);
        assert_eq!(entire.scroll_pos.1, expected);
        assert_eq!(split.scroll_pos.1, expected);
        split.drag_follow((12.0, 0.0), 0.02);
        assert_eq!(split.scroll_pos, (12.0, expected));
        split.drag_follow((0.0, -drag * 1.25), 0.02);
        assert_eq!(split.scroll_pos.1, start - drag * 0.25);
    }
}

#[test]
fn drag_follow_skips_zero_overlap_axis() {
    let mut st = ScrollPaneState::default();
    st.overlap = (0.0, 100.0);
    st.viewport_size = (100.0, 100.0);
    st.drag_follow((50.0, 10.0), 0.016);
    assert!(
        st.scroll_pos.0 == 0.0,
        "overlap=0 轴 drag 不动（防抖），got {}",
        st.scroll_pos.0
    );
    assert!(
        (st.scroll_pos.1 - 10.0).abs() < 1e-2,
        "y 轴正常跟手，got {}",
        st.scroll_pos.1
    );
}

#[test]
fn drag_follow_large_over_bound_caps_at_vp_pull_ratio() {
    let mut st = ScrollPaneState::default();
    st.overlap = (0.0, 100.0);
    st.viewport_size = (100.0, 100.0);
    st.scroll_pos = (0.0, 0.0);
    st.drag_follow((0.0, -500.0), 0.016);
    assert!(
        (st.scroll_pos.1 - (-50.0)).abs() < 1e-1,
        "大越界 cap 在 vp*PULL_RATIO=-50，got {}",
        st.scroll_pos.1
    );
}

#[test]
fn inertia_advances_toward_target_then_settles() {
    let mut st = ScrollPaneState::default();
    st.overlap = (0.0, 1000.0);
    st.scroll_pos = (0.0, 0.0);
    st.velocity = (0.0, 2000.0);
    st.begin_inertia(false);
    for _ in 0..150 {
        st.advance(0.016);
        if st.tweening_idle() {
            break;
        }
    }
    assert!(
        st.scroll_pos.1 > 100.0,
        "惯性产生了位移，got {}",
        st.scroll_pos.1
    );
    assert!(st.tweening_idle(), "tween 完成归零");
}

#[test]
fn bounce_returns_to_boundary() {
    let mut st = ScrollPaneState::default();
    st.overlap = (0.0, 100.0);
    st.scroll_pos = (0.0, -30.0);
    st.begin_bounce();
    for _ in 0..60 {
        st.advance(0.016);
        if st.tweening_idle() {
            break;
        }
    }
    assert!(
        (st.scroll_pos.1 - 0.0).abs() < 1e-2,
        "回弹回边界 0，got {}",
        st.scroll_pos.1
    );
}

#[test]
fn wheel_steps_and_clamps() {
    let mut st = ScrollPaneState::default();
    st.overlap = (0.0, 1000.0);
    st.apply_wheel((0.0, 1.0));
    assert!(
        st.tweening_any() || st.scroll_pos.1 == 0.0,
        "wheel 启 tween 或 clamp 到 0，tweening={:?}, pos={}",
        st.tweening,
        st.scroll_pos.1
    );
}

#[test]
fn wheel_pulses_accumulate_on_each_axis_before_advance() {
    let mut pane = ScrollPaneState {
        overlap: (200.0, 200.0),
        ..Default::default()
    };
    pane.apply_wheel((-0.5, -0.2));
    pane.apply_wheel((0.0, -0.3));
    pane.advance(1.0);
    assert_eq!(pane.scroll_pos, (50.0, 50.0));
}

#[test]
fn set_pos_snap_when_not_animated() {
    let mut st = ScrollPaneState::default();
    st.overlap = (0.0, 100.0);
    st.tweening = [0, 2];
    st.set_pos((0.0, 50.0), false);
    assert_eq!(st.scroll_pos.1, 50.0, "snap 直接到位");
    assert!(st.tweening_idle(), "animated=false tweening 归零");
}

#[test]
fn set_pos_animated_starts_tween() {
    let mut st = ScrollPaneState::default();
    st.overlap = (0.0, 100.0);
    st.scroll_pos = (0.0, 10.0);
    st.set_pos((0.0, 50.0), true);
    assert_eq!(st.tweening[1], 1, "animated=true 启 tweening=1");
    assert_eq!(st.tween_start.1, 10.0, "tween_start = 当前 pos");
    assert_eq!(st.tween_change.1, 40.0, "tween_change = target - start");
    assert_eq!(st.tween_duration.1, TWEEN_TIME_DEFAULT);
}

#[test]
fn vertical_wheel_preserves_an_interrupted_horizontal_position() {
    let mut pane = ScrollPaneState {
        overlap: (600.0, 600.0),
        ..Default::default()
    };
    pane.set_pos((300.0, 0.0), true);
    pane.advance(0.05);
    pane.set_pos((24.0, 40.0), false);
    pane.apply_wheel((0.0, -1.0));
    pane.advance(0.05);
    assert_eq!(pane.scroll_pos.0, 24.0);
    assert!(pane.scroll_pos.1 > 40.0);
    pane.advance(1.0);
    assert_eq!(pane.scroll_pos, (24.0, 140.0));
    assert!(pane.tweening_idle());
}

#[test]
fn immediate_page_seek_stops_only_the_snap_axis() {
    let mut pane = ScrollPaneState {
        snap_axis: Some(1),
        snap_points: vec![0.0, 100.0],
        overlap: (300.0, 100.0),
        ..Default::default()
    };
    pane.set_pos((180.0, 100.0), true);
    pane.advance(0.05);
    pane.scroll_to_page(0, false);
    pane.advance(1.0);
    assert_eq!(pane.scroll_pos, (180.0, 0.0));
    assert!(pane.tweening_idle());
}

#[test]
fn cubic_out_curve_endpoints() {
    assert!((cubic_out(0.0) - 0.0).abs() < 1e-4, "cubic_out(0)=0");
    assert!((cubic_out(1.0) - 1.0).abs() < 1e-4, "cubic_out(1)=1");
    let mid = cubic_out(0.5);
    assert!(
        mid > 0.5 && mid < 1.0,
        "cubic_out(0.5)∈(0.5,1)，got {}",
        mid
    );
}

#[test]
fn content_size_change_clamps_running_tween() {
    let mut s = build_scroll_scene();
    let root0 = scroll_container_id(&s);
    let (c0, c1) = child_ids(&s);
    s.get_mut(c0).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 40.0,
        h: 40.0,
    };
    s.get_mut(c1).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 30.0,
        h: 200.0,
    };
    refresh_content_sizes(&mut s);
    let st = s.scroll.get_mut(root0).unwrap();
    st.scroll_pos = (0.0, 80.0);
    st.tweening = [0, 1];
    s.get_mut(c1).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 30.0,
        h: 100.0,
    };
    refresh_content_sizes(&mut s);
    let st2 = s.scroll.get(root0).unwrap();
    assert_eq!(st2.overlap.1, 0.0, "content 缩后 overlap=0");
    assert_eq!(st2.scroll_pos.1, 0.0, "越界 pos 被 clamp 到新 overlap");
    assert!(st2.tweening_idle(), "content 变化时 tween 取消");
}

#[test]
fn content_size_change_in_range_keeps_tween() {
    let mut s = build_scroll_scene();
    let root0 = scroll_container_id(&s);
    let (c0, c1) = child_ids(&s);
    s.get_mut(c0).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 40.0,
        h: 40.0,
    };
    s.get_mut(c1).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 30.0,
        h: 200.0,
    };
    refresh_content_sizes(&mut s);
    let st = s.scroll.get_mut(root0).unwrap();
    st.scroll_pos = (0.0, 10.0);
    st.tweening = [0, 1];
    s.get_mut(c1).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 30.0,
        h: 150.0,
    };
    refresh_content_sizes(&mut s);
    let st2 = s.scroll.get(root0).unwrap();
    assert_eq!(st2.tweening[1], 1, "pos 在范围内不打断 tween");
}

#[test]
fn apply_wheel_to_hit_scrolls_nearest_effective_ancestor() {
    use crate::scene::transform::compute_world_transforms;

    let mut s = build_scroll_scene();
    let root0 = scroll_container_id(&s);
    let (_, c1) = child_ids(&s);
    s.get_mut(c1).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 30.0,
        h: 250.0,
    };
    s.get_mut(root0).unwrap().clip_rect = Some(Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 100.0,
    });

    refresh_content_sizes(&mut s);
    compute_world_transforms(&mut s);

    {
        let st = s.scroll.get(root0).unwrap();
        assert!(
            st.overlap.1 > 0.0,
            "content 超出 viewport，overlap_y={}",
            st.overlap.1
        );
        assert!(st.tweening_idle(), "初始 tweening=0");
    }

    apply_wheel_to_hit(
        &mut s,
        WheelEvent {
            x: 10.0,
            y: 10.0,
            delta_x: 0.0,
            delta_y: 1.0,
        },
    );

    let st = s.scroll.get(root0).unwrap();
    assert!(
        st.tweening_any(),
        "wheel 触发滚动 tween，tweening={:?}",
        st.tweening
    );
}

#[test]
fn apply_wheel_to_hit_on_thumb_decodes_sentinel() {
    use crate::scene::transform::compute_world_transforms;

    let mut s = build_scroll_scene();
    let root0 = scroll_container_id(&s);
    let (_, c1) = child_ids(&s);
    s.get_mut(c1).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 30.0,
        h: 250.0,
    };
    s.get_mut(root0).unwrap().clip_rect = Some(Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 100.0,
    });

    refresh_content_sizes(&mut s);
    compute_world_transforms(&mut s);

    let st = s.scroll.get(root0).unwrap();
    assert!(st.overlap.1 > 0.0, "overlap needed for thumb");
    assert!(st.tweening_idle());

    // 滑块高为 100 × 100 / 250 = 40，取滑块内部的点击点。
    let hit = crate::hit::hit_test(&s, (96.0, 20.0));
    assert!(
        hit.is_some_and(|id| id.0 & crate::scroll::V_THUMB_FLAG != 0),
        "thumb 命中应返 sentinel，got {:?}",
        hit
    );

    apply_wheel_to_hit(
        &mut s,
        WheelEvent {
            x: 96.0,
            y: 20.0,
            delta_x: 0.0,
            delta_y: 1.0,
        },
    );

    let st = s.scroll.get(root0).unwrap();
    assert!(
        st.tweening_any(),
        "thumb wheel 应触发滚动，tweening={:?}",
        st.tweening
    );
}

#[test]
fn v_thumb_rect_is_right_edge_with_proportional_size() {
    let mut s = build_scroll_scene();
    let root0 = scroll_container_id(&s);
    let (c0, c1) = child_ids(&s);
    s.get_mut(c0).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 40.0,
        h: 40.0,
    };
    s.get_mut(c1).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 30.0,
        h: 200.0,
    };
    refresh_content_sizes(&mut s);
    let r = v_thumb_rect(&s, root0).expect("overlap>0 → thumb");
    assert_eq!(r.w, 8.0, "track_w=8");
    assert!(
        (r.h - 50.0).abs() < 1e-2,
        "thumb_h = 100*(100/200)=50, got {}",
        r.h
    );
    assert_eq!(r.x, 92.0, "右边缘: x = lr.x(0) + lr.w(100) - track_w(8)");
    assert_eq!(r.y, 0.0, "scroll_pos=0 → thumb 在顶端");
}

#[test]
fn v_thumb_rect_moves_with_scroll_pos() {
    let mut s = build_scroll_scene();
    let root0 = scroll_container_id(&s);
    let (c0, c1) = child_ids(&s);
    s.get_mut(c0).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 40.0,
        h: 40.0,
    };
    s.get_mut(c1).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 30.0,
        h: 200.0,
    };
    refresh_content_sizes(&mut s);
    let st = s.scroll.get_mut(root0).unwrap();
    st.scroll_pos.1 = 50.0;
    let r = v_thumb_rect(&s, root0).unwrap();
    assert!(
        (r.y - 25.0).abs() < 1e-2,
        "50% scroll → thumb_y=25, got {}",
        r.y
    );
}

#[test]
fn thumb_rect_returns_none_when_no_overlap() {
    let mut s = build_scroll_scene();
    let root0 = scroll_container_id(&s);
    let (c0, c1) = child_ids(&s);
    s.get_mut(c0).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 40.0,
        h: 40.0,
    };
    s.get_mut(c1).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 50.0,
        w: 30.0,
        h: 30.0,
    };
    refresh_content_sizes(&mut s);
    assert!(v_thumb_rect(&s, root0).is_none(), "overlap=0 → 无 thumb");
    assert!(h_thumb_rect(&s, root0).is_none(), "overlap=0 → 无 thumb");
}

#[test]
fn h_thumb_rect_is_bottom_edge() {
    let mut s = build_scroll_scene();
    let root0 = scroll_container_id(&s);
    s.get_mut(root0).unwrap().style.overflow_x = OverflowMode::Scroll;
    let (c0, c1) = child_ids(&s);
    s.get_mut(c0).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 200.0,
        h: 40.0,
    };
    s.get_mut(c1).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 50.0,
        w: 30.0,
        h: 30.0,
    };
    refresh_content_sizes(&mut s);
    let r = h_thumb_rect(&s, root0).expect("overlap_x>0 → h_thumb");
    assert_eq!(r.h, 8.0, "track_h=8");
    assert!((r.w - 50.0).abs() < 1e-1, "thumb_w = 100*(100/200)=50");
    assert_eq!(r.y, 92.0, "底边: y = lr.y(0) + lr.h(100) - track_h(8)");
}

#[test]
fn inertia_quad_ratio_damps_low_velocity() {
    let mut st = ScrollPaneState::default();
    st.overlap = (0.0, 1000.0);
    st.viewport_size = (200.0, 200.0);
    st.scroll_pos = (0.0, 500.0);
    st.velocity = (0.0, 625.0);
    st.begin_inertia(false);
    assert_eq!(st.tweening[1], 2, "ratio>0 启 inertia");
    assert!(
        st.tween_change.1.abs() < 10.0,
        "二次 ratio 削弱：|change|<10（≈5px），got {}",
        st.tween_change.1
    );
}

#[test]
fn inertia_overshoot_then_bounce_back_to_boundary() {
    let mut st = ScrollPaneState::default();
    st.overlap = (0.0, 400.0);
    st.viewport_size = (200.0, 200.0);
    st.scroll_pos = (0.0, 380.0);
    st.velocity = (0.0, 2000.0);
    st.begin_inertia(false);
    let mut max_pos: f32 = 0.0;
    let mut settled = false;
    for _ in 0..300 {
        st.advance(0.016);
        max_pos = max_pos.max(st.scroll_pos.1);
        if st.tweening_idle() {
            settled = true;
            break;
        }
    }
    assert!(settled, "inertia + 回弹应完成");
    assert!(
        (st.scroll_pos.1 - 400.0).abs() < 1e-1,
        "最终回弹到边界 400，got {}",
        st.scroll_pos.1
    );
    assert!(
        max_pos < 500.0,
        "过冲 <500（弹性过冲上限），got {}",
        max_pos
    );
}

#[test]
fn over_bounds_small_release_bounces_smoothly_not_snap() {
    let mut st = ScrollPaneState::default();
    st.overlap = (0.0, 400.0);
    st.viewport_size = (200.0, 200.0);
    st.scroll_pos = (0.0, -5.0);
    st.velocity = (0.0, -100.0);
    st.begin_inertia(false);
    assert_eq!(st.tweening[1], 2, "越界松手启 bounce tween");
    assert!(
        (st.tween_change.1 - 5.0).abs() < 1e-2,
        "bounce change = 0-(-5) = +5，got {}",
        st.tween_change.1
    );
    st.advance(0.016);
    assert!(
        st.scroll_pos.1 > -5.0 && st.scroll_pos.1 < 0.0,
        "第 1 帧平滑回弹（非瞬间 snap），got {}",
        st.scroll_pos.1
    );
    for _ in 0..60 {
        st.advance(0.016);
        if st.tweening_idle() {
            break;
        }
    }
    assert!(
        (st.scroll_pos.1 - 0.0).abs() < 1e-2,
        "bounce 回边界 0，got {}",
        st.scroll_pos.1
    );
}

#[test]
fn over_bounds_fast_velocity_bounces_not_overshoot() {
    let mut st = ScrollPaneState::default();
    st.overlap = (0.0, 400.0);
    st.viewport_size = (200.0, 200.0);
    st.scroll_pos = (0.0, -25.0);
    st.velocity = (0.0, -2000.0);
    st.begin_inertia(false);
    for _ in 0..200 {
        st.advance(0.016);
        assert!(
            st.scroll_pos.1 >= -30.0,
            "越界松手不冲空白（>=-30），got {}",
            st.scroll_pos.1
        );
        if st.tweening_idle() {
            break;
        }
    }
    assert!(
        (st.scroll_pos.1 - 0.0).abs() < 1e-1,
        "bounce 回边界 0，got {}",
        st.scroll_pos.1
    );
}

#[test]
fn in_bounds_low_velocity_stays_put() {
    let mut st = ScrollPaneState::default();
    st.overlap = (0.0, 400.0);
    st.viewport_size = (200.0, 200.0);
    st.scroll_pos = (0.0, 100.0);
    st.velocity = (0.0, 100.0);
    st.begin_inertia(false);
    assert!(st.tweening_idle(), "界内 velocity 不足 → 不启 tween（停）");
    st.advance(0.016);
    assert!(
        (st.scroll_pos.1 - 100.0).abs() < 1e-4,
        "pos 保持 100（不回原位/不弹），got {}",
        st.scroll_pos.1
    );
}

fn build_scroll_stage() -> crate::stage::Stage {
    let mut stage = crate::stage::Stage::new((200.0, 200.0)).unwrap();
    stage
        .register_font("DejaVu", crate::test_fonts::DEJAVU.to_vec(), true)
        .unwrap();
    let mut scroll_style = ResolvedStyle::default();
    scroll_style.overflow_y = OverflowMode::Scroll;
    let entries: Vec<(
        Option<usize>,
        NodeKind,
        ResolvedStyle,
        Vec<String>,
        Option<String>,
        bool,
        Option<i32>,
        Option<String>,
        Option<String>,
        Option<String>,
    )> = vec![(
        None,
        NodeKind::Container,
        scroll_style,
        vec![],
        None,
        false,
        None,
        None,
        None,
        None,
    )];
    let mut s = Scene::build(&entries);
    let root0 = s.roots[0];
    s.get_mut(root0).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 200.0,
        h: 100.0,
    };
    stage.scene = Some(s);
    stage
}

#[test]
fn set_content_size_overrides_refresh() {
    let mut stage = build_scroll_stage();
    let root_id = stage
        .scene
        .as_ref()
        .unwrap()
        .nodes
        .values()
        .next()
        .unwrap()
        .id;
    stage.set_content_size(root_id, 0.0, 8000.0);
    let st = stage.scene.as_ref().unwrap().scroll.get(root_id).unwrap();
    assert_eq!(st.content_size, (0.0, 8000.0));
    assert!(st.content_size_overridden, "注入后标 overridden");
    crate::scroll::refresh_content_sizes(stage.scene.as_mut().unwrap());
    let st = stage.scene.as_ref().unwrap().scroll.get(root_id).unwrap();
    assert_eq!(
        st.content_size,
        (0.0, 8000.0),
        "refresh 不覆盖已注入的 content_size"
    );
    assert!(
        (st.viewport_size.0 - 200.0).abs() < 1e-3 && (st.viewport_size.1 - 100.0).abs() < 1e-3,
        "viewport 更新为 layout_rect 尺寸"
    );
    assert!(
        (st.overlap.1 - 7900.0).abs() < 1e-3,
        "overlap = content(8000) - viewport(100) = 7900"
    );
}

#[test]
fn get_scroll_pos_reads_state() {
    let mut stage = build_scroll_stage();
    let root_id = stage
        .scene
        .as_ref()
        .unwrap()
        .nodes
        .values()
        .next()
        .unwrap()
        .id;
    stage.set_content_size(root_id, 0.0, 200.0);
    crate::scroll::refresh_content_sizes(stage.scene.as_mut().unwrap());
    stage.set_scroll_pos(root_id, 0.0, 50.0, false);
    assert_eq!(stage.get_scroll_pos(root_id), Some((0.0, 50.0)));
    assert_eq!(stage.get_scroll_pos(NodeId(0xFFFF_FFFF)), None);
}

#[test]
fn get_node_layout_rect_reads_solved() {
    let stage = build_scroll_stage();
    let root_id = stage
        .scene
        .as_ref()
        .unwrap()
        .nodes
        .values()
        .next()
        .unwrap()
        .id;
    assert_eq!(
        stage.get_node_layout_rect(root_id),
        Some(Rect {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 100.0
        })
    );
    assert_eq!(stage.get_node_layout_rect(NodeId(0xFFFF_FFFF)), None);
}

#[test]
fn clear_content_size_override_restores_auto() {
    let mut stage = build_scroll_stage();
    let root_id = stage
        .scene
        .as_ref()
        .unwrap()
        .nodes
        .values()
        .next()
        .unwrap()
        .id;
    stage.set_content_size(root_id, 0.0, 8000.0);
    assert!(
        stage
            .scene
            .as_ref()
            .unwrap()
            .scroll
            .get(root_id)
            .unwrap()
            .content_size_overridden
    );
    stage.clear_content_size_override(root_id);
    assert!(
        !stage
            .scene
            .as_ref()
            .unwrap()
            .scroll
            .get(root_id)
            .unwrap()
            .content_size_overridden
    );
    crate::scroll::refresh_content_sizes(stage.scene.as_mut().unwrap());
    let st = stage.scene.as_ref().unwrap().scroll.get(root_id).unwrap();
    assert!(!st.content_size_overridden, "clear 后不再 overridden");
    assert_ne!(
        st.content_size.1, 8000.0,
        "clear 后 content_size 回到自动算"
    );
}

#[test]
fn refresh_clamps_idle_out_of_range_pos() {
    let mut s = build_scroll_scene();
    let root0 = scroll_container_id(&s);
    let (c0, c1) = child_ids(&s);
    s.get_mut(c0).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 40.0,
        h: 40.0,
    };
    s.get_mut(c1).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 30.0,
        h: 200.0,
    };
    refresh_content_sizes(&mut s);
    let st = s.scroll.get_mut(root0).unwrap();
    st.scroll_pos = (0.0, 80.0);
    st.tweening = [0, 0];
    s.get_mut(c1).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 30.0,
        h: 100.0,
    };
    refresh_content_sizes(&mut s);
    let st2 = s.scroll.get(root0).unwrap();
    assert_eq!(st2.overlap.1, 0.0, "content 缩后 overlap=0");
    assert_eq!(st2.scroll_pos.1, 0.0, "idle 时越界 pos 也该被 clamp");
}

#[test]
fn refresh_clamps_idle_overridden_out_of_range_pos() {
    let mut stage = build_scroll_stage();
    let root_id = stage
        .scene
        .as_ref()
        .unwrap()
        .nodes
        .values()
        .next()
        .unwrap()
        .id;
    stage.set_content_size(root_id, 0.0, 8000.0);
    crate::scroll::refresh_content_sizes(stage.scene.as_mut().unwrap());
    let st = stage
        .scene
        .as_mut()
        .unwrap()
        .scroll
        .get_mut(root_id)
        .unwrap();
    st.scroll_pos = (0.0, 5000.0);
    st.tweening = [0, 0];
    stage
        .scene
        .as_mut()
        .unwrap()
        .get_mut(root_id)
        .unwrap()
        .layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 200.0,
        h: 400.0,
    };
    refresh_content_sizes(stage.scene.as_mut().unwrap());
    let st2 = stage.scene.as_ref().unwrap().scroll.get(root_id).unwrap();
    assert_eq!(st2.overlap.1, 7600.0, "viewport 变大 → overlap 缩");
    assert_eq!(st2.scroll_pos.1, 5000.0, "pos 仍在界内不 clamp");
    stage.set_content_size(root_id, 0.0, 4000.0);
    refresh_content_sizes(stage.scene.as_mut().unwrap());
    let st3 = stage.scene.as_ref().unwrap().scroll.get(root_id).unwrap();
    assert_eq!(
        st3.scroll_pos.1, 3600.0,
        "idle overridden 容器越界 pos 应被 clamp"
    );
    assert_eq!(st3.overlap.1, 3600.0);
}

#[test]
fn refresh_clamp_keeps_tween_when_anchoring_active() {
    use crate::list::ListState;
    use crate::scene::node::{Node, NodeKind};
    let mut scroll_style = ResolvedStyle::default();
    scroll_style.overflow_y = OverflowMode::Scroll;
    let pane_node = Node {
        kind: NodeKind::Container,
        style: scroll_style,
        layout_rect: Rect {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 200.0,
        },
        ..Node::default()
    };
    let ul_node = Node {
        kind: NodeKind::ListView,
        layout_rect: Rect {
            x: 0.0,
            y: 0.0,
            w: 200.0,
            h: 1000.0,
        },
        ..Node::default()
    };
    let scene = crate::scene::node::Scene::from_nodes(vec![pane_node, ul_node], vec![(0, 1)]);
    let pane = scene.roots[0];
    let ul = scene.get(pane).unwrap().children[0];
    let mut s = Scene::default();
    s.nodes = scene.nodes;
    s.roots = vec![pane];
    refresh_content_sizes(&mut s);
    let st = s.scroll.get_mut(pane).unwrap();
    st.scroll_pos = (0.0, 800.0);
    st.tweening = [1, 1];
    let mut ls = ListState::default();
    ls.anchoring_active = true;
    s.lists.0.insert(ul, ls);
    s.get_mut(ul).unwrap().layout_rect.h = 600.0;
    refresh_content_sizes(&mut s);
    let st2 = s.scroll.get(pane).unwrap();
    assert_eq!(st2.scroll_pos.1, 400.0, "越界 pos 仍被 clamp 到 overlap");
    assert_eq!(st2.tweening, [1, 1], "anchoring 期不清 tweening");
    s.lists.get_mut(ul).unwrap().anchoring_active = false;
    s.scroll.get_mut(pane).unwrap().tweening = [1, 1];
    s.get_mut(ul).unwrap().layout_rect.h = 500.0;
    refresh_content_sizes(&mut s);
    let st3 = s.scroll.get(pane).unwrap();
    assert_eq!(st3.scroll_pos.1, 300.0, "非 anchoring 越界仍 clamp");
    assert_eq!(
        st3.tweening,
        [0, 0],
        "非 anchoring 越界清 tweening（原行为）"
    );
}

#[test]
fn wheel_on_dead_scroll_container_warns_once() {
    use crate::scene::transform::compute_world_transforms;

    let mut style = ResolvedStyle::default();
    style.overflow_y = OverflowMode::Auto;
    let entries = vec![
        (
            None,
            NodeKind::Container,
            style,
            vec![],
            None,
            false,
            None,
            None,
            None,
            None,
        ),
        (
            Some(0),
            NodeKind::Container,
            ResolvedStyle::default(),
            vec![],
            None,
            false,
            None,
            None,
            None,
            None,
        ),
    ];
    let mut s = Scene::build(&entries);
    let pane = s.roots[0];
    let child = s.get(pane).unwrap().children[0];
    s.get_mut(pane).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 100.0,
    };
    s.get_mut(pane).unwrap().clip_rect = Some(Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 100.0,
    });
    s.get_mut(child).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 40.0,
        h: 40.0,
    };
    refresh_content_sizes(&mut s);
    compute_world_transforms(&mut s);
    assert_eq!(s.scroll.get(pane).unwrap().overlap.1, 0.0, "内容不溢出");

    let wheel = WheelEvent {
        x: 10.0,
        y: 10.0,
        delta_x: 0.0,
        delta_y: 1.0,
    };
    apply_wheel_to_hit(&mut s, wheel);
    assert_eq!(s.warnings.len(), 1, "死容器吃不掉滚轮 → 一条告警");
    assert!(s.warnings[0].contains("no overflow to scroll"));
    apply_wheel_to_hit(&mut s, wheel);
    assert_eq!(s.warnings.len(), 1, "warn-once：第二次不再推");

    s.get_mut(child).unwrap().layout_rect.h = 250.0;
    refresh_content_sizes(&mut s);
    s.warnings.clear();
    s.warned_keys.clear();
    apply_wheel_to_hit(&mut s, wheel);
    assert!(s.warnings.is_empty(), "活容器不告警");
    assert!(
        s.scroll.get(pane).unwrap().tweening_any(),
        "滚轮实际生效（set_pos 补间）"
    );
}

#[test]
fn nested_scroll_thumb_follows_ancestor_scroll() {
    let mut outer_style = ResolvedStyle::default();
    outer_style.overflow_y = OverflowMode::Scroll;
    let inner_style = outer_style.clone();
    let mut outer = Node::default();
    outer.style = outer_style;
    outer.layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 100.0,
    };
    let mut inner = Node::default();
    inner.style = inner_style;
    inner.layout_rect = Rect {
        x: 10.0,
        y: 10.0,
        w: 80.0,
        h: 80.0,
    };
    let mut scene = Scene::from_nodes(vec![outer, inner], vec![(0, 1)]);
    let outer_id = scene.roots[0];
    let inner_id = scene.get(outer_id).unwrap().children[0];
    let so = scene.scroll.ensure(outer_id);
    so.viewport_size = (100.0, 100.0);
    so.content_size = (100.0, 300.0);
    so.overlap = (0.0, 200.0);
    so.scroll_pos = (0.0, 50.0);
    let si = scene.scroll.ensure(inner_id);
    si.viewport_size = (80.0, 80.0);
    si.content_size = (80.0, 200.0);
    si.overlap = (0.0, 120.0);
    si.scroll_pos = (0.0, 10.0);

    let r = super::v_thumb_rect(&scene, inner_id).expect("inner thumb");
    let perc = 10.0f32 / 120.0;
    let expect_y = 10.0 + (80.0 - 32.0) * perc - 50.0;
    assert!(
        (r.y - expect_y).abs() < 1e-3,
        "thumb y 应含祖先滚动 -50，期望 {expect_y} 得 {}",
        r.y
    );
    assert!((r.x - (10.0 + 80.0 - super::SCROLLBAR_TRACK_THICKNESS)).abs() < 1e-3);
    scene.scroll.ensure(outer_id).scroll_pos = (0.0, 0.0);
    let r0 = super::v_thumb_rect(&scene, inner_id).expect("inner thumb");
    let expect0 = 10.0 + (80.0 - 32.0) * perc;
    assert!(
        (r0.y - expect0).abs() < 1e-3,
        "滚回 0 复位，期望 {expect0} 得 {}",
        r0.y
    );
}

fn build_snap_scene() -> Scene {
    use crate::style::resolved::{SnapAlign, SnapTypeMode};
    let mut pane_style = ResolvedStyle::default();
    pane_style.overflow_x = OverflowMode::Scroll;
    pane_style.scroll_snap_type = SnapTypeMode::XMandatory;
    let mut page_style = ResolvedStyle::default();
    page_style.scroll_snap_align = SnapAlign::Start;
    let entries: Vec<(
        Option<usize>,
        NodeKind,
        ResolvedStyle,
        Vec<String>,
        Option<String>,
        bool,
        Option<i32>,
        Option<String>,
        Option<String>,
        Option<String>,
    )> = vec![
        (
            None,
            NodeKind::Container,
            pane_style,
            vec![],
            None,
            false,
            None,
            None,
            None,
            None,
        ),
        (
            Some(0),
            NodeKind::Container,
            page_style.clone(),
            vec![],
            None,
            false,
            None,
            None,
            None,
            None,
        ),
        (
            Some(0),
            NodeKind::Container,
            page_style.clone(),
            vec![],
            None,
            false,
            None,
            None,
            None,
            None,
        ),
        (
            Some(0),
            NodeKind::Container,
            page_style,
            vec![],
            None,
            false,
            None,
            None,
            None,
            None,
        ),
    ];
    let mut s = Scene::build(&entries);
    let pane = s.roots[0];
    let xs = [0.0f32, 100.0, 200.0];
    let kids: Vec<_> = s.get(pane).unwrap().children.clone();
    for (i, (&c, &x)) in kids.iter().zip(xs.iter()).enumerate() {
        let n = s.get_mut(c).unwrap();
        n.layout_rect = Rect {
            x,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        };
        let _ = i;
    }
    s.get_mut(pane).unwrap().layout_rect = Rect {
        x: 0.0,
        y: 0.0,
        w: 100.0,
        h: 100.0,
    };
    s
}

#[test]
fn snap_points_computed_from_aligned_children() {
    let mut scene = build_snap_scene();
    refresh_content_sizes(&mut scene);
    let pane = scene.roots[0];
    let st = scene.scroll.get(pane).unwrap();
    assert_eq!(st.snap_axis, Some(0));
    assert_eq!(st.snap_points, vec![0.0, 100.0, 200.0]);
}

#[test]
fn snap_points_center_align_offsets() {
    use crate::style::resolved::SnapAlign;
    let mut scene = build_snap_scene();
    let pane = scene.roots[0];
    let kids: Vec<_> = scene.get(pane).unwrap().children.clone();
    for (i, &c) in kids.iter().enumerate() {
        let n = scene.get_mut(c).unwrap();
        n.style.scroll_snap_align = SnapAlign::Center;
        n.layout_rect = Rect {
            x: i as f32 * 100.0,
            y: 0.0,
            w: 60.0,
            h: 100.0,
        };
    }
    refresh_content_sizes(&mut scene);
    let st = scene.scroll.get(pane).unwrap();
    assert_eq!(st.snap_axis, Some(0));
    // 最后一页的居中位置为 180，最大滚动位置为 160。
    assert_eq!(st.snap_points, vec![0.0, 80.0, 160.0]);
}

#[test]
fn snap_points_empty_when_no_child_aligned() {
    let mut scene = build_snap_scene();
    let pane = scene.roots[0];
    let kids: Vec<_> = scene.get(pane).unwrap().children.clone();
    for &c in &kids {
        scene.get_mut(c).unwrap().style.scroll_snap_align = crate::style::resolved::SnapAlign::None;
    }
    refresh_content_sizes(&mut scene);
    let st = scene.scroll.get(pane).unwrap();
    assert_eq!(st.snap_axis, Some(0));
    assert!(st.snap_points.is_empty());
    assert_eq!(st.page_index(), -1);
}

#[test]
fn snap_release_uses_the_distance_to_the_neighbor_in_travel_direction() {
    for (points, origin, release, expected) in [
        ([0.0, 100.0, 500.0], 100.0, 60.0, 0.0),
        ([0.0, 400.0, 500.0], 400.0, 360.0, 400.0),
        ([0.0, 100.0, 500.0], 100.0, 230.0, 500.0),
    ] {
        for axis in [0, 1] {
            let mut pane = ScrollPaneState {
                snap_axis: Some(axis),
                snap_points: points.to_vec(),
                snap_ref_pos: origin,
                overlap: (500.0, 500.0),
                scroll_pos: (release, release),
                ..Default::default()
            };
            pane.begin_snap_release(false);
            pane.advance(1.0);
            let position = [pane.scroll_pos.0, pane.scroll_pos.1][usize::from(axis)];
            assert_eq!(
                position, expected,
                "axis {axis}, origin {origin}, release {release}"
            );
        }
    }
}

#[test]
fn snap_release_forward_third_commits_next_page() {
    let mut st = ScrollPaneState {
        snap_axis: Some(0),
        snap_points: vec![0.0, 100.0, 200.0],
        overlap: (200.0, 0.0),
        scroll_pos: (35.0, 0.0),
        snap_ref_pos: 0.0,
        ..Default::default()
    };
    st.begin_snap_release(false);
    let target = st.tween_start.0 + st.tween_change.0;
    assert!(
        (target - 100.0).abs() < 1e-3,
        "顺向越过 1/3 页应翻下一页，得 {target}"
    );
    assert_eq!(st.tweening[0], 2);
}

#[test]
fn snap_release_short_drag_stays() {
    let mut st = ScrollPaneState {
        snap_axis: Some(0),
        snap_points: vec![0.0, 100.0, 200.0],
        overlap: (200.0, 0.0),
        scroll_pos: (20.0, 0.0),
        snap_ref_pos: 0.0,
        ..Default::default()
    };
    st.begin_snap_release(false);
    let target = st.tween_start.0 + st.tween_change.0;
    assert!(
        (target - 0.0).abs() < 1e-3,
        "顺向 0.2 页应回本页，得 {target}"
    );
}

#[test]
fn snap_release_reverse_drag() {
    let mut st = ScrollPaneState {
        snap_axis: Some(0),
        snap_points: vec![0.0, 100.0, 200.0],
        overlap: (200.0, 0.0),
        scroll_pos: (75.0, 0.0),
        snap_ref_pos: 100.0,
        ..Default::default()
    };
    st.begin_snap_release(false);
    let target = st.tween_start.0 + st.tween_change.0;
    assert!(
        (target - 100.0).abs() < 1e-3,
        "回退 0.25 页应停本页，得 {target}"
    );
    let mut st = ScrollPaneState {
        snap_axis: Some(0),
        snap_points: vec![0.0, 100.0, 200.0],
        overlap: (200.0, 0.0),
        scroll_pos: (65.0, 0.0),
        snap_ref_pos: 100.0,
        ..Default::default()
    };
    st.begin_snap_release(false);
    let target = st.tween_start.0 + st.tween_change.0;
    assert!(
        (target - 0.0).abs() < 1e-3,
        "回退 0.35 页应退上一页，得 {target}"
    );
}

#[test]
fn snap_release_fling_uses_projected_end_and_caps_one_page() {
    let mut st = ScrollPaneState {
        snap_axis: Some(0),
        snap_points: vec![0.0, 100.0, 200.0],
        overlap: (200.0, 0.0),
        scroll_pos: (10.0, 0.0),
        snap_ref_pos: 0.0,
        velocity: (3000.0, 0.0),
        ..Default::default()
    };
    st.begin_snap_release(false);
    let target = st.tween_start.0 + st.tween_change.0;
    assert!(
        (target - 100.0).abs() < 1e-3,
        "快甩应翻下一页且至多一页，得 {target}"
    );
}

#[test]
fn snap_wheel_steps_pages() {
    let mut st = ScrollPaneState {
        snap_axis: Some(0),
        snap_points: vec![0.0, 100.0, 200.0],
        overlap: (200.0, 0.0),
        scroll_pos: (0.0, 0.0),
        ..Default::default()
    };
    st.apply_wheel((-1.0, 0.0));
    assert!((st.scroll_pos.0 - 0.0).abs() < 1e-3, "tween 起点 pos 不动");
    assert!((st.tween_start.0 + st.tween_change.0 - 100.0).abs() < 1e-3);
    st.scroll_pos = (200.0, 0.0);
    st.apply_wheel((-1.0, 0.0));
    assert!((st.tween_start.0 + st.tween_change.0 - 200.0).abs() < 1e-3);
}

#[test]
fn scroll_to_page_and_index() {
    let mut st = ScrollPaneState {
        snap_axis: Some(0),
        snap_points: vec![0.0, 100.0, 200.0],
        overlap: (200.0, 0.0),
        scroll_pos: (0.0, 0.0),
        ..Default::default()
    };
    assert_eq!(st.page_index(), 0);
    st.scroll_to_page(2, false);
    assert_eq!(st.scroll_pos.0, 200.0);
    assert_eq!(st.page_index(), 2);
    st.scroll_to_page(99, false);
    assert_eq!(st.scroll_pos.0, 200.0);
    st.scroll_to_page(-5, false);
    assert_eq!(st.scroll_pos.0, 0.0);
}

#[test]
fn page_events_settle_only_when_idle() {
    use crate::event::UiEvent;
    use crate::input::EVT_PAGE_CHANGED;
    let mut scene = build_snap_scene();
    refresh_content_sizes(&mut scene);
    let pane = scene.roots[0];

    let mut out: Vec<UiEvent> = Vec::new();
    drain_page_events(&mut scene, &mut out);
    assert_eq!(
        out.iter().filter(|e| e.kind() == EVT_PAGE_CHANGED).count(),
        1,
        "首帧结算发初始页 0"
    );
    assert_eq!(out.last().unwrap().signal, Signal::Page(0));

    scene.scroll.get_mut(pane).unwrap().scroll_dragging = true;
    scene.scroll.get_mut(pane).unwrap().scroll_pos = (150.0, 0.0);
    let mut out2: Vec<UiEvent> = Vec::new();
    drain_page_events(&mut scene, &mut out2);
    assert!(out2.is_empty(), "拖拽中不结算");

    let st = scene.scroll.get_mut(pane).unwrap();
    st.scroll_dragging = false;
    let mut out3: Vec<UiEvent> = Vec::new();
    drain_page_events(&mut scene, &mut out3);
    assert_eq!(out3.len(), 1);
    assert_eq!(out3[0].signal, Signal::Page(1));

    let mut out4: Vec<UiEvent> = Vec::new();
    drain_page_events(&mut scene, &mut out4);
    assert!(out4.is_empty());
}
