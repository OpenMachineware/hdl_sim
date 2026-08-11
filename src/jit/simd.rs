// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! SIMD-accelerated batch 4-state operations
//!
//! Supports NEON (aarch64), AVX2 (x86_64), and generic fallback.
//! All operations target SoA layout: SIMD over [values] and [xz_masks].
//!
//! # Tail handling strategy: overlapping write-back
//!
//! When the tail is smaller than one SIMD chunk, repeat the full SIMD
//! operation from position `n - chunk`. This overlaps with the last
//! iteration of the main loop (some elements are computed twice), but
//! the result is idempotent: same input → same output; writing again
//! does not affect correctness. Avoids branch and call overhead of a
//! soft fallback.

use super::SimdBackend;

// ============================================================================
// NEON implementation (aarch64, 128-bit → 2×u64/iteration)
// ============================================================================

#[cfg(target_arch = "aarch64")]
mod neon {
    use std::arch::aarch64::*;

    const CHUNK: usize = 2;

    #[inline]
    pub unsafe fn bit_and(
        n: usize,
        dst_v: &mut [u64],
        dst_xz: &mut [u64],
        a_v: &[u64],
        a_xz: &[u64],
        b_v: &[u64],
        b_xz: &[u64],
    ) {
        let all_ones = unsafe { vdupq_n_u64(u64::MAX) };
        let mut i = 0usize;
        while i + CHUNK <= n {
            unsafe {
                let xa = vld1q_u64(a_xz.as_ptr().add(i));
                let xb = vld1q_u64(b_xz.as_ptr().add(i));
                let va = vld1q_u64(a_v.as_ptr().add(i));
                let vb = vld1q_u64(b_v.as_ptr().add(i));

                let xa_or_xb = vorrq_u64(xa, xb);
                let both_known = veorq_u64(xa_or_xb, all_ones);
                let v_result = vandq_u64(vandq_u64(va, vb), both_known);

                vst1q_u64(dst_v.as_mut_ptr().add(i), v_result);
                vst1q_u64(dst_xz.as_mut_ptr().add(i), xa_or_xb);
            }
            i += CHUNK;
        }
        if i < n {
            let tail = n - CHUNK;
            unsafe {
                let xa = vld1q_u64(a_xz.as_ptr().add(tail));
                let xb = vld1q_u64(b_xz.as_ptr().add(tail));
                let va = vld1q_u64(a_v.as_ptr().add(tail));
                let vb = vld1q_u64(b_v.as_ptr().add(tail));

                let xa_or_xb = vorrq_u64(xa, xb);
                let both_known = veorq_u64(xa_or_xb, all_ones);
                let v_result = vandq_u64(vandq_u64(va, vb), both_known);

                vst1q_u64(dst_v.as_mut_ptr().add(tail), v_result);
                vst1q_u64(dst_xz.as_mut_ptr().add(tail), xa_or_xb);
            }
        }
    }

    #[inline]
    pub unsafe fn bit_or(
        n: usize,
        dst_v: &mut [u64],
        dst_xz: &mut [u64],
        a_v: &[u64],
        a_xz: &[u64],
        b_v: &[u64],
        b_xz: &[u64],
    ) {
        let all_ones = unsafe { vdupq_n_u64(u64::MAX) };
        let mut i = 0usize;
        while i + CHUNK <= n {
            unsafe {
                let xa = vld1q_u64(a_xz.as_ptr().add(i));
                let xb = vld1q_u64(b_xz.as_ptr().add(i));
                let va = vld1q_u64(a_v.as_ptr().add(i));
                let vb = vld1q_u64(b_v.as_ptr().add(i));

                let xa_or_xb = vorrq_u64(xa, xb);
                let both_known = veorq_u64(xa_or_xb, all_ones);
                let v_result = vandq_u64(vorrq_u64(va, vb), both_known);

                vst1q_u64(dst_v.as_mut_ptr().add(i), v_result);
                vst1q_u64(dst_xz.as_mut_ptr().add(i), xa_or_xb);
            }
            i += CHUNK;
        }
        if i < n {
            let tail = n - CHUNK;
            unsafe {
                let xa = vld1q_u64(a_xz.as_ptr().add(tail));
                let xb = vld1q_u64(b_xz.as_ptr().add(tail));
                let va = vld1q_u64(a_v.as_ptr().add(tail));
                let vb = vld1q_u64(b_v.as_ptr().add(tail));

                let xa_or_xb = vorrq_u64(xa, xb);
                let both_known = veorq_u64(xa_or_xb, all_ones);
                let v_result = vandq_u64(vorrq_u64(va, vb), both_known);

                vst1q_u64(dst_v.as_mut_ptr().add(tail), v_result);
                vst1q_u64(dst_xz.as_mut_ptr().add(tail), xa_or_xb);
            }
        }
    }

    #[inline]
    pub unsafe fn bit_xor(
        n: usize,
        dst_v: &mut [u64],
        dst_xz: &mut [u64],
        a_v: &[u64],
        a_xz: &[u64],
        b_v: &[u64],
        b_xz: &[u64],
    ) {
        let all_ones = unsafe { vdupq_n_u64(u64::MAX) };
        let mut i = 0usize;
        while i + CHUNK <= n {
            unsafe {
                let xa = vld1q_u64(a_xz.as_ptr().add(i));
                let xb = vld1q_u64(b_xz.as_ptr().add(i));
                let va = vld1q_u64(a_v.as_ptr().add(i));
                let vb = vld1q_u64(b_v.as_ptr().add(i));

                let xa_or_xb = vorrq_u64(xa, xb);
                let both_known = veorq_u64(xa_or_xb, all_ones);
                let v_result = vandq_u64(veorq_u64(va, vb), both_known);

                vst1q_u64(dst_v.as_mut_ptr().add(i), v_result);
                vst1q_u64(dst_xz.as_mut_ptr().add(i), xa_or_xb);
            }
            i += CHUNK;
        }
        if i < n {
            let tail = n - CHUNK;
            unsafe {
                let xa = vld1q_u64(a_xz.as_ptr().add(tail));
                let xb = vld1q_u64(b_xz.as_ptr().add(tail));
                let va = vld1q_u64(a_v.as_ptr().add(tail));
                let vb = vld1q_u64(b_v.as_ptr().add(tail));

                let xa_or_xb = vorrq_u64(xa, xb);
                let both_known = veorq_u64(xa_or_xb, all_ones);
                let v_result = vandq_u64(veorq_u64(va, vb), both_known);

                vst1q_u64(dst_v.as_mut_ptr().add(tail), v_result);
                vst1q_u64(dst_xz.as_mut_ptr().add(tail), xa_or_xb);
            }
        }
    }

    #[inline]
    pub unsafe fn bit_not(
        n: usize,
        dst_v: &mut [u64],
        dst_xz: &mut [u64],
        a_v: &[u64],
        a_xz: &[u64],
    ) {
        let all_ones = unsafe { vdupq_n_u64(u64::MAX) };
        let mut i = 0usize;
        while i + CHUNK <= n {
            unsafe {
                let xz = vld1q_u64(a_xz.as_ptr().add(i));
                let v = vld1q_u64(a_v.as_ptr().add(i));

                let known = veorq_u64(xz, all_ones);
                let v_result = veorq_u64(v, known);

                vst1q_u64(dst_v.as_mut_ptr().add(i), v_result);
                vst1q_u64(dst_xz.as_mut_ptr().add(i), xz);
            }
            i += CHUNK;
        }
        if i < n {
            let tail = n - CHUNK;
            unsafe {
                let xz = vld1q_u64(a_xz.as_ptr().add(tail));
                let v = vld1q_u64(a_v.as_ptr().add(tail));

                let known = veorq_u64(xz, all_ones);
                let v_result = veorq_u64(v, known);

                vst1q_u64(dst_v.as_mut_ptr().add(tail), v_result);
                vst1q_u64(dst_xz.as_mut_ptr().add(tail), xz);
            }
        }
    }

    // ---- Arithmetic: add/sub/mul/neg/lshift/rshift ----

    #[inline]
    pub unsafe fn add(
        n: usize,
        dst_v: &mut [u64],
        dst_xz: &mut [u64],
        a_v: &[u64],
        a_xz: &[u64],
        b_v: &[u64],
        b_xz: &[u64],
    ) {
        let zero = unsafe { vdupq_n_u64(0) };
        let all_ones = unsafe { vdupq_n_u64(u64::MAX) };
        let mut i = 0usize;
        while i + CHUNK <= n {
            unsafe {
                let xa = vld1q_u64(a_xz.as_ptr().add(i));
                let xb = vld1q_u64(b_xz.as_ptr().add(i));
                let va = vld1q_u64(a_v.as_ptr().add(i));
                let vb = vld1q_u64(b_v.as_ptr().add(i));
                let xz_or = vorrq_u64(xa, xb);
                let clean = vceqq_u64(xz_or, zero);
                let v_res = vaddq_u64(va, vb);
                let v_final = vandq_u64(v_res, clean);
                let xz_final = veorq_u64(clean, all_ones);
                vst1q_u64(dst_v.as_mut_ptr().add(i), v_final);
                vst1q_u64(dst_xz.as_mut_ptr().add(i), xz_final);
            }
            i += CHUNK;
        }
        if i < n {
            for k in i..n {
                if (a_xz[k] | b_xz[k]) != 0 {
                    dst_v[k] = 0;
                    dst_xz[k] = u64::MAX;
                } else {
                    dst_v[k] = a_v[k].wrapping_add(b_v[k]);
                    dst_xz[k] = 0;
                }
            }
        }
    }

    #[inline]
    pub unsafe fn sub(
        n: usize,
        dst_v: &mut [u64],
        dst_xz: &mut [u64],
        a_v: &[u64],
        a_xz: &[u64],
        b_v: &[u64],
        b_xz: &[u64],
    ) {
        let zero = unsafe { vdupq_n_u64(0) };
        let all_ones = unsafe { vdupq_n_u64(u64::MAX) };
        let mut i = 0usize;
        while i + CHUNK <= n {
            unsafe {
                let xa = vld1q_u64(a_xz.as_ptr().add(i));
                let xb = vld1q_u64(b_xz.as_ptr().add(i));
                let va = vld1q_u64(a_v.as_ptr().add(i));
                let vb = vld1q_u64(b_v.as_ptr().add(i));
                let xz_or = vorrq_u64(xa, xb);
                let clean = vceqq_u64(xz_or, zero);
                let v_res = vsubq_u64(va, vb);
                let v_final = vandq_u64(v_res, clean);
                let xz_final = veorq_u64(clean, all_ones);
                vst1q_u64(dst_v.as_mut_ptr().add(i), v_final);
                vst1q_u64(dst_xz.as_mut_ptr().add(i), xz_final);
            }
            i += CHUNK;
        }
        if i < n {
            for k in i..n {
                if (a_xz[k] | b_xz[k]) != 0 {
                    dst_v[k] = 0;
                    dst_xz[k] = u64::MAX;
                } else {
                    dst_v[k] = a_v[k].wrapping_sub(b_v[k]);
                    dst_xz[k] = 0;
                }
            }
        }
    }

    #[inline]
    pub unsafe fn mul(
        n: usize,
        dst_v: &mut [u64],
        dst_xz: &mut [u64],
        a_v: &[u64],
        a_xz: &[u64],
        b_v: &[u64],
        b_xz: &[u64],
    ) {
        // NEON does not support vmulq_u64, scalar fallback
        for k in 0..n {
            if (a_xz[k] | b_xz[k]) != 0 {
                dst_v[k] = 0;
                dst_xz[k] = u64::MAX;
            } else {
                dst_v[k] = a_v[k].wrapping_mul(b_v[k]);
                dst_xz[k] = 0;
            }
        }
    }

    #[inline]
    pub unsafe fn lshift(
        n: usize,
        dst_v: &mut [u64],
        dst_xz: &mut [u64],
        a_v: &[u64],
        a_xz: &[u64],
        b_v: &[u64],
        b_xz: &[u64],
    ) {
        let zero = unsafe { vdupq_n_u64(0) };
        let clamp = unsafe { vdupq_n_u64(63) };
        let all_ones = unsafe { vdupq_n_u64(u64::MAX) };
        let mut i = 0usize;
        while i + CHUNK <= n {
            unsafe {
                let xa = vld1q_u64(a_xz.as_ptr().add(i));
                let xb = vld1q_u64(b_xz.as_ptr().add(i));
                let va = vld1q_u64(a_v.as_ptr().add(i));
                let vb = vld1q_u64(b_v.as_ptr().add(i));
                let xz_or = vorrq_u64(xa, xb);
                let clean = vceqq_u64(xz_or, zero);
                let over63 = vcgtq_u64(vb, clamp);
                let vb_clamped = vbslq_u64(over63, clamp, vb);
                let vb_s = vreinterpretq_s64_u64(vb_clamped);
                let v_res = vshlq_u64(va, vb_s);
                let v_final = vandq_u64(v_res, clean);
                let xz_final = veorq_u64(clean, all_ones);
                vst1q_u64(dst_v.as_mut_ptr().add(i), v_final);
                vst1q_u64(dst_xz.as_mut_ptr().add(i), xz_final);
            }
            i += CHUNK;
        }
        if i < n {
            for k in i..n {
                if (a_xz[k] | b_xz[k]) != 0 {
                    dst_v[k] = 0;
                    dst_xz[k] = u64::MAX;
                } else {
                    dst_v[k] = a_v[k] << (b_v[k].min(63));
                    dst_xz[k] = 0;
                }
            }
        }
    }

    #[inline]
    pub unsafe fn rshift(
        n: usize,
        dst_v: &mut [u64],
        dst_xz: &mut [u64],
        a_v: &[u64],
        a_xz: &[u64],
        b_v: &[u64],
        b_xz: &[u64],
    ) {
        let zero = unsafe { vdupq_n_u64(0) };
        let clamp = unsafe { vdupq_n_u64(63) };
        let all_ones = unsafe { vdupq_n_u64(u64::MAX) };
        let mut i = 0usize;
        while i + CHUNK <= n {
            unsafe {
                let xa = vld1q_u64(a_xz.as_ptr().add(i));
                let xb = vld1q_u64(b_xz.as_ptr().add(i));
                let va = vld1q_u64(a_v.as_ptr().add(i));
                let vb = vld1q_u64(b_v.as_ptr().add(i));
                let xz_or = vorrq_u64(xa, xb);
                let clean = vceqq_u64(xz_or, zero);
                let over63 = vcgtq_u64(vb, clamp);
                let vb_clamped = vbslq_u64(over63, clamp, vb);
                let vb_neg = vnegq_s64(vreinterpretq_s64_u64(vb_clamped));
                let v_res = vshlq_u64(va, vb_neg);
                let v_final = vandq_u64(v_res, clean);
                let xz_final = veorq_u64(clean, all_ones);
                vst1q_u64(dst_v.as_mut_ptr().add(i), v_final);
                vst1q_u64(dst_xz.as_mut_ptr().add(i), xz_final);
            }
            i += CHUNK;
        }
        if i < n {
            for k in i..n {
                if (a_xz[k] | b_xz[k]) != 0 {
                    dst_v[k] = 0;
                    dst_xz[k] = u64::MAX;
                } else {
                    dst_v[k] = a_v[k] >> (b_v[k].min(63));
                    dst_xz[k] = 0;
                }
            }
        }
    }

    #[inline]
    pub unsafe fn neg(
        n: usize,
        dst_v: &mut [u64],
        dst_xz: &mut [u64],
        a_v: &[u64],
        a_xz: &[u64],
    ) {
        let zero = unsafe { vdupq_n_u64(0) };
        let all_ones = unsafe { vdupq_n_u64(u64::MAX) };
        let mut i = 0usize;
        while i + CHUNK <= n {
            unsafe {
                let xa = vld1q_u64(a_xz.as_ptr().add(i));
                let va = vld1q_u64(a_v.as_ptr().add(i));
                let clean = vceqq_u64(xa, zero);
                let v_res = vsubq_u64(zero, va);
                let v_final = vandq_u64(v_res, clean);
                let xz_final = veorq_u64(clean, all_ones);
                vst1q_u64(dst_v.as_mut_ptr().add(i), v_final);
                vst1q_u64(dst_xz.as_mut_ptr().add(i), xz_final);
            }
            i += CHUNK;
        }
        if i < n {
            for k in i..n {
                if a_xz[k] != 0 {
                    dst_v[k] = 0;
                    dst_xz[k] = u64::MAX;
                } else {
                    dst_v[k] = u64::MAX - a_v[k] + 1;
                    dst_xz[k] = 0;
                }
            }
        }
    }

    #[inline]
    pub unsafe fn mux(
        n: usize,
        dst_v: &mut [u64],
        dst_xz: &mut [u64],
        c_v: &[u64],
        c_xz: &[u64],
        a_v: &[u64],
        a_xz: &[u64],
        b_v: &[u64],
        b_xz: &[u64],
    ) {
        let all_ones = unsafe { vdupq_n_u64(u64::MAX) };
        let mut i = 0usize;
        while i + CHUNK <= n {
            unsafe {
                let cv = vld1q_u64(c_v.as_ptr().add(i));
                let cx = vld1q_u64(c_xz.as_ptr().add(i));
                let av = vld1q_u64(a_v.as_ptr().add(i));
                let ax = vld1q_u64(a_xz.as_ptr().add(i));
                let bv = vld1q_u64(b_v.as_ptr().add(i));
                let bx = vld1q_u64(b_xz.as_ptr().add(i));

                let c_known = veorq_u64(cx, all_ones);
                let c_ones = vandq_u64(cv, c_known);
                let c_zeros = veorq_u64(c_known, c_ones);

                let v_result =
                    vorrq_u64(vandq_u64(c_ones, av), vandq_u64(c_zeros, bv));

                let xz_result = vorrq_u64(
                    cx,
                    vorrq_u64(vandq_u64(c_ones, ax), vandq_u64(c_zeros, bx)),
                );

                vst1q_u64(dst_v.as_mut_ptr().add(i), v_result);
                vst1q_u64(dst_xz.as_mut_ptr().add(i), xz_result);
            }
            i += CHUNK;
        }
        if i < n {
            let tail = n - CHUNK;
            unsafe {
                let cv = vld1q_u64(c_v.as_ptr().add(tail));
                let cx = vld1q_u64(c_xz.as_ptr().add(tail));
                let av = vld1q_u64(a_v.as_ptr().add(tail));
                let ax = vld1q_u64(a_xz.as_ptr().add(tail));
                let bv = vld1q_u64(b_v.as_ptr().add(tail));
                let bx = vld1q_u64(b_xz.as_ptr().add(tail));

                let c_known = veorq_u64(cx, all_ones);
                let c_ones = vandq_u64(cv, c_known);
                let c_zeros = veorq_u64(c_known, c_ones);

                let v_result =
                    vorrq_u64(vandq_u64(c_ones, av), vandq_u64(c_zeros, bv));

                let xz_result = vorrq_u64(
                    cx,
                    vorrq_u64(vandq_u64(c_ones, ax), vandq_u64(c_zeros, bx)),
                );

                vst1q_u64(dst_v.as_mut_ptr().add(tail), v_result);
                vst1q_u64(dst_xz.as_mut_ptr().add(tail), xz_result);
            }
        }
    }
}

// ============================================================================
// AVX2 implementation (x86_64, 256-bit → 4×u64/iteration)
// ============================================================================

#[cfg(target_arch = "x86_64")]
mod avx2 {
    use std::arch::x86_64::*;

    const CHUNK: usize = 4;

    #[inline]
    pub unsafe fn bit_and(
        n: usize,
        dst_v: &mut [u64],
        dst_xz: &mut [u64],
        a_v: &[u64],
        a_xz: &[u64],
        b_v: &[u64],
        b_xz: &[u64],
    ) {
        let all_ones = unsafe { _mm256_set1_epi64x(-1) };
        let mut i = 0usize;
        while i + CHUNK <= n {
            unsafe {
                let xa =
                    _mm256_loadu_si256(a_xz.as_ptr().add(i) as *const __m256i);
                let xb =
                    _mm256_loadu_si256(b_xz.as_ptr().add(i) as *const __m256i);
                let va =
                    _mm256_loadu_si256(a_v.as_ptr().add(i) as *const __m256i);
                let vb =
                    _mm256_loadu_si256(b_v.as_ptr().add(i) as *const __m256i);

                let xa_or_xb = _mm256_or_si256(xa, xb);
                let both_known = _mm256_xor_si256(xa_or_xb, all_ones);
                let v_result =
                    _mm256_and_si256(_mm256_and_si256(va, vb), both_known);

                _mm256_storeu_si256(
                    dst_v.as_mut_ptr().add(i) as *mut __m256i,
                    v_result,
                );
                _mm256_storeu_si256(
                    dst_xz.as_mut_ptr().add(i) as *mut __m256i,
                    xa_or_xb,
                );
            }
            i += CHUNK;
        }
        if i < n {
            let tail = n - CHUNK;
            unsafe {
                let xa = _mm256_loadu_si256(
                    a_xz.as_ptr().add(tail) as *const __m256i
                );
                let xb = _mm256_loadu_si256(
                    b_xz.as_ptr().add(tail) as *const __m256i
                );
                let va = _mm256_loadu_si256(
                    a_v.as_ptr().add(tail) as *const __m256i
                );
                let vb = _mm256_loadu_si256(
                    b_v.as_ptr().add(tail) as *const __m256i
                );

                let xa_or_xb = _mm256_or_si256(xa, xb);
                let both_known = _mm256_xor_si256(xa_or_xb, all_ones);
                let v_result =
                    _mm256_and_si256(_mm256_and_si256(va, vb), both_known);

                _mm256_storeu_si256(
                    dst_v.as_mut_ptr().add(tail) as *mut __m256i,
                    v_result,
                );
                _mm256_storeu_si256(
                    dst_xz.as_mut_ptr().add(tail) as *mut __m256i,
                    xa_or_xb,
                );
            }
        }
    }

    #[inline]
    pub unsafe fn bit_or(
        n: usize,
        dst_v: &mut [u64],
        dst_xz: &mut [u64],
        a_v: &[u64],
        a_xz: &[u64],
        b_v: &[u64],
        b_xz: &[u64],
    ) {
        let all_ones = unsafe { _mm256_set1_epi64x(-1) };
        let mut i = 0usize;
        while i + CHUNK <= n {
            unsafe {
                let xa =
                    _mm256_loadu_si256(a_xz.as_ptr().add(i) as *const __m256i);
                let xb =
                    _mm256_loadu_si256(b_xz.as_ptr().add(i) as *const __m256i);
                let va =
                    _mm256_loadu_si256(a_v.as_ptr().add(i) as *const __m256i);
                let vb =
                    _mm256_loadu_si256(b_v.as_ptr().add(i) as *const __m256i);

                let xa_or_xb = _mm256_or_si256(xa, xb);
                let both_known = _mm256_xor_si256(xa_or_xb, all_ones);
                let v_result =
                    _mm256_and_si256(_mm256_or_si256(va, vb), both_known);

                _mm256_storeu_si256(
                    dst_v.as_mut_ptr().add(i) as *mut __m256i,
                    v_result,
                );
                _mm256_storeu_si256(
                    dst_xz.as_mut_ptr().add(i) as *mut __m256i,
                    xa_or_xb,
                );
            }
            i += CHUNK;
        }
        if i < n {
            let tail = n - CHUNK;
            unsafe {
                let xa = _mm256_loadu_si256(
                    a_xz.as_ptr().add(tail) as *const __m256i
                );
                let xb = _mm256_loadu_si256(
                    b_xz.as_ptr().add(tail) as *const __m256i
                );
                let va = _mm256_loadu_si256(
                    a_v.as_ptr().add(tail) as *const __m256i
                );
                let vb = _mm256_loadu_si256(
                    b_v.as_ptr().add(tail) as *const __m256i
                );

                let xa_or_xb = _mm256_or_si256(xa, xb);
                let both_known = _mm256_xor_si256(xa_or_xb, all_ones);
                let v_result =
                    _mm256_and_si256(_mm256_or_si256(va, vb), both_known);

                _mm256_storeu_si256(
                    dst_v.as_mut_ptr().add(tail) as *mut __m256i,
                    v_result,
                );
                _mm256_storeu_si256(
                    dst_xz.as_mut_ptr().add(tail) as *mut __m256i,
                    xa_or_xb,
                );
            }
        }
    }

    #[inline]
    pub unsafe fn bit_xor(
        n: usize,
        dst_v: &mut [u64],
        dst_xz: &mut [u64],
        a_v: &[u64],
        a_xz: &[u64],
        b_v: &[u64],
        b_xz: &[u64],
    ) {
        let all_ones = unsafe { _mm256_set1_epi64x(-1) };
        let mut i = 0usize;
        while i + CHUNK <= n {
            unsafe {
                let xa =
                    _mm256_loadu_si256(a_xz.as_ptr().add(i) as *const __m256i);
                let xb =
                    _mm256_loadu_si256(b_xz.as_ptr().add(i) as *const __m256i);
                let va =
                    _mm256_loadu_si256(a_v.as_ptr().add(i) as *const __m256i);
                let vb =
                    _mm256_loadu_si256(b_v.as_ptr().add(i) as *const __m256i);

                let xa_or_xb = _mm256_or_si256(xa, xb);
                let both_known = _mm256_xor_si256(xa_or_xb, all_ones);
                let v_result =
                    _mm256_and_si256(_mm256_xor_si256(va, vb), both_known);

                _mm256_storeu_si256(
                    dst_v.as_mut_ptr().add(i) as *mut __m256i,
                    v_result,
                );
                _mm256_storeu_si256(
                    dst_xz.as_mut_ptr().add(i) as *mut __m256i,
                    xa_or_xb,
                );
            }
            i += CHUNK;
        }
        if i < n {
            let tail = n - CHUNK;
            unsafe {
                let xa = _mm256_loadu_si256(
                    a_xz.as_ptr().add(tail) as *const __m256i
                );
                let xb = _mm256_loadu_si256(
                    b_xz.as_ptr().add(tail) as *const __m256i
                );
                let va = _mm256_loadu_si256(
                    a_v.as_ptr().add(tail) as *const __m256i
                );
                let vb = _mm256_loadu_si256(
                    b_v.as_ptr().add(tail) as *const __m256i
                );

                let xa_or_xb = _mm256_or_si256(xa, xb);
                let both_known = _mm256_xor_si256(xa_or_xb, all_ones);
                let v_result =
                    _mm256_and_si256(_mm256_xor_si256(va, vb), both_known);

                _mm256_storeu_si256(
                    dst_v.as_mut_ptr().add(tail) as *mut __m256i,
                    v_result,
                );
                _mm256_storeu_si256(
                    dst_xz.as_mut_ptr().add(tail) as *mut __m256i,
                    xa_or_xb,
                );
            }
        }
    }

    #[inline]
    pub unsafe fn bit_not(
        n: usize,
        dst_v: &mut [u64],
        dst_xz: &mut [u64],
        a_v: &[u64],
        a_xz: &[u64],
    ) {
        let all_ones = unsafe { _mm256_set1_epi64x(-1) };
        let mut i = 0usize;
        while i + CHUNK <= n {
            unsafe {
                let xz =
                    _mm256_loadu_si256(a_xz.as_ptr().add(i) as *const __m256i);
                let v =
                    _mm256_loadu_si256(a_v.as_ptr().add(i) as *const __m256i);

                let known = _mm256_xor_si256(xz, all_ones);
                let v_result = _mm256_xor_si256(v, known);

                _mm256_storeu_si256(
                    dst_v.as_mut_ptr().add(i) as *mut __m256i,
                    v_result,
                );
                _mm256_storeu_si256(
                    dst_xz.as_mut_ptr().add(i) as *mut __m256i,
                    xz,
                );
            }
            i += CHUNK;
        }
        if i < n {
            let tail = n - CHUNK;
            unsafe {
                let xz = _mm256_loadu_si256(
                    a_xz.as_ptr().add(tail) as *const __m256i
                );
                let v = _mm256_loadu_si256(
                    a_v.as_ptr().add(tail) as *const __m256i
                );

                let known = _mm256_xor_si256(xz, all_ones);
                let v_result = _mm256_xor_si256(v, known);

                _mm256_storeu_si256(
                    dst_v.as_mut_ptr().add(tail) as *mut __m256i,
                    v_result,
                );
                _mm256_storeu_si256(
                    dst_xz.as_mut_ptr().add(tail) as *mut __m256i,
                    xz,
                );
            }
        }
    }

    // ---- Arithmetic: add/sub/mul/neg/lshift/rshift ----

    #[inline]
    pub unsafe fn add(
        n: usize,
        dst_v: &mut [u64],
        dst_xz: &mut [u64],
        a_v: &[u64],
        a_xz: &[u64],
        b_v: &[u64],
        b_xz: &[u64],
    ) {
        unsafe {
            let zero = _mm256_set1_epi64x(0);
            let all_ones = _mm256_set1_epi64x(-1);
            let mut i = 0usize;
            while i + CHUNK <= n {
                let xa =
                    _mm256_loadu_si256(a_xz.as_ptr().add(i) as *const __m256i);
                let xb =
                    _mm256_loadu_si256(b_xz.as_ptr().add(i) as *const __m256i);
                let va =
                    _mm256_loadu_si256(a_v.as_ptr().add(i) as *const __m256i);
                let vb =
                    _mm256_loadu_si256(b_v.as_ptr().add(i) as *const __m256i);
                let xz_or = _mm256_or_si256(xa, xb);
                let clean = _mm256_cmpeq_epi64(xz_or, zero);
                let v_res = _mm256_add_epi64(va, vb);
                let v_final = _mm256_and_si256(v_res, clean);
                let xz_final = _mm256_xor_si256(clean, all_ones);
                _mm256_storeu_si256(
                    dst_v.as_mut_ptr().add(i) as *mut __m256i,
                    v_final,
                );
                _mm256_storeu_si256(
                    dst_xz.as_mut_ptr().add(i) as *mut __m256i,
                    xz_final,
                );
                i += CHUNK;
            }
            if i < n {
                for k in i..n {
                    if (a_xz[k] | b_xz[k]) != 0 {
                        dst_v[k] = 0;
                        dst_xz[k] = u64::MAX;
                    } else {
                        dst_v[k] = a_v[k].wrapping_add(b_v[k]);
                        dst_xz[k] = 0;
                    }
                }
            }
        }
    }

    #[inline]
    pub unsafe fn sub(
        n: usize,
        dst_v: &mut [u64],
        dst_xz: &mut [u64],
        a_v: &[u64],
        a_xz: &[u64],
        b_v: &[u64],
        b_xz: &[u64],
    ) {
        unsafe {
            let zero = _mm256_set1_epi64x(0);
            let all_ones = _mm256_set1_epi64x(-1);
            let mut i = 0usize;
            while i + CHUNK <= n {
                let xa =
                    _mm256_loadu_si256(a_xz.as_ptr().add(i) as *const __m256i);
                let xb =
                    _mm256_loadu_si256(b_xz.as_ptr().add(i) as *const __m256i);
                let va =
                    _mm256_loadu_si256(a_v.as_ptr().add(i) as *const __m256i);
                let vb =
                    _mm256_loadu_si256(b_v.as_ptr().add(i) as *const __m256i);
                let xz_or = _mm256_or_si256(xa, xb);
                let clean = _mm256_cmpeq_epi64(xz_or, zero);
                let v_res = _mm256_sub_epi64(va, vb);
                let v_final = _mm256_and_si256(v_res, clean);
                let xz_final = _mm256_xor_si256(clean, all_ones);
                _mm256_storeu_si256(
                    dst_v.as_mut_ptr().add(i) as *mut __m256i,
                    v_final,
                );
                _mm256_storeu_si256(
                    dst_xz.as_mut_ptr().add(i) as *mut __m256i,
                    xz_final,
                );
                i += CHUNK;
            }
            if i < n {
                for k in i..n {
                    if (a_xz[k] | b_xz[k]) != 0 {
                        dst_v[k] = 0;
                        dst_xz[k] = u64::MAX;
                    } else {
                        dst_v[k] = a_v[k].wrapping_sub(b_v[k]);
                        dst_xz[k] = 0;
                    }
                }
            }
        }
    }

    #[inline]
    pub unsafe fn mul(
        n: usize,
        dst_v: &mut [u64],
        dst_xz: &mut [u64],
        a_v: &[u64],
        a_xz: &[u64],
        b_v: &[u64],
        b_xz: &[u64],
    ) {
        // AVX2 has no native 64×64→64 multiply, scalar fallback
        for k in 0..n {
            if (a_xz[k] | b_xz[k]) != 0 {
                dst_v[k] = 0;
                dst_xz[k] = u64::MAX;
            } else {
                dst_v[k] = a_v[k].wrapping_mul(b_v[k]);
                dst_xz[k] = 0;
            }
        }
    }

    #[inline]
    pub unsafe fn lshift(
        n: usize,
        dst_v: &mut [u64],
        dst_xz: &mut [u64],
        a_v: &[u64],
        a_xz: &[u64],
        b_v: &[u64],
        b_xz: &[u64],
    ) {
        unsafe {
            let zero = _mm256_set1_epi64x(0);
            let all_ones = _mm256_set1_epi64x(-1);
            let clamp = _mm256_set1_epi64x(63);
            let mut i = 0usize;
            while i + CHUNK <= n {
                let xa =
                    _mm256_loadu_si256(a_xz.as_ptr().add(i) as *const __m256i);
                let xb =
                    _mm256_loadu_si256(b_xz.as_ptr().add(i) as *const __m256i);
                let va =
                    _mm256_loadu_si256(a_v.as_ptr().add(i) as *const __m256i);
                let vb =
                    _mm256_loadu_si256(b_v.as_ptr().add(i) as *const __m256i);
                let xz_or = _mm256_or_si256(xa, xb);
                let clean = _mm256_cmpeq_epi64(xz_or, zero);
                // AVX2 sllv auto-masks to low 7 bits, but we still
                // clamp to 63 via blend
                let over63 = _mm256_cmpgt_epi64(vb, clamp);
                let vb_clamped = _mm256_blendv_epi8(vb, clamp, over63);
                let v_res = _mm256_sllv_epi64(va, vb_clamped);
                let v_final = _mm256_and_si256(v_res, clean);
                let xz_final = _mm256_xor_si256(clean, all_ones);
                _mm256_storeu_si256(
                    dst_v.as_mut_ptr().add(i) as *mut __m256i,
                    v_final,
                );
                _mm256_storeu_si256(
                    dst_xz.as_mut_ptr().add(i) as *mut __m256i,
                    xz_final,
                );
                i += CHUNK;
            }
            if i < n {
                for k in i..n {
                    if (a_xz[k] | b_xz[k]) != 0 {
                        dst_v[k] = 0;
                        dst_xz[k] = u64::MAX;
                    } else {
                        dst_v[k] = a_v[k] << (b_v[k].min(63));
                        dst_xz[k] = 0;
                    }
                }
            }
        }
    }

    #[inline]
    pub unsafe fn rshift(
        n: usize,
        dst_v: &mut [u64],
        dst_xz: &mut [u64],
        a_v: &[u64],
        a_xz: &[u64],
        b_v: &[u64],
        b_xz: &[u64],
    ) {
        unsafe {
            let zero = _mm256_set1_epi64x(0);
            let all_ones = _mm256_set1_epi64x(-1);
            let clamp = _mm256_set1_epi64x(63);
            let mut i = 0usize;
            while i + CHUNK <= n {
                let xa =
                    _mm256_loadu_si256(a_xz.as_ptr().add(i) as *const __m256i);
                let xb =
                    _mm256_loadu_si256(b_xz.as_ptr().add(i) as *const __m256i);
                let va =
                    _mm256_loadu_si256(a_v.as_ptr().add(i) as *const __m256i);
                let vb =
                    _mm256_loadu_si256(b_v.as_ptr().add(i) as *const __m256i);
                let xz_or = _mm256_or_si256(xa, xb);
                let clean = _mm256_cmpeq_epi64(xz_or, zero);
                let over63 = _mm256_cmpgt_epi64(vb, clamp);
                let vb_clamped = _mm256_blendv_epi8(vb, clamp, over63);
                let v_res = _mm256_srlv_epi64(va, vb_clamped);
                let v_final = _mm256_and_si256(v_res, clean);
                let xz_final = _mm256_xor_si256(clean, all_ones);
                _mm256_storeu_si256(
                    dst_v.as_mut_ptr().add(i) as *mut __m256i,
                    v_final,
                );
                _mm256_storeu_si256(
                    dst_xz.as_mut_ptr().add(i) as *mut __m256i,
                    xz_final,
                );
                i += CHUNK;
            }
            if i < n {
                for k in i..n {
                    if (a_xz[k] | b_xz[k]) != 0 {
                        dst_v[k] = 0;
                        dst_xz[k] = u64::MAX;
                    } else {
                        dst_v[k] = a_v[k] >> (b_v[k].min(63));
                        dst_xz[k] = 0;
                    }
                }
            }
        }
    }

    #[inline]
    pub unsafe fn neg(
        n: usize,
        dst_v: &mut [u64],
        dst_xz: &mut [u64],
        a_v: &[u64],
        a_xz: &[u64],
    ) {
        unsafe {
            let zero = _mm256_set1_epi64x(0);
            let all_ones = _mm256_set1_epi64x(-1);
            let mut i = 0usize;
            while i + CHUNK <= n {
                let xa =
                    _mm256_loadu_si256(a_xz.as_ptr().add(i) as *const __m256i);
                let va =
                    _mm256_loadu_si256(a_v.as_ptr().add(i) as *const __m256i);
                let clean = _mm256_cmpeq_epi64(xa, zero);
                let v_res = _mm256_sub_epi64(zero, va);
                let v_final = _mm256_and_si256(v_res, clean);
                let xz_final = _mm256_xor_si256(clean, all_ones);
                _mm256_storeu_si256(
                    dst_v.as_mut_ptr().add(i) as *mut __m256i,
                    v_final,
                );
                _mm256_storeu_si256(
                    dst_xz.as_mut_ptr().add(i) as *mut __m256i,
                    xz_final,
                );
                i += CHUNK;
            }
            if i < n {
                for k in i..n {
                    if a_xz[k] != 0 {
                        dst_v[k] = 0;
                        dst_xz[k] = u64::MAX;
                    } else {
                        dst_v[k] = u64::MAX - a_v[k] + 1;
                        dst_xz[k] = 0;
                    }
                }
            }
        }
    }

    #[inline]
    pub unsafe fn mux(
        n: usize,
        dst_v: &mut [u64],
        dst_xz: &mut [u64],
        c_v: &[u64],
        c_xz: &[u64],
        a_v: &[u64],
        a_xz: &[u64],
        b_v: &[u64],
        b_xz: &[u64],
    ) {
        let all_ones = unsafe { _mm256_set1_epi64x(-1) };
        let mut i = 0usize;
        while i + CHUNK <= n {
            unsafe {
                let cv =
                    _mm256_loadu_si256(c_v.as_ptr().add(i) as *const __m256i);
                let cx =
                    _mm256_loadu_si256(c_xz.as_ptr().add(i) as *const __m256i);
                let av =
                    _mm256_loadu_si256(a_v.as_ptr().add(i) as *const __m256i);
                let ax =
                    _mm256_loadu_si256(a_xz.as_ptr().add(i) as *const __m256i);
                let bv =
                    _mm256_loadu_si256(b_v.as_ptr().add(i) as *const __m256i);
                let bx =
                    _mm256_loadu_si256(b_xz.as_ptr().add(i) as *const __m256i);

                let c_known = _mm256_xor_si256(cx, all_ones);
                let c_ones = _mm256_and_si256(cv, c_known);
                let c_zeros = _mm256_xor_si256(c_known, c_ones);

                let v_result = _mm256_or_si256(
                    _mm256_and_si256(c_ones, av),
                    _mm256_and_si256(c_zeros, bv),
                );

                let xz_result = _mm256_or_si256(
                    cx,
                    _mm256_or_si256(
                        _mm256_and_si256(c_ones, ax),
                        _mm256_and_si256(c_zeros, bx),
                    ),
                );

                _mm256_storeu_si256(
                    dst_v.as_mut_ptr().add(i) as *mut __m256i,
                    v_result,
                );
                _mm256_storeu_si256(
                    dst_xz.as_mut_ptr().add(i) as *mut __m256i,
                    xz_result,
                );
            }
            i += CHUNK;
        }
        if i < n {
            let tail = n - CHUNK;
            unsafe {
                let cv = _mm256_loadu_si256(
                    c_v.as_ptr().add(tail) as *const __m256i
                );
                let cx = _mm256_loadu_si256(
                    c_xz.as_ptr().add(tail) as *const __m256i
                );
                let av = _mm256_loadu_si256(
                    a_v.as_ptr().add(tail) as *const __m256i
                );
                let ax = _mm256_loadu_si256(
                    a_xz.as_ptr().add(tail) as *const __m256i
                );
                let bv = _mm256_loadu_si256(
                    b_v.as_ptr().add(tail) as *const __m256i
                );
                let bx = _mm256_loadu_si256(
                    b_xz.as_ptr().add(tail) as *const __m256i
                );

                let c_known = _mm256_xor_si256(cx, all_ones);
                let c_ones = _mm256_and_si256(cv, c_known);
                let c_zeros = _mm256_xor_si256(c_known, c_ones);

                let v_result = _mm256_or_si256(
                    _mm256_and_si256(c_ones, av),
                    _mm256_and_si256(c_zeros, bv),
                );

                let xz_result = _mm256_or_si256(
                    cx,
                    _mm256_or_si256(
                        _mm256_and_si256(c_ones, ax),
                        _mm256_and_si256(c_zeros, bx),
                    ),
                );

                _mm256_storeu_si256(
                    dst_v.as_mut_ptr().add(tail) as *mut __m256i,
                    v_result,
                );
                _mm256_storeu_si256(
                    dst_xz.as_mut_ptr().add(tail) as *mut __m256i,
                    xz_result,
                );
            }
        }
    }
}

// ============================================================================
// Soft fallback (only when user explicitly selects the Soft backend)
// ============================================================================

mod soft {
    fn fs_bit_and(lv: u64, lx: u64, rv: u64, rx: u64) -> (u64, u64) {
        let both_known = !lx & !rx;
        (both_known & (lv & rv), !both_known)
    }

    fn fs_bit_or(lv: u64, lx: u64, rv: u64, rx: u64) -> (u64, u64) {
        let both_known = !lx & !rx;
        (both_known & (lv | rv), !both_known)
    }

    fn fs_bit_xor(lv: u64, lx: u64, rv: u64, rx: u64) -> (u64, u64) {
        let both_known = !lx & !rx;
        (both_known & (lv ^ rv), !both_known)
    }

    fn fs_bit_not(v: u64, x: u64) -> (u64, u64) {
        let known = !x;
        (v ^ known, x)
    }

    fn fs_mux(
        cv: u64,
        cx: u64,
        av: u64,
        ax: u64,
        bv: u64,
        bx: u64,
    ) -> (u64, u64) {
        let c_known = !cx;
        let c_ones = cv & c_known;
        let c_zeros = c_known ^ c_ones;
        let rv = (c_ones & av) | (c_zeros & bv);
        let rx = cx | (c_ones & ax) | (c_zeros & bx);
        (rv, rx)
    }

    pub fn bit_and(
        n: usize,
        dst_v: &mut [u64],
        dst_xz: &mut [u64],
        a_v: &[u64],
        a_xz: &[u64],
        b_v: &[u64],
        b_xz: &[u64],
    ) {
        for i in 0..n {
            let (v, x) = fs_bit_and(a_v[i], a_xz[i], b_v[i], b_xz[i]);
            dst_v[i] = v;
            dst_xz[i] = x;
        }
    }

    pub fn bit_or(
        n: usize,
        dst_v: &mut [u64],
        dst_xz: &mut [u64],
        a_v: &[u64],
        a_xz: &[u64],
        b_v: &[u64],
        b_xz: &[u64],
    ) {
        for i in 0..n {
            let (v, x) = fs_bit_or(a_v[i], a_xz[i], b_v[i], b_xz[i]);
            dst_v[i] = v;
            dst_xz[i] = x;
        }
    }

    pub fn bit_xor(
        n: usize,
        dst_v: &mut [u64],
        dst_xz: &mut [u64],
        a_v: &[u64],
        a_xz: &[u64],
        b_v: &[u64],
        b_xz: &[u64],
    ) {
        for i in 0..n {
            let (v, x) = fs_bit_xor(a_v[i], a_xz[i], b_v[i], b_xz[i]);
            dst_v[i] = v;
            dst_xz[i] = x;
        }
    }

    pub fn bit_not(
        n: usize,
        dst_v: &mut [u64],
        dst_xz: &mut [u64],
        a_v: &[u64],
        a_xz: &[u64],
    ) {
        for i in 0..n {
            let (v, x) = fs_bit_not(a_v[i], a_xz[i]);
            dst_v[i] = v;
            dst_xz[i] = x;
        }
    }

    pub fn mux(
        n: usize,
        dst_v: &mut [u64],
        dst_xz: &mut [u64],
        c_v: &[u64],
        c_xz: &[u64],
        a_v: &[u64],
        a_xz: &[u64],
        b_v: &[u64],
        b_xz: &[u64],
    ) {
        for i in 0..n {
            let (v, x) =
                fs_mux(c_v[i], c_xz[i], a_v[i], a_xz[i], b_v[i], b_xz[i]);
            dst_v[i] = v;
            dst_xz[i] = x;
        }
    }

    pub fn add(
        n: usize,
        dst_v: &mut [u64],
        dst_xz: &mut [u64],
        a_v: &[u64],
        a_xz: &[u64],
        b_v: &[u64],
        b_xz: &[u64],
    ) {
        for i in 0..n {
            if (a_xz[i] | b_xz[i]) != 0 {
                dst_v[i] = 0;
                dst_xz[i] = u64::MAX;
            } else {
                dst_v[i] = a_v[i].wrapping_add(b_v[i]);
                dst_xz[i] = 0;
            }
        }
    }

    pub fn sub(
        n: usize,
        dst_v: &mut [u64],
        dst_xz: &mut [u64],
        a_v: &[u64],
        a_xz: &[u64],
        b_v: &[u64],
        b_xz: &[u64],
    ) {
        for i in 0..n {
            if (a_xz[i] | b_xz[i]) != 0 {
                dst_v[i] = 0;
                dst_xz[i] = u64::MAX;
            } else {
                dst_v[i] = a_v[i].wrapping_sub(b_v[i]);
                dst_xz[i] = 0;
            }
        }
    }

    pub fn mul(
        n: usize,
        dst_v: &mut [u64],
        dst_xz: &mut [u64],
        a_v: &[u64],
        a_xz: &[u64],
        b_v: &[u64],
        b_xz: &[u64],
    ) {
        for i in 0..n {
            if (a_xz[i] | b_xz[i]) != 0 {
                dst_v[i] = 0;
                dst_xz[i] = u64::MAX;
            } else {
                dst_v[i] = a_v[i].wrapping_mul(b_v[i]);
                dst_xz[i] = 0;
            }
        }
    }

    pub fn lshift(
        n: usize,
        dst_v: &mut [u64],
        dst_xz: &mut [u64],
        a_v: &[u64],
        a_xz: &[u64],
        b_v: &[u64],
        b_xz: &[u64],
    ) {
        for i in 0..n {
            if (a_xz[i] | b_xz[i]) != 0 {
                dst_v[i] = 0;
                dst_xz[i] = u64::MAX;
            } else {
                dst_v[i] = a_v[i] << (b_v[i].min(63));
                dst_xz[i] = 0;
            }
        }
    }

    pub fn rshift(
        n: usize,
        dst_v: &mut [u64],
        dst_xz: &mut [u64],
        a_v: &[u64],
        a_xz: &[u64],
        b_v: &[u64],
        b_xz: &[u64],
    ) {
        for i in 0..n {
            if (a_xz[i] | b_xz[i]) != 0 {
                dst_v[i] = 0;
                dst_xz[i] = u64::MAX;
            } else {
                dst_v[i] = a_v[i] >> (b_v[i].min(63));
                dst_xz[i] = 0;
            }
        }
    }

    pub fn neg(
        n: usize,
        dst_v: &mut [u64],
        dst_xz: &mut [u64],
        a_v: &[u64],
        a_xz: &[u64],
    ) {
        for i in 0..n {
            if a_xz[i] != 0 {
                dst_v[i] = 0;
                dst_xz[i] = u64::MAX;
            } else {
                dst_v[i] = u64::MAX - a_v[i] + 1;
                dst_xz[i] = 0;
            }
        }
    }
}

// ============================================================================
// Unified public API
// ============================================================================

macro_rules! dispatch {
    ($backend:expr, $fn_name:ident, $($arg:expr),+ $(,)?) => {
        match $backend.resolve() {
            #[cfg(target_arch = "aarch64")]
            SimdBackend::Neon => unsafe { neon::$fn_name($($arg),+) },
            #[cfg(target_arch = "x86_64")]
            SimdBackend::Avx2 => unsafe { avx2::$fn_name($($arg),+) },
            _ => soft::$fn_name($($arg),+),
        }
    };
}

/// Batch bit_and
pub fn batch_bit_and(
    backend: SimdBackend,
    n: usize,
    dst_v: &mut [u64],
    dst_xz: &mut [u64],
    a_v: &[u64],
    a_xz: &[u64],
    b_v: &[u64],
    b_xz: &[u64],
) {
    dispatch!(backend, bit_and, n, dst_v, dst_xz, a_v, a_xz, b_v, b_xz);
}

/// Batch bit_or
pub fn batch_bit_or(
    backend: SimdBackend,
    n: usize,
    dst_v: &mut [u64],
    dst_xz: &mut [u64],
    a_v: &[u64],
    a_xz: &[u64],
    b_v: &[u64],
    b_xz: &[u64],
) {
    dispatch!(backend, bit_or, n, dst_v, dst_xz, a_v, a_xz, b_v, b_xz);
}

/// Batch bit_xor
pub fn batch_bit_xor(
    backend: SimdBackend,
    n: usize,
    dst_v: &mut [u64],
    dst_xz: &mut [u64],
    a_v: &[u64],
    a_xz: &[u64],
    b_v: &[u64],
    b_xz: &[u64],
) {
    dispatch!(backend, bit_xor, n, dst_v, dst_xz, a_v, a_xz, b_v, b_xz);
}

/// Batch bit_not
pub fn batch_bit_not(
    backend: SimdBackend,
    n: usize,
    dst_v: &mut [u64],
    dst_xz: &mut [u64],
    a_v: &[u64],
    a_xz: &[u64],
) {
    dispatch!(backend, bit_not, n, dst_v, dst_xz, a_v, a_xz);
}

/// Batch MUX
pub fn batch_mux(
    backend: SimdBackend,
    n: usize,
    dst_v: &mut [u64],
    dst_xz: &mut [u64],
    c_v: &[u64],
    c_xz: &[u64],
    a_v: &[u64],
    a_xz: &[u64],
    b_v: &[u64],
    b_xz: &[u64],
) {
    dispatch!(backend, mux, n, dst_v, dst_xz, c_v, c_xz, a_v, a_xz, b_v, b_xz);
}

/// Batch 4-state addition
pub fn batch_add(
    backend: SimdBackend,
    n: usize,
    dst_v: &mut [u64],
    dst_xz: &mut [u64],
    a_v: &[u64],
    a_xz: &[u64],
    b_v: &[u64],
    b_xz: &[u64],
) {
    dispatch!(backend, add, n, dst_v, dst_xz, a_v, a_xz, b_v, b_xz);
}

/// Batch 4-state subtraction
pub fn batch_sub(
    backend: SimdBackend,
    n: usize,
    dst_v: &mut [u64],
    dst_xz: &mut [u64],
    a_v: &[u64],
    a_xz: &[u64],
    b_v: &[u64],
    b_xz: &[u64],
) {
    dispatch!(backend, sub, n, dst_v, dst_xz, a_v, a_xz, b_v, b_xz);
}

/// Batch 4-state multiplication (scalar fallback)
pub fn batch_mul(
    backend: SimdBackend,
    n: usize,
    dst_v: &mut [u64],
    dst_xz: &mut [u64],
    a_v: &[u64],
    a_xz: &[u64],
    b_v: &[u64],
    b_xz: &[u64],
) {
    dispatch!(backend, mul, n, dst_v, dst_xz, a_v, a_xz, b_v, b_xz);
}

/// Batch 4-state left shift
pub fn batch_lshift(
    backend: SimdBackend,
    n: usize,
    dst_v: &mut [u64],
    dst_xz: &mut [u64],
    a_v: &[u64],
    a_xz: &[u64],
    b_v: &[u64],
    b_xz: &[u64],
) {
    dispatch!(backend, lshift, n, dst_v, dst_xz, a_v, a_xz, b_v, b_xz);
}

/// Batch 4-state right shift
pub fn batch_rshift(
    backend: SimdBackend,
    n: usize,
    dst_v: &mut [u64],
    dst_xz: &mut [u64],
    a_v: &[u64],
    a_xz: &[u64],
    b_v: &[u64],
    b_xz: &[u64],
) {
    dispatch!(backend, rshift, n, dst_v, dst_xz, a_v, a_xz, b_v, b_xz);
}

/// Batch 4-state negation
pub fn batch_neg(
    backend: SimdBackend,
    n: usize,
    dst_v: &mut [u64],
    dst_xz: &mut [u64],
    a_v: &[u64],
    a_xz: &[u64],
) {
    dispatch!(backend, neg, n, dst_v, dst_xz, a_v, a_xz);
}
