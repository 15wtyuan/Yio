use yio_core::event::{AnimationPhase, Signal, UiEvent};
use yio_core::scene::animation::player_key_as_u64;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct PointerPacket {
    pub x: f32,
    pub y: f32,
    pub dx: f32,
    pub dy: f32,
    pub contact: i32,
    pub button: u8,
    pub clicks: u8,
    pub reserved: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct AnimationPacket {
    pub player: u64,
    pub name: u32,
    pub iteration: u32,
    pub percent: f32,
    pub hook: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ScrollPacket {
    pub x: f32,
    pub y: f32,
    pub dx: f32,
    pub dy: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KeyPacket {
    pub code: u32,
    pub modifiers: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct TweenPacket {
    pub property: u32,
    pub tag: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub union EventPayload {
    pub pointer: PointerPacket,
    pub animation: AnimationPacket,
    pub scroll: ScrollPacket,
    pub key: KeyPacket,
    pub tween: TweenPacket,
    pub flag: u32,
    pub index: i32,
    pub value: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct EventPacket {
    pub target: u64,
    pub kind: u32,
    pub reserved: u32,
    pub payload: EventPayload,
}

impl From<&UiEvent> for EventPacket {
    fn from(event: &UiEvent) -> Self {
        let mut payload = EventPayload {
            animation: AnimationPacket::default(),
        };
        match event.signal {
            Signal::Pointer(_, sample) => {
                let [x, y] = sample.position;
                let [dx, dy] = sample.delta;
                payload.pointer = PointerPacket {
                    x,
                    y,
                    dx,
                    dy,
                    contact: sample.contact,
                    button: sample.button,
                    clicks: sample.clicks,
                    reserved: 0,
                };
            }
            Signal::Key {
                code, modifiers, ..
            } => {
                payload.key = KeyPacket {
                    code,
                    modifiers: modifiers.into(),
                }
            }
            Signal::TweenComplete { property, tag } => {
                payload.tween = TweenPacket {
                    property: property as u32,
                    tag,
                }
            }
            Signal::TransitionSnap(property) => {
                payload.tween = TweenPacket {
                    property: property as u32,
                    tag: 0,
                }
            }
            Signal::Scroll {
                position: [x, y],
                delta: [dx, dy],
            } => payload.scroll = ScrollPacket { x, y, dx, dy },
            Signal::Animation {
                player,
                name,
                phase,
            } => {
                let mut animation = AnimationPacket {
                    player: player_key_as_u64(player),
                    name: name.0,
                    ..Default::default()
                };
                match phase {
                    AnimationPhase::Iteration(i) => animation.iteration = i,
                    AnimationPhase::Key(percent) => animation.percent = percent,
                    AnimationPhase::Hook(hook) => animation.hook = hook.0,
                    AnimationPhase::Start | AnimationPhase::End => {}
                }
                payload.animation = animation;
            }
            Signal::ValueChanged(value) | Signal::ValueCommitted(value) => payload.value = value,
            Signal::Checked(flag) | Signal::Expanded(flag) => payload.flag = flag.into(),
            Signal::Selection(index) | Signal::Page(index) => payload.index = index,
            Signal::Focus(_) | Signal::Submitted => {}
        }
        Self {
            target: event.target.0,
            kind: event.kind().into(),
            reserved: 0,
            payload,
        }
    }
}

/// ABI used by native clients shipped with v0.1.0.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct LegacyEvent {
    pub node_id: u64,
    pub event_type: u8,
    pub click_count: u8,
    pub pad: [u8; 2],
    pub touch_id: i32,
    pub x: f32,
    pub y: f32,
    pub dx: f32,
    pub dy: f32,
}

impl From<&UiEvent> for LegacyEvent {
    fn from(event: &UiEvent) -> Self {
        let mut record = Self {
            node_id: event.target.0,
            event_type: event.kind(),
            ..Self::default()
        };
        match event.signal {
            Signal::Pointer(_, sample) => {
                record.touch_id = sample.contact;
                [record.x, record.y] = sample.position;
                [record.dx, record.dy] = sample.delta;
                record.pad[0] = sample.button;
                record.click_count = sample.clicks;
            }
            Signal::Key {
                code, modifiers, ..
            } => {
                record.touch_id = code as i32;
                record.pad[0] = modifiers;
            }
            Signal::TweenComplete { property, tag } => {
                record.click_count = property as u8;
                record.touch_id = tag as i32;
            }
            Signal::Scroll { position, delta } => {
                [record.x, record.y] = position;
                [record.dx, record.dy] = delta;
                record.touch_id = -1;
            }
            Signal::Animation {
                player,
                name,
                phase,
            } => {
                let bits = player_key_as_u64(player);
                record.touch_id = bits as i32;
                record.x = f32::from_bits((bits >> 32) as u32);
                let [low, middle, high, _] = name.0.to_le_bytes();
                record.click_count = low;
                record.pad = [middle, high];
                record.y = match phase {
                    AnimationPhase::Iteration(i) => f32::from_bits(i),
                    AnimationPhase::Hook(hook) => f32::from_bits(hook.0),
                    AnimationPhase::Key(percent) => percent,
                    AnimationPhase::Start | AnimationPhase::End => 0.0,
                };
            }
            Signal::ValueChanged(value) | Signal::ValueCommitted(value) => record.x = value,
            Signal::Checked(checked) => record.pad[0] = checked.into(),
            Signal::Selection(index) | Signal::Page(index) => record.touch_id = index,
            Signal::Expanded(expanded) => record.touch_id = expanded.into(),
            Signal::TransitionSnap(property) => record.click_count = property as u8,
            Signal::Focus(_) | Signal::Submitted => {}
        }
        record
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yio_core::event::EventName;
    use yio_core::scene::{animation::player_key_from_u64, NodeId};

    #[test]
    fn animation_dispatch_preserves_full_handle_and_symbol_widths() {
        let bits = 0x7123_4567_89ab_cdef;
        let event = UiEvent::new(
            NodeId(7),
            Signal::Animation {
                player: player_key_from_u64(bits),
                name: EventName(0x1234_5678),
                phase: AnimationPhase::Hook(EventName(0xfedc_ba98)),
            },
        );
        let packet = EventPacket::from(&event);
        assert_eq!((packet.target, packet.kind), (7, 28));
        let hook = unsafe { packet.payload.animation };
        assert_eq!(hook.player, bits);
        assert_eq!(hook.name, 0x1234_5678);
        assert_eq!(hook.hook, 0xfedc_ba98);
        assert_eq!(std::mem::size_of::<EventPacket>(), 40);
        assert_eq!(std::mem::offset_of!(EventPacket, payload), 16);
    }
}
