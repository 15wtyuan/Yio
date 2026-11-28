//! Keyboard, text and pointer input in design-space coordinates.

use crate::event::{Signal, UiEvent};
use crate::scene::node::{ControlState, NodeFlags, NodeId, NodeKind, Scene};
use crate::scroll::{SCROLL_THRESHOLD_MOUSE, SCROLL_THRESHOLD_TOUCH};

/// 每帧一次的软件指针形态决策输出（#93 桌面指针 affordance）。
/// 判别值即 FFI 线格式（`yio_stage_cursor_query` 直接返回），宿主缓存去抖后驱动
/// `Cursor.SetCursor`。触摸设备无悬停语义，宿主侧自行不消费即可（决策恒基于鼠标槽）。
#[repr(u32)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CursorIntent {
    /// 系统箭头（缺省：无命中 / 非 pressable 命中 / 作者 `cursor:default`）。
    #[default]
    Arrow = 0,
    /// 手型 pointer：pressable 控件悬停（UA 默认）或作者 `cursor:pointer`。
    Hand = 1,
    /// 元素级隐藏软件指针：作者 `cursor:none`（游戏自绘光标让位用）。
    Hidden = 2,
}

impl CursorIntent {
    pub fn from_u32(v: u32) -> Self {
        match v {
            1 => CursorIntent::Hand,
            2 => CursorIntent::Hidden,
            _ => CursorIntent::Arrow,
        }
    }

    pub fn as_u32(self) -> u32 {
        self as u32
    }
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct PointerEvent {
    pub kind: PointerKind,
    pub button: u8,
    pub pad: [u8; 2],
    pub touch_id: i32, // -1=鼠标主指 slots[0]；>=0=触摸 fingerId
    pub x: f32,
    pub y: f32,
}

/// 指针事件种类。repr(u8)：FFI 1 字节判别（PointerEvent 16B 紧凑布局，C# 对齐 byte）。
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerKind {
    Down = 0,
    Up = 1,
    Move = 2,
    Canceled = 3, // 触摸 TouchPhase.Canceled（鼠标无）
}

/// Key codes and modifier bits are part of the host input ABI.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct KeyEvent {
    pub key_code: u32,
    pub modifiers: u8, // bit0=shift / bit1=ctrl / bit2=alt
    pub is_down: bool,
    pub pad: [u8; 2],
}

/// modifiers 位掩码（KeyEvent.modifiers）。
pub const MOD_SHIFT: u8 = 0x01;
pub const MOD_CTRL: u8 = 0x02;
pub const MOD_ALT: u8 = 0x04;

pub const KEY_TAB: u32 = 9;
pub const KEY_BACKSPACE: u32 = 8;
pub const KEY_RETURN: u32 = 13;
pub const KEY_SPACE: u32 = 32;
pub const KEY_ESCAPE: u32 = 27;
pub const KEY_DELETE: u32 = 323;
pub const KEY_LEFT: u32 = 276;
pub const KEY_RIGHT: u32 = 275;
pub const KEY_UP: u32 = 273;
pub const KEY_DOWN: u32 = 274;
pub const KEY_HOME: u32 = 278;
pub const KEY_END: u32 = 279;
pub const KEY_A: u32 = 97;
pub const KEY_C: u32 = 99;
pub const KEY_V: u32 = 118;
pub const KEY_X: u32 = 120;
pub const KEY_Z: u32 = 122;

pub const EVT_DOWN: u8 = 0;
pub const EVT_UP: u8 = 1;
pub const EVT_MOVE: u8 = 2;
pub const EVT_CLICK: u8 = 3;
pub const EVT_ROLL_OVER: u8 = 4;
pub const EVT_ROLL_OUT: u8 = 5;
pub const EVT_DRAG_START: u8 = 6;
pub const EVT_DRAG_MOVE: u8 = 7;
pub const EVT_DRAG_END: u8 = 8;
pub const EVT_LONG_PRESS: u8 = 9;
pub const EVT_KEY_DOWN: u8 = 12;
pub const EVT_KEY_UP: u8 = 13;
pub const EVT_FOCUS_IN: u8 = 14;
pub const EVT_FOCUS_OUT: u8 = 15;
pub const EVT_TWEEN_COMPLETE: u8 = 16;
pub const EVT_TRANSITION_SNAP: u8 = 29;
pub const EVT_VALUE_CHANGED: u8 = 22;
pub const EVT_CHECKED_CHANGED: u8 = 23;
pub const EVT_CHANGE_COMMITTED: u8 = 24;
pub const EVT_SUBMITTED: u8 = 25;
pub const EVT_SELECTION_CHANGED: u8 = 26;
pub const EVT_EXPAND_CHANGED: u8 = 30;
pub const EVT_PAGE_CHANGED: u8 = 31;
pub const EVT_SCROLL_CHANGED: u8 = 17;

const CLICK_THRESHOLD_MOUSE: f32 = 10.0; // per-axis click 容忍（鼠标）
const CLICK_THRESHOLD_TOUCH: f32 = 50.0; // per-axis click 容忍（触摸）
const DOUBLE_CLICK_TIME: f32 = 0.35; // 双击窗口秒
const MOVE_CANCEL_PX: f32 = 50.0; // Move 硬编码取消阈值（per-axis，mouse+touch 通用）
const DRAG_THRESHOLD_MOUSE: f32 = 2.0; // drag 启动阈值（鼠标）
const DRAG_THRESHOLD_TOUCH: f32 = 10.0; // drag 启动阈值（触摸）
const LONGPRESS_TRIGGER: f32 = 1.5; // 长按触发秒

fn click_threshold(touch_id: i32) -> f32 {
    if touch_id == -1 {
        CLICK_THRESHOLD_MOUSE
    } else {
        CLICK_THRESHOLD_TOUCH
    }
}

fn drag_threshold(touch_id: i32) -> f32 {
    if touch_id == -1 {
        DRAG_THRESHOLD_MOUSE
    } else {
        DRAG_THRESHOLD_TOUCH
    }
}

/// scroll 手势触发阈值（mouse 8 / touch 20）。
/// 大于 drag 阈值（mouse 2 / touch 10）→ 两候选并存时 drag 通常先达。
fn scroll_threshold(touch_id: i32) -> f32 {
    if touch_id == -1 {
        SCROLL_THRESHOLD_MOUSE
    } else {
        SCROLL_THRESHOLD_TOUCH
    }
}

mod pointer;
pub use pointer::PointerState;

fn ancestors(scene: &Scene, start: Option<NodeId>) -> impl Iterator<Item = &crate::scene::Node> {
    std::iter::successors(start.and_then(|id| scene.get(id)), |node| {
        scene.get(node.parent?)
    })
}

fn accepts_pointer(scene: &Scene, id: NodeId) -> bool {
    crate::scene::stacking::on_screen(scene, id)
        && ancestors(scene, Some(id))
            .all(|node| !node.interaction.flags.contains(NodeFlags::DISABLED))
}

fn close_outside_dropdowns(scene: &mut Scene, hit: Option<NodeId>) {
    let open: Vec<_> = scene
        .controls
        .iter()
        .filter_map(|(id, control)| {
            (matches!(control, ControlState::Dropdown { open: true, .. })
                && !ancestors(scene, hit).any(|node| node.id == id))
            .then_some(id)
        })
        .collect();
    for id in open {
        crate::scene::control::close_dropdown(scene, id);
    }
}

/// 设焦点为 new（None=清除焦点）。发 FocusOut@旧焦点 + FocusIn@新焦点。
/// 模块级 pub(crate) 自由函数——process（click-to-focus）+ process_keys（Tab）+ Stage（pending_focus_request）共用。
/// 写 scene.focused_node + node.focused 标志 + 推 FocusOut/FocusIn 进 out。old==new → no-op。
pub(crate) fn focus_node(scene: &mut Scene, new: Option<NodeId>, out: &mut Vec<UiEvent>) {
    let old = scene.focused_node;
    if old == new {
        return;
    }
    if let Some(o) = old {
        if let Some(n) = scene.get_mut(o) {
            n.interaction.flags.remove(NodeFlags::FOCUSED);
        }
        out.push(UiEvent::new(o, Signal::Focus(false)));
    }
    if let Some(n) = new {
        if let Some(node) = scene.get_mut(n) {
            node.interaction.flags.insert(NodeFlags::FOCUSED);
        }
        out.push(UiEvent::new(n, Signal::Focus(true)));
    }
    scene.focused_node = new;
}

pub(crate) fn build_tab_chain(scene: &Scene) -> Vec<NodeId> {
    let mut ordered = Vec::new();
    let mut natural = Vec::new();
    let mut work: Vec<_> = scene.roots.iter().rev().copied().collect();
    while let Some(id) = work.pop() {
        let Some(node) = scene.get(id) else { continue };
        if !crate::scene::stacking::screen_node(scene, node)
            || node.interaction.flags.contains(NodeFlags::DISABLED)
        {
            continue;
        }
        match node.interaction.tabindex {
            Some(0) => natural.push(id),
            Some(index) if index > 0 => ordered.push((index, id)),
            _ => {}
        }
        work.extend(node.children.iter().rev().copied());
    }
    ordered.sort_by_key(|&(index, _)| index);
    ordered
        .into_iter()
        .map(|(_, id)| id)
        .chain(natural)
        .collect()
}

/// 从 current 焦点算 Tab/Shift+Tab 下一个焦点。空链 → None。
/// current 在链中 → 取前/后；不在（或 None）→ 链首(forward)/链尾(backward)；边界 wrap。
fn next_focus(chain: &[NodeId], current: Option<NodeId>, backward: bool) -> Option<NodeId> {
    if chain.is_empty() {
        return None;
    }
    let idx = current.and_then(|c| chain.iter().position(|n| *n == c));
    let next = match idx {
        Some(i) => {
            let len = chain.len();
            let ni = if backward {
                (i + len - 1) % len
            } else {
                (i + 1) % len
            };
            chain[ni]
        }
        None => {
            if backward {
                *chain.last().unwrap()
            } else {
                chain[0]
            }
        }
    };
    Some(next)
}

/// 处理键盘事件——keydown/up（有焦点才发）+ Tab/Shift+Tab 导航（focus_node）+
/// 控制键路由到 focused TextField/TextArea 编辑内核。
/// Stage tick 在 pointer process 后调。Tab 被导航消费（不发 keydown，照 DOM Tab 默认动作=移焦）。
/// 控制键（Backspace/Delete/方向/Home/End/Enter/Escape/ctrl+A）被编辑内核消费（不发 keydown，
/// 照现有 Tab 消费模式）；非控制键（如无 ctrl 的字母）透传 keydown（字符输入走 textinput 通道）。
pub(crate) fn process_keys(scene: &mut Scene, keys: &[KeyEvent], out: &mut Vec<UiEvent>) {
    for ke in keys {
        let focused = scene.focused_node;
        if ke.is_down && ke.key_code == KEY_TAB {
            let chain = build_tab_chain(scene);
            if chain.is_empty() {
                continue; // 无可聚焦节点 → Tab 无操作（不发 keydown）
            }
            let backward = (ke.modifiers & MOD_SHIFT) != 0;
            let next = next_focus(&chain, focused, backward);
            focus_node(scene, next, out);
            continue; // Tab 被消费，不发 keydown
        }
        // 控制键路由：keydown 且 focused 是 TextField/TextArea → 路由到编辑内核。
        // 路由键 consume（continue，不发 keydown）。非路由键（含 keyup）透传到下面的普通分支。
        // 借用模式（同 stage.rs textinput / on_text_pointer_down）：先不可变读 kind，再 controls.get_mut。
        if ke.is_down {
            if let Some(fid) = focused {
                let kind = scene.get(fid).map(|n| n.kind);
                if matches!(ke.key_code, KEY_UP | KEY_DOWN) {
                    if let Some(state @ ControlState::NumberField { .. }) =
                        scene.controls.get_mut(fid)
                    {
                        let ControlState::NumberField { edit, step, .. } = state else {
                            unreachable!()
                        };
                        if !edit.readonly {
                            let step = if *step > 0.0 { *step } else { 1.0 };
                            let delta = if ke.key_code == KEY_UP { step } else { -step };
                            let value = edit.value.parse::<f32>().unwrap_or(0.0) + delta;
                            if crate::scene::control::set_number_value(state, value) == Some(true) {
                                crate::scene::control::emit_value_changed(out, fid);
                            }
                        }
                        continue;
                    }
                }
                // NumberField 的 EditState 与 TextField/TextArea 同构，编辑原语（Backspace/Delete/
                // 方向键/Home/End/ctrl+A/C/X/V）共享：它们只动 EditState 的 value/cursor/anchor。
                let is_text = matches!(
                    kind,
                    Some(NodeKind::TextField)
                        | Some(NodeKind::TextArea)
                        | Some(NodeKind::NumberField)
                );
                if is_text {
                    let ctrl = ke.modifiers & MOD_CTRL != 0;
                    let shift = ke.modifiers & MOD_SHIFT != 0;
                    let mut routed = false;
                    let mut changed = false;
                    // TextArea 键盘导航上下文（Up/Down 跨行 + 行级 Home/End 需 layout）。
                    // 克隆解借用（同 on_text_pointer_down 模式）；无缓存 layout（首帧未
                    // measure）→ None，导航键退化文档级/no-op。TextField/NumberField 单行
                    // 无行概念 → 恒 None。
                    let nav_ctx = if kind == Some(NodeKind::TextArea) {
                        crate::scene::control::text_nav_context(scene, fid)
                    } else {
                        None
                    };
                    // 单次 controls 可变借跑除 Escape 外的全部路由（这些只动 EditState / 推 out，
                    // 不碰 scene）。Escape 单独处理——它调 focus_node(scene,None) 要 &mut scene，
                    // 与此处 controls 借冲突。
                    // 三控件共享同一 &mut EditState（NumberField 是 struct 变体，解出 edit 字段）。
                    if let Some(
                        ControlState::TextField(e)
                        | ControlState::TextArea(e)
                        | ControlState::NumberField { edit: e, .. },
                    ) = scene.controls.get_mut(fid)
                    {
                        match ke.key_code {
                            KEY_BACKSPACE => {
                                let deleted = if ctrl {
                                    crate::scene::control::delete_word(e, true)
                                } else {
                                    crate::scene::control::delete_char(e, kind.unwrap(), true)
                                };
                                if deleted {
                                    changed = true;
                                }
                                routed = true;
                            }
                            KEY_DELETE => {
                                let deleted = if ctrl {
                                    crate::scene::control::delete_word(e, false)
                                } else {
                                    crate::scene::control::delete_char(e, kind.unwrap(), false)
                                };
                                if deleted {
                                    changed = true;
                                }
                                routed = true;
                            }
                            // ctrl+Left/Right 词移动（浏览器惯例）；裸键字符级。
                            KEY_LEFT => {
                                if ctrl {
                                    crate::scene::control::move_word(e, false, shift);
                                } else {
                                    crate::scene::control::move_cursor(
                                        e,
                                        kind.unwrap(),
                                        false,
                                        shift,
                                    );
                                }
                                routed = true;
                            }
                            KEY_RIGHT => {
                                if ctrl {
                                    crate::scene::control::move_word(e, true, shift);
                                } else {
                                    crate::scene::control::move_cursor(
                                        e,
                                        kind.unwrap(),
                                        true,
                                        shift,
                                    );
                                }
                                routed = true;
                            }
                            // Home/End：TextArea 裸键=行级（视觉行）、ctrl=文档级；
                            // 单行框行==文档，恒文档级。
                            KEY_HOME => {
                                match nav_ctx.as_ref() {
                                    Some(ctx) if !ctrl => {
                                        crate::scene::control::line_home_end(e, ctx, true, shift);
                                    }
                                    _ => {
                                        e.cursor = 0;
                                        if !shift {
                                            e.anchor = 0;
                                        }
                                    }
                                }
                                routed = true;
                            }
                            KEY_END => {
                                match nav_ctx.as_ref() {
                                    Some(ctx) if !ctrl => {
                                        crate::scene::control::line_home_end(e, ctx, false, shift);
                                    }
                                    _ => {
                                        e.cursor = e.value.len();
                                        if !shift {
                                            e.anchor = e.cursor;
                                        }
                                    }
                                }
                                routed = true;
                            }
                            // TextArea 上下行导航（视觉行 + sticky x）。仅 TextArea 消费
                            // （单行框无行概念，Up/Down 落后面的 TabList 路由照旧）。
                            KEY_UP if nav_ctx.is_some() => {
                                crate::scene::control::move_vertical(
                                    e,
                                    nav_ctx.as_ref().unwrap(),
                                    false,
                                    shift,
                                );
                                routed = true;
                            }
                            KEY_DOWN if nav_ctx.is_some() => {
                                crate::scene::control::move_vertical(
                                    e,
                                    nav_ctx.as_ref().unwrap(),
                                    true,
                                    shift,
                                );
                                routed = true;
                            }
                            // ctrl+A 全选（单选一条，避免与「无 ctrl 的 A」冲突——后者透传 keydown）。
                            KEY_A if ctrl => {
                                e.anchor = 0;
                                e.cursor = e.value.len();
                                routed = true;
                            }
                            // Enter：line_break 只用 e/kind/out/fid（不碰 scene），
                            // 可在此 controls 借内调用。
                            KEY_RETURN => {
                                crate::scene::control::line_break(e, kind.unwrap(), out, fid);
                                routed = true;
                            }
                            // ctrl+C：复制选区到剪贴板。不改 value（非破坏性），不发 ValueChanged。
                            // copy_selection 经 host 回调写剪贴板（未注册回调则 no-op）。
                            KEY_C if ctrl => {
                                crate::scene::control::copy_selection(e);
                                routed = true;
                            }
                            // ctrl+X：剪切（复制 + 删选区）。value 改变时发 ValueChanged
                            // （同其余编辑原语的 change 模式）。readonly 时 delete
                            // 自身 no-op（返 false→不发事件），但复制仍发生（readonly 不阻 copy）。
                            KEY_X if ctrl => {
                                if crate::scene::control::cut_selection(e, kind.unwrap()) {
                                    changed = true;
                                }
                                routed = true;
                            }
                            // ctrl+V：粘贴（读剪贴板 + insert_text）。insert_text 自带选区替换
                            // + sanitize + max_length 校验，返 true 才发 ValueChanged。
                            // 未注册 host 读回调 / 剪贴板空 / readonly → no-op，不发事件。
                            KEY_V if ctrl => {
                                if crate::scene::control::paste(e, kind.unwrap()) {
                                    changed = true;
                                }
                                routed = true;
                            }
                            _ => {}
                        }
                    }
                    // Escape 要改 scene.focused_node（focus_node 借 &mut scene），故放在 controls 借释放后。
                    if !routed && ke.key_code == KEY_ESCAPE {
                        focus_node(scene, None, out);
                        routed = true;
                    }
                    if changed {
                        crate::scene::control::emit_value_changed(out, fid);
                    }
                    if routed {
                        continue; // 控制键被消费，不发 keydown
                    }
                }
                // Dropdown 键盘路由（仅 open 时）：Up/Down seek 跳 disabled、Enter 提交、
                // Esc 回滚。消费的路由键不发普通 keydown（同 TextField 控制键消费模式）。
                // is_text 已先走文本路由；Dropdown 不是 TextField/TextArea/NumberField，二者互斥。
                let is_open_dropdown = matches!(
                    scene.controls.get(fid),
                    Some(ControlState::Dropdown { open: true, .. })
                );
                if ke.is_down
                    && is_open_dropdown
                    && crate::scene::control::on_dropdown_key(scene, fid, ke.key_code, out)
                {
                    continue; // 路由键被消费，不发 keydown
                }
                // TabList 键盘路由（激活模型见 ControlState::TabList::manual_activation）：
                // 焦点在 TabList 子树（Tab 是 focusable 元素，TabList 自身不聚焦）→ 向上找
                // ControlState::TabList 祖先，方向键按 flex-direction 选轴移动焦点（roving
                // tabindex）+ 按激活模型定选中是否跟随（automatic：即时选中；manual：只移
                // 焦点，Enter/Space 才提交）。互斥于 Dropdown（Dropdown 非 TabList）。
                //
                // 与 TextField 的隔离靠 panel 跨树不变量，而非 is_text 消费方向键：TextArea
                // 在文本路由消费 Up/Down（routed=true，见上方 KEY_UP/KEY_DOWN 臂）；单行框
                // （TextField/NumberField）不消费，Up/Down 落到本路由。真正保证「焦点在文本
                // 控件上时 TabList 路由不误触发」的是：panel 内容跨树（非 TabList 子，靠
                // aria-controls 关联）→ 从 panel 内控件向上走 find_tablist_ancestor 返回 None。
                if ke.is_down {
                    if let Some(tl) = crate::scene::control::find_tablist_ancestor(scene, Some(fid))
                    {
                        if crate::scene::control::on_tablist_key(scene, tl, ke.key_code, out) {
                            continue; // 路由键被消费，不发 keydown
                        }
                    }
                }
                // Tree 键盘路由（#8，APG Tree View 核心档）：焦点恰在 treeitem 上
                //（roving tabindex——条目持焦点）才路由；treeitem 后代内嵌的控件（按钮/
                // 输入框）拥有自己的键，不误吞（精确判焦点自身，不走祖先链——嵌套树里
                // 祖先链会误触）。方向键/Home/End/Enter/Space 见 on_tree_key；方向键连发
                //（key repeat #76）逐发步进。互斥于 TabList/Dropdown（控件态类型互斥）。
                if ke.is_down
                    && scene.get(fid).map(|n| n.kind)
                        == Some(crate::scene::node::NodeKind::TreeItem)
                {
                    if let Some(tree) = crate::scene::control::tree_owner(scene, fid) {
                        if crate::scene::control::on_tree_key(scene, tree, ke.key_code, out) {
                            continue; // 路由键被消费，不发 keydown
                        }
                    }
                }
            }
        }
        // 普通 keydown/up：有焦点才发（无焦点丢弃）
        if let Some(n) = focused {
            out.push(UiEvent::new(
                n,
                Signal::Key {
                    down: ke.is_down,
                    code: ke.key_code,
                    modifiers: ke.modifiers,
                },
            ));
        }
    }
}

// IME：「composition 预编辑期不过滤，commit 时过滤」。composition 走独立渠（set_composition /
// commit_composition，Stage 层）：set_composition 是 control 层纯函数（不区分控件语义），
// 不过滤 provisional 串；commit 路径（Stage.commit_composition 的 NumberField 臂）调
// [`filter_number_field_text`] 把 composition.text 滤成数字再落定。

/// NumberField 输入 guard 谓词：字符是否属于合法数字语法。
/// 允许 0-9、'-'（负号）、'.'（小数点）、'e'/'E'（科学记数法指数）。其余字符被拒。
/// 注意：这是**输入过滤器**，不是完整浮点语法校验——它拒明显非数字字符（'a'/'x'/'@'），
/// 不拒 "1.2.3" 这种语法上非法的串（那是读值时 parse 的职责，不在输入期拦）。
pub fn is_number_input_char(c: char) -> bool {
    c.is_ascii_digit() || matches!(c, '-' | '.' | 'e' | 'E')
}

/// 把字符串滤成只含 NumberField 合法字符。逐字符调 [`is_number_input_char`]。
/// 用于 textinput 提交（process_text_input）与 IME commit（Stage.commit_composition
/// 的 NumberField 臂）——两路径共享同一过滤语义，避免漂移。
pub fn filter_number_field_text(s: &str) -> String {
    s.chars().filter(|c| is_number_input_char(*c)).collect()
}

/// 处理字符输入（textinput 通道）——把本帧 UTF-32 codepoints 提交进聚焦的文本控件。
///
/// 与 [`process_keys`]（keydown 物理键通道）互补：keydown 走物理键（控制键路由 + Tab 导航），
/// textinput 走已映射的可打印字符。仅作用于聚焦的 TextField/TextArea/NumberField；
/// 非聚焦 / 非文本控件 → 静默丢弃（无副作用）。readonly 控件 insert_text 自身返 false
/// （不改值）。非法 codepoint（代理项/越界）被 `char::from_u32` 滤掉。
///
/// NumberField guard：提交前用 [`filter_number_field_text`] 过滤，仅留数字语法字符；
/// 全部被滤掉 → 不改值（不发 ValueChanged）。TextField/TextArea 不过滤（接受任意字符）。
pub(crate) fn process_text_input(scene: &mut Scene, codepoints: &[u32], out: &mut Vec<UiEvent>) {
    if codepoints.is_empty() {
        return;
    }
    let Some(fid) = scene.focused_node else {
        return;
    };
    // kind 须在 controls.get_mut 之前读——避免与 mutable 借冲突（同 on_text_pointer_down 克隆模式）。
    let kind = scene
        .get(fid)
        .map(|n| n.kind)
        .unwrap_or(NodeKind::TextField);
    let changed = match scene.controls.get_mut(fid) {
        Some(ControlState::TextField(e) | ControlState::TextArea(e)) => {
            // TextField/TextArea：接受任意字符（sanitize 滤换行/制表等由 insert_text 内部处理）。
            let s: String = codepoints
                .iter()
                .filter_map(|&cp| char::from_u32(cp))
                .collect();
            crate::scene::control::insert_text(e, kind, &s)
        }
        Some(ControlState::NumberField { edit, .. }) => {
            // NumberField：先滤成数字语法字符，再插。全部被滤掉 → 空串 → insert_text no-op。
            let raw: String = codepoints
                .iter()
                .filter_map(|&cp| char::from_u32(cp))
                .collect();
            let s = filter_number_field_text(&raw);
            if s.is_empty() {
                false
            } else {
                crate::scene::control::insert_text(edit, NodeKind::NumberField, &s)
            }
        }
        _ => false,
    };
    if changed {
        crate::scene::control::emit_value_changed(out, fid);
    }
}
