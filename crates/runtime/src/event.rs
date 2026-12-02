use std::collections::HashMap;
use std::sync::Arc;

use crate::scene::animation::PlayerKey;
use crate::scene::NodeId;
use crate::tween::TweenProp;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Gesture {
    Down = 0,
    Up = 1,
    Move = 2,
    Click = 3,
    Enter = 4,
    Leave = 5,
    DragStart = 6,
    DragMove = 7,
    DragEnd = 8,
    LongPress = 9,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PointerSample {
    pub contact: i32,
    /// Zero for events that do not belong to a physical press, including keyboard clicks.
    pub press_id: u32,
    pub position: [f32; 2],
    pub delta: [f32; 2],
    pub button: u8,
    pub clicks: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EventName(pub u32);

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AnimationPhase {
    Start,
    Iteration(u32),
    End,
    Key(f32),
    Hook(EventName),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Signal {
    Pointer(Gesture, PointerSample),
    Key {
        down: bool,
        code: u32,
        modifiers: u8,
    },
    Focus(bool),
    TweenComplete {
        property: TweenProp,
        tag: u32,
    },
    Scroll {
        position: [f32; 2],
        delta: [f32; 2],
    },
    Animation {
        player: PlayerKey,
        name: EventName,
        phase: AnimationPhase,
    },
    ValueChanged(f32),
    Checked(bool),
    ValueCommitted(f32),
    Submitted,
    Selection(i32),
    TransitionSnap(TweenProp),
    Expanded(bool),
    Page(i32),
}

#[derive(Debug, Clone, PartialEq)]
pub struct UiEvent {
    pub target: NodeId,
    pub signal: Signal,
    pub text_value: Option<Arc<str>>,
}

impl UiEvent {
    pub fn new(target: NodeId, signal: Signal) -> Self {
        Self {
            target,
            signal,
            text_value: None,
        }
    }

    /// The field can change again before the host dispatches this frame.
    pub fn submitted(target: NodeId, value: impl Into<Arc<str>>) -> Self {
        Self {
            target,
            signal: Signal::Submitted,
            text_value: Some(value.into()),
        }
    }

    pub fn kind(&self) -> u8 {
        match self.signal {
            Signal::Pointer(gesture, _) => gesture as u8,
            Signal::Key { down: true, .. } => 12,
            Signal::Key { down: false, .. } => 13,
            Signal::Focus(true) => 14,
            Signal::Focus(false) => 15,
            Signal::TweenComplete { .. } => 16,
            Signal::Scroll { .. } => 17,
            Signal::Animation { phase, .. } => match phase {
                AnimationPhase::Start => 18,
                AnimationPhase::Iteration(_) => 19,
                AnimationPhase::End => 20,
                AnimationPhase::Key(_) => 27,
                AnimationPhase::Hook(_) => 28,
            },
            Signal::ValueChanged(_) => 22,
            Signal::Checked(_) => 23,
            Signal::ValueCommitted(_) => 24,
            Signal::Submitted => 25,
            Signal::Selection(_) => 26,
            Signal::TransitionSnap(_) => 29,
            Signal::Expanded(_) => 30,
            Signal::Page(_) => 31,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct EventNames {
    by_name: HashMap<Arc<str>, EventName>,
    names: Vec<Arc<str>>,
}

impl EventNames {
    pub fn intern(&mut self, name: &str) -> EventName {
        if let Some(&id) = self.by_name.get(name) {
            return id;
        }
        let name: Arc<str> = Arc::from(name);
        let id = EventName(u32::try_from(self.names.len()).expect("event name table exhausted"));
        self.names.push(name.clone());
        self.by_name.insert(name, id);
        id
    }

    pub fn get(&self, id: EventName) -> Option<&str> {
        self.names.get(id.0 as usize).map(AsRef::as_ref)
    }
}
