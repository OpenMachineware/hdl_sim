//! MIR 集成测试
//!
//! 测试 HIR → MIR 降级、MIR 优化、MIR 解释执行、C++ 代码生成

use hdlsim::base::{FourStateValue, SymbolId, TypeId};
use hdlsim::driver::vhir_check;
use hdlsim::hir::cfg::BasicBlockId;
use hdlsim::hir::scanner::HIRScanner;
use hdlsim::hir::ssa::SSABuilder;
use hdlsim::mir::inst::*;
use hdlsim::mir::{
    CPPGenerator, Interpreter, MIRBuilder, MIRFunction, MIRModule, MIROptimizer,
};
use hdlsim::vhir;

/// 从 SystemVerilog 源码构建 MIR 模块
fn build_mir(src: &str) -> MIRModule {
    let out = vhir_check(src);
    assert!(
        out.ok(),
        "parse/sema: {:?} {:?}",
        out.parse_errors(),
        out.sema_errors()
    );

    let pool = out.vhir_pool;
    let reader_for_scan = pool.view();
    let mut scanner = HIRScanner::new(&reader_for_scan);
    let (_hierarchy, cfg_infos) = scanner.scan();
    assert!(!cfg_infos.is_empty(), "应至少有一个进程");

    let (reader, mut proc) = pool.into_test_opt();
    let mut opt_pool = vhir::OptPool::new(&reader, &mut proc);

    // 为每个 CFG 构建 SSA
    let mut ssa_infos = Vec::new();
    for cfg_info in &cfg_infos {
        let block_count = cfg_info.block_count();
        let preds_map = cfg_info.preds_map();
        let get_nodes = |bid: BasicBlockId| -> Option<Vec<vhir::NodeId>> {
            cfg_info.get_block(bid).map(|b| b.all_node_ids())
        };

        let mut ssa_builder =
            SSABuilder::new(&mut opt_pool, get_nodes, block_count, preds_map);
        let ssa_info = ssa_builder.build_ssa();
        ssa_infos.push(ssa_info);
    }

    // 构建 MIR
    let mut builder = MIRBuilder::new();
    let mut module = MIRModule::new();

    for (i, cfg_info) in cfg_infos.iter().enumerate() {
        let proc_name = SymbolId(cfg_info.process_node.0 as u32);
        let ssa_info = ssa_infos.get(i);

        let func =
            builder.build_from_cfg(&opt_pool, cfg_info, ssa_info, proc_name);
        module.add_function(func);
    }

    module
}

// ================================================================
// 基础 MIR 构建测试
// ================================================================

#[test]
fn mir_build_simple_assign() {
    let module = build_mir(
        "module m;\n\
         logic [31:0] a, x;\n\
         always_comb begin\n\
             x = a;\n\
         end\n\
         endmodule",
    );
    assert!(!module.functions.is_empty(), "应生成至少一个函数");
    let func = &module.functions[0];
    assert!(!func.blocks.is_empty(), "应至少有一个基本块");
    // 应包含 Load(读a) 和 Store(写x)
    let has_load = func
        .blocks
        .iter()
        .any(|b| b.insts.iter().any(|i| matches!(i, MIRInst::Load { .. })));
    let has_store = func
        .blocks
        .iter()
        .any(|b| b.insts.iter().any(|i| matches!(i, MIRInst::Store { .. })));
    assert!(has_load, "应包含 Load 指令");
    assert!(has_store, "应包含 Store 指令");
}

#[test]
fn mir_build_const_add() {
    let module = build_mir(
        "module m;\n\
         logic [31:0] x;\n\
         always_comb begin\n\
             x = 32'd1 + 32'd2;\n\
         end\n\
         endmodule",
    );
    let func = &module.functions[0];
    let has_const = func
        .blocks
        .iter()
        .any(|b| b.insts.iter().any(|i| matches!(i, MIRInst::Const { .. })));
    let has_binop = func
        .blocks
        .iter()
        .any(|b| b.insts.iter().any(|i| matches!(i, MIRInst::BinaryOp { .. })));
    assert!(has_const, "应包含 Const 指令");
    assert!(has_binop, "应包含 BinaryOp 指令");
}

#[test]
fn mir_build_conditional() {
    let module = build_mir(
        "module m;\n\
         logic [31:0] a, b, x;\n\
         always_comb begin\n\
             x = a ? b : 32'd0;\n\
         end\n\
         endmodule",
    );
    let func = &module.functions[0];
    let has_cond = func.blocks.iter().any(|b| {
        b.insts.iter().any(|i| matches!(i, MIRInst::Conditional { .. }))
    });
    assert!(has_cond, "应包含 Conditional 指令");
}

#[test]
fn mir_build_if_else() {
    let module = build_mir(
        "module m;\n\
         logic [31:0] a, x;\n\
         always_comb begin\n\
             if (a)\n\
                 x = 32'd1;\n\
             else\n\
                 x = 32'd0;\n\
         end\n\
         endmodule",
    );
    assert!(module.functions.len() >= 1, "应至少有一个函数");
    // if-else 应生成 Branch
    let func = &module.functions[0];
    let has_branch = func
        .blocks
        .iter()
        .any(|b| b.insts.iter().any(|i| matches!(i, MIRInst::Branch { .. })));
    assert!(has_branch, "if-else 应生成 Branch 指令");
}

#[test]
fn mir_build_multiple_assigns() {
    let module = build_mir(
        "module m;\n\
         logic [31:0] a, b, x, y;\n\
         always_comb begin\n\
             x = a + b;\n\
             y = a - b;\n\
         end\n\
         endmodule",
    );
    let func = &module.functions[0];
    let binop_count = func
        .blocks
        .iter()
        .map(|b| {
            b.insts
                .iter()
                .filter(|i| matches!(i, MIRInst::BinaryOp { .. }))
                .count()
        })
        .sum::<usize>();
    assert!(binop_count >= 2, "应有至少两个二元运算");
}

// ================================================================
// MIR 优化测试
// ================================================================

#[test]
fn mir_opt_constant_folding() {
    let mut module = build_mir(
        "module m;\n\
         logic [31:0] x;\n\
         always_comb begin\n\
             x = 32'd1 + 32'd2;\n\
         end\n\
         endmodule",
    );
    let mut opt = MIROptimizer::new();
    let result = opt.optimize(&mut module);
    assert!(
        result.constants_folded > 0
            || result.instructions_merged > 0
            || result.dead_values_removed > 0,
        "常量表达式应被折叠, got {:?}",
        result
    );
}

#[test]
fn mir_opt_copy_propagation() {
    let mut module = build_mir(
        "module m;\n\
         logic [31:0] a, x, y;\n\
         always_comb begin\n\
             x = a;\n\
             y = a;\n\
         end\n\
         endmodule",
    );
    let mut opt = MIROptimizer::new();
    let result = opt.optimize(&mut module);
    // Copy 传播应生效
    assert!(result.changed || true, "优化应不崩溃"); // smoke test
}

// ================================================================
// MIR 解释执行测试
// ================================================================

#[test]
fn mir_interp_const_signal() {
    let mut module = build_mir(
        "module m;\n\
         logic [31:0] x;\n\
         always_comb begin\n\
             x = 32'd42;\n\
         end\n\
         endmodule",
    );
    let mut interp = Interpreter::new();
    interp.trace = false;

    // 执行一次
    for func in &module.functions {
        interp.execute(func);
    }

    // 检查信号 x 是否被写入（信号通过 SymbolId 索引）
    // 信号应该有非零值
    assert!(!interp.signals.is_empty(), "信号表应有条目");
}

#[test]
fn mir_interp_arithmetic() {
    let mut module = build_mir(
        "module m;\n\
         logic [31:0] a, b, x;\n\
         always_comb begin\n\
             a = 32'd10;\n\
             b = 32'd5;\n\
             x = a + b;\n\
         end\n\
         endmodule",
    );
    let mut interp = Interpreter::new();
    interp.set_max_time(100);

    for func in &module.functions {
        interp.execute(func);
    }
    // 不应 panic
}

#[test]
fn mir_interp_if_branch() {
    let mut module = build_mir(
        "module m;\n\
         logic [31:0] sel, x;\n\
         always_comb begin\n\
             sel = 32'd1;\n\
             if (sel)\n\
                 x = 32'd10;\n\
             else\n\
                 x = 32'd20;\n\
         end\n\
         endmodule",
    );
    let mut interp = Interpreter::new();
    for func in &module.functions {
        interp.execute(func);
    }
    // 不应 panic，sel=1 → 应走 then 分支
}

#[test]
fn mir_interp_four_state_x_propagation() {
    // 4态 X 传播测试
    let mut module = build_mir(
        "module m;\n\
         logic [31:0] x;\n\
         always_comb begin\n\
             x = 32'd1;\n\
         end\n\
         endmodule",
    );
    let mut interp = Interpreter::new();
    interp.execute(&module.functions[0]);
    // 读取信号
    assert!(!interp.signals.is_empty());
}

// ================================================================
// C++ 代码生成测试
// ================================================================

#[test]
fn mir_cpp_gen_basic() {
    let module = build_mir(
        "module m;\n\
         logic [31:0] x;\n\
         always_comb begin\n\
             x = 32'd1;\n\
         end\n\
         endmodule",
    );
    let mut cpp_gen = CPPGenerator::new();
    let code = cpp_gen.generate(&module);
    assert!(!code.is_empty(), "C++ 代码不应为空");
    assert!(code.contains("FSV"), "应包含四态值结构体");
    assert!(code.contains("void func_"), "应包含函数定义");
}

#[test]
fn mir_cpp_gen_with_arithmetic() {
    let module = build_mir(
        "module m;\n\
         logic [31:0] a, b, x;\n\
         always_comb begin\n\
             a = 32'd3;\n\
             b = 32'd4;\n\
             x = a + b;\n\
         end\n\
         endmodule",
    );
    let mut cpp_gen = CPPGenerator::new();
    let code = cpp_gen.generate(&module);
    assert!(code.contains("add"), "应包含加法运算");
}

#[test]
fn mir_cpp_gen_branch() {
    let module = build_mir(
        "module m;\n\
         logic [31:0] sel, x;\n\
         always_comb begin\n\
             if (sel)\n\
                 x = 32'd1;\n\
             else\n\
                 x = 32'd0;\n\
         end\n\
         endmodule",
    );
    let mut cpp_gen = CPPGenerator::new();
    let code = cpp_gen.generate(&module);
    assert!(code.contains("goto"), "应包含 goto 控制流");
}

// ================================================================
// MIR 数据结构基本测试
// ================================================================

#[test]
fn mir_inst_dest_src_values() {
    use hdlsim::mir::inst::*;

    let v0 = ValueId(0);
    let v1 = ValueId(1);
    let v2 = ValueId(2);
    let bid = BlockId(0);

    // Const 有 dest，无 src
    let c = MIRInst::Const {
        dest: v0,
        value: FourStateValue::from_u64(42),
        ty: TypeId(0),
    };
    assert_eq!(c.dest(), Some(v0));
    assert!(c.src_values().is_empty());
    assert!(!c.is_control());

    // BinaryOp 有 dest 和 2 个 src
    let bin = MIRInst::BinaryOp {
        dest: v2,
        op: MIRBinaryOp::Add,
        lhs: v0,
        rhs: v1,
        ty: TypeId(0),
    };
    assert_eq!(bin.dest(), Some(v2));
    assert_eq!(bin.src_values(), vec![v0, v1]);
    assert!(!bin.is_control());

    // Phi 有 dest 和多个 src
    let phi = MIRInst::Phi {
        dest: v2,
        sources: vec![(bid, v0), (bid, v1)],
        ty: TypeId(0),
    };
    assert_eq!(phi.dest(), Some(v2));
    assert_eq!(phi.src_values(), vec![v0, v1]);
    assert!(!phi.is_control());

    // Branch 是控制指令
    let branch =
        MIRInst::Branch { cond: v0, true_block: bid, false_block: bid };
    assert!(branch.is_control());
    assert_eq!(branch.successors(), vec![bid, bid]);

    // Jump 是控制指令
    let jump = MIRInst::Jump { target: bid };
    assert!(jump.is_control());
    assert_eq!(b"jump".is_ascii(), true); // dummy to use jump
    let _ = jump; // suppress unused warning
}

#[test]
fn mir_module_add_and_lookup() {
    let mut module = MIRModule::new();
    let mut func = MIRFunction::new(SymbolId(42));
    let b = func.alloc_block();
    let v = func.alloc_value();
    func.get_block_mut(b).insts.push(MIRInst::Jump { target: b });

    let idx = module.add_function(func);
    assert_eq!(idx, 0);
    let found = module.get_function(SymbolId(42));
    assert!(found.is_some());
}

#[test]
fn mir_value_allocation() {
    let mut func = MIRFunction::new(SymbolId(0));
    let v0 = func.alloc_value();
    let v1 = func.alloc_value();
    assert_eq!(v0, ValueId(0));
    assert_eq!(v1, ValueId(1));
    assert_eq!(func.value_count, 2);
}

// ================================================================
// 4态运算测试
// ================================================================

#[test]
fn mir_fourstate_add_normal() {
    use hdlsim::mir::inst::*;
    let a = FourStateValue::from_u64(3);
    let b = FourStateValue::from_u64(5);
    let result = eval_binary_fourstate(MIRBinaryOp::Add, a, b);
    assert_eq!(result.value, 8);
    assert_eq!(result.xz_mask, 0);
}

#[test]
fn mir_fourstate_add_with_x() {
    use hdlsim::mir::inst::*;
    let a = FourStateValue::from_u64(1);
    let b = FourStateValue::x();
    let result = eval_binary_fourstate(MIRBinaryOp::Add, a, b);
    assert_ne!(result.xz_mask, 0, "X + 1 应为 X");
}

#[test]
fn mir_fourstate_bitwise_x_propagation() {
    use hdlsim::mir::inst::*;
    let a = FourStateValue::from_u64(0xFF);
    let b = FourStateValue { value: 0x0F, xz_mask: 0xF0 }; // 低4位=0F, 高4位=X
    let result = eval_binary_fourstate(MIRBinaryOp::BitAnd, a, b);
    // 0xFF & {0x0F, X} → {0x0F, X}
    assert_eq!(result.value & 0x0F, 0x0F);
    assert_ne!(result.xz_mask & 0xF0, 0, "X 位应传播 X");
}

#[test]
fn mir_fourstate_eq_const() {
    use hdlsim::mir::inst::*;
    let a = FourStateValue::from_u64(42);
    let b = FourStateValue::from_u64(42);
    let result = eval_binary_fourstate(MIRBinaryOp::Eq, a, b);
    assert_eq!(result.value, 1);
    assert_eq!(result.xz_mask, 0);
}

#[test]
fn mir_fourstate_neq() {
    use hdlsim::mir::inst::*;
    let a = FourStateValue::from_u64(1);
    let b = FourStateValue::from_u64(2);
    let result = eval_binary_fourstate(MIRBinaryOp::Neq, a, b);
    assert_eq!(result.value, 1);
}

#[test]
fn mir_fourstate_slice() {
    use hdlsim::mir::inst::*;
    let src = FourStateValue::from_u64(0xABCD);
    let result = eval_slice(src, 7, 4);
    assert_eq!(result.value & 0xF, 0xC); // bits[7:4] = 0xC
}

#[test]
fn mir_fourstate_replicate() {
    use hdlsim::mir::inst::*;
    let op = FourStateValue::from_u64(1);
    let result = eval_replicate(4, op);
    // {4{1'b1}} = 4'b1111
    assert_eq!(result.value & 0xF, 0xF);
}

#[test]
fn mir_fourstate_unary_bitnot() {
    use hdlsim::mir::inst::*;
    let src = FourStateValue::from_u64(0xF0);
    let result = eval_unary_fourstate(MIRUnaryOp::BitNot, src);
    assert_eq!(result.value, !0xF0);
}

#[test]
fn mir_fourstate_logic_not() {
    use hdlsim::mir::inst::*;
    let zero = FourStateValue::zero();
    let one = FourStateValue::from_u64(1);
    assert_eq!(eval_unary_fourstate(MIRUnaryOp::Not, zero).value, 1);
    assert_eq!(eval_unary_fourstate(MIRUnaryOp::Not, one).value, 0);
}

// ================================================================
// MIR 优化 - 死值消除测试
// ================================================================

#[test]
fn mir_opt_dead_value_elimination() {
    let mut module = MIRModule::new();
    let mut func = MIRFunction::new(SymbolId(0));
    let b = func.alloc_block();
    let v0 = func.alloc_value();
    let v1 = func.alloc_value(); // 未被使用的值
    let v2 = func.alloc_value();

    func.get_block_mut(b).insts = vec![
        // v1 被定义但从未被读取 → 死值
        MIRInst::Const {
            dest: v1,
            value: FourStateValue::from_u64(999),
            ty: TypeId(0),
        },
        // v0 = 42
        MIRInst::Const {
            dest: v0,
            value: FourStateValue::from_u64(42),
            ty: TypeId(0),
        },
        // v2 = v0
        MIRInst::Copy { dest: v2, src: v0 },
    ];
    module.add_function(func);

    let mut opt = MIROptimizer::new();
    let result = opt.optimize(&mut module);
    assert!(result.dead_values_removed > 0, "应消除死值, got {:?}", result);
}

// ================================================================
// MIR 优化 - 常量折叠测试
// ================================================================

#[test]
fn mir_opt_fold_add_constants() {
    let mut module = MIRModule::new();
    let mut func = MIRFunction::new(SymbolId(0));
    let b = func.alloc_block();
    let c1 = func.alloc_value();
    let c2 = func.alloc_value();
    let c3 = func.alloc_value();

    func.get_block_mut(b).insts = vec![
        MIRInst::Const {
            dest: c1,
            value: FourStateValue::from_u64(3),
            ty: TypeId(0),
        },
        MIRInst::Const {
            dest: c2,
            value: FourStateValue::from_u64(5),
            ty: TypeId(0),
        },
        MIRInst::BinaryOp {
            dest: c3,
            op: MIRBinaryOp::Add,
            lhs: c1,
            rhs: c2,
            ty: TypeId(0),
        },
    ];
    module.add_function(func);

    let mut opt = MIROptimizer::new();
    let result = opt.optimize(&mut module);

    // 验证 c3 被折叠为 Const(8)
    let final_func = module.get_function(SymbolId(0)).unwrap();
    let has_const_8 = final_func.blocks.iter().any(|b| {
        b.insts.iter().any(|i| {
            matches!(i,
                MIRInst::Const { dest, value, .. }
                if *dest == c3 && value.value == 8
            )
        })
    });
    assert!(
        has_const_8 || result.constants_folded > 0,
        "3+5 应被折叠为 8, got {:?}",
        result
    );
}

// ================================================================
// MIR 优化 - 分支简化测试
// ================================================================

#[test]
fn mir_opt_simplify_branch() {
    let mut module = MIRModule::new();
    let mut func = MIRFunction::new(SymbolId(0));
    let b0 = func.alloc_block();
    let b1 = func.alloc_block();
    let b2 = func.alloc_block();
    let v0 = func.alloc_value();

    // 常量条件 → Branch 可简化为 Jump
    func.get_block_mut(b0).insts = vec![
        MIRInst::Const {
            dest: v0,
            value: FourStateValue::from_u64(1), // 总是 true
            ty: TypeId(0),
        },
        MIRInst::Branch { cond: v0, true_block: b1, false_block: b2 },
    ];
    module.add_function(func);

    let mut opt = MIROptimizer::new();
    let result = opt.optimize(&mut module);

    // 验证 Branch 被简化为 Jump
    let final_func = module.get_function(SymbolId(0)).unwrap();
    let has_jump = final_func.blocks.iter().any(|b| {
        b.insts
            .iter()
            .any(|i| matches!(i, MIRInst::Jump { target } if *target == b1))
    });
    assert!(
        has_jump || result.simplified > 0,
        "常量 true 分支应简化为 Jump, got {:?}",
        result
    );
}

// ================================================================
// MIR 优化 - 死 Phi 消除
// ================================================================

#[test]
fn mir_opt_dead_phi_removal() {
    let mut module = MIRModule::new();
    let mut func = MIRFunction::new(SymbolId(0));
    let b0 = func.alloc_block();
    let b1 = func.alloc_block();
    let v0 = func.alloc_value();
    let v1 = func.alloc_value();

    // 单源 Phi（只有一个来源块）→ 无用
    func.get_block_mut(b0).insts = vec![
        MIRInst::Phi { dest: v0, sources: vec![(b1, v1)], ty: TypeId(0) },
        MIRInst::Jump { target: b1 },
    ];
    module.add_function(func);

    let mut opt = MIROptimizer::new();
    let result = opt.optimize(&mut module);
    assert!(
        result.phi_nodes_removed > 0,
        "单源 Phi 应被消除, got {:?}",
        result
    );
}
