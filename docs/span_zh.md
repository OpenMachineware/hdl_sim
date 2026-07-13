# span —— 代码位置

## 用途
精确描述源代码中的一个区间，是 diagnostics / parser / lexer 的核心类型。

## 创建
```rust
use crate::base::span::Span;

let span = Span::new(file_id, start_offset, end_offset);
let empty = Span::empty(file_id);
let byte = Span::byte(file_id, offset);
```

## 合并区间
```rust
let merged = span1.merge(&span2); // 必须同文件
```

## 扩展区间
```rust
let ext = span.extend_to(offset);
```

## 查询位置
```rust
let (line, col) = span.line_col(&file_mgr);
let snippet = span.snippet(&file_mgr);
let line_text = span.line_content(&file_mgr);
```

## 显示位置
```rust
println!("{}:{}:{}",
    span.file_display_name(&file_mgr),
    line + 1,
    col + 1,
);
```

## 使用场景
✅ parser 记录 AST 节点位置  
✅ lexer 标记 token 位置  
✅ diagnostics 高亮出错代码  
✅ macro 展开跟踪源头  
❌ 运行时地址  
❌ 非文本数据位置

## 重要规则
- `start <= end`
- `end` 是独占的（half-open）
- Span 无效时返回 `None`，不 panic
- 永远通过 `FileMgr` 查询内容

## 常见错误
```rust
// ❌ 错误：直接操作字符串
let text = &source[start..end]; // Span 才是正确抽象

// ❌ 错误：跨文件 merge
span1.merge(&span2); // 不同 file_id 返回 None
```

## 设计备注
- Span 非常小（3 个 u32）
- 可 Copy
- 适合大量存储在 AST 中
