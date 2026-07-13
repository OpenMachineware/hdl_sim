# diagnostics —— 诊断系统

## 用途
向用户报告编译错误、警告、建议，类似 rustc 风格。

## 创建诊断
```rust
use crate::base::diagnostics::{Diagnostic, DiagnosticLevel};

let diag = Diagnostic::error("type mismatch")
    .with_code("E001")
    .with_span(span);
```

## 添加标注
```rust
use crate::base::diagnostics::SpanLabel;

diag.with_label(SpanLabel::primary(span, "expected logic"));
diag.with_label(SpanLabel::secondary(other_span, "found int"));
```

## 添加注释 / 帮助
```rust
diag.with_note("this happens when ...");
diag.with_help("try casting with $cast");
```

## 输出诊断
```rust
diag.emit(&file_mgr);
```

## 诊断级别
- `Bug`：编译器内部错误
- `Error`：编译失败
- `Warning`：可继续编译
- `Note`：补充说明
- `Help`：修复建议

## 使用场景
✅ parse / elaborate 报错
✅ lint / 风格检查
❌ 性能统计
❌ 波形输出

## 注意
- `emit()` 只调用一次
- Span 无效时会优雅降级
