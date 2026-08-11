// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

// benches/string_pool_bench.rs
#![allow(clippy::all)]

use criterion::{
    BenchmarkId, Criterion, black_box, criterion_group, criterion_main,
};
use hdlsim::base::string_pool::StringPool;

// ============================================================================
// Basic intern performance
// ============================================================================

fn bench_intern_short_string(c: &mut Criterion) {
    c.bench_function("StringPool/intern_short", |b| {
        let mut pool = StringPool::new();
        b.iter(|| {
            black_box(pool.intern("hello"));
        });
    });
}

fn bench_intern_long_string(c: &mut Criterion) {
    c.bench_function("StringPool/intern_long_1KB", |b| {
        let mut pool = StringPool::new();
        let long = "a".repeat(1024);
        b.iter(|| {
            black_box(pool.intern(&long));
        });
    });
}

// ============================================================================
// Duplicate strings (cache hits)
// ============================================================================

fn bench_intern_duplicate(c: &mut Criterion) {
    c.bench_function("StringPool/intern_duplicate_1K", |b| {
        let mut pool = StringPool::new();
        let strings: Vec<String> =
            (0..1000).map(|i| format!("string_{}", i)).collect();
        b.iter(|| {
            for s in &strings {
                black_box(pool.intern(s));
            }
        });
    });
}

// ============================================================================
// Unique strings (cache misses)
// ============================================================================

fn bench_intern_unique(c: &mut Criterion) {
    c.bench_function("StringPool/intern_unique", |b| {
        let mut pool = StringPool::new();
        let mut i = 0usize;
        b.iter(|| {
            i += 1;
            let s = format!("unique_string_{}", i);
            black_box(pool.intern(&s));
        });
    });
}

// ============================================================================
// get performance
// ============================================================================

fn bench_get(c: &mut Criterion) {
    c.bench_function("StringPool/get", |b| {
        let mut pool = StringPool::new();
        let id = pool.intern("hello");
        b.iter(|| {
            black_box(pool.get(id));
        });
    });
}

// ============================================================================
// intern strings of various sizes
// ============================================================================

fn bench_intern_various_sizes(c: &mut Criterion) {
    let sizes = [8, 64, 256, 1024, 4096];

    for size in sizes {
        c.bench_with_input(
            BenchmarkId::new("StringPool/intern_size", size),
            &size,
            |b, &size| {
                let mut pool = StringPool::new();
                let s = "x".repeat(size);
                b.iter(|| {
                    black_box(pool.intern(&s));
                });
            },
        );
    }
}

// ============================================================================
// Criterion groups
// ============================================================================

criterion_group! {
    name = string_pool_benches;
    config = Criterion::default()
        .sample_size(1000)
        .warm_up_time(std::time::Duration::from_millis(500));

    targets =
        bench_intern_short_string,
        bench_intern_long_string,
        bench_intern_duplicate,
        bench_intern_unique,
        bench_get,
        bench_intern_various_sizes,
}

criterion_main!(string_pool_benches);
