# timer — Performance Timing

## Purpose
Measure compiler phase durations for performance analysis and
optimisation.

## RAII Timing (Recommended)

```rust
use crate::base::timer::Timer;

{
    let _t = Timer::new("parsing");
    // parsing work...
} // automatically prints elapsed time
```

## Manual Control

```rust
let mut g = TimerGuard::new("elaborate");
// work...
g.stop();
```

## Global Timer

```rust
use crate::base::timer::GlobalTimer;

let mut gt = GlobalTimer::new();
gt.start("lex");
// lex...
gt.stop("lex");

gt.start("parse");
// parse...
gt.stop("parse");

gt.report(); // print statistics
```

## Convenience Macros

```rust
time!("lex", {
    // lex work
});

let guard = time_guard!("elaborate");
```

## Precision

- Nanosecond-level precision
- Microsecond / millisecond auto-conversion
- Suitable for both short and long measurements

## Use Cases

✅ compiler phase timing statistics
✅ performance regression testing
✅ before/after optimisation comparison
❌ business logic timing
❌ real-time systems

## Sample Output

```
⏱️  parsing: 12.34ms
⏱️  elaboration: 45.67ms
=== Timing Report ===
           parsing:    12.34ms (21.3%)
        elaboration:    45.67ms (78.7%)
             TOTAL:    58.01ms
```

## Notes

- Timer auto-prints on drop
- GlobalTimer is suitable for multi-phase statistics
- Avoid for high-frequency short operations (clock overhead)
