# logger —— 开发者日志

## 用途
给编译器开发者看的调试日志，不是给用户看的。

## 创建
```rust
use crate::base::logger::Logger;

let logger = Logger::new()
    .with_min_level(LogLevel::Debug)
    .with_module("parser");
```

## 记录日志
```rust
logger.info("starting parse");
logger.debug("token count = 1024");
logger.warning("unexpected EOF");
```

## 带位置信息
```rust
logger.debug_at("entering module", file!(), line!(), "parse_module");
```

## 快捷宏（推荐）
```rust
log_debug!(logger, "parsing port list", "parse_ports");
log_warn!(logger, "empty module body");
```

## 日志级别
- `Trace`：极细粒度，宏展开、token 流
- `Debug`：一般调试信息
- `Info`：里程碑事件
- `Warning`：可疑但不致命
- `Error`：严重错误
- `Success`：阶段完成

## 控制输出
```rust
logger.without_timestamp();  // CI 环境
logger.without_location();  // 简洁输出
logger.without_module();    // 脚本化
```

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
