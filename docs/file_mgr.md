# file_mgr — File Manager

## Purpose
Unified management of all source files, supporting disk files,
in-memory files, and virtual files.

## Creating

```rust
use crate::base::file_mgr::FileMgr;

let mut mgr = FileMgr::new();
```

## Adding a Disk File

```rust
let id = mgr.add_disk_file("top.sv".as_ref())?;
```

## Adding an In-Memory File

```rust
let id = mgr.add_memory_file(
    "test.sv".into(),
    "module top; endmodule".to_string(),
);
```

## Adding a Virtual File (macro expansion)

```rust
let id = mgr.add_virtual_file(
    "macro_expansion",
    expanded_code,
);
```

## Querying Content

```rust
let content = mgr.get_content(id).unwrap();
let line = mgr.get_line(id, 0);
```

## Offset ↔ Line/Col Conversion

```rust
let (line, col) = mgr.offset_to_line_col(id, offset);
```

## Use Cases

✅ preprocessor reads source files
✅ lexer fetches line content
✅ diagnostics prints error locations
✅ macro expansion generates virtual files
❌ runtime modification of source code
❌ as a general-purpose KV store

## Important Rules (Must Follow)

### 1️⃣ Virtual file paths must be unique

```rust
// ✅ Correct
mgr.add_virtual_file("macro_expansion_42", code);

// ❌ Wrong: duplicate virtual paths will panic
mgr.add_virtual_file("macro", code1);
mgr.add_virtual_file("macro", code2); // panic
```

### 2️⃣ Disk files are deduplicated by path

```rust
let a = mgr.add_disk_file("top.sv".as_ref())?;
let b = mgr.add_disk_file("top.sv".as_ref())?;
assert_eq!(a, b); // same file
```

### 3️⃣ Spans always reference a FileId

```rust
let span = Span::new(file_id, start, end);
// Do not construct spans from string paths
```

## Common Mistakes

### ❌ Wrong: reopening a file inside diagnostics

```rust
// diagnostics should only access content through FileMgr
std::fs::read_to_string(path); // wrong
```

### ❌ Wrong: assuming 1-based line numbers

```rust
// FileMgr uses 0-based line numbers internally
// Add 1 when printing to the user
println!("{}:{}", line + 1, col + 1);
```

## Performance Characteristics

- File content is resident in memory
- Line index built once
- `offset → line/col` is O(log N)
- Suitable for repeated random access

## Design Notes

- FileId is a compact integer
- File paths never invalidate
- Content is immutable (macro expansion = new file)
