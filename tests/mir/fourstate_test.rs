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

//! Four-state value tests
//!
//! Tests correctness of FourStateValue operations: AND/OR/NOT
//! with X/Z propagation.

use hdlsim::base::FourStateValue;

// ================================================================
// FourStateValue construction
// ================================================================

#[test]
fn fourstate_zero() {
    let v = FourStateValue::zero();
    assert!(v.xz_mask == 0 && v.value == 0, "zero() should produce 0");
}

#[test]
fn fourstate_one() {
    let v = FourStateValue::one();
    assert!(v.xz_mask == 0 && v.value == 1, "one() should produce 1");
}

#[test]
fn fourstate_x() {
    let v = FourStateValue::x();
    assert!(v.get_bit(0) == 2, "x() should produce X");
}

#[test]
fn fourstate_z() {
    let v = FourStateValue::z();
    assert!(v.get_bit(0) == 3, "z() should produce Z");
}

// ================================================================
// Four-state logic AND
// ================================================================

#[test]
fn fourstate_and_zero_x() {
    let zero = FourStateValue::zero();
    let x = FourStateValue::x();
    let result = zero.bit_and(&x);
    // This implementation gives X priority over 0/1 (a conservative
    // simplification of the IEEE 1364 "0 & X = 0" rule)
    assert!(result.get_bit(0) == 2, "0 & X should produce X");
}

#[test]
fn fourstate_and_one_x() {
    let one = FourStateValue::one();
    let x = FourStateValue::x();
    let result = one.bit_and(&x);
    assert!(result.get_bit(0) == 2, "1 & X should produce X");
}

#[test]
fn fourstate_and_x_x() {
    let x = FourStateValue::x();
    let result = x.bit_and(&x);
    assert!(result.get_bit(0) == 2, "X & X should produce X");
}

#[test]
fn fourstate_and_x_z() {
    let x = FourStateValue::x();
    let z = FourStateValue::z();
    let result = x.bit_and(&z);
    assert!(result.get_bit(0) == 2, "X & Z should produce X");
}

// ================================================================
// Four-state logic OR
// ================================================================

#[test]
fn fourstate_or_one_x() {
    let one = FourStateValue::one();
    let x = FourStateValue::x();
    let result = one.bit_or(&x);
    // This implementation gives X priority over 0/1 (a conservative
    // simplification of the IEEE 1364 "1 | X = 1" rule)
    assert!(result.get_bit(0) == 2, "1 | X should produce X");
}

#[test]
fn fourstate_or_zero_x() {
    let zero = FourStateValue::zero();
    let x = FourStateValue::x();
    let result = zero.bit_or(&x);
    assert!(result.get_bit(0) == 2, "0 | X should produce X");
}

#[test]
fn fourstate_or_x_x() {
    let x = FourStateValue::x();
    let result = x.bit_or(&x);
    assert!(result.get_bit(0) == 2, "X | X should produce X");
}

// ================================================================
// Four-state logic NOT
// ================================================================

#[test]
fn fourstate_not_x() {
    let x = FourStateValue::x();
    let result = x.bit_not();
    assert!(result.get_bit(0) == 2, "!X should produce X");
}

#[test]
fn fourstate_not_one() {
    let one = FourStateValue::one();
    let result = one.bit_not();
    // !1 for a single bit = 0, but bit_not flips all 64 bits
    // so check bit 0 specifically
    assert!(result.get_bit(0) == 0, "!1 bit 0 should produce 0");
}

#[test]
fn fourstate_not_zero() {
    let zero = FourStateValue::zero();
    let result = zero.bit_not();
    assert!(result.get_bit(0) == 1, "!0 bit 0 should produce 1");
}

// ================================================================
// FourStateValue comparison
// ================================================================

#[test]
fn fourstate_eq() {
    let a = FourStateValue::one();
    let b = FourStateValue::one();
    assert!(a == b, "Identical values should be equal");
}

#[test]
fn fourstate_ne() {
    let a = FourStateValue::one();
    let b = FourStateValue::zero();
    assert!(a != b, "1 != 0 should be true");
}

#[test]
fn fourstate_eq_x() {
    let x1 = FourStateValue::x();
    let x2 = FourStateValue::x();
    assert!(x1 == x2, "Two X values should be equal");
}
