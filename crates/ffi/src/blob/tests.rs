use super::*;
use yio_core::render::node::{BlendMode, EffectBlock, MaskContext};
use yio_core::render::ClipEntry;
use yio_core::transform::Affine2Ext;

fn build_blob(frame: &FrameData) -> Vec<u8> {
    super::build_blob(frame, &Scene::default())
}

fn frame(nodes: &[RenderNode]) -> FrameData {
    FrameData {
        nodes: nodes.to_vec(),
        clips: Vec::new(),
        warnings: Vec::new(),
        composite: Default::default(),
    }
}

fn mesh_node(id: u64, parent: Option<u64>, x: f32, y: f32, w: f32, h: f32) -> RenderNode {
    RenderNode {
        mount_root_id: 0,
        node_id: id,
        parent_id: parent,
        visible: true,
        alpha: 1.0,
        color_tint: [1.0; 4],
        world_matrix: transform::from_translate(x, y),
        blend: BlendMode::Normal,
        mask_context: MaskContext(0),
        sort_key: id as u32,
        change_level: ChangeLevel::Full,
        reuse_key: 0,
        effect: EffectBlock::default(),
        shadow_params: [0.0; 6],
        gradient: yio_core::render::gradient::GradientParams::default(),
        payload: NodePayload::Mesh {
            verts: vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]],
            uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            colors: vec![[1.0; 4]; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
            image_path: None,
            program: 0,
            color_matrix: [0.0; 20],
        },
    }
}

fn mesh_node_with_path(id: u64, path: Option<&str>) -> RenderNode {
    let mut n = mesh_node(id, None, 0.0, 0.0, 5.0, 5.0);
    let NodePayload::Mesh { image_path, .. } = &mut n.payload;
    *image_path = path.map(|s| s.to_string());
    n
}

fn mesh_node_with_program(id: u64, program: u32) -> RenderNode {
    let mut n = mesh_node(id, None, 0.0, 0.0, 5.0, 5.0);
    let NodePayload::Mesh { program: p, .. } = &mut n.payload;
    *p = program;
    n
}

fn mesh_node_tinted(id: u64, tint: [f32; 4], alpha: f32, bg: [f32; 4]) -> RenderNode {
    RenderNode {
        mount_root_id: 0,
        node_id: id,
        parent_id: None,
        visible: true,
        alpha,
        color_tint: tint,
        world_matrix: transform::IDENTITY,
        blend: BlendMode::Normal,
        mask_context: MaskContext(0),
        sort_key: id as u32,
        change_level: ChangeLevel::Full,
        reuse_key: 0,
        effect: EffectBlock::default(),
        shadow_params: [0.0; 6],
        gradient: yio_core::render::gradient::GradientParams::default(),
        payload: NodePayload::Mesh {
            verts: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
            colors: vec![bg; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
            image_path: None,
            program: 0,
            color_matrix: [0.0; 20],
        },
    }
}

fn mesh_node_raw(verts: Vec<[f32; 2]>, indices: Vec<u32>, tx: f32, ty: f32) -> RenderNode {
    let n = verts.len();
    RenderNode {
        mount_root_id: 0,
        node_id: 0,
        parent_id: None,
        visible: true,
        alpha: 1.0,
        color_tint: [1.0; 4],
        world_matrix: transform::from_translate(tx, ty),
        blend: BlendMode::Normal,
        mask_context: MaskContext(0),
        sort_key: 0,
        change_level: ChangeLevel::Full,
        reuse_key: 0,
        effect: EffectBlock::default(),
        shadow_params: [0.0; 6],
        gradient: yio_core::render::gradient::GradientParams::default(),
        payload: NodePayload::Mesh {
            verts,
            uvs: vec![[0.0, 0.0]; n],
            colors: vec![[1.0; 4]; n],
            indices,
            image_path: None,
            program: 0,
            color_matrix: [0.0; 20],
        },
    }
}

#[test]
fn rounded_rect_mesh_round_trips_n_verts() {
    use yio_core::scene::node::Rect;
    let rect = Rect {
        x: 10.0,
        y: 20.0,
        w: 80.0,
        h: 80.0,
    };
    let (verts, _uvs, _colors, indices) = yio_core::render::mesh::rounded_rect(
        &rect,
        [1.0; 4],
        &[(8.0, 8.0); 4],
        [0.0, 0.0],
        [1.0, 1.0],
    );
    let vertex_count = verts.len();
    assert!(vertex_count > 4);
    let ic = indices.len();
    let node = mesh_node_raw(verts, indices, 10.0, 20.0);
    let blob = build_blob(&frame(&[node]));
    let view = TestView::parse(&blob);
    assert_eq!(view.payload_kind(0), 1, "Mesh kind=1");
    let (vc, ic2) = view.mesh_vert_count(0);
    assert_eq!(vc as usize, vertex_count, "vert_count round-trip");
    assert_eq!(ic2 as usize, ic, "idx_count round-trip");
    let (cx, cy) = view.mesh_vert(0, 0);
    assert!(
        (cx - 40.0).abs() < 1e-4 && (cy - 40.0).abs() < 1e-4,
        "中心顶点 re-base (40,40)，得 ({},{})",
        cx,
        cy
    );
}

#[test]
fn blob_emits_parked_keepalive_entries() {
    use yio_core::list::{ListState, Slot};
    use yio_core::scene::dynamic;

    let mut scene = Scene::default();
    let ul = dynamic::create_root(&mut scene, "div", "").unwrap();
    let mut slots = Vec::new();
    for (i, parked) in [true, false, true].into_iter().enumerate() {
        let node = dynamic::create_node(&mut scene, "div", "").unwrap();
        dynamic::append_child(&mut scene, ul, node).unwrap();
        dynamic::set_reuse_key(&mut scene, node, 0x0001_0000 | (i as u32));
        slots.push(Slot {
            node,
            item_index: i,
            parked,
            template_idx: 0,
        });
    }
    let mut want: Vec<u64> = slots
        .iter()
        .filter(|s| s.parked)
        .map(|s| s.node.0)
        .collect();
    want.sort_unstable();
    scene.lists.0.insert(
        ul,
        ListState {
            slots,
            ..Default::default()
        },
    );

    let blob = super::build_blob(
        &frame(&[
            mesh_node(1, None, 0.0, 0.0, 5.0, 5.0),
            mesh_node(2, None, 0.0, 0.0, 5.0, 5.0),
        ]),
        &scene,
    );
    let view = TestView::parse(&blob);
    assert_eq!(
        view.node_count(),
        2 + 2,
        "node_count = render 条目 2 + parked keepalive 2"
    );
    assert_eq!(view.lean_count(), 2, "lean 行 = 2 个 active render 节点");
    assert_eq!(view.version(), VERSION, "VERSION 同步");

    let parked: Vec<usize> = (0..view.skip_entry_count())
        .filter(|&s| view.skip_entry(s).2 & 0x02 != 0)
        .collect();
    assert_eq!(parked.len(), 2, "恰 2 条 parked keepalive");
    for &s in &parked {
        let (_id, rk, flags) = view.skip_entry(s);
        assert_eq!(flags, 0b10, "parked 条目 flags = bit1 置位、bit0 清");
        assert!(rk > 0, "parked 条目带非零 reuse_key（后端据此认镜像对象）");
    }
    let mut got: Vec<u64> = parked.iter().map(|&s| view.skip_entry(s).0).collect();
    got.sort_unstable();
    assert_eq!(got, want, "keepalive 条目的 node_id 即 parked slot 节点");

    for i in 0..2 {
        assert!(view.visible(i), "render 条目 bit0 置位");
    }
}

#[test]
fn blob_emits_parked_keepalive_for_slot_subtree() {
    use yio_core::list::{ListState, Slot};
    use yio_core::scene::dynamic;

    let mut scene = Scene::default();
    let ul = dynamic::create_root(&mut scene, "div", "").unwrap();
    let slot = dynamic::create_node(&mut scene, "div", "").unwrap();
    dynamic::append_child(&mut scene, ul, slot).unwrap();
    dynamic::set_reuse_key(&mut scene, slot, 0x0001_0000);
    let dot = dynamic::create_node(&mut scene, "div", "").unwrap();
    dynamic::append_child(&mut scene, slot, dot).unwrap();
    let body = dynamic::create_node(&mut scene, "div", "").unwrap();
    dynamic::append_child(&mut scene, slot, body).unwrap();

    scene.lists.0.insert(
        ul,
        ListState {
            slots: vec![Slot {
                node: slot,
                item_index: 0,
                parked: true,
                template_idx: 0,
            }],
            ..Default::default()
        },
    );

    let blob = super::build_blob(&frame(&[]), &scene);
    let view = TestView::parse(&blob);

    let mut got: Vec<u64> = view.skip_parked_ids();
    got.sort_unstable();
    let mut want = [slot.0, dot.0, body.0];
    want.sort_unstable();
    assert_eq!(got.len(), 3, "keepalive 覆盖整子树（根 + 2 后代），不止根");
    assert_eq!(got, want, "根 + 两后代都发 keepalive");

    for s in 0..view.skip_entry_count() {
        let (nid, rk, _flags) = view.skip_entry(s);
        if nid == slot.0 {
            assert_eq!(rk, 0x0001_0000, "slot 根带永久 reuse_key");
        } else {
            assert_eq!(rk, 0, "后代 reuse_key=0（后端按 node_id 池化）");
        }
    }
}

#[test]
fn blob_no_keepalive_when_all_slots_active() {
    use yio_core::list::{ListState, Slot};
    use yio_core::scene::dynamic;

    let mut scene = Scene::default();
    let ul = dynamic::create_root(&mut scene, "div", "").unwrap();
    let node = dynamic::create_node(&mut scene, "div", "").unwrap();
    dynamic::append_child(&mut scene, ul, node).unwrap();
    dynamic::set_reuse_key(&mut scene, node, 0x0001_0000);
    scene.lists.0.insert(
        ul,
        ListState {
            slots: vec![Slot {
                node,
                item_index: 0,
                parked: false,
                template_idx: 0,
            }],
            ..Default::default()
        },
    );

    let blob = super::build_blob(&frame(&[mesh_node(1, None, 0.0, 0.0, 5.0, 5.0)]), &scene);
    let view = TestView::parse(&blob);
    assert_eq!(view.node_count(), 1, "无 parked slot → 零追加");
    assert_eq!(
        view.skip_entry_count(),
        0,
        "skip 段空（无 Skip 行无 keepalive）"
    );
    assert!(view.visible(0));
}

#[test]
fn build_blob_has_magic_and_count() {
    let blob = build_blob(&frame(&[mesh_node(0, None, 10.0, 20.0, 5.0, 5.0)]));
    assert_eq!(&blob[0..4], &MAGIC.to_le_bytes());
    let v = u32::from_le_bytes(blob[4..8].try_into().unwrap());
    assert_eq!(v, VERSION);
    assert_eq!(v, 16);
    let n = u32::from_le_bytes(blob[8..12].try_into().unwrap());
    assert_eq!(n, 1);
}

#[test]
fn grad_params_column_round_trips() {
    let mut grad = yio_core::render::gradient::GradientParams {
        kind: 1,
        angle_deg: 137.0,
        dir: [0.68, -0.73],
        t0: -70.7,
        inv_span: 0.00707,
        center: [1574.4, -129.6],
        radii: [1100.0, 560.0],
        stop_count: 3,
        ..Default::default()
    };
    grad.stops[0] = [0.37, 0.71, 0.83, 0.1, 0.0];
    grad.stops[1] = [0.1, 0.2, 0.3, 0.5, 0.6];
    grad.stops[2] = [0.0, 0.0, 0.0, 0.0, 1.0];

    let mut grad_node = mesh_node_with_program(0, 6);
    grad_node.gradient = grad;
    let plain = mesh_node_with_program(1, 0);

    let blob = build_blob(&frame(&[grad_node, plain]));
    let view = TestView::parse(&blob);
    assert!(view.fat_off(0) > 0, "渐变节点有 fat 引用");
    assert_eq!(view.fat_mask(0) & 0b1000, 0b1000, "fat mask 含 grad 位");
    let bytes = view.grad_bytes(0).expect("grad 块存在");
    let back = yio_core::render::gradient::GradientParams::from_bytes(bytes);
    assert_eq!(back, grad, "grad_params 208B fat 块 round-trip");
    assert_eq!(view.fat_off(1), 0, "纯色节点无胖块（全零不写，省 208B）");
    assert!(view.grad_bytes(1).is_none(), "非渐变节点无 grad 块");
}

#[test]
fn path_idx_column_round_trips() {
    let blob = build_blob(&frame(&[
        mesh_node_with_path(0, Some("icons/skin.png")),
        mesh_node_with_path(1, None),
        mesh_node_with_path(2, Some("icons/skin.png")),
    ]));
    let view = TestView::parse(&blob);
    let idx0 = view.path_idx(0);
    assert!(idx0 > 0, "节点 0 Some(path) → path_idx 应 > 0，实={}", idx0);
    assert_eq!(view.path_idx(1), 0, "节点 1 None（纯色）→ path_idx=0");
    assert_eq!(view.path_idx(2), idx0, "节点 2 同 path → idx 复用（去重）");
    let path = view.read_path(idx0).expect("path_idx>0 应能读回 path");
    assert_eq!(path, "icons/skin.png", "path string table round-trip");
    assert_eq!(view.path_count(), 1, "单 path 去重后 path_count=1");
}

#[test]
fn program_column_round_trips() {
    let blob = build_blob(&frame(&[
        mesh_node_with_program(0, 2), // 带背景图的容器
        mesh_node(1, None, 0.0, 0.0, 5.0, 5.0),
        mesh_node_with_program(2, 0),
    ]));
    let view = TestView::parse(&blob);
    assert_eq!(view.version(), 16, "VERSION=16（列级增量）");
    assert_eq!(view.program(0), 2, "Mesh program=2 round-trip");
    assert_eq!(view.program(1), 0, "Mesh program=0 占位");
    assert_eq!(view.program(2), 0, "Mesh program=0 round-trip");
}

#[test]
fn blob_header_has_text_and_clip_arena_fields() {
    let blob = build_blob(&frame(&[mesh_node(0, None, 0.0, 0.0, 1.0, 1.0)]));

    assert_eq!(u32::from_le_bytes(blob[0..4].try_into().unwrap()), MAGIC);
    assert_eq!(
        u32::from_le_bytes(blob[4..8].try_into().unwrap()),
        16,
        "version=15"
    );
    assert_eq!(
        u32::from_le_bytes(blob[12..16].try_into().unwrap()),
        0,
        "无 Skip 行：skip_count=0"
    );

    let header_len = 16 + 21 * 4 + 4 * 8;
    let mut prev = header_len;
    for i in 0..21usize {
        let o = 16 + i * 4;
        let off = u32::from_le_bytes(blob[o..o + 4].try_into().unwrap()) as usize;
        assert!(
            off >= prev,
            "col_offset[{}] 应 >= header_len({}), 实={}",
            i,
            prev,
            off
        );
        prev = off;
    }

    let mesh_arena_off = u32::from_le_bytes(blob[100..104].try_into().unwrap()) as usize;
    let mesh_arena_len = u32::from_le_bytes(blob[104..108].try_into().unwrap()) as usize;
    assert!(mesh_arena_len > 0, "单 mesh 节点：mesh_arena_len 应 > 0");

    let clip_table_off = u32::from_le_bytes(blob[108..112].try_into().unwrap()) as usize;
    let clip_table_len = u32::from_le_bytes(blob[112..116].try_into().unwrap());
    assert_eq!(
        clip_table_len, 4,
        "clip 表至少含 clip_count(u32)=0，故 len=4"
    );
    assert_eq!(
        clip_table_off,
        mesh_arena_off + mesh_arena_len,
        "clip_table 紧跟 mesh_arena"
    );
    let clip_count =
        u32::from_le_bytes(blob[clip_table_off..clip_table_off + 4].try_into().unwrap());
    assert_eq!(clip_count, 0, "clip_count=0");

    let path_table_off = u32::from_le_bytes(blob[116..120].try_into().unwrap()) as usize;
    let path_table_len = u32::from_le_bytes(blob[120..124].try_into().unwrap());
    assert_eq!(
        path_table_len, 4,
        "无 image_path：path table 仅 path_count=0，len=4"
    );
    assert_eq!(
        path_table_off,
        clip_table_off + clip_table_len as usize,
        "path_table 紧跟 clip_table"
    );
    let path_count =
        u32::from_le_bytes(blob[path_table_off..path_table_off + 4].try_into().unwrap());
    assert_eq!(path_count, 0, "path_count=0");

    let fat_arena_off = u32::from_le_bytes(blob[124..128].try_into().unwrap()) as usize;
    let fat_arena_len = u32::from_le_bytes(blob[128..132].try_into().unwrap()) as usize;
    assert_eq!(fat_arena_len, 0, "无胖块：fat_arena_len=0");
    assert_eq!(
        fat_arena_off,
        path_table_off + path_table_len as usize,
        "fat_arena 紧跟 path_table"
    );
    assert_eq!(
        fat_arena_off + fat_arena_len,
        blob.len(),
        "空 skip 段后 fat_arena 末即 blob 末"
    );
}

#[test]
fn test_view_parses_layout_and_text_placeholders() {
    let blob = build_blob(&frame(&[mesh_node(0, None, 0.0, 0.0, 1.0, 1.0)]));
    let view = TestView::parse(&blob);
    assert_eq!(view.clip_count(), 0, "clip_count=0");
    assert_eq!(view.payload_kind(0), 1, "Mesh payload_kind=1");
    assert_eq!(view.version(), 16, "VERSION=16");
}

#[test]
fn mesh_verts_are_rebased_to_local() {
    let blob = build_blob(&frame(&[mesh_node(0, None, 10.0, 20.0, 5.0, 5.0)]));
    let view = TestView::parse(&blob);
    let verts = view.mesh_verts(0);
    assert_eq!(verts[0], [0.0, 0.0]);
    assert_eq!(verts[2], [5.0, 5.0]);
    let mtx = f32::from_le_bytes(
        view.buf[view.col_off[10]..view.col_off[10] + 4]
            .try_into()
            .unwrap(),
    );
    let mty = f32::from_le_bytes(
        view.buf[view.col_off[11]..view.col_off[11] + 4]
            .try_into()
            .unwrap(),
    );
    assert_eq!(mtx, 10.0);
    assert_eq!(mty, 20.0);
}

#[test]
fn parent_id_minus_one_for_none() {
    let blob = build_blob(&frame(&[mesh_node(0, None, 0.0, 0.0, 1.0, 1.0)]));
    let view = TestView::parse(&blob);
    assert_eq!(view.parent_id(0), -1);
}

#[test]
fn mesh_colors_no_longer_bake_alpha() {
    let blob = build_blob(&frame(&[mesh_node_tinted(
        0,
        [0.5, 0.5, 0.5, 1.0],
        0.5,
        [1.0, 0.0, 0.0, 1.0],
    )]));
    let view = TestView::parse(&blob);
    let colors = view.mesh_colors(0);
    assert_eq!(colors.len(), 4);
    assert_eq!(
        colors[0],
        [1.0, 0.0, 0.0, 1.0],
        "colors.a=原始1.0（alpha 0.5 不烤，走 uniform）"
    );
    let alpha_o = view.col_off[3];
    assert_eq!(
        f32::from_le_bytes(view.buf[alpha_o..alpha_o + 4].try_into().unwrap()),
        0.5
    );
}

// 从序列化字节直接读取各段，校验宿主使用的偏移和步长。
struct TestView<'a> {
    buf: &'a [u8],
    col_off: [usize; 21],
    mesh_arena_off: usize,
    clip_table_off: usize,
    clip_table_len: u32,
    path_table_off: usize,
    path_table_len: u32,
    fat_arena_off: usize,
    fat_arena_len: u32,
    skip_count: u32,
}
impl<'a> TestView<'a> {
    fn parse(buf: &'a [u8]) -> Self {
        assert_eq!(&buf[0..4], &MAGIC.to_le_bytes());
        let skip_count = u32::from_le_bytes(buf[12..16].try_into().unwrap());
        let mut col_off = [0usize; 21];
        let mut h = 16;
        for i in 0..21 {
            col_off[i] = u32::from_le_bytes(buf[h..h + 4].try_into().unwrap()) as usize;
            h += 4;
        }
        let mesh_arena_off = u32::from_le_bytes(buf[h..h + 4].try_into().unwrap()) as usize;
        h += 4;
        let _mesh_arena_len = u32::from_le_bytes(buf[h..h + 4].try_into().unwrap());
        h += 4;
        let clip_table_off = u32::from_le_bytes(buf[h..h + 4].try_into().unwrap()) as usize;
        h += 4;
        let clip_table_len = u32::from_le_bytes(buf[h..h + 4].try_into().unwrap());
        h += 4;
        let path_table_off = u32::from_le_bytes(buf[h..h + 4].try_into().unwrap()) as usize;
        h += 4;
        let path_table_len = u32::from_le_bytes(buf[h..h + 4].try_into().unwrap());
        h += 4;
        let fat_arena_off = u32::from_le_bytes(buf[h..h + 4].try_into().unwrap()) as usize;
        h += 4;
        let fat_arena_len = u32::from_le_bytes(buf[h..h + 4].try_into().unwrap());
        TestView {
            buf,
            col_off,
            mesh_arena_off,
            clip_table_off,
            clip_table_len,
            path_table_off,
            path_table_len,
            fat_arena_off,
            fat_arena_len,
            skip_count,
        }
    }
    fn parent_id(&self, i: usize) -> i64 {
        let o = self.col_off[COL_PARENT_ID] + i * 8;
        i64::from_le_bytes(self.buf[o..o + 8].try_into().unwrap())
    }
    fn node_id(&self, i: usize) -> u64 {
        let o = self.col_off[COL_NODE_ID] + i * 8;
        u64::from_le_bytes(self.buf[o..o + 8].try_into().unwrap())
    }
    fn visible(&self, i: usize) -> bool {
        self.buf[self.col_off[COL_VISIBLE] + i] & 0x01 != 0
    }
    fn skip_entry_count(&self) -> usize {
        self.skip_count as usize
    }
    fn skip_entry(&self, s: usize) -> (u64, u32, u8) {
        let o = self.fat_arena_off + self.fat_arena_len as usize + s * SKIP_ENTRY_SIZE;
        let id = u64::from_le_bytes(self.buf[o..o + 8].try_into().unwrap());
        let rk = u32::from_le_bytes(self.buf[o + 8..o + 12].try_into().unwrap());
        let flags = self.buf[o + 12];
        (id, rk, flags)
    }
    fn skip_parked_ids(&self) -> Vec<u64> {
        (0..self.skip_entry_count())
            .filter(|&s| self.skip_entry(s).2 & 0x02 != 0)
            .map(|s| self.skip_entry(s).0)
            .collect()
    }
    fn mesh_verts(&self, i: usize) -> Vec<[f32; 2]> {
        let (seg, vc) = self.mesh_seg(i);
        let mut p = seg + 8;
        (0..vc)
            .map(|_| {
                let vx = f32::from_le_bytes(self.buf[p..p + 4].try_into().unwrap());
                p += 4;
                let vy = f32::from_le_bytes(self.buf[p..p + 4].try_into().unwrap());
                p += 4;
                [vx, vy]
            })
            .collect()
    }
    fn mesh_colors(&self, i: usize) -> Vec<[f32; 4]> {
        let (seg, vc) = self.mesh_seg(i);
        let mut p = seg + 8;
        p += vc * 2 * 4 * 2;
        (0..vc)
            .map(|_| {
                let r = f32::from_le_bytes(self.buf[p..p + 4].try_into().unwrap());
                p += 4;
                let g = f32::from_le_bytes(self.buf[p..p + 4].try_into().unwrap());
                p += 4;
                let b = f32::from_le_bytes(self.buf[p..p + 4].try_into().unwrap());
                p += 4;
                let a = f32::from_le_bytes(self.buf[p..p + 4].try_into().unwrap());
                p += 4;
                [r, g, b, a]
            })
            .collect()
    }
    fn mesh_seg(&self, i: usize) -> (usize, usize) {
        let seg = self.mesh_arena_off
            + u32::from_le_bytes(
                self.buf[self.col_off[COL_MESH_OFF] + i * 4..][0..4]
                    .try_into()
                    .unwrap(),
            ) as usize;
        let vc = u32::from_le_bytes(self.buf[seg..seg + 4].try_into().unwrap()) as usize;
        (seg, vc)
    }
    fn path_idx(&self, i: usize) -> u32 {
        u32::from_le_bytes(
            self.buf[self.col_off[COL_PATH_IDX] + i * 4..][0..4]
                .try_into()
                .unwrap(),
        )
    }
    fn path_count(&self) -> u32 {
        if self.path_table_len >= 4 {
            u32::from_le_bytes(
                self.buf[self.path_table_off..self.path_table_off + 4]
                    .try_into()
                    .unwrap(),
            )
        } else {
            0
        }
    }
    fn read_path(&self, idx: u32) -> Option<String> {
        if idx == 0 {
            return None;
        }
        let count = self.path_count();
        assert!(idx <= count, "path_idx {} 超出 path_count {}", idx, count);
        let mut p = self.path_table_off + 4;
        for n in 1..=idx {
            let len = u32::from_le_bytes(self.buf[p..p + 4].try_into().unwrap()) as usize;
            p += 4;
            if n == idx {
                let bytes = &self.buf[p..p + len];
                return Some(std::str::from_utf8(bytes).ok()?.to_string());
            }
            p += len;
        }
        None
    }
    fn program(&self, i: usize) -> u8 {
        self.buf[self.col_off[COL_PROGRAM] + i]
    }
    // 扩展区偏移从 1 起算，0 表示没有扩展数据。
    fn fat_off(&self, i: usize) -> u32 {
        u32::from_le_bytes(
            self.buf[self.col_off[COL_FAT_OFF] + i * 4..][0..4]
                .try_into()
                .unwrap(),
        )
    }
    fn fat_mask(&self, i: usize) -> u8 {
        let off = self.fat_off(i);
        if off == 0 {
            return 0;
        }
        self.buf[self.fat_arena_off + (off - 1) as usize]
    }
    fn fat_block(&self, i: usize, bit: u8) -> Option<&'a [u8]> {
        const CM: u8 = 0b0001;
        const EFFECT: u8 = 0b0010;
        const SHADOW: u8 = 0b0100;
        let off = self.fat_off(i);
        if off == 0 {
            return None;
        }
        let mask = self.buf[self.fat_arena_off + (off - 1) as usize];
        if mask & bit == 0 {
            return None;
        }
        let mut p = self.fat_arena_off + off as usize;
        if mask & CM != 0 {
            if bit == CM {
                return Some(&self.buf[p..p + 80]);
            }
            p += 80;
        }
        if mask & EFFECT != 0 {
            if bit == EFFECT {
                return Some(&self.buf[p..p + EffectBlock::SIZE]);
            }
            p += EffectBlock::SIZE;
        }
        if mask & SHADOW != 0 {
            if bit == SHADOW {
                return Some(&self.buf[p..p + 24]);
            }
            p += 24;
        }
        Some(&self.buf[p..p + 208])
    }
    fn color_matrix(&self, i: usize) -> [f32; 20] {
        let mut m = [0.0; 20];
        if let Some(b) = self.fat_block(i, 0b0001) {
            for j in 0..20 {
                m[j] = f32::from_le_bytes(b[j * 4..j * 4 + 4].try_into().unwrap());
            }
        }
        m
    }
    fn effect_block_f32(&self, i: usize, j: usize) -> f32 {
        self.fat_block(i, 0b0010)
            .map(|b| f32::from_le_bytes(b[j * 4..j * 4 + 4].try_into().unwrap()))
            .unwrap_or(0.0)
    }
    fn shadow_params_f32(&self, i: usize, j: usize) -> f32 {
        self.fat_block(i, 0b0100)
            .map(|b| f32::from_le_bytes(b[j * 4..j * 4 + 4].try_into().unwrap()))
            .unwrap_or(0.0)
    }
    fn grad_bytes(&self, i: usize) -> Option<&'a [u8]> {
        self.fat_block(i, 0b1000)
    }
    fn change_level(&self, i: usize) -> u8 {
        self.buf[self.col_off[COL_CHANGE_LEVEL] + i]
    }
    fn reuse_key(&self, i: usize) -> u32 {
        let o = self.col_off[COL_REUSE_KEY] + i * 4;
        u32::from_le_bytes(self.buf[o..o + 4].try_into().unwrap())
    }
    fn mesh_len_col(&self, i: usize) -> u32 {
        u32::from_le_bytes(
            self.buf[self.col_off[COL_MESH_LEN] + i * 4..][0..4]
                .try_into()
                .unwrap(),
        )
    }
    fn version(&self) -> u32 {
        u32::from_le_bytes(self.buf[4..8].try_into().unwrap())
    }
    fn node_count(&self) -> u32 {
        u32::from_le_bytes(self.buf[8..12].try_into().unwrap())
    }
    fn lean_count(&self) -> u32 {
        (self.col_off_len(COL_NODE_ID) / 8) as u32
    }
    fn col_off_len(&self, col: usize) -> usize {
        let start = self.col_off[col];
        let end = if col + 1 < 21 {
            self.col_off[col + 1]
        } else {
            self.mesh_arena_off
        };
        end - start
    }
    fn payload_kind(&self, i: usize) -> u8 {
        self.buf[self.col_off[COL_KIND] + i]
    }
    fn mesh_vert_count(&self, i: usize) -> (u32, u32) {
        let (seg, _vc) = self.mesh_seg(i);
        let vc = u32::from_le_bytes(self.buf[seg..seg + 4].try_into().unwrap());
        let ic = u32::from_le_bytes(self.buf[seg + 4..seg + 8].try_into().unwrap());
        (vc, ic)
    }
    fn mesh_vert(&self, i: usize, vi: usize) -> (f32, f32) {
        let (seg, _vc) = self.mesh_seg(i);
        let p = seg + 8 + vi * 2 * 4;
        let vx = f32::from_le_bytes(self.buf[p..p + 4].try_into().unwrap());
        let vy = f32::from_le_bytes(self.buf[p + 4..p + 8].try_into().unwrap());
        (vx, vy)
    }
    fn mesh_color_alpha(&self, i: usize, vi: usize) -> f32 {
        let (seg, vc) = self.mesh_seg(i);
        let colors_off = seg + 8 + vc * 2 * 4 * 2;
        let a_off = colors_off + vi * 16 + 12;
        f32::from_le_bytes(self.buf[a_off..a_off + 4].try_into().unwrap())
    }
    fn clip_count(&self) -> u32 {
        if self.clip_table_len >= 4 {
            u32::from_le_bytes(
                self.buf[self.clip_table_off..self.clip_table_off + 4]
                    .try_into()
                    .unwrap(),
            )
        } else {
            0
        }
    }
    #[allow(clippy::type_complexity)]
    fn read_clips(
        &self,
    ) -> Vec<(
        u32,
        u32,
        [f32; 6],
        (f32, f32),
        Option<[(f32, f32); 4]>,
        (f32, f32, f32),
        Vec<(f32, f32)>,
    )> {
        let count = self.clip_count() as usize;
        let entries_end = self.clip_table_off + 4 + count * 92;
        let mut p = self.clip_table_off + 4;
        (0..count)
            .map(|_| {
                let cid = u32::from_le_bytes(self.buf[p..p + 4].try_into().unwrap());
                p += 4;
                let flags = u32::from_le_bytes(self.buf[p..p + 4].try_into().unwrap());
                p += 4;
                let mut frame = [0.0f32; 6];
                for v in frame.iter_mut() {
                    *v = f32::from_le_bytes(self.buf[p..p + 4].try_into().unwrap());
                    p += 4;
                }
                let rw = f32::from_le_bytes(self.buf[p..p + 4].try_into().unwrap());
                p += 4;
                let rh = f32::from_le_bytes(self.buf[p..p + 4].try_into().unwrap());
                p += 4;
                let mut radii = [(0.0f32, 0.0f32); 4];
                for corner in radii.iter_mut() {
                    let rx = f32::from_le_bytes(self.buf[p..p + 4].try_into().unwrap());
                    p += 4;
                    let ry = f32::from_le_bytes(self.buf[p..p + 4].try_into().unwrap());
                    p += 4;
                    *corner = (rx, ry);
                }
                let all_zero = radii.iter().all(|&(rx, ry)| rx == 0.0 && ry == 0.0);
                let radii_opt = if all_zero { None } else { Some(radii) };
                let cx = f32::from_le_bytes(self.buf[p..p + 4].try_into().unwrap());
                p += 4;
                let cy = f32::from_le_bytes(self.buf[p..p + 4].try_into().unwrap());
                p += 4;
                let r = f32::from_le_bytes(self.buf[p..p + 4].try_into().unwrap());
                p += 4;
                let poly_count =
                    u32::from_le_bytes(self.buf[p..p + 4].try_into().unwrap()) as usize;
                p += 4;
                let poly_off = u32::from_le_bytes(self.buf[p..p + 4].try_into().unwrap()) as usize;
                p += 4;
                let mut poly = Vec::with_capacity(poly_count);
                let mut q = entries_end + poly_off;
                for _ in 0..poly_count {
                    let x = f32::from_le_bytes(self.buf[q..q + 4].try_into().unwrap());
                    let y = f32::from_le_bytes(self.buf[q + 4..q + 8].try_into().unwrap());
                    poly.push((x, y));
                    q += 8;
                }
                (cid, flags, frame, (rw, rh), radii_opt, (cx, cy, r), poly)
            })
            .collect()
    }
}

#[test]
fn clip_table_round_trip_with_entries() {
    let node = mesh_node(0, None, 0.0, 0.0, 1.0, 1.0);
    let frame = FrameData {
        nodes: vec![node],
        clips: vec![
            ClipEntry {
                context_id: 1,
                inv_frame: [1.0, 0.0, 0.0, 1.0, 10.0, 20.0],
                rect: Some(yio_core::render::ClipRectSpec {
                    w: 100.0,
                    h: 100.0,
                    radii: None,
                }),
                shape: yio_core::style::resolved::ClipShape::None,
            },
            ClipEntry {
                context_id: 2,
                inv_frame: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
                rect: None,
                shape: yio_core::style::resolved::ClipShape::Circle {
                    cx: 50.0,
                    cy: 50.0,
                    r: 50.0,
                },
            },
        ],
        warnings: Vec::new(),
        composite: Default::default(),
    };
    let blob = build_blob(&frame);
    let view = TestView::parse(&blob);
    assert_eq!(view.clip_count(), 2, "clip_count == 2");
    let clips = view.read_clips();
    assert_eq!(clips.len(), 2);
    assert_eq!(clips[0].0, 1);
    assert_eq!(clips[0].1, 0b001, "rect-only entry flags");
    assert_eq!(clips[0].2, [1.0, 0.0, 0.0, 1.0, 10.0, 20.0]);
    assert_eq!(clips[0].3, (100.0, 100.0));
    assert!(clips[0].4.is_none(), "radii=None → 全零");
    assert_eq!(clips[0].5, (0.0, 0.0, 0.0), "无 circle 参数");
    assert!(clips[0].6.is_empty(), "无 poly");
    assert_eq!(clips[1].0, 2);
    assert_eq!(clips[1].1, 0b100, "circle-only entry flags");
    assert_eq!(clips[1].3, (0.0, 0.0), "无 rect");
    assert_eq!(clips[1].5, (50.0, 50.0, 50.0), "circle cx,cy,r");
    assert_eq!(view.clip_table_len, 188, "clip_table_len = 4 + count×92");
    assert_eq!(
        view.path_table_off,
        view.clip_table_off + view.clip_table_len as usize,
        "path_table 紧跟 clip_table"
    );
    assert_eq!(
        view.path_table_off + view.path_table_len as usize,
        blob.len(),
        "path_table 应是 blob 末段"
    );
}

#[test]
fn clip_table_polygon_round_trip() {
    let node = mesh_node(0, None, 0.0, 0.0, 1.0, 1.0);
    let frame = FrameData {
        nodes: vec![node],
        clips: vec![
            ClipEntry {
                context_id: 1,
                inv_frame: yio_core::transform::IDENTITY,
                rect: None,
                shape: yio_core::style::resolved::ClipShape::Polygon {
                    points: vec![(50.0, 0.0), (100.0, 50.0), (50.0, 100.0), (0.0, 50.0)],
                },
            },
            ClipEntry {
                context_id: 2,
                inv_frame: yio_core::transform::IDENTITY,
                rect: None,
                shape: yio_core::style::resolved::ClipShape::Polygon {
                    points: vec![(10.0, 20.0), (30.0, 20.0), (30.0, 40.0)],
                },
            },
        ],
        warnings: Vec::new(),
        composite: Default::default(),
    };
    let blob = build_blob(&frame);
    let view = TestView::parse(&blob);
    assert_eq!(view.clip_count(), 2);
    let clips = view.read_clips();
    assert_eq!(clips[0].1, 0b100 | (1 << 8), "polygon entry flags");
    assert_eq!(
        clips[0].6,
        vec![(50.0, 0.0), (100.0, 50.0), (50.0, 100.0), (0.0, 50.0)],
        "菱形 4 点保真"
    );
    assert_eq!(clips[1].1, 0b100 | (1 << 8));
    assert_eq!(
        clips[1].6,
        vec![(10.0, 20.0), (30.0, 20.0), (30.0, 40.0)],
        "三角形 3 点保真"
    );
    assert_eq!(view.clip_table_len, 244, "clip_table_len 含 poly arena");
}

#[test]
fn empty_clip_table_round_trip() {
    let blob = build_blob(&frame(&[mesh_node(0, None, 0.0, 0.0, 1.0, 1.0)]));
    let view = TestView::parse(&blob);
    assert_eq!(view.clip_count(), 0);
    assert_eq!(
        view.clip_table_len, 4,
        "空 clip 表 len=4（仅 clip_count=0）"
    );
    assert_eq!(view.read_clips().len(), 0);
}

#[test]
fn clip_table_radii_round_trip() {
    let node = mesh_node(0, None, 0.0, 0.0, 1.0, 1.0);
    let radii = [
        (10.0, 12.0), // 左上
        (20.0, 22.0), // 右上
        (30.0, 32.0), // 右下
        (40.0, 42.0), // 左下
    ];
    let frame = FrameData {
        nodes: vec![node],
        clips: vec![ClipEntry {
            context_id: 1,
            inv_frame: yio_core::transform::IDENTITY,
            rect: Some(yio_core::render::ClipRectSpec {
                w: 100.0,
                h: 80.0,
                radii: Some(radii),
            }),
            shape: yio_core::style::resolved::ClipShape::None,
        }],
        warnings: Vec::new(),
        composite: Default::default(),
    };
    let blob = build_blob(&frame);
    let view = TestView::parse(&blob);
    assert_eq!(view.clip_count(), 1);
    assert_eq!(view.clip_table_len, 96, "圆角 clip entry 92B");
    let clips = view.read_clips();
    assert_eq!(clips.len(), 1);
    assert_eq!(clips[0].0, 1);
    assert_eq!(clips[0].1, 0b011, "rect + radii flags");
    assert_eq!(clips[0].3, (100.0, 80.0), "box-local rect (w,h)");
    let r = clips[0].4.expect("radii 应 Some");
    for i in 0..4 {
        assert!(
            (r[i].0 - radii[i].0).abs() < 1e-5 && (r[i].1 - radii[i].1).abs() < 1e-5,
            "corner[{i}] 期望 {:?} 得 {:?}",
            radii[i],
            r[i]
        );
    }
}

#[test]
fn merged_mesh_blob_keeps_absolute_verts_and_no_double_alpha() {
    let merged = RenderNode {
        mount_root_id: 0,
        node_id: 1,
        parent_id: None,
        visible: true,
        alpha: 1.0,
        color_tint: [1.0; 4],
        world_matrix: transform::IDENTITY,
        blend: BlendMode::Normal,
        mask_context: MaskContext(0),
        sort_key: 0,
        change_level: ChangeLevel::Full,
        reuse_key: 0,
        effect: EffectBlock::default(),
        shadow_params: [0.0; 6],
        gradient: yio_core::render::gradient::GradientParams::default(),
        payload: NodePayload::Mesh {
            verts: vec![
                [0.0, 0.0],
                [10.0, 0.0],
                [10.0, 10.0],
                [0.0, 10.0],
                [100.0, 0.0],
                [110.0, 0.0],
                [110.0, 10.0],
                [100.0, 10.0],
            ],
            uvs: vec![[0.0, 0.0]; 8],
            colors: vec![
                [1.0, 1.0, 1.0, 1.0],
                [1.0, 1.0, 1.0, 1.0],
                [1.0, 1.0, 1.0, 1.0],
                [1.0, 1.0, 1.0, 1.0],
                [1.0, 1.0, 1.0, 0.5],
                [1.0, 1.0, 1.0, 0.5],
                [1.0, 1.0, 1.0, 0.5],
                [1.0, 1.0, 1.0, 0.5],
            ],
            indices: vec![0, 1, 2, 0, 2, 3, 4, 5, 6, 4, 6, 7],
            image_path: Some("merged/atlas.png".into()),
            program: 0,
            color_matrix: [0.0; 20],
        },
    };
    let frame = FrameData {
        nodes: vec![merged],
        clips: vec![],
        warnings: vec![],
        composite: Default::default(),
    };
    let buf = build_blob(&frame);
    let view = TestView::parse(&buf);
    assert_eq!(view.node_count(), 1);
    assert_eq!(view.payload_kind(0), 1, "merged 仍是 Mesh payload_kind=1");
    let (vc, _ic) = view.mesh_vert_count(0);
    assert_eq!(vc, 8, "merged segment 8 顶点");
    let (vx, vy) = view.mesh_vert(0, 0);
    assert_eq!((vx, vy), (0.0, 0.0));
    let (vx5, vy5) = view.mesh_vert(0, 4);
    assert_eq!((vx5, vy5), (100.0, 0.0));
    let ca = view.mesh_color_alpha(0, 4);
    assert!((ca - 0.5).abs() < 1e-6, "merged alpha=1 → blob 不二次烤");
    for vi in 0..4 {
        let a = view.mesh_color_alpha(0, vi);
        assert!((a - 1.0).abs() < 1e-6, "第一组 colors.a=1.0");
    }
}
#[test]
fn blob_world_matrix_roundtrip() {
    let mk = |wm: transform::Affine2| RenderNode {
        mount_root_id: 0,
        node_id: 0,
        parent_id: None,
        visible: true,
        alpha: 1.0,
        color_tint: [1.0; 4],
        world_matrix: wm,
        blend: BlendMode::Normal,
        mask_context: MaskContext(0),
        sort_key: 0,
        change_level: ChangeLevel::Full,
        reuse_key: 0,
        effect: EffectBlock::default(),
        shadow_params: [0.0; 6],
        gradient: yio_core::render::gradient::GradientParams::default(),
        payload: NodePayload::Mesh {
            verts: vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]],
            uvs: vec![[0.0, 0.0]; 4],
            colors: vec![[1.0; 4]; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
            image_path: None,
            program: 0,
            color_matrix: [0.0; 20],
        },
    };
    let pure = mk(transform::from_translate(5.0, 7.0));
    let skew = mk(transform::from_scale(2.0, 1.0).mul(transform::from_rotate(0.5)));
    let blob = build_blob(&FrameData {
        nodes: vec![pure, skew],
        clips: vec![],
        warnings: vec![],
        composite: Default::default(),
    });
    assert_eq!(
        u32::from_le_bytes(blob[4..8].try_into().unwrap()),
        16,
        "VERSION=16"
    );
    assert!(blob.len() > 100);
}

#[test]
fn blob_pure_mesh_kind_is_one() {
    let rn = mesh_node(0, None, 0.0, 0.0, 1.0, 1.0);
    let frame = FrameData {
        nodes: vec![rn],
        clips: vec![],
        warnings: vec![],
        composite: Default::default(),
    };
    let blob = build_blob(&frame);
    assert!(!blob.is_empty(), "纯色 mesh 节点 blob 非空");
    assert_eq!(&blob[0..4], &MAGIC.to_le_bytes(), "magic");
    let view = TestView::parse(&blob);
    assert_eq!(view.node_count(), 1, "单节点占 1 位");
    assert_eq!(view.payload_kind(0), 1, "纯色 mesh payload_kind==1 透传");
    assert_eq!(view.program(0), 0, "纯色 mesh program=0");
    assert_eq!(
        u32::from_le_bytes(blob[4..8].try_into().unwrap()),
        16,
        "VERSION=16"
    );
}

#[test]
fn blob_color_matrix_column_round_trips() {
    let matrix = [
        0.299, 0.587, 0.114, 0.0, 0.0, 0.299, 0.587, 0.114, 0.0, 0.0, 0.299, 0.587, 0.114, 0.0,
        0.0, 0.0, 0.0, 0.0, 1.0, 0.0,
    ];
    let nodes = vec![RenderNode {
        mount_root_id: 0,
        node_id: 1,
        parent_id: None,
        visible: true,
        alpha: 1.0,
        color_tint: [1.0; 4],
        world_matrix: [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
        mask_context: MaskContext(0),
        sort_key: 0,
        blend: BlendMode::Normal,
        change_level: ChangeLevel::Full,
        reuse_key: 0,
        effect: EffectBlock::default(),
        shadow_params: [0.0; 6],
        gradient: yio_core::render::gradient::GradientParams::default(),
        payload: NodePayload::Mesh {
            verts: vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]],
            uvs: vec![[0.0, 0.0]; 4],
            colors: vec![[1.0; 4]; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
            image_path: None,
            program: 3,
            color_matrix: matrix,
        },
    }];
    let blob = build_blob(&FrameData {
        nodes,
        clips: vec![],
        warnings: vec![],
        composite: Default::default(),
    });
    let view = TestView::parse(&blob);
    assert_eq!(view.version(), 16, "VERSION=16（列级增量）");
    assert_eq!(view.program(0), 3, "program=3 round-trip");
    let m = view.color_matrix(0);
    for i in 0..20 {
        assert!(
            (m[i] - matrix[i]).abs() < 1e-5,
            "color_matrix[{}] round-trip",
            i
        );
    }
}

#[test]
fn change_level_column_round_trips() {
    let mut skip = mesh_node(0, None, 0.0, 0.0, 5.0, 5.0);
    skip.change_level = ChangeLevel::Skip;
    let mut header = mesh_node(1, None, 0.0, 0.0, 5.0, 5.0);
    header.change_level = ChangeLevel::Header;
    let mut full = mesh_node(2, None, 0.0, 0.0, 5.0, 5.0);
    full.change_level = ChangeLevel::Full;
    let blob = build_blob(&frame(&[skip, header, full]));
    let view = TestView::parse(&blob);
    assert_eq!(view.version(), 16, "VERSION=16");
    assert_eq!(view.node_count(), 3, "总条目数 = lean 2 + skip 1");
    assert_eq!(view.lean_count(), 2, "Skip 行出 SOA");
    assert_eq!(view.skip_entry_count(), 1, "Skip 行进 skip 段");
    assert_eq!(view.skip_entry(0).0, 0, "skip 条目 node_id=0");
    assert_eq!(view.change_level(0), 1, "lean[0]=Header=1");
    assert_eq!(view.change_level(1), 2, "lean[1]=Full=2");
    assert_eq!(view.mesh_len_col(0), 0, "Header 不写 arena");
    assert!(view.mesh_len_col(1) > 0, "Full 写 arena");
}

#[test]
fn blob_v9_round_trips_reuse_key() {
    let rn = RenderNode {
        mount_root_id: 0,
        node_id: 7,
        parent_id: None,
        visible: true,
        alpha: 1.0,
        color_tint: [1.0; 4],
        world_matrix: transform::IDENTITY,
        blend: BlendMode::Normal,
        mask_context: MaskContext(0),
        sort_key: 0,
        change_level: ChangeLevel::Full,
        reuse_key: 42,
        effect: EffectBlock::default(),
        shadow_params: [0.0; 6],
        gradient: yio_core::render::gradient::GradientParams::default(),
        payload: NodePayload::Mesh {
            verts: vec![[0.0, 0.0]; 4],
            uvs: vec![[0.0, 0.0]; 4],
            colors: vec![[1.0; 4]; 4],
            indices: vec![0, 1, 2, 0, 2, 3],
            image_path: None,
            program: 0,
            color_matrix: [0.0; 20],
        },
    };
    let blob = build_blob(&frame(&[rn]));
    let view = TestView::parse(&blob);
    assert_eq!(view.version(), 16, "blob VERSION=16");
    assert_eq!(view.reuse_key(0), 42, "reuse_key round-trip");
}

#[test]
fn blob_writes_effect_block_column() {
    let mut effect = EffectBlock::default();
    effect.outline_width = 2.0;
    effect.glow_power = 0.5;
    let mut node_with_effect = mesh_node(0, None, 0.0, 0.0, 5.0, 5.0);
    node_with_effect.effect = effect;
    let plain_node = mesh_node(1, None, 0.0, 0.0, 5.0, 5.0);

    let blob = build_blob(&frame(&[plain_node, node_with_effect]));
    let view = TestView::parse(&blob);

    assert_eq!(
        view.effect_block_f32(0, 0),
        0.0,
        "默认 effect：outline_width=0"
    );
    assert_eq!(
        view.effect_block_f32(1, 0),
        2.0,
        "effect outline_width=2.0 round-trip"
    );
    for j in 1..5 {
        assert_eq!(
            view.effect_block_f32(1, j),
            0.0,
            "outline_color 默认全 0（f32 idx {}）",
            j
        );
    }
    assert_eq!(
        view.effect_block_f32(1, 26),
        0.5,
        "effect glow_power=0.5 round-trip（f32 idx 26）"
    );
    for j in 0..(EffectBlock::SIZE / 4) {
        assert_eq!(
            view.effect_block_f32(0, j),
            0.0,
            "默认 effect 全 0（f32 idx {}）",
            j
        );
    }
}

#[test]
fn blob_writes_shadow_params_column() {
    let params = [12.5, 6.0, 3.0, 2.5, 1.0, 0.0];
    let mut node_with_shadow = mesh_node(0, None, 0.0, 0.0, 5.0, 5.0);
    node_with_shadow.shadow_params = params;
    let plain_node = mesh_node(1, None, 0.0, 0.0, 5.0, 5.0);

    let blob = build_blob(&frame(&[plain_node, node_with_shadow]));
    let view = TestView::parse(&blob);

    for j in 0..6 {
        assert_eq!(
            view.shadow_params_f32(0, j),
            0.0,
            "默认 shadow_params 全 0（f32 idx {}）",
            j
        );
    }
    for j in 0..6 {
        assert_eq!(
            view.shadow_params_f32(1, j),
            params[j],
            "shadow_params[{}] round-trip",
            j
        );
    }
}

#[test]
fn blob_column_count_is_21() {
    let blob = build_blob(&frame(&[mesh_node(0, None, 0.0, 0.0, 1.0, 1.0)]));
    assert_eq!(
        u32::from_le_bytes(blob[4..8].try_into().unwrap()),
        16,
        "VERSION=16（列级增量；21 lean 列）"
    );
    let mesh_arena_off_field_at = 16 + 21 * 4;
    assert_eq!(
        mesh_arena_off_field_at, 100,
        "v15 header：N=21 列 → mesh_arena_off @ 100"
    );
    let mesh_arena_off = u32::from_le_bytes(
        blob[mesh_arena_off_field_at..mesh_arena_off_field_at + 4]
            .try_into()
            .unwrap(),
    ) as usize;
    assert!(
        mesh_arena_off >= 132,
        "21 列布局后 mesh_arena_off({}) >= header_len(132)",
        mesh_arena_off
    );
}

#[test]
fn blob_column_lengths_match_lean_rows_times_stride() {
    let blob = build_blob(&frame(&[
        mesh_node(0, None, 0.0, 0.0, 1.0, 1.0),
        mesh_node(1, None, 2.0, 2.0, 3.0, 3.0),
    ]));
    let node_count = u32::from_le_bytes(blob[8..12].try_into().unwrap()) as usize;
    assert_eq!(node_count, 2, "2 render nodes");

    let strides: [usize; 21] = [
        8, 8, 1, 4, 4, 4, 4, 4, 4, 4, 4, 4, 1, 4, 4, 4, 1, 1, 4, 8, 4,
    ];
    let mut col_off = [0usize; 21];
    for k in 0..21 {
        col_off[k] =
            u32::from_le_bytes(blob[16 + k * 4..16 + k * 4 + 4].try_into().unwrap()) as usize;
    }
    let arena_off = u32::from_le_bytes(blob[100..104].try_into().unwrap()) as usize;

    for k in 0..21 {
        let start = col_off[k];
        let end = if k < 20 { col_off[k + 1] } else { arena_off };
        let actual_len = end - start;
        let expected = node_count * strides[k];
        assert_eq!(
            actual_len, expected,
            "col {} len: {} (expected {} = {} * {})",
            k, actual_len, expected, node_count, strides[k]
        );
    }
}

#[test]
fn v15_all_skip_frame_costs_sixteen_bytes_per_row() {
    let mk = |id: u64| {
        let mut n = mesh_node(id, None, 0.0, 0.0, 5.0, 5.0);
        n.change_level = ChangeLevel::Skip;
        n
    };
    const N: usize = 100;
    let nodes: Vec<_> = (0..N as u64).map(mk).collect();
    let blob = build_blob(&frame(&nodes));
    assert_eq!(
        blob.len(),
        132 + 4 + 4 + N * SKIP_ENTRY_SIZE,
        "全 Skip 帧字节预算（132 header + 8 空 arena 表 + 16×{N}）"
    );
    let view = TestView::parse(&blob);
    assert_eq!(view.skip_entry_count(), N, "全部行进 skip 段");
    assert_eq!(view.lean_count(), 0, "SOA 零行");
    for s in 0..N {
        let (id, _rk, flags) = view.skip_entry(s);
        assert_eq!(id, s as u64);
        assert_eq!(flags, 0, "render Skip 行 flags=0（非 parked）");
    }
}

#[test]
fn v15_header_row_lean_stride_is_eighty_four_bytes() {
    let mut h = mesh_node(0, None, 0.0, 0.0, 5.0, 5.0);
    h.change_level = ChangeLevel::Header;
    let blob = build_blob(&frame(&[h]));
    let view = TestView::parse(&blob);
    assert_eq!(view.lean_count(), 1);
    let lean_bytes = view.mesh_arena_off - view.col_off[COL_NODE_ID];
    assert_eq!(lean_bytes, 84, "lean 21 列 stride 合计 84B/行");
    assert_eq!(
        blob.len(),
        132 + 84 + 4 + 4,
        "Header 单行帧 = header 132 + lean 84 + clip 4 + path 4"
    );
}

#[test]
fn v15_mount_id_column_defaults_zero() {
    let blob = build_blob(&frame(&[mesh_node(0, None, 0.0, 0.0, 1.0, 1.0)]));
    let view = TestView::parse(&blob);
    let o = view.col_off[COL_MOUNT_ID];
    assert_eq!(
        u64::from_le_bytes(view.buf[o..o + 8].try_into().unwrap()),
        0,
        "mount_id 列在 v15 落位（未挂载行恒 0）"
    );
    assert_eq!(view.node_id(0), 0, "lean node_id 访问器仍按列序读");
}

#[test]
fn v15_mount_id_column_carries_row_slot() {
    let mut mounted = mesh_node(0, None, 0.0, 0.0, 1.0, 1.0);
    mounted.mount_root_id = 7;
    let mut screen = mesh_node(1, None, 2.0, 0.0, 1.0, 1.0);
    screen.mount_root_id = 0;
    let blob = build_blob(&frame(&[mounted, screen]));
    let view = TestView::parse(&blob);
    let read_mount = |row: usize| -> u64 {
        let o = view.col_off[COL_MOUNT_ID] + row * 8;
        u64::from_le_bytes(view.buf[o..o + 8].try_into().unwrap())
    };
    assert_eq!(read_mount(0), 7, "挂载行写槽位");
    assert_eq!(read_mount(1), 0, "屏幕空间行恒 0（同帧混排）");
}

#[test]
fn setting_visibility_publishes_the_changed_node_to_the_host() {
    use crate::{
        test_helpers::stage_new_with_dejavu, yio_stage_append_child, yio_stage_borrow_frame,
        yio_stage_create_node, yio_stage_create_root, yio_stage_free, yio_stage_set_node_visible,
        yio_stage_tick,
    };
    let stage = stage_new_with_dejavu(100.0, 50.0);
    let css = b"width:30px;height:20px;background-color:#123456;opacity:0.5";
    let root = yio_stage_create_root(stage, b"div".as_ptr(), 3, std::ptr::null(), 0);
    let button = yio_stage_create_node(stage, b"button".as_ptr(), 6, css.as_ptr(), css.len());
    assert_eq!(yio_stage_append_child(stage, root, button), 0);
    for visible in [true, false, true] {
        assert_eq!(yio_stage_set_node_visible(stage, button, visible as u8), 0);
        yio_stage_tick(stage, 0.0);
        let mut len = 0;
        let bytes = yio_stage_borrow_frame(stage, &mut len);
        assert!(!bytes.is_null());
        let frame = TestView::parse(unsafe { std::slice::from_raw_parts(bytes, len) });
        let row = (0..frame.lean_count() as usize)
            .find(|&i| frame.node_id(i) == button)
            .unwrap();
        assert_eq!(frame.visible(row), visible);
    }
    yio_stage_free(stage);
}
