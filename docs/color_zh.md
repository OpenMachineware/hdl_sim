# color —— 终端样式

## 用途
给终端输出加颜色、粗体、下划线等样式，用于日志和诊断信息。

## 创建样式
```rust
use crate::base::color::{Style, Color};

let style = Style::new()
    .color(Color::Yellow)
    .bold();
```

## 预定义样式
```rust
Style::error();      // 红 + 粗
Style::warning();    // 黄
Style::note();       // 青
Style::help();       // 绿
Style::code();       // 白 + 暗
```

## 应用到文本
```rust
let s = style.apply_to("hello");
println!("{}", s);
```

## 无颜色环境
```rust
if !Style::supports_color() {
    // 自动退化为纯文本
}
```

## 使用场景
✅ 诊断信息（errors/warnings）
✅ 日志高亮
❌ 语义分析
❌ 数据持久化

## 注意
- `Style` 不是 `Copy`，但 `Clone` 很便宜
- 样式只影响显示，不影响字符串内容
