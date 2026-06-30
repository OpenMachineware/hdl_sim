use crate::base::{FileId, Span};
use std::collections::HashMap;

/// 原始位置信息
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OriginalLocation {
    pub file_id: FileId,
    pub line: usize,
    pub col: usize,
}

impl OriginalLocation {
    pub fn new(file_id: FileId, line: usize, col: usize) -> Self {
        Self { file_id, line, col }
    }

    pub fn dummy() -> Self {
        Self {
            file_id: FileId(0),
            line: 0,
            col: 0,
        }
    }

    pub fn is_valid(&self) -> bool {
        self.line > 0 && self.col > 0
    }
}

impl std::fmt::Display for OriginalLocation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}:{}:{}", self.file_id.0, self.line, self.col)
    }
}

/// 位置映射条目
#[derive(Debug, Clone)]
pub struct LocationEntry {
    pub expanded_offset: usize,
    pub original: OriginalLocation,
    pub original_span: Option<Span>,
}

/// 位置映射
#[derive(Debug, Clone)]
pub struct LocationMap {
    entries: Vec<LocationEntry>,
    cache: HashMap<usize, usize>,
    current_file: FileId,
    line_offset: usize,
}

impl LocationMap {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            cache: HashMap::new(),
            current_file: FileId(0),
            line_offset: 0,
        }
    }

    pub fn with_file(file_id: FileId) -> Self {
        Self {
            entries: Vec::new(),
            cache: HashMap::new(),
            current_file: file_id,
            line_offset: 0,
        }
    }

    pub fn record(&mut self, expanded_offset: usize, original: OriginalLocation) {
        self.record_with_span(expanded_offset, original, None);
    }

    pub fn record_with_span(&mut self, expanded_offset: usize, original: OriginalLocation, original_span: Option<Span>) {
        let entry = LocationEntry {
            expanded_offset,
            original,
            original_span,
        };
        let idx = self.entries.len();
        self.entries.push(entry);
        self.cache.insert(expanded_offset, idx);
    }

    pub fn record_batch(&mut self, expanded_base: usize, locations: &[(usize, OriginalLocation)]) {
        for (offset, loc) in locations {
            self.record(expanded_base + offset, *loc);
        }
    }

    pub fn resolve(&self, expanded_offset: usize) -> Option<OriginalLocation> {
        if let Some(&idx) = self.cache.get(&expanded_offset) {
            return Some(self.entries[idx].original);
        }

        match self.entries.binary_search_by_key(&expanded_offset, |e| e.expanded_offset) {
            Ok(idx) => Some(self.entries[idx].original),
            Err(idx) if idx > 0 => {
                let entry = &self.entries[idx - 1];
                if entry.expanded_offset <= expanded_offset {
                    Some(entry.original)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    pub fn resolve_span(&self, expanded_offset: usize) -> Option<Span> {
        if let Some(&idx) = self.cache.get(&expanded_offset) {
            return self.entries[idx].original_span;
        }

        match self.entries.binary_search_by_key(&expanded_offset, |e| e.expanded_offset) {
            Ok(idx) => self.entries[idx].original_span,
            Err(idx) if idx > 0 => self.entries[idx - 1].original_span,
            _ => None,
        }
    }

    /// 合并另一个位置映射
    ///
    /// # 参数
    /// - `other`: 要合并的映射
    /// - `offset`: 在展开后文件中的偏移量（用于 include 后的位置调整）
    /// - `base_offset`: 基础偏移量（当前展开位置）
    ///
    /// # 示例
    /// 当 include 一个文件时：
    /// - `base_offset` = 当前展开位置
    /// - `offset` = include 文件内容在展开后的起始位置
    pub fn merge(&mut self, other: &LocationMap, offset: usize, base_offset: usize) {
        for entry in &other.entries {
            // 计算新的展开位置：base_offset + entry.expanded_offset + offset
            let new_offset = base_offset + entry.expanded_offset + offset;
            self.record_with_span(new_offset, entry.original, entry.original_span);
        }
    }

    pub fn set_current_file(&mut self, file_id: FileId) {
        self.current_file = file_id;
    }

    pub fn set_line_offset(&mut self, offset: usize) {
        self.line_offset = offset;
    }

    pub fn entries(&self) -> &[LocationEntry] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.cache.clear();
    }

    pub fn map_offset(&self, expanded_offset: usize) -> Option<(FileId, usize)> {
        if let Some(loc) = self.resolve(expanded_offset) {
            Some((loc.file_id, loc.line))
        } else {
            Some((self.current_file, expanded_offset))
        }
    }
}

impl Default for LocationMap {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_location_map() {
        let mut map = LocationMap::new();
        let file_id = FileId(1);

        let loc1 = OriginalLocation::new(file_id, 10, 5);
        map.record(100, loc1);

        let loc2 = OriginalLocation::new(file_id, 20, 10);
        map.record(200, loc2);

        assert_eq!(map.resolve(100), Some(loc1));
        assert_eq!(map.resolve(150), Some(loc1));
        assert_eq!(map.resolve(200), Some(loc2));
        assert_eq!(map.resolve(250), Some(loc2));
        assert_eq!(map.resolve(0), None);
    }

    #[test]
    fn test_location_map_merge() {
        let mut map1 = LocationMap::new();
        let file_id1 = FileId(1);
        map1.record(10, OriginalLocation::new(file_id1, 5, 3));

        let mut map2 = LocationMap::new();
        let file_id2 = FileId(2);
        map2.record(20, OriginalLocation::new(file_id2, 10, 7));

        // 合并 map2 到 map1
        map1.merge(&map2, 0, 0);

        assert_eq!(map1.len(), 2);

        // map2 的映射现在在 20 位置
        assert_eq!(
            map1.resolve(20),
            Some(OriginalLocation::new(file_id2, 10, 7))
        );

        // map1 原来的映射还在 10 位置
        assert_eq!(
            map1.resolve(10),
            Some(OriginalLocation::new(file_id1, 5, 3))
        );
    }

    #[test]
    fn test_location_map_merge_with_base_offset() {
        let mut map1 = LocationMap::new();
        let file_id1 = FileId(1);
        map1.record(10, OriginalLocation::new(file_id1, 5, 3));

        let mut map2 = LocationMap::new();
        let file_id2 = FileId(2);
        map2.record(20, OriginalLocation::new(file_id2, 10, 7));

        // 模拟 include: map2 的内容被插入到 map1 的 100 位置之后
        map1.merge(&map2, 0, 100);

        assert_eq!(map1.len(), 2);

        // map2 的映射现在应该在 100 + 20 = 120 位置
        assert_eq!(
            map1.resolve(120),
            Some(OriginalLocation::new(file_id2, 10, 7))
        );

        // map1 原来的映射在 10 位置
        assert_eq!(
            map1.resolve(10),
            Some(OriginalLocation::new(file_id1, 5, 3))
        );
    }

    #[test]
    fn test_original_location_validity() {
        let valid = OriginalLocation::new(FileId(1), 10, 5);
        assert!(valid.is_valid());

        let invalid = OriginalLocation::new(FileId(1), 0, 0);
        assert!(!invalid.is_valid());

        let dummy = OriginalLocation::dummy();
        assert!(!dummy.is_valid());
    }
}
