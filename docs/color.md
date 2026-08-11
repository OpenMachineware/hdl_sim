# color — Terminal Styling

## Purpose
Add color, bold, underline and other styles to terminal output,
used for logs and diagnostic messages.

## Creating a Style

```rust
use crate::base::color::{Style, Color};

let style = Style::new()
    .color(Color::Yellow)
    .bold();
```

## Predefined Styles

```rust
Style::error();      // red + bold
Style::warning();    // yellow
Style::note();       // cyan
Style::help();       // green
Style::code();       // white + dim
```

## Applying to Text

```rust
let s = style.apply_to("hello");
println!("{}", s);
```

## Non-Color Environments

```rust
if !Style::supports_color() {
    // automatically degrades to plain text
}
```

## Use Cases

✅ diagnostic messages (errors / warnings)
✅ log highlighting
❌ semantic analysis
❌ data persistence

## Notes

- `Style` is not `Copy`, but `Clone` is cheap
- Styles only affect display, not the string content
