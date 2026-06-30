use std::collections::HashMap;

/// 字符串池 - 存储字符串常量（去重）
pub struct StringPool {
    strings: HashMap<String, StringId>,
    reverse: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StringId(usize);

impl StringId {
    pub fn new(id: usize) -> Self {
        Self(id)
    }

    pub fn as_usize(&self) -> usize {
        self.0
    }
}

impl StringPool {
    pub fn new() -> Self {
        Self {
            strings: HashMap::new(),
            reverse: Vec::new(),
        }
    }

    /// 插入或获取字符串ID
    pub fn intern(&mut self, s: &str) -> StringId {
        if let Some(&id) = self.strings.get(s) {
            return id;
        }

        let id = StringId(self.reverse.len());
        self.strings.insert(s.to_string(), id);
        self.reverse.push(s.to_string());
        id
    }

    /// 根据ID获取字符串
    pub fn get(&self, id: StringId) -> Option<&str> {
        self.reverse.get(id.0).map(|s| s.as_str())
    }

    /// 获取所有字符串
    pub fn all_strings(&self) -> &[String] {
        &self.reverse
    }

    /// 获取字符串数量
    pub fn len(&self) -> usize {
        self.reverse.len()
    }

    pub fn is_empty(&self) -> bool {
        self.reverse.is_empty()
    }

    /// 检查是否包含某个字符串
    pub fn contains(&self, s: &str) -> bool {
        self.strings.contains_key(s)
    }

    /// 清空字符串池
    pub fn clear(&mut self) {
        self.strings.clear();
        self.reverse.clear();
    }
}

impl Default for StringPool {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_string_pool() {
        let pool = StringPool::new();
        assert!(pool.is_empty());
        assert_eq!(pool.len(), 0);
    }

    #[test]
    fn test_intern_new_string() {
        let mut pool = StringPool::new();

        let id = pool.intern("hello");
        assert_eq!(id.as_usize(), 0);
        assert_eq!(pool.len(), 1);
        assert!(pool.contains("hello"));
    }

    #[test]
    fn test_intern_existing_string() {
        let mut pool = StringPool::new();

        let id1 = pool.intern("hello");
        let id2 = pool.intern("hello");

        assert_eq!(id1, id2);
        assert_eq!(pool.len(), 1);
    }

    #[test]
    fn test_intern_different_strings() {
        let mut pool = StringPool::new();

        let id1 = pool.intern("hello");
        let id2 = pool.intern("world");

        assert_ne!(id1, id2);
        assert_eq!(pool.len(), 2);
    }

    #[test]
    fn test_get_string() {
        let mut pool = StringPool::new();

        let id = pool.intern("test");
        let s = pool.get(id);

        assert_eq!(s, Some("test"));
    }

    #[test]
    fn test_get_nonexistent_id() {
        let pool = StringPool::new();
        let id = StringId::new(999);

        assert!(pool.get(id).is_none());
    }

    #[test]
    fn test_all_strings() {
        let mut pool = StringPool::new();

        pool.intern("hello");
        pool.intern("world");
        pool.intern("test");

        let all = pool.all_strings();
        assert_eq!(all.len(), 3);
        assert!(all.contains(&"hello".to_string()));
        assert!(all.contains(&"world".to_string()));
        assert!(all.contains(&"test".to_string()));
    }

    #[test]
    fn test_clear() {
        let mut pool = StringPool::new();

        pool.intern("hello");
        pool.intern("world");
        assert_eq!(pool.len(), 2);

        pool.clear();
        assert!(pool.is_empty());
        assert_eq!(pool.len(), 0);
        assert!(!pool.contains("hello"));
    }
}
