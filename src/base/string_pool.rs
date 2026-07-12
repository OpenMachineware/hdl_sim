use crate::arena::DroplessArena;
use rustc_hash::FxHashMap;
use std::hash::Hash;

// ============================================================================
// StringId
// ============================================================================

/// 字符串ID - 轻量级句柄
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StringId(pub u32);

impl StringId {
    pub const INVALID: Self = StringId(u32::MAX);

    pub fn is_valid(&self) -> bool {
        self.0 != u32::MAX
    }
}

// ============================================================================
// StringPool
// ============================================================================

/// 字符串池
///
/// 特性：
/// 1. 字符串驻留：相同的字符串只存储一份
/// 2. 内存效率：所有字符串连续存储在 Arena 中
/// 3. 快速比较：通过 StringId 比较 (O(1))
/// 4. 零拷贝：返回的 &str 直接指向 Arena 中的内存
/// 5. 线程安全：内部使用只读共享，无需锁
pub struct StringPool<'a> {
    /// Arena 用于存储字符串数据
    arena: &'a DroplessArena,

    /// 从字符串内容到 ID 的映射 (使用自定义哈希器)
    map: FxHashMap<&'a str, StringId>,

    /// 从 ID 到字符串的逆向映射
    strings: Vec<&'a str>,
}

impl<'a> StringPool<'a> {
    /// 创建新的字符串池
    pub fn new(arena: &'a DroplessArena) -> Self {
        StringPool {
            arena,
            map: FxHashMap::default(),
            strings: Vec::with_capacity(1024),
        }
    }

    /// 驻留字符串 - 从 &str
    ///
    /// 如果字符串已存在，返回已有的 ID
    /// 否则在 Arena 中分配新字符串并返回新 ID
    #[inline]
    pub fn intern(&mut self, s: &str) -> StringId {
        // 先查找是否已存在
        if let Some(&id) = self.map.get(s) {
            return id;
        }

        // 在 Arena 中分配副本
        let copy = self.arena.alloc_str(s);
        let id = StringId(self.strings.len() as u32);

        // 存储
        self.map.insert(copy, id);
        self.strings.push(copy);

        id
    }

    /// 纯查找（不 intern）
    #[inline]
    pub fn get_id(&self, s: &str) -> Option<StringId> {
        self.map.get(s).copied()
    }

    /// 驻留字符串 - 从 String (消耗所有权)
    #[inline]
    pub fn intern_string(&mut self, s: String) -> StringId {
        // 先查找是否已存在
        if let Some(&id) = self.map.get(s.as_str()) {
            return id;
        }

        // 在 Arena 中分配副本
        let copy = self.arena.alloc_str(&s);
        let id = StringId(self.strings.len() as u32);

        // 存储
        self.map.insert(copy, id);
        self.strings.push(copy);

        id
    }

    /// 获取字符串内容
    #[inline]
    pub fn get(&self, id: StringId) -> &'a str {
        self.strings[id.0 as usize]
    }

    /// 获取字符串内容（返回 Option）
    #[inline]
    pub fn try_get(&self, id: StringId) -> Option<&'a str> {
        self.strings.get(id.0 as usize).copied()
    }

    /// 获取字符串内容，如果 ID 无效则返回空字符串
    #[inline]
    pub fn get_or_empty(&self, id: StringId) -> &'a str {
        self.try_get(id).unwrap_or("")
    }

    /// 获取字符串长度
    #[inline]
    pub fn len(&self, id: StringId) -> usize {
        self.strings[id.0 as usize].len()
    }

    /// 检查字符串是否为空
    #[inline]
    pub fn is_empty(&self, id: StringId) -> bool {
        self.strings[id.0 as usize].is_empty()
    }

    /// 获取池中字符串总数
    #[inline]
    pub fn num_strings(&self) -> usize {
        self.strings.len()
    }

    /// 获取池占用的总字节数
    #[inline]
    pub fn total_bytes(&self) -> usize {
        self.strings.iter().map(|s| s.len()).sum()
    }

    /// 检查字符串是否已驻留
    #[inline]
    pub fn contains(&self, s: &str) -> bool {
        self.map.contains_key(s)
    }

    /// 获取所有字符串的迭代器
    #[inline]
    pub fn iter(&self) -> impl Iterator<Item = &'a str> + '_ {
        self.strings.iter().copied()
    }

    /// 获取所有 (ID, 字符串) 对的迭代器
    #[inline]
    pub fn iter_with_ids(
        &self,
    ) -> impl Iterator<Item = (StringId, &'a str)> + '_ {
        self.strings.iter().enumerate().map(|(id, s)| (StringId(id as u32), *s))
    }

    /// 清空池（谨慎使用）
    ///
    /// ⚠️ 注意：此方法不会释放 Arena 中的内存，
    /// 且所有已存在的 `StringId` 在此调用后均失效。
    /// 调用者必须确保不再使用旧的 `StringId`。
    pub fn clear(&mut self) {
        self.map.clear();
        self.strings.clear();
        // 注意：Arena 中的数据不会立即释放
        // 如果需要释放，需要重新创建 Arena
    }

    /// 预分配容量
    pub fn reserve(&mut self, additional: usize) {
        self.map.reserve(additional);
        self.strings.reserve(additional);
    }
}

impl<'a> std::fmt::Debug for StringPool<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StringPool")
            .field("num_strings", &self.strings.len())
            .field("total_bytes", &self.total_bytes())
            .finish()
    }
}

// ============================================================================
// StringId 的实用扩展
// ============================================================================

impl StringId {
    /// 创建新的 StringId (仅在测试中使用)
    #[cfg(test)]
    pub fn new(id: u32) -> Self {
        StringId(id)
    }
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_basic_intern() {
        let arena = DroplessArena::new();
        let mut pool = StringPool::new(&arena);

        let id1 = pool.intern("hello");
        let id2 = pool.intern("hello");
        let id3 = pool.intern("world");

        assert_eq!(id1, id2); // 相同内容返回相同 ID
        assert_ne!(id1, id3); // 不同内容返回不同 ID
        assert_eq!(pool.get(id1), "hello");
        assert_eq!(pool.get(id3), "world");
    }

    #[test]
    fn test_intern_string() {
        let arena = DroplessArena::new();
        let mut pool = StringPool::new(&arena);

        let s = String::from("hello");
        let id1 = pool.intern_string(s);
        let id2 = pool.intern("hello");

        assert_eq!(id1, id2);
    }

    #[test]
    fn test_get_or_empty() {
        let arena = DroplessArena::new();
        let mut pool = StringPool::new(&arena);

        let id = pool.intern("hello");
        assert_eq!(pool.get_or_empty(id), "hello");
        assert_eq!(pool.get_or_empty(StringId::INVALID), "");
    }

    #[test]
    fn test_contains() {
        let arena = DroplessArena::new();
        let mut pool = StringPool::new(&arena);

        pool.intern("hello");
        assert!(pool.contains("hello"));
        assert!(!pool.contains("world"));
    }

    #[test]
    fn test_iterators() {
        let arena = DroplessArena::new();
        let mut pool = StringPool::new(&arena);

        pool.intern("hello");
        pool.intern("world");
        pool.intern("rust");

        let strings: Vec<&str> = pool.iter().collect();
        assert_eq!(strings.len(), 3);
        assert!(strings.contains(&"hello"));
        assert!(strings.contains(&"world"));
        assert!(strings.contains(&"rust"));

        let pairs: Vec<_> = pool.iter_with_ids().collect();
        assert_eq!(pairs.len(), 3);
        for (id, s) in pairs {
            assert_eq!(pool.get(id), s);
        }
    }

    #[test]
    fn test_large_number_of_strings() {
        let arena = DroplessArena::new();
        let mut pool = StringPool::new(&arena);

        // 预分配容量避免频繁 rehash
        pool.reserve(10000);

        let mut ids = Vec::new();
        for i in 0..1000 {
            let s = format!("string_{}", i);
            let id = pool.intern(&s);
            ids.push((id, s));
        }

        // 验证所有字符串都在池中
        for (id, s) in &ids {
            assert_eq!(pool.get(*id), s);
        }

        // 验证重复字符串返回相同 ID
        for (id, s) in &ids {
            let new_id = pool.intern(s);
            assert_eq!(*id, new_id);
        }
    }

    #[test]
    fn test_unicode() {
        let arena = DroplessArena::new();
        let mut pool = StringPool::new(&arena);

        let id1 = pool.intern("你好");
        let id2 = pool.intern("世界");
        let id3 = pool.intern("🚀 Rust 🦀");

        assert_eq!(pool.get(id1), "你好");
        assert_eq!(pool.get(id2), "世界");
        assert_eq!(pool.get(id3), "🚀 Rust 🦀");

        // 验证 Unicode 字符串的重复驻留
        let id4 = pool.intern("你好");
        assert_eq!(id1, id4);
    }

    #[test]
    fn test_empty_string() {
        let arena = DroplessArena::new();
        let mut pool = StringPool::new(&arena);

        let id = pool.intern("");
        assert_eq!(pool.get(id), "");
        assert_eq!(pool.len(id), 0);
        assert!(pool.is_empty(id));

        // 再次驻留空字符串应返回相同 ID
        let id2 = pool.intern("");
        assert_eq!(id, id2);
    }

    #[test]
    fn test_total_bytes() {
        let arena = DroplessArena::new();
        let mut pool = StringPool::new(&arena);

        pool.intern("hello"); // 5 bytes
        pool.intern("world"); // 5 bytes
        pool.intern("rust"); // 4 bytes

        assert_eq!(pool.total_bytes(), 14);
    }

    #[test]
    fn test_clear() {
        let arena = DroplessArena::new();
        let mut pool = StringPool::new(&arena);

        pool.intern("hello");
        pool.intern("world");
        assert_eq!(pool.num_strings(), 2);

        pool.clear();
        assert_eq!(pool.num_strings(), 0);
        assert!(!pool.contains("hello"));

        // 清空后可以继续使用
        let id = pool.intern("new");
        assert_eq!(pool.get(id), "new");
    }

    #[test]
    fn test_clear_invalidates_old_ids() {
        let arena = DroplessArena::new();
        let mut pool = StringPool::new(&arena);

        let _id = pool.intern("hello");
        pool.clear();

        // 重新 intern，ID 可能重用
        let new_id = pool.intern("hello");

        // 但旧 ID 不应该再被信任
        // 实际上我们无法强制禁止，但文档要说明
        assert_eq!(pool.get(new_id), "hello");
    }
}
