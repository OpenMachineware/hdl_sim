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

//! MIR instruction data structure tests
//!
//! Tests construction and operations of MIRInst, MIRBlock,
//! MIRFunction, and MIRModule.

use hdlsim::base::SymbolId;
use hdlsim::mir::inst::*;

// ================================================================
// MIRFunction
// ================================================================

#[test]
fn inst_func_new_block() {
    let name = SymbolId(0);
    let mut func = MIRFunction::new(name);
    let bid = func.alloc_block();
    assert_eq!(func.blocks.len(), 1);
    assert_eq!(func.blocks[0].id, bid);
}

#[test]
fn inst_func_alloc_value() {
    let name = SymbolId(0);
    let mut func = MIRFunction::new(name);
    let vid1 = func.alloc_value();
    let vid2 = func.alloc_value();
    assert!(vid1 != vid2);
}

#[test]
fn inst_func_multiple_blocks() {
    let name = SymbolId(0);
    let mut func = MIRFunction::new(name);
    let b0 = func.alloc_block();
    let b1 = func.alloc_block();
    let b2 = func.alloc_block();
    assert_eq!(func.blocks.len(), 3);
    assert!(b0 != b1 && b1 != b2 && b0 != b2);
}

#[test]
fn inst_func_get_block() {
    let name = SymbolId(0);
    let mut func = MIRFunction::new(name);
    let b0 = func.alloc_block();
    let b1 = func.alloc_block();

    let block0 = func.get_block(b0);
    assert_eq!(block0.id, b0);

    let block1 = func.get_block(b1);
    assert_eq!(block1.id, b1);
}

#[test]
fn inst_func_get_block_mut() {
    let name = SymbolId(0);
    let mut func = MIRFunction::new(name);
    let b0 = func.alloc_block();
    let vid = func.alloc_value();

    // push some instructions
    let block = func.get_block_mut(b0);
    block.insts.push(MIRInst::Const {
        dest: vid,
        value: hdlsim::base::FourStateValue::zero(),
        ty: hdlsim::base::TypeId::INVALID,
    });

    assert_eq!(block.insts.len(), 1);
}

// ================================================================
// MIRBlock
// ================================================================

#[test]
fn inst_block_has_terminator() {
    let name = SymbolId(0);
    let mut func = MIRFunction::new(name);
    let bid = func.alloc_block();

    // No terminator
    let block = func.get_block(bid);
    assert!(block.terminator().is_none());

    // push Jump (terminator)
    let target = func.alloc_block();
    let block = func.get_block_mut(bid);
    block.insts.push(MIRInst::Jump { target });

    assert!(block.terminator().is_some());
}

#[test]
fn inst_block_predecessors() {
    let name = SymbolId(0);
    let mut func = MIRFunction::new(name);
    let bid_a = func.alloc_block();
    let bid_b = func.alloc_block();

    // Manually add predecessor
    let block_b = func.get_block_mut(bid_b);
    block_b.preds.push(bid_a);

    let block_b = func.get_block(bid_b);
    assert!(block_b.preds.contains(&bid_a));
}

#[test]
fn inst_block_push_pop() {
    let name = SymbolId(0);
    let mut func = MIRFunction::new(name);
    let bid = func.alloc_block();

    let vid1 = func.alloc_value();
    let vid2 = func.alloc_value();

    let inst = MIRInst::BinaryOp {
        dest: vid1,
        op: MIRBinaryOp::Add,
        lhs: vid1,
        rhs: vid2,
        ty: hdlsim::base::TypeId::INVALID,
    };

    {
        let block = func.get_block_mut(bid);
        block.insts.push(inst);
        assert_eq!(block.insts.len(), 1);
    }

    {
        let block = func.get_block_mut(bid);
        let popped = block.insts.pop();
        assert!(popped.is_some());
        assert!(block.insts.is_empty());
    }
}

// ================================================================
// MIRInst
// ================================================================

#[test]
fn inst_dest_const() {
    let name = SymbolId(0);
    let mut func = MIRFunction::new(name);
    let vid = func.alloc_value();
    let inst = MIRInst::Const {
        dest: vid,
        value: hdlsim::base::FourStateValue::zero(),
        ty: hdlsim::base::TypeId::INVALID,
    };
    assert_eq!(inst.dest(), Some(vid));
}

#[test]
fn inst_dest_binaryop() {
    let name = SymbolId(0);
    let mut func = MIRFunction::new(name);
    let dest = func.alloc_value();
    let lhs = func.alloc_value();
    let rhs = func.alloc_value();
    let inst = MIRInst::BinaryOp {
        dest,
        op: MIRBinaryOp::Add,
        lhs,
        rhs,
        ty: hdlsim::base::TypeId::INVALID,
    };
    assert_eq!(inst.dest(), Some(dest));
}

#[test]
fn inst_dest_jump() {
    let name = SymbolId(0);
    let mut func = MIRFunction::new(name);
    let target = func.alloc_block();
    let inst = MIRInst::Jump { target };
    assert_eq!(inst.dest(), None);
    assert!(inst.is_control());
}

#[test]
fn inst_dest_return() {
    let inst = MIRInst::Return;
    assert_eq!(inst.dest(), None);
    assert!(inst.is_control());
}

#[test]
fn inst_dest_branch() {
    let name = SymbolId(0);
    let mut func = MIRFunction::new(name);
    let cond = func.alloc_value();
    let t = func.alloc_block();
    let f = func.alloc_block();
    let inst = MIRInst::Branch { cond, true_block: t, false_block: f };
    assert_eq!(inst.dest(), None);
    assert!(inst.is_control());
}

#[test]
fn inst_src_values_const() {
    let name = SymbolId(0);
    let mut func = MIRFunction::new(name);
    let vid = func.alloc_value();
    let inst = MIRInst::Const {
        dest: vid,
        value: hdlsim::base::FourStateValue::from_u64(42),
        ty: hdlsim::base::TypeId::INVALID,
    };
    let srcs = inst.src_values();
    assert!(srcs.is_empty(), "Const's src_values should be empty");
}

#[test]
fn inst_src_values_binaryop() {
    let name = SymbolId(0);
    let mut func = MIRFunction::new(name);
    let dest = func.alloc_value();
    let lhs = func.alloc_value();
    let rhs = func.alloc_value();
    let inst = MIRInst::BinaryOp {
        dest,
        op: MIRBinaryOp::Add,
        lhs,
        rhs,
        ty: hdlsim::base::TypeId::INVALID,
    };
    let srcs = inst.src_values();
    assert_eq!(srcs.len(), 2);
    assert!(srcs.contains(&lhs));
    assert!(srcs.contains(&rhs));
}

#[test]
fn inst_src_values_unaryop() {
    let name = SymbolId(0);
    let mut func = MIRFunction::new(name);
    let dest = func.alloc_value();
    let src = func.alloc_value();
    let inst = MIRInst::UnaryOp {
        dest,
        op: MIRUnaryOp::BitNot,
        src,
        ty: hdlsim::base::TypeId::INVALID,
    };
    let srcs = inst.src_values();
    assert_eq!(srcs.len(), 1);
    assert_eq!(srcs[0], src);
}

#[test]
fn inst_src_values_conditional() {
    let name = SymbolId(0);
    let mut func = MIRFunction::new(name);
    let dest = func.alloc_value();
    let cond = func.alloc_value();
    let t = func.alloc_value();
    let f = func.alloc_value();
    let inst = MIRInst::Conditional {
        dest,
        cond,
        true_val: t,
        false_val: f,
        ty: hdlsim::base::TypeId::INVALID,
    };
    let srcs = inst.src_values();
    assert_eq!(srcs.len(), 3);
}

#[test]
fn inst_successors_branch() {
    let name = SymbolId(0);
    let mut func = MIRFunction::new(name);
    let cond = func.alloc_value();
    let t = func.alloc_block();
    let f = func.alloc_block();
    let inst = MIRInst::Branch { cond, true_block: t, false_block: f };
    let succs = inst.successors();
    assert_eq!(succs.len(), 2);
    assert!(succs.contains(&t));
    assert!(succs.contains(&f));
}

#[test]
fn inst_successors_jump() {
    let name = SymbolId(0);
    let mut func = MIRFunction::new(name);
    let target = func.alloc_block();
    let inst = MIRInst::Jump { target };
    let succs = inst.successors();
    assert_eq!(succs.len(), 1);
    assert_eq!(succs[0], target);
}

#[test]
fn inst_successors_return() {
    let inst = MIRInst::Return;
    let succs = inst.successors();
    assert!(succs.is_empty(), "Return has no successors");
}

// ================================================================
// MIRModule
// ================================================================

#[test]
fn inst_module_add_func() {
    let mut module = MIRModule::new();
    let name = SymbolId(0);
    let mut func = MIRFunction::new(name);
    let _bid = func.alloc_block();
    module.add_function(func);
    assert_eq!(module.functions.len(), 1);
    assert_eq!(module.functions[0].blocks.len(), 1);
}

#[test]
fn inst_module_get_func() {
    let mut module = MIRModule::new();
    let sym = SymbolId(42);
    let func = MIRFunction::new(sym);
    module.add_function(func);

    let found = module.get_function(sym);
    assert!(found.is_some());
    assert_eq!(found.unwrap().name, sym);
}

#[test]
fn inst_module_get_func_not_found() {
    let module = MIRModule::new();
    let found = module.get_function(SymbolId(999));
    assert!(found.is_none());
}

// ================================================================
// FourStateValue
// ================================================================

#[test]
fn inst_fourstate_zero() {
    let v = hdlsim::base::FourStateValue::zero();
    assert_eq!(v.value, 0);
    assert_eq!(v.xz_mask, 0);
}

#[test]
fn inst_fourstate_from_u64() {
    let v = hdlsim::base::FourStateValue::from_u64(42);
    assert_eq!(v.value, 42);
    assert_eq!(v.xz_mask, 0);
}
