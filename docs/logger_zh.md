# logger —— 开发者日志

## 用途
给编译器开发者看的调试日志，不是给用户看的。

用法跟 println! 一模一样，自动带颜色、文件名、行号、函数名

```rust
use crate::log_info;

log_info!("parsed {} tokens", count);

```

- log_info
- log_debug
- log_trace
- log_warn
- log_error
- log_success

这些用法都一样，只是输出颜色不同罢了。

## 使用场景
✅ 编译器开发调试  
✅ 性能分析  
✅ 复杂流程追踪  
❌ 用户诊断信息（用 diagnostics）  
❌ 性能指标（用 timer）

## 注意
- 日志默认带颜色和时间戳
- 无颜色终端自动降级
- 高频日志会影响性能
