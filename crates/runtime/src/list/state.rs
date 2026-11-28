use crate::scene::node::NodeId;

/// 在可见范围的两端各预留这些行。
pub const BUFFER: usize = 2;
/// 首次布局前视口尺寸未知，先准备固定数量的行。
pub const INITIAL_SLOTS: usize = 1 + 2 * BUFFER;

#[derive(Debug, Clone, Default)]
pub struct HeightCache {
    pub(super) known: Vec<Option<f32>>,
    total: f64,
    measured: usize,
    offsets: std::cell::OnceCell<super::metrics::RowOffsets>,
    estimates_dirty: bool,
}

impl HeightCache {
    pub fn new(count: usize) -> Self {
        Self {
            known: vec![None; count],
            ..Self::default()
        }
    }
    pub fn resize(&mut self, count: usize) {
        if count == self.known.len() {
            return;
        }
        if count < self.known.len() {
            self.remove(count..self.known.len());
        } else {
            self.known.resize(count, None);
            self.invalidate();
        }
    }
    pub(super) fn invalidate(&mut self) {
        self.offsets.take();
        self.estimates_dirty = true;
    }
    pub(super) fn insert(&mut self, at: usize, n: usize) {
        self.known.splice(at..at, std::iter::repeat_n(None, n));
        self.invalidate();
    }
    pub(super) fn remove(&mut self, range: std::ops::Range<usize>) {
        for value in self.known.drain(range).flatten() {
            self.total -= f64::from(value);
            self.measured -= 1;
        }
        self.invalidate();
    }
    pub(super) fn moved(&mut self, from: usize, to: usize) {
        let row = self.known.remove(from);
        self.known.insert(to, row);
        self.invalidate();
    }
    pub fn mean_known(&self) -> Option<f32> {
        (self.measured > 0).then(|| (self.total / self.measured as f64) as f32)
    }
    pub fn any_known(&self) -> bool {
        self.measured != 0
    }
    pub fn height_of(&self, i: usize, fallback: f32) -> f32 {
        self.known
            .get(i)
            .copied()
            .flatten()
            .unwrap_or(fallback.max(0.))
    }
    pub fn set(&mut self, i: usize, height: f32) {
        let Some(row) = self.known.get_mut(i) else {
            return;
        };
        let value = height.max(0.);
        if *row == Some(value) {
            return;
        }
        if let Some(old) = row.replace(value) {
            self.total -= f64::from(old);
        } else {
            self.measured += 1;
        }
        self.total += f64::from(value);
        self.invalidate();
    }
    pub fn clear(&mut self, i: usize) {
        if let Some(old) = self.known.get_mut(i).and_then(Option::take) {
            self.measured -= 1;
            self.total -= f64::from(old);
        }
        self.invalidate();
    }
    pub fn sum(&self, range: std::ops::Range<usize>, fallback: impl Fn(usize) -> f32) -> f32 {
        range.map(|i| self.height_of(i, fallback(i))).sum()
    }
}

/// 模板副本独立于来源节点。来源句柄仍可作为已登记模板的查找键。
#[derive(Debug, Clone)]
pub struct Blueprint {
    pub root: NodeId,
    pub src_key: NodeId,
    /// 已测项的平均高度，0 表示还没有测量样本。
    pub estimate: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct Slot {
    pub node: NodeId,
    /// 休眠时保留上次绑定的项序号。
    pub item_index: usize,
    pub parked: bool,
    pub template_idx: u16,
}

/// 游戏可以在设置项数之前指定模板。进入虚拟列表时才解析这些选择。
#[derive(Debug, Clone, Default)]
pub struct PendingListCfg {
    pub override_src: Option<NodeId>,
    /// None 使用默认模板。has_map 区分显式空映射与尚未指定映射。
    pub item_templates: Vec<Option<NodeId>>,
    pub has_map: bool,
}

#[derive(Debug, Clone)]
pub struct ListState {
    pub item_count: usize,
    pub blueprints: Vec<Blueprint>,
    pub bp_by_src: std::collections::HashMap<NodeId, u32>,
    pub default_bp: u32,
    pub template_ids: Vec<u16>,
    pub heights: HeightCache,
    pub slots: Vec<Slot>,
    pub visible: std::ops::Range<usize>,
    pub head_spacer: NodeId,
    pub tail_spacer: NodeId,
    pub pending_binds: Vec<(NodeId, usize)>,
    pub list_ordinal: u32,
    pub anchoring_active: bool,
    pub dirty: bool,
    pub grid: bool,
    /// 0 表示尚未测得列数。
    pub columns: usize,
    pub row_pitch: f32,
    pub warned_no_pane: bool,
    /// 首次准备行节点可能早于滚动容器的布局，因此延后诊断缺失的容器。
    pub plans_seen: u32,
}

impl ListState {
    pub fn bp_of(&self, i: usize) -> u32 {
        let max = self.blueprints.len() as u32;
        if max == 0 {
            return 0;
        }
        self.template_ids
            .get(i)
            .map(|&t| t as u32)
            .unwrap_or(self.default_bp)
            .min(max - 1)
    }

    /// 优先采用本模板的已测均值，其次采用整个列表的均值。
    pub fn bp_estimate_of(&self, i: usize) -> f32 {
        let bp = self.bp_of(i) as usize;
        let own = self.blueprints.get(bp).map(|b| b.estimate).unwrap_or(0.0);
        if own > 0.0 {
            own
        } else {
            self.heights.mean_known().unwrap_or(0.0)
        }
    }

    pub fn item_height(&self, i: usize) -> f32 {
        self.heights.height_of(i, self.bp_estimate_of(i))
    }

    pub(super) fn offsets(&self) -> &super::metrics::RowOffsets {
        self.heights.offsets.get_or_init(|| {
            super::metrics::RowOffsets::new(self.item_count, |i| self.item_height(i))
        })
    }
    pub fn sum_heights(&self, range: std::ops::Range<usize>) -> f32 {
        self.offsets().height(range)
    }
    pub(super) fn update_estimates(&mut self) {
        if !std::mem::take(&mut self.heights.estimates_dirty) || self.blueprints.is_empty() {
            return;
        }
        let mut samples = vec![(0.0_f64, 0usize); self.blueprints.len()];
        for (i, height) in self.heights.known.iter().enumerate() {
            if let Some(h) = height {
                let (sum, count) = &mut samples[self.bp_of(i) as usize];
                *sum += f64::from(*h);
                *count += 1;
            }
        }
        for (blueprint, (sum, count)) in self.blueprints.iter_mut().zip(samples) {
            if count > 0 {
                blueprint.estimate = (sum / count as f64) as f32;
            }
        }
        self.heights.offsets.take();
    }
}

impl Default for ListState {
    fn default() -> Self {
        Self {
            item_count: 0,
            blueprints: Vec::new(),
            bp_by_src: std::collections::HashMap::new(),
            default_bp: 0,
            template_ids: Vec::new(),
            heights: HeightCache::default(),
            slots: Vec::new(),
            visible: 0..0,
            head_spacer: NodeId::INVALID,
            tail_spacer: NodeId::INVALID,
            pending_binds: Vec::new(),
            list_ordinal: 0,
            anchoring_active: false,
            dirty: true,
            grid: false,
            columns: 0,
            row_pitch: 0.0,
            warned_no_pane: false,
            plans_seen: 0,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct ListTable(pub std::collections::HashMap<NodeId, ListState>);

impl ListTable {
    pub fn get(&self, id: NodeId) -> Option<&ListState> {
        self.0.get(&id)
    }
    pub fn get_mut(&mut self, id: NodeId) -> Option<&mut ListState> {
        self.0.get_mut(&id)
    }
    pub fn remove(&mut self, id: NodeId) {
        self.0.remove(&id);
    }
}
