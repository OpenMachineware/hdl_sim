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

use criterion::{Criterion, black_box, criterion_group, criterion_main};
use hdlsim::base::FourStateValue;
use hdlsim::jit::SimdBackend;
use hdlsim::jit::signal_store::SignalStore;
use hdlsim::jit::simd;

// ============================================================================
// Scalar FourStateValue operations
// ============================================================================

fn bench_scalar_add(c: &mut Criterion) {
    let a = FourStateValue::from_u64(0x1234_5678_9ABC_DEF0);
    let b = FourStateValue::from_u64(0x0FED_CBA9_8765_4321);
    c.bench_function("four_state/add", |bencher| {
        bencher.iter(|| {
            black_box(a.add(&b, None));
        });
    });
}

fn bench_scalar_sub(c: &mut Criterion) {
    let a = FourStateValue::from_u64(0xFFFF_FFFF_FFFF_FFFF);
    let b = FourStateValue::from_u64(0x1234_5678_9ABC_DEF0);
    c.bench_function("four_state/sub", |bencher| {
        bencher.iter(|| {
            black_box(a.sub(&b, None));
        });
    });
}

fn bench_scalar_mul(c: &mut Criterion) {
    let a = FourStateValue::from_u64(0x1234_5678);
    let b = FourStateValue::from_u64(0x9ABC_DEF0);
    c.bench_function("four_state/mul", |bencher| {
        bencher.iter(|| {
            black_box(a.mul(&b, None));
        });
    });
}

fn bench_scalar_bit_and(c: &mut Criterion) {
    let a = FourStateValue::from_u64(0xAAAA_BBBB_CCCC_DDDD);
    let b = FourStateValue::from_u64(0xFFFF_0000_FFFF_0000);
    c.bench_function("four_state/bit_and", |bencher| {
        bencher.iter(|| {
            black_box(a.bit_and(&b));
        });
    });
}

fn bench_scalar_bit_or(c: &mut Criterion) {
    let a = FourStateValue::from_u64(0xAAAA_BBBB_CCCC_DDDD);
    let b = FourStateValue::from_u64(0xFFFF_0000_FFFF_0000);
    c.bench_function("four_state/bit_or", |bencher| {
        bencher.iter(|| {
            black_box(a.bit_or(&b));
        });
    });
}

fn bench_scalar_bit_xor(c: &mut Criterion) {
    let a = FourStateValue::from_u64(0xAAAA_BBBB_CCCC_DDDD);
    let b = FourStateValue::from_u64(0xFFFF_0000_FFFF_0000);
    c.bench_function("four_state/bit_xor", |bencher| {
        bencher.iter(|| {
            black_box(a.bit_xor(&b));
        });
    });
}

fn bench_scalar_bit_not(c: &mut Criterion) {
    let a = FourStateValue::from_u64(0xAAAA_BBBB_CCCC_DDDD);
    c.bench_function("four_state/bit_not", |bencher| {
        bencher.iter(|| {
            black_box(a.bit_not());
        });
    });
}

fn bench_scalar_eq(c: &mut Criterion) {
    let a = FourStateValue::from_u64(0x1234_5678);
    let b = FourStateValue::from_u64(0x1234_5678);
    c.bench_function("four_state/eq", |bencher| {
        bencher.iter(|| {
            black_box(a.eq(&b));
        });
    });
}

fn bench_scalar_lshift(c: &mut Criterion) {
    let a = FourStateValue::from_u64(0x0000_0000_ABCD_EF01);
    let b = FourStateValue::from_u64(16);
    c.bench_function("four_state/lshift", |bencher| {
        bencher.iter(|| {
            black_box(a.lshift(&b, None));
        });
    });
}

fn bench_scalar_rshift(c: &mut Criterion) {
    let a = FourStateValue::from_u64(0xABCD_EF01_0000_0000);
    let b = FourStateValue::from_u64(32);
    c.bench_function("four_state/rshift", |bencher| {
        bencher.iter(|| {
            black_box(a.rshift(&b, None));
        });
    });
}

fn bench_scalar_neg(c: &mut Criterion) {
    let a = FourStateValue::from_u64(0x1234_5678_9ABC_DEF0);
    c.bench_function("four_state/neg", |bencher| {
        bencher.iter(|| {
            black_box(a.neg());
        });
    });
}

fn bench_scalar_add_with_x(c: &mut Criterion) {
    let a = FourStateValue::from_u64(0x1234_5678);
    let b = FourStateValue::x();
    c.bench_function("four_state/add_with_x", |bencher| {
        bencher.iter(|| {
            black_box(a.add(&b, None));
        });
    });
}

fn bench_scalar_bit_and_with_z(c: &mut Criterion) {
    let a = FourStateValue::from_u64(0x1234_5678);
    let b = FourStateValue::z();
    c.bench_function("four_state/bit_and_with_z", |bencher| {
        bencher.iter(|| {
            black_box(a.bit_and(&b));
        });
    });
}

// ============================================================================
// Batch SIMD operations
// ============================================================================

const BATCH_N: usize = 4096;

fn bench_batch_add(c: &mut Criterion) {
    let n = BATCH_N;
    let a_v: Vec<u64> = (0..n).map(|i| i as u64).collect();
    let a_xz = vec![0u64; n];
    let b_v: Vec<u64> = (0..n).map(|i| (i * 3) as u64).collect();
    let b_xz = vec![0u64; n];
    let mut dst_v = vec![0u64; n];
    let mut dst_xz = vec![0u64; n];
    let backend = SimdBackend::Auto;

    c.bench_function("simd_batch/add", |bencher| {
        bencher.iter(|| {
            simd::batch_add(
                backend,
                n,
                &mut dst_v,
                &mut dst_xz,
                &a_v,
                &a_xz,
                &b_v,
                &b_xz,
            );
            black_box((&dst_v, &dst_xz));
        });
    });
}

fn bench_batch_sub(c: &mut Criterion) {
    let n = BATCH_N;
    let a_v: Vec<u64> = (0..n).map(|i| (i * 5) as u64).collect();
    let a_xz = vec![0u64; n];
    let b_v: Vec<u64> = (0..n).map(|i| (i * 2) as u64).collect();
    let b_xz = vec![0u64; n];
    let mut dst_v = vec![0u64; n];
    let mut dst_xz = vec![0u64; n];
    let backend = SimdBackend::Auto;

    c.bench_function("simd_batch/sub", |bencher| {
        bencher.iter(|| {
            simd::batch_sub(
                backend,
                n,
                &mut dst_v,
                &mut dst_xz,
                &a_v,
                &a_xz,
                &b_v,
                &b_xz,
            );
            black_box((&dst_v, &dst_xz));
        });
    });
}

fn bench_batch_mul(c: &mut Criterion) {
    let n = BATCH_N;
    let a_v: Vec<u64> = (0..n).map(|i| i as u64).collect();
    let a_xz = vec![0u64; n];
    let b_v: Vec<u64> = vec![7u64; n];
    let b_xz = vec![0u64; n];
    let mut dst_v = vec![0u64; n];
    let mut dst_xz = vec![0u64; n];
    let backend = SimdBackend::Auto;

    c.bench_function("simd_batch/mul", |bencher| {
        bencher.iter(|| {
            simd::batch_mul(
                backend,
                n,
                &mut dst_v,
                &mut dst_xz,
                &a_v,
                &a_xz,
                &b_v,
                &b_xz,
            );
            black_box((&dst_v, &dst_xz));
        });
    });
}

fn bench_batch_bit_and(c: &mut Criterion) {
    let n = BATCH_N;
    let a_v: Vec<u64> = (0..n).map(|i| i as u64).collect();
    let a_xz = vec![0u64; n];
    let b_v: Vec<u64> = vec![0xFFFF_0000_FFFF_0000u64; n];
    let b_xz = vec![0u64; n];
    let mut dst_v = vec![0u64; n];
    let mut dst_xz = vec![0u64; n];
    let backend = SimdBackend::Auto;

    c.bench_function("simd_batch/bit_and", |bencher| {
        bencher.iter(|| {
            simd::batch_bit_and(
                backend,
                n,
                &mut dst_v,
                &mut dst_xz,
                &a_v,
                &a_xz,
                &b_v,
                &b_xz,
            );
            black_box((&dst_v, &dst_xz));
        });
    });
}

fn bench_batch_bit_xor(c: &mut Criterion) {
    let n = BATCH_N;
    let a_v: Vec<u64> = (0..n).map(|i| i as u64).collect();
    let a_xz = vec![0u64; n];
    let b_v: Vec<u64> = vec![0xAAAA_BBBB_CCCC_DDDDu64; n];
    let b_xz = vec![0u64; n];
    let mut dst_v = vec![0u64; n];
    let mut dst_xz = vec![0u64; n];
    let backend = SimdBackend::Auto;

    c.bench_function("simd_batch/bit_xor", |bencher| {
        bencher.iter(|| {
            simd::batch_bit_xor(
                backend,
                n,
                &mut dst_v,
                &mut dst_xz,
                &a_v,
                &a_xz,
                &b_v,
                &b_xz,
            );
            black_box((&dst_v, &dst_xz));
        });
    });
}

fn bench_batch_lshift(c: &mut Criterion) {
    let n = BATCH_N;
    let a_v: Vec<u64> = (0..n).map(|i| i as u64).collect();
    let a_xz = vec![0u64; n];
    let b_v: Vec<u64> = vec![4u64; n];
    let b_xz = vec![0u64; n];
    let mut dst_v = vec![0u64; n];
    let mut dst_xz = vec![0u64; n];
    let backend = SimdBackend::Auto;

    c.bench_function("simd_batch/lshift", |bencher| {
        bencher.iter(|| {
            simd::batch_lshift(
                backend,
                n,
                &mut dst_v,
                &mut dst_xz,
                &a_v,
                &a_xz,
                &b_v,
                &b_xz,
            );
            black_box((&dst_v, &dst_xz));
        });
    });
}

fn bench_batch_neg(c: &mut Criterion) {
    let n = BATCH_N;
    let a_v: Vec<u64> = (0..n).map(|i| i as u64).collect();
    let a_xz = vec![0u64; n];
    let mut dst_v = vec![0u64; n];
    let mut dst_xz = vec![0u64; n];
    let backend = SimdBackend::Auto;

    c.bench_function("simd_batch/neg", |bencher| {
        bencher.iter(|| {
            simd::batch_neg(backend, n, &mut dst_v, &mut dst_xz, &a_v, &a_xz);
            black_box((&dst_v, &dst_xz));
        });
    });
}

// ============================================================================
// SignalStore read/write
// ============================================================================

fn bench_signal_store_write(c: &mut Criterion) {
    let n = BATCH_N;
    let mut store = SignalStore::new();
    let syms: Vec<_> =
        (0..n).map(|i| hdlsim::base::SymbolId(i as u32)).collect();
    for &s in &syms {
        store.allocate(s);
    }
    let values: Vec<FourStateValue> =
        (0..n).map(|i| FourStateValue::from_u64(i as u64)).collect();

    c.bench_function("signal_store/write", |bencher| {
        bencher.iter(|| {
            for i in 0..n {
                store.set(syms[i], values[i]);
            }
            black_box(&store);
        });
    });
}

fn bench_signal_store_read(c: &mut Criterion) {
    let n = BATCH_N;
    let mut store = SignalStore::new();
    let syms: Vec<_> =
        (0..n).map(|i| hdlsim::base::SymbolId(i as u32)).collect();
    for &s in &syms {
        store.allocate(s);
        store.set(s, FourStateValue::from_u64(s.0 as u64));
    }

    c.bench_function("signal_store/read", |bencher| {
        bencher.iter(|| {
            for &s in &syms {
                black_box(store.get(s));
            }
        });
    });
}

// ============================================================================
// Full pipeline
// ============================================================================

fn bench_mir_pipeline_simple(c: &mut Criterion) {
    use hdlsim::driver::mir_check;
    let sv = r#"
module top;
    logic [31:0] a, b, c;
    always_comb begin
        c = a + b;
    end
endmodule
"#;
    c.bench_function("pipeline/mir_simple", |bencher| {
        bencher.iter(|| {
            black_box(mir_check(sv));
        });
    });
}

fn bench_mir_pipeline_medium(c: &mut Criterion) {
    use hdlsim::driver::mir_check;
    let sv = r#"
module top;
    logic [31:0] a[0:15], b[0:15], c[0:15], x, y, z;
    always_comb begin
        x = a[0] + b[0];
        y = a[1] * b[1] + a[2] * b[2] + a[3] * b[3] + a[4] * b[4];
        z = (a[5] & b[5]) | (a[6] ^ b[6]);
        for (int i = 0; i < 16; i++) c[i] = a[i] + b[i];
    end
endmodule
"#;
    c.bench_function("pipeline/mir_medium", |bencher| {
        bencher.iter(|| {
            black_box(mir_check(sv));
        });
    });
}

criterion_group!(
    scalar,
    bench_scalar_add,
    bench_scalar_sub,
    bench_scalar_mul,
    bench_scalar_bit_and,
    bench_scalar_bit_or,
    bench_scalar_bit_xor,
    bench_scalar_bit_not,
    bench_scalar_eq,
    bench_scalar_lshift,
    bench_scalar_rshift,
    bench_scalar_neg,
    bench_scalar_add_with_x,
    bench_scalar_bit_and_with_z,
);

criterion_group!(
    batch,
    bench_batch_add,
    bench_batch_sub,
    bench_batch_mul,
    bench_batch_bit_and,
    bench_batch_bit_xor,
    bench_batch_lshift,
    bench_batch_neg,
);

criterion_group!(
    signal_storage,
    bench_signal_store_write,
    bench_signal_store_read,
);

criterion_group!(
    pipeline,
    bench_mir_pipeline_simple,
    bench_mir_pipeline_medium,
);

criterion_main!(scalar, batch, signal_storage, pipeline);
