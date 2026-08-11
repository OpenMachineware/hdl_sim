# diagnostics — Diagnostic System

## Purpose
Report compilation errors, warnings, and suggestions to the user,
in a rustc-like style.

## Creating a Diagnostic

```rust
use crate::base::diagnostics::{Diagnostic, DiagnosticLevel};

let diag = Diagnostic::error("type mismatch")
    .with_code("E001")
    .with_span(span);
```

## Adding Labels

```rust
use crate::base::diagnostics::SpanLabel;

diag.with_label(SpanLabel::primary(span, "expected logic"));
diag.with_label(SpanLabel::secondary(other_span, "found int"));
```

## Adding Notes / Help

```rust
diag.with_note("this happens when ...");
diag.with_help("try casting with $cast");
```

## Emitting Diagnostics

```rust
diag.emit(&file_mgr);
```

## Diagnostic Levels

- `Bug` — internal compiler error
- `Error` — compilation failure
- `Warning` — compilation can continue
- `Note` — supplementary information
- `Help` — fix suggestion

## Use Cases

✅ parse / elaborate errors
✅ lint / style checks
❌ performance statistics
❌ waveform output

## Notes

- Call `emit()` only once
- Invalid spans degrade gracefully
