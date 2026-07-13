# timer —— 性能计时

## 用途
测量编译器各阶段耗时，用于性能分析和优化。

## RAII 计时（推荐）
```rust
use crate::base::timer::Timer;

{
    let _t = Timer::new("parsing");
    // 解析工作
} // 自动打印耗时
```

## 手动控制
```rust
let mut g = TimerGuard::new("elaborate");
// 工作...
g.stop();
```

## 全局计时器
```rust
use crate::base::timer::GlobalTimer;

let mut gt = GlobalTimer::new();
gt.start("lex");
// lex...
gt.stop("lex");

gt.start("parse");
// parse...
gt.stop("parse");

gt.report(); // 打印统计
```

## 快捷宏
```rust
time!("lex", {
    // lex work
});

let guard = time_guard!("elaborate");
```

## 精度
- 纳秒级精度
- 微秒 / 毫秒自动换算
- 适合短时间和长时间测量

## 使用场景
✅ 编译器阶段耗时统计  
✅ 性能回归测试  
✅ 优化前后对比  
❌ 业务逻辑计时  
❌ 实时系统

## 输出示例
```
⏱️  parsing: 12.34ms
⏱️  elaboration: 45.67ms
=== Timing Report ===
           parsing:    12.34ms (21.3%)
        elaboration:    45.67ms (78.7%)
             TOTAL:    58.01ms
```

## 注意
- Timer 析构时自动打印
- GlobalTimer 适合多阶段统计
- 高频短操作慎用（时钟开销）
