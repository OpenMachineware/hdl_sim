use std::collections::HashMap;

/// 类型池 - 存储类型定义（去重）
pub struct TypePool {
    types: HashMap<TypeKey, TypeInfo>,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TypeKey {
    pub name: String,
    pub width: usize,
    pub signed: bool,
}

impl TypeKey {
    pub fn new(name: impl Into<String>, width: usize, signed: bool) -> Self {
        Self {
            name: name.into(),
            width,
            signed,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeInfo {
    pub key: TypeKey,
    pub dimensions: Vec<Dimension>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dimension {
    pub left: usize,
    pub right: usize,
}

impl Dimension {
    pub fn new(left: usize, right: usize) -> Self {
        Self { left, right }
    }

    pub fn size(&self) -> usize {
        if self.left >= self.right {
            self.left - self.right + 1
        } else {
            self.right - self.left + 1
        }
    }
}

impl TypePool {
    pub fn new() -> Self {
        Self {
            types: HashMap::new(),
        }
    }

    pub fn get_or_create(&mut self, key: TypeKey) -> TypeInfo {
        if let Some(t) = self.types.get(&key) {
            return t.clone();
        }

        let type_info = TypeInfo {
            key: key.clone(),
            dimensions: Vec::new(),
        };
        self.types.insert(key, type_info.clone());
        type_info
    }

    pub fn find(&self, key: &TypeKey) -> Option<&TypeInfo> {
        self.types.get(key)
    }

    pub fn contains(&self, key: &TypeKey) -> bool {
        self.types.contains_key(key)
    }

    pub fn len(&self) -> usize {
        self.types.len()
    }

    pub fn is_empty(&self) -> bool {
        self.types.is_empty()
    }

    pub fn add_dimension(&mut self, key: &TypeKey, dimension: Dimension) -> Option<&mut TypeInfo> {
        if let Some(info) = self.types.get_mut(key) {
            info.dimensions.push(dimension);
            return Some(info);
        }
        None
    }
}

impl Default for TypePool {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_type_pool() {
        let pool = TypePool::new();
        assert!(pool.is_empty());
        assert_eq!(pool.len(), 0);
    }

    #[test]
    fn test_get_or_create() {
        let mut pool = TypePool::new();

        let key = TypeKey::new("logic", 32, false);
        let info = pool.get_or_create(key.clone());

        assert_eq!(pool.len(), 1);
        assert_eq!(info.key, key);
        assert!(info.dimensions.is_empty());
    }

    #[test]
    fn test_get_or_create_dedup() {
        let mut pool = TypePool::new();

        let key1 = TypeKey::new("logic", 32, false);
        let key2 = TypeKey::new("logic", 32, false);

        let info1 = pool.get_or_create(key1.clone());
        let info2 = pool.get_or_create(key2.clone());

        assert_eq!(pool.len(), 1);
        assert_eq!(info1, info2);
    }

    #[test]
    fn test_find() {
        let mut pool = TypePool::new();

        let key = TypeKey::new("wire", 16, true);
        pool.get_or_create(key.clone());

        let found = pool.find(&key);
        assert!(found.is_some());
        assert_eq!(found.unwrap().key.name, "wire");
    }

    #[test]
    fn test_find_nonexistent() {
        let pool = TypePool::new();
        let key = TypeKey::new("nonexistent", 8, false);
        assert!(pool.find(&key).is_none());
    }

    #[test]
    fn test_add_dimension() {
        let mut pool = TypePool::new();

        let key = TypeKey::new("memory", 8, false);
        pool.get_or_create(key.clone());

        let dim = Dimension::new(7, 0);
        let result = pool.add_dimension(&key, dim);

        assert!(result.is_some());
        let info = pool.find(&key).unwrap();
        assert_eq!(info.dimensions.len(), 1);
        assert_eq!(info.dimensions[0].size(), 8);
    }

    #[test]
    fn test_dimension_size() {
        let dim1 = Dimension::new(7, 0);
        assert_eq!(dim1.size(), 8);

        let dim2 = Dimension::new(0, 7);
        assert_eq!(dim2.size(), 8);

        let dim3 = Dimension::new(3, 3);
        assert_eq!(dim3.size(), 1);
    }

    #[test]
    fn test_type_key_equality() {
        let key1 = TypeKey::new("logic", 32, false);
        let key2 = TypeKey::new("logic", 32, false);
        let key3 = TypeKey::new("logic", 64, false);

        assert_eq!(key1, key2);
        assert_ne!(key1, key3);
    }
}
