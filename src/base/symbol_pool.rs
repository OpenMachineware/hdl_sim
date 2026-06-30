use std::collections::HashMap;

/// 符号池 - 存储符号（变量/函数/模块名 + 属性）
pub struct SymbolPool {
    symbols: HashMap<String, Symbol>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    pub name: String,
    pub kind: SymbolKind,
    pub attributes: Vec<SymbolAttribute>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolKind {
    Module,
    Variable,
    Function,
    Parameter,
    Net,
    Register,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SymbolAttribute {
    Width(usize),
    Signed(bool),
    InitialValue(String),
}

impl SymbolPool {
    pub fn new() -> Self {
        Self {
            symbols: HashMap::new(),
        }
    }

    pub fn insert(&mut self, symbol: Symbol) -> Option<Symbol> {
        let name = symbol.name.clone();
        self.symbols.insert(name, symbol)
    }

    pub fn find(&self, name: &str) -> Option<&Symbol> {
        self.symbols.get(name)
    }

    pub fn contains(&self, name: &str) -> bool {
        self.symbols.contains_key(name)
    }

    pub fn remove(&mut self, name: &str) -> Option<Symbol> {
        self.symbols.remove(name)
    }

    pub fn len(&self) -> usize {
        self.symbols.len()
    }

    pub fn is_empty(&self) -> bool {
        self.symbols.is_empty()
    }

    pub fn iter(&self) -> std::collections::hash_map::Iter<'_, String, Symbol> {
        self.symbols.iter()
    }
}

impl Default for SymbolPool {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_new_symbol_pool() {
        let pool = SymbolPool::new();
        assert!(pool.is_empty());
        assert_eq!(pool.len(), 0);
    }

    #[test]
    fn test_insert_and_find() {
        let mut pool = SymbolPool::new();

        let symbol = Symbol {
            name: "clk".to_string(),
            kind: SymbolKind::Variable,
            attributes: vec![SymbolAttribute::Width(1)],
        };

        assert!(pool.insert(symbol).is_none());
        assert_eq!(pool.len(), 1);
        assert!(pool.contains("clk"));

        let found = pool.find("clk");
        assert!(found.is_some());
        assert_eq!(found.unwrap().name, "clk");
        assert_eq!(found.unwrap().kind, SymbolKind::Variable);
    }

    #[test]
    fn test_insert_override() {
        let mut pool = SymbolPool::new();

        let symbol1 = Symbol {
            name: "data".to_string(),
            kind: SymbolKind::Variable,
            attributes: vec![SymbolAttribute::Width(8)],
        };

        let symbol2 = Symbol {
            name: "data".to_string(),
            kind: SymbolKind::Register,
            attributes: vec![SymbolAttribute::Width(16)],
        };

        pool.insert(symbol1);
        let old = pool.insert(symbol2);

        assert!(old.is_some());
        assert_eq!(old.unwrap().kind, SymbolKind::Variable);
        assert_eq!(pool.len(), 1);

        let found = pool.find("data").unwrap();
        assert_eq!(found.kind, SymbolKind::Register);
        assert_eq!(found.attributes[0], SymbolAttribute::Width(16));
    }

    #[test]
    fn test_remove() {
        let mut pool = SymbolPool::new();

        let symbol = Symbol {
            name: "reset".to_string(),
            kind: SymbolKind::Variable,
            attributes: vec![],
        };

        pool.insert(symbol);
        assert!(pool.contains("reset"));

        let removed = pool.remove("reset");
        assert!(removed.is_some());
        assert_eq!(removed.unwrap().name, "reset");
        assert!(!pool.contains("reset"));
        assert_eq!(pool.len(), 0);
    }

    #[test]
    fn test_find_nonexistent() {
        let pool = SymbolPool::new();
        assert!(pool.find("nonexistent").is_none());
        assert!(!pool.contains("nonexistent"));
    }

    #[test]
    fn test_iter() {
        let mut pool = SymbolPool::new();

        pool.insert(Symbol {
            name: "a".to_string(),
            kind: SymbolKind::Variable,
            attributes: vec![],
        });

        pool.insert(Symbol {
            name: "b".to_string(),
            kind: SymbolKind::Variable,
            attributes: vec![],
        });

        let names: Vec<&String> = pool.iter().map(|(name, _)| name).collect();
        assert_eq!(names.len(), 2);
        assert!(names.contains(&&"a".to_string()));
        assert!(names.contains(&&"b".to_string()));
    }
}
