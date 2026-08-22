// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu & HDLSim Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// This file is part of hdl_sim.
//
// hdl_sim is free software: you can redistribute it and/or modify
// it under the terms of the GNU Affero General Public License as
// published by the Free Software Foundation, either version 3 of
// the License, or (at your option) any later version.
//
// hdl_sim is also available under a commercial license.
// See COMMERCIAL-LICENSE.md for details.
// For commercial licensing inquiries, please contact the author.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
// GNU Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

#![allow(clippy::all)]

use criterion::{
    BenchmarkId, Criterion, black_box, criterion_group, criterion_main,
};
use hdlsim::base::arena::{DroplessArena, TypedArena};

// ============================================================================
// TypedArena benchmarks
// ============================================================================

fn typed_arena_alloc_i32(c: &mut Criterion) {
    c.bench_function("TypedArena/alloc_i32", |b| {
        let arena = TypedArena::<i32>::new();
        b.iter(|| {
            black_box(arena.alloc(42));
        });
    });
}

fn typed_arena_alloc_string(c: &mut Criterion) {
    c.bench_function("TypedArena/alloc_string", |b| {
        let arena = TypedArena::<String>::new();
        b.iter(|| {
            black_box(arena.alloc(String::from("benchmark")));
        });
    });
}

fn typed_arena_alloc_slice(c: &mut Criterion) {
    let data = vec![1, 2, 3, 4, 5];
    c.bench_function("TypedArena/alloc_slice_5", |b| {
        let arena = TypedArena::<i32>::new();
        b.iter(|| {
            black_box(arena.alloc_slice(&data));
        });
    });
}

fn typed_arena_alloc_from_iter(c: &mut Criterion) {
    c.bench_function("TypedArena/alloc_from_iter_100", |b| {
        let arena = TypedArena::<i32>::new();
        b.iter(|| {
            black_box(arena.alloc_from_iter(0..100));
        });
    });
}

// ============================================================================
// DroplessArena benchmarks
// ============================================================================

fn dropless_arena_alloc_i32(c: &mut Criterion) {
    c.bench_function("DroplessArena/alloc_i32", |b| {
        let arena = DroplessArena::new();
        b.iter(|| {
            black_box(arena.alloc(42));
        });
    });
}

fn dropless_arena_alloc_str(c: &mut Criterion) {
    c.bench_function("DroplessArena/alloc_str", |b| {
        let arena = DroplessArena::new();
        b.iter(|| {
            black_box(arena.alloc_str("benchmark"));
        });
    });
}

fn dropless_arena_alloc_slice(c: &mut Criterion) {
    let data = vec![1.0, 2.0, 3.0];
    c.bench_function("DroplessArena/alloc_slice_3", |b| {
        let arena = DroplessArena::new();
        b.iter(|| {
            black_box(arena.alloc_slice(&data));
        });
    });
}

// ============================================================================
// Large allocation benchmark
// ============================================================================

fn dropless_arena_large_alloc(c: &mut Criterion) {
    let sizes = [64, 1024, 4096];

    for size in sizes {
        c.bench_with_input(
            BenchmarkId::new("DroplessArena/large_alloc", size),
            &size,
            |b, &size| {
                let arena = DroplessArena::new();
                let buf = vec![0u8; size];
                b.iter(|| {
                    black_box(arena.alloc_slice(&buf));
                });
            },
        );
    }
}

// ============================================================================
// Criterion groups
// ============================================================================

criterion_group! {
    name = benches;
    config = Criterion::default()
        .sample_size(1000)
        .warm_up_time(std::time::Duration::from_millis(500));

    targets =
        typed_arena_alloc_i32,
        typed_arena_alloc_string,
        typed_arena_alloc_slice,
        typed_arena_alloc_from_iter,
        dropless_arena_alloc_i32,
        dropless_arena_alloc_str,
        dropless_arena_alloc_slice,
        dropless_arena_large_alloc,
}

criterion_main!(benches);
