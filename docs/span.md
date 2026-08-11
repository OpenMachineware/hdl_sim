# span — Source Code Position

## Purpose
Precisely describe a range in source code. A core type for
diagnostics, parser, and lexer.

## Creating

```rust
use crate::base::span::Span;

let span = Span::new(file_id, start_offset, end_offset);
let empty = Span::empty(file_id);
let byte = Span::byte(file_id, offset);
```

## Merging Ranges

```rust
let merged = span1.merge(&span2); // must be same file
```

## Extending a Range

```rust
let ext = span.extend_to(offset);
```

## Querying Position

```rust
let (line, col) = span.line_col(&file_mgr);
let snippet = span.snippet(&file_mgr);
let line_text = span.line_content(&file_mgr);
```

## Displaying Position

```rust
println!("{}:{}:{}",
    span.file_display_name(&file_mgr),
    line + 1,
    col + 1,
);
```

## Use Cases

✅ parser records AST node positions
✅ lexer marks token positions
✅ diagnostics highlights offending code
✅ macro expansion tracks origin
❌ runtime addresses
❌ non-textual data positions

## Important Rules

- `start <= end`
- `end` is exclusive (half-open)
- Invalid spans return `None`, never panic
- Always query content through `FileMgr`

## Common Mistakes

```rust
// ❌ Wrong: manipulating strings directly
let text = &source[start..end]; // Span is the correct abstraction

// ❌ Wrong: cross-file merge
span1.merge(&span2); // different file_id → returns None
```

## Design Notes

- Span is very small (3 × u32)
- Copy-able
- Suitable for dense storage in ASTs
