# file_mgr —— 文件管理器

## 用途
统一管理所有源文件，支持磁盘文件、内存文件、虚拟文件。

## 创建
```rust
use crate::base::file_mgr::FileMgr;

let mut mgr = FileMgr::new();
```

## 添加磁盘文件
```rust
let id = mgr.add_disk_file("top.sv".as_ref())?;
```

## 添加内存文件
```rust
let id = mgr.add_memory_file(
    "test.sv".into(),
    "module top; endmodule".to_string(),
);
```

## 添加虚拟文件（宏展开）
```rust
let id = mgr.add_virtual_file(
    "macro_expansion",
    expanded_code,
);
```

## 查询内容
```rust
let content = mgr.get_content(id).unwrap();
let line = mgr.get_line(id, 0);
```

## 行列转换
```rust
let (line, col) = mgr.offset_to_line_col(id, offset);
```

## 使用场景
✅ preprocessor 读入源文件  
✅ lexer 获取行内容  
✅ diagnostics 打印出错位置  
✅ macro 展开生成虚拟文件  
❌ 运行时动态修改源码  
❌ 作为通用 KV 存储

## 重要规则（必须遵守）

### 1️⃣ 虚拟文件路径必须唯一
```rust
// ✅ 正确
mgr.add_virtual_file("macro_expansion_42", code);

// ❌ 错误：重复虚拟路径会被 panic
mgr.add_virtual_file("macro", code1);
mgr.add_virtual_file("macro", code2); // panic
```

### 2️⃣ 磁盘文件按路径去重
```rust
let a = mgr.add_disk_file("top.sv".as_ref())?;
let b = mgr.add_disk_file("top.sv".as_ref())?;
assert_eq!(a, b); // 同一个文件
```

### 3️⃣ Span 永远关联 FileId
```rust
let span = Span::new(file_id, start, end);
// 不要用字符串路径构造 Span
```

## 常见错误

### ❌ 错误：在 diagnostics 里重新打开文件
```rust
// diagnostics 只应通过 FileMgr 访问内容
std::fs::read_to_string(path); // 错误
```

### ❌ 错误：假设行号从 1 开始
```rust
// FileMgr 内部行号是 0-based
// 打印给用户时才 +1
println!("{}:{}", line + 1, col + 1);
```

## 性能特性
- 文件内容常驻内存
- 行索引一次性构建
- `offset → line/col` 为 O(log N)
- 适合多次随机访问

## 设计备注
- FileId 是紧凑整数
- 文件路径永不失效
- 内容不可变（macro 展开 = 新文件）
