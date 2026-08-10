//! SoA (Struct-of-Arrays) 信号存储
//!
//! 将 FourStateValue 拆分为独立的 value 和 xz_mask 数组，
//! 对 SIMD 批量操作更友好，同时提升缓存局部性。

use crate::base::FourStateValue;
use crate::base::SymbolId;
use rustc_hash::FxHashMap;

/// SoA 信号存储
///
/// 信号数据以 {value[], xz_mask[]} 形式存储，signal index → 数组偏移。
/// `index` 表将全局 SymbolId 映射到数组中的位置。
#[derive(Clone)]
pub struct SignalStore {
    pub values: Vec<u64>,
    pub xz_masks: Vec<u64>,
    index: FxHashMap<SymbolId, usize>,
}

impl SignalStore {
    /// 创建一个空的 SignalStore
    pub fn new() -> Self {
        SignalStore {
            values: Vec::new(),
            xz_masks: Vec::new(),
            index: FxHashMap::default(),
        }
    }

    /// 预分配指定数量的信号槽位
    pub fn with_capacity(capacity: usize) -> Self {
        SignalStore {
            values: Vec::with_capacity(capacity),
            xz_masks: Vec::with_capacity(capacity),
            index: FxHashMap::default(),
        }
    }

    /// 分配一个信号槽位并返回其索引
    pub fn allocate(&mut self, symbol: SymbolId) -> usize {
        let idx = self.values.len();
        self.values.push(0);
        self.xz_masks.push(0);
        self.index.insert(symbol, idx);
        idx
    }

    /// 批量分配信号槽位
    pub fn allocate_batch<I: IntoIterator<Item = SymbolId>>(
        &mut self,
        symbols: I,
    ) {
        for sym in symbols {
            self.allocate(sym);
        }
    }

    /// 按 SymbolId 读取
    #[inline]
    pub fn get(&self, symbol: SymbolId) -> FourStateValue {
        match self.index.get(&symbol) {
            Some(&idx) => FourStateValue {
                value: self.values[idx],
                xz_mask: self.xz_masks[idx],
            },
            None => FourStateValue::x(),
        }
    }

    /// 按 SymbolId 写入
    #[inline]
    pub fn set(&mut self, symbol: SymbolId, val: FourStateValue) {
        if let Some(&idx) = self.index.get(&symbol) {
            self.values[idx] = val.value;
            self.xz_masks[idx] = val.xz_mask;
        }
    }

    /// 按索引读取 value
    #[inline]
    pub fn get_value(&self, idx: usize) -> u64 {
        self.values[idx]
    }

    /// 按索引读取 xz_mask
    #[inline]
    pub fn get_xz_mask(&self, idx: usize) -> u64 {
        self.xz_masks[idx]
    }

    /// 按索引写入 value 和 xz_mask
    #[inline]
    pub fn set_idx(&mut self, idx: usize, value: u64, xz_mask: u64) {
        self.values[idx] = value;
        self.xz_masks[idx] = xz_mask;
    }

    /// 按 SymbolId 获取索引
    #[inline]
    pub fn index_of(&self, symbol: SymbolId) -> Option<usize> {
        self.index.get(&symbol).copied()
    }

    /// 信号总数
    #[inline]
    pub fn len(&self) -> usize {
        self.values.len()
    }

    /// 是否为空
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }

    /// 删除所有信号
    pub fn clear(&mut self) {
        self.values.clear();
        self.xz_masks.clear();
        self.index.clear();
    }

    /// 获取 values 切片引用
    #[inline]
    pub fn values_slice(&self) -> &[u64] {
        &self.values
    }

    /// 获取 xz_masks 切片引用
    #[inline]
    pub fn xz_masks_slice(&self) -> &[u64] {
        &self.xz_masks
    }

    /// 获取 values 可变切片
    #[inline]
    pub fn values_slice_mut(&mut self) -> &mut [u64] {
        &mut self.values
    }

    /// 获取 xz_masks 可变切片
    #[inline]
    pub fn xz_masks_slice_mut(&mut self) -> &mut [u64] {
        &mut self.xz_masks
    }

    /// 制作快照（深拷贝 values 和 xz_masks）
    pub fn snapshot(&self) -> SignalSnapshot {
        SignalSnapshot {
            values: self.values.clone(),
            xz_masks: self.xz_masks.clone(),
        }
    }
}

/// 信号快照，用于冲突检测
pub struct SignalSnapshot {
    pub values: Vec<u64>,
    pub xz_masks: Vec<u64>,
}

impl SignalSnapshot {
    /// 将快照与当前 SignalStore 比较，冲突位设为 X
    pub fn merge_into(&self, store: &mut SignalStore) {
        let n = store.len();
        for i in 0..n {
            if store.values[i] != self.values[i]
                || store.xz_masks[i] != self.xz_masks[i]
            {
                store.values[i] = 0;
                store.xz_masks[i] = u64::MAX; // X
            }
        }
    }
}

impl Default for SignalStore {
    fn default() -> Self {
        Self::new()
    }
}
