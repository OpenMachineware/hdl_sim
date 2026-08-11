# logger — Developer Logger

## Purpose
Debug logging for compiler developers, not for end users.

Usage is identical to `println!`, automatically including color,
filename, line number, and function name.

```rust
use crate::log_info;

log_info!("parsed {} tokens", count);
```

Available variants:

- `log_info`
- `log_debug`
- `log_trace`
- `log_warn`
- `log_error`
- `log_success`

They all work the same way, just with different output colors.

## Use Cases

✅ compiler development debugging
✅ performance analysis
✅ complex flow tracing
❌ user diagnostic messages (use diagnostics)
❌ performance metrics (use timer)

## Notes

- Logs include color and timestamps by default
- Non-color terminals degrade gracefully
- High-frequency logging impacts performance
