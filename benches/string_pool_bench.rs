// benches/string_pool_bench.rs
#![allow(clippy::all)]

use criterion::{
    BenchmarkId, Criterion, black_box, criterion_group, criterion_main,
};
use hdlsim::base::arena::DroplessArena;
use hdlsim::base::string_pool::StringPool;

// ============================================================================
// 基础 intern 性能
// ============================================================================

fn bench_intern_short_string(c: &mut Criterion) {
    c.bench_function("StringPool/intern_short", |b| {
        let arena = DroplessArena::new();
        let mut pool = StringPool::new(&arena);
        b.iter(|| {
            black_box(pool.intern("hello"));
        });
    });
}

fn bench_intern_long_string(c: &mut Criterion) {
    c.bench_function("StringPool/intern_long_1KB", |b| {
        let arena = DroplessArena::new();
        let mut pool = StringPool::new(&arena);
        let long = "a".repeat(1024);
        b.iter(|| {
            black_box(pool.intern(&long));
        });
    });
}

// ============================================================================
// 重复字符串（命中缓存）
// ============================================================================

fn bench_intern_duplicate(c: &mut Criterion) {
    c.bench_function("StringPool/intern_duplicate_1K", |b| {
        let arena = DroplessArena::new();
        let mut pool = StringPool::new(&arena);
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
// 唯一字符串（不命中缓存）
// ============================================================================

fn bench_intern_unique(c: &mut Criterion) {
    c.bench_function("StringPool/intern_unique", |b| {
        let arena = DroplessArena::new();
        let mut pool = StringPool::new(&arena);
        let mut i = 0usize;
        b.iter(|| {
            i += 1;
            let s = format!("unique_string_{}", i);
            black_box(pool.intern(&s));
        });
    });
}

// ============================================================================
// get 性能
// ============================================================================

fn bench_get(c: &mut Criterion) {
    c.bench_function("StringPool/get", |b| {
        let arena = DroplessArena::new();
        let mut pool = StringPool::new(&arena);
        let id = pool.intern("hello");
        b.iter(|| {
            black_box(pool.get(id));
        });
    });
}

// ============================================================================
// 不同大小字符串的 intern
// ============================================================================

fn bench_intern_various_sizes(c: &mut Criterion) {
    let sizes = [8, 64, 256, 1024, 4096];

    for size in sizes {
        c.bench_with_input(
            BenchmarkId::new("StringPool/intern_size", size),
            &size,
            |b, &size| {
                let arena = DroplessArena::new();
                let mut pool = StringPool::new(&arena);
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
