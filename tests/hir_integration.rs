//! HIR 集成测试 — CFG + SSA + 优化

use hdlsim::driver::vhir_check;
use hdlsim::hir;
use hdlsim::hir::cfg::BasicBlockId;
use hdlsim::hir::opt::{
    ConstProp, CopyProp, DCEPass, Pass, PassContext, SimplifyPass,
};
use hdlsim::hir::{CFGBuilder, HIRScanner, SSABuilder};
use hdlsim::vhir::{IRKind, IRPool};

// ============================================================================
// CFG 测试
// ============================================================================

#[test]
fn cfg_simple_assign() {
    let out = vhir_check(
        "module m;\nlogic a;\nalways_comb begin a = 1; end\nendmodule",
    );
    assert!(out.ok(), "parse/sema 应通过: {:?}", out.parse_errors());

    let process = out.find(|k| matches!(k, IRKind::Process { .. }));
    assert!(process.is_some(), "应该有一个 Process 节点");

    let mut builder = CFGBuilder::new(&out.vhir_pool);
    let (entry, blocks) = builder.build_for_process(process.unwrap());
    assert!(!blocks.is_empty(), "至少有一个基本块");
    assert_eq!(entry, BasicBlockId(0));
}

#[test]
fn cfg_if_else() {
    let out = vhir_check(
        "module m;\nlogic a,b;\nalways_comb begin if (a) b = 1; else b = 2; end\nendmodule",
    );
    assert!(out.ok(), "parse/sema 应通过: {:?}", out.sema_errors());

    let process = out.find(|k| matches!(k, IRKind::Process { .. })).unwrap();
    let mut builder = CFGBuilder::new(&out.vhir_pool);
    let (_entry, blocks) = builder.build_for_process(process);
    assert!(blocks.len() >= 3, "if-else 至少 3 个基本块");

    let has_branch = blocks
        .iter()
        .any(|b| matches!(&b.terminator, Some(hir::Terminator::Branch { .. })));
    assert!(has_branch, "应有条件分支终止符");
}

#[test]
fn cfg_while_loop() {
    let out = vhir_check(
        "module m;\nlogic a, cond;\nalways_comb begin while (cond) a = a + 1; end\nendmodule",
    );
    assert!(out.ok(), "parse/sema 应通过: {:?}", out.sema_errors());

    let process = out.find(|k| matches!(k, IRKind::Process { .. })).unwrap();
    let mut builder = CFGBuilder::new(&out.vhir_pool);
    let (_entry, blocks) = builder.build_for_process(process);
    assert!(blocks.len() >= 3, "while 至少 3 个基本块, got {}", blocks.len());
    // Loop 节点是控制结构，不一定在块节点列表中
}

#[test]
fn cfg_for_loop() {
    let out = vhir_check(
        "module m;\nlogic [31:0] a, i;\nalways_comb begin for (i = 0; i < 10; i = i + 1) a = a + i; end\nendmodule",
    );
    assert!(out.ok(), "parse/sema 应通过: {:?}", out.sema_errors());

    let process = out.find(|k| matches!(k, IRKind::Process { .. })).unwrap();
    let mut builder = CFGBuilder::new(&out.vhir_pool);
    let (_entry, blocks) = builder.build_for_process(process);
    assert!(blocks.len() >= 4, "for 至少 4 个基本块");
}

#[test]
fn cfg_forever_loop() {
    let out = vhir_check(
        "module m;\nlogic a, b, clk;\n\
         always_ff @(posedge clk) begin forever a <= b; end\n\
         endmodule",
    );
    assert!(out.ok(), "parse/sema 应通过: {:?}", out.sema_errors());

    let process = out.find(|k| matches!(k, IRKind::Process { .. })).unwrap();
    let mut builder = CFGBuilder::new(&out.vhir_pool);
    let (_entry, blocks) = builder.build_for_process(process);
    assert!(!blocks.is_empty(), "forever 循环应成功构建 CFG");
}

#[test]
fn cfg_repeat_loop() {
    let out = vhir_check(
        "module m;\nlogic [31:0] a;\nalways_comb begin repeat (10) a = a + 1; end\nendmodule",
    );
    assert!(out.ok(), "parse/sema 应通过: {:?}", out.sema_errors());

    let process = out.find(|k| matches!(k, IRKind::Process { .. })).unwrap();
    let mut builder = CFGBuilder::new(&out.vhir_pool);
    let (_entry, blocks) = builder.build_for_process(process);
    assert!(!blocks.is_empty(), "repeat 循环 CFG 应正确");
}

#[test]
fn cfg_case_statement() {
    let out = vhir_check(
        "module m;\nlogic [1:0] sel;\nlogic [31:0] b;\n\
         always_comb begin case (sel) 0: b = 1; 1: b = 2; default: b = 0; endcase end\n\
         endmodule",
    );
    assert!(out.ok(), "parse/sema 应通过: {:?}", out.sema_errors());

    let process = out.find(|k| matches!(k, IRKind::Process { .. })).unwrap();
    let mut builder = CFGBuilder::new(&out.vhir_pool);
    let (entry, blocks) = builder.build_for_process(process);
    assert!(blocks.len() >= 4, "case 至少 4 个基本块, got {}", blocks.len());

    let has_switch = blocks
        .iter()
        .any(|b| matches!(&b.terminator, Some(hir::Terminator::Switch { .. })));
    assert!(has_switch, "应有 Switch 终止符");

    for b in &blocks {
        if b.id == entry {
            assert!(b.preds.is_empty(), "入口块应无前驱");
        }
    }
}

#[test]
fn cfg_event_control() {
    let out = vhir_check(
        "module m;\nlogic a, b, clk;\nalways @(posedge clk) a <= b;\nendmodule",
    );
    assert!(out.ok(), "parse/sema 应通过: {:?}", out.sema_errors());

    let process = out.find(|k| matches!(k, IRKind::Process { .. })).unwrap();
    let mut builder = CFGBuilder::new(&out.vhir_pool);
    let (_entry, blocks) = builder.build_for_process(process);
    assert!(
        blocks.len() >= 2,
        "EventControl 应分割为至少 2 个基本块, got {}",
        blocks.len()
    );

    let has_eventctrl = blocks.iter().any(|b| {
        matches!(&b.terminator, Some(hir::Terminator::EventControl { .. }))
    });
    assert!(has_eventctrl, "应有 EventControl 终止符");
}

#[test]
fn cfg_preds_succs() {
    let out = vhir_check(
        "module m;\nlogic a,b,c;\n\
         always_comb begin if (a) b = 1; else b = 2; c = 3; end\n\
         endmodule",
    );
    assert!(out.ok(), "parse/sema 应通过: {:?}", out.sema_errors());

    let process = out.find(|k| matches!(k, IRKind::Process { .. })).unwrap();
    let mut builder = CFGBuilder::new(&out.vhir_pool);
    let (_entry, blocks) = builder.build_for_process(process);

    assert!(!blocks[0].succs.is_empty(), "入口块应有后继");
    for b in blocks.iter().skip(1) {
        assert!(!b.preds.is_empty(), "块 {} 应有前驱", b.id.0);
    }
}

// ============================================================================
// SSA 测试
// ============================================================================

#[test]
fn ssa_single_assign() {
    let out = vhir_check(
        "module m;\nlogic [31:0] a, b;\nalways_comb begin a = 1; b = a + 1; end\nendmodule",
    );
    assert!(out.ok(), "parse/sema 应通过: {:?}", out.sema_errors());

    let mut pool = out.vhir_pool;
    let (_, cfg_infos) = {
        let mut scanner = HIRScanner::new(&pool);
        scanner.scan()
    };
    assert!(!cfg_infos.is_empty());
    let cfg = &cfg_infos[0];

    let preds_map = cfg.preds_map();
    let mut ssa_builder = SSABuilder::new(
        &mut pool,
        |bid| cfg.get_block(bid).map(|b| b.all_node_ids()),
        cfg.block_count(),
        preds_map,
    );
    let ssa_info = ssa_builder.build_ssa();

    let has_assign_var =
        ssa_info.values.iter().any(|v| v.def_node.is_some() && !v.is_phi);
    assert!(has_assign_var, "SSA 应包含被赋值的变量");
}

#[test]
fn ssa_if_branch() {
    let out = vhir_check(
        "module m;\nlogic c, a, b;\n\
         always_comb begin if (c) a = 1; else a = 2; b = a; end\n\
         endmodule",
    );
    assert!(out.ok(), "parse/sema 应通过: {:?}", out.sema_errors());

    let mut pool = out.vhir_pool;
    let (_hierarchy, cfg_infos) = {
        let mut scanner = HIRScanner::new(&pool);
        scanner.scan()
    };
    let cfg = &cfg_infos[0];
    let preds_map = cfg.preds_map();

    let mut ssa_builder = SSABuilder::new(
        &mut pool,
        |bid| cfg.get_block(bid).map(|b| b.all_node_ids()),
        cfg.block_count(),
        preds_map,
    );
    let ssa_info = ssa_builder.build_ssa();

    let has_phi =
        !ssa_info.phis.is_empty() || ssa_info.values.iter().any(|v| v.is_phi);
    assert!(has_phi, "分支赋值应产生 Phi 节点");
}

// ============================================================================
// 优化 Pass 测试
// ============================================================================

#[test]
fn simplify_const_fold() {
    let out = vhir_check(
        "module m;\nlogic [31:0] a;\nalways_comb begin a = 1 + 2; end\nendmodule",
    );
    assert!(out.ok(), "parse/sema 应通过: {:?}", out.sema_errors());

    let mut pool = out.vhir_pool;
    let (_, cfg_infos) = {
        let mut scanner = HIRScanner::new(&pool);
        scanner.scan()
    };
    assert!(!cfg_infos.is_empty());

    let block_nodes: Vec<_> =
        cfg_infos[0].blocks.iter().map(|b| (b.id, b.all_node_ids())).collect();

    let ctx = PassContext { block_nodes, ssa_info: None };
    let mut pass = SimplifyPass;
    let result = pass.run(&mut pool, &ctx);

    assert!(result.simplified > 0, "常量 1+2 应被折叠");
}

#[test]
fn dce_removes_unused() {
    let out = vhir_check(
        "module m;\nlogic [31:0] a, b, c;\n\
         always_comb begin a = 1; b = 2; c = a + b; end\n\
         endmodule",
    );
    assert!(out.ok(), "parse/sema 应通过: {:?}", out.sema_errors());

    let mut pool = out.vhir_pool;
    let (_, cfg_infos) = {
        let mut scanner = HIRScanner::new(&pool);
        scanner.scan()
    };

    let block_nodes: Vec<_> =
        cfg_infos[0].blocks.iter().map(|b| (b.id, b.all_node_ids())).collect();

    let ctx = PassContext { block_nodes, ssa_info: None };
    let mut pass = DCEPass;
    let _result = pass.run(&mut pool, &ctx);
    // 主要验证不崩溃
}

#[test]
fn copy_prop_no_crash() {
    let out = vhir_check(
        "module m;\nlogic [31:0] a, b, c;\n\
         always_comb begin a = b; c = a; end\n\
         endmodule",
    );
    assert!(out.ok(), "parse/sema 应通过: {:?}", out.sema_errors());

    let mut pool = out.vhir_pool;
    let (_, cfg_infos) = {
        let mut scanner = HIRScanner::new(&pool);
        scanner.scan()
    };

    let block_nodes: Vec<_> =
        cfg_infos[0].blocks.iter().map(|b| (b.id, b.all_node_ids())).collect();

    let ctx = PassContext { block_nodes, ssa_info: None };
    let mut pass = CopyProp;
    let _ = pass.run(&mut pool, &ctx);
}

#[test]
fn const_prop_no_crash() {
    let out = vhir_check(
        "module m;\nlogic [31:0] a, b;\n\
         always_comb begin a = 1; b = a + 2; end\n\
         endmodule",
    );
    assert!(out.ok(), "parse/sema 应通过: {:?}", out.sema_errors());

    let mut pool = out.vhir_pool;
    let (_, cfg_infos) = {
        let mut scanner = HIRScanner::new(&pool);
        scanner.scan()
    };

    let block_nodes: Vec<_> =
        cfg_infos[0].blocks.iter().map(|b| (b.id, b.all_node_ids())).collect();

    let ctx = PassContext { block_nodes, ssa_info: None };
    let mut pass = ConstProp;
    let _ = pass.run(&mut pool, &ctx);
}

#[test]
fn combiner_all_passes() {
    let out = vhir_check(
        "module m;\n\
         logic [31:0] a, b, c;\n\
         always_comb begin \
             a = 1 + 2 * 3; \
             if (a) b = 4; else b = 0; \
             c = a + b; \
         end \
         endmodule",
    );
    assert!(out.ok(), "parse/sema 应通过: {:?}", out.sema_errors());

    let mut pool = out.vhir_pool;
    let (_, cfg_infos) = {
        let mut scanner = HIRScanner::new(&pool);
        scanner.scan()
    };
    assert!(!cfg_infos.is_empty());

    let block_nodes: Vec<_> =
        cfg_infos[0].blocks.iter().map(|b| (b.id, b.all_node_ids())).collect();

    let ctx = PassContext { block_nodes: block_nodes.clone(), ssa_info: None };
    let mut combiner = hir::Combiner::new();
    let result = combiner.run(&mut pool, &ctx);

    eprintln!("Combiner result: {:?}", result);
    // 验证优化器可以运行多遍
    assert!(
        result.dead_nodes + result.simplified + result.propagated > 0
            || !result.changed,
        "优化器应能运行"
    );
}
