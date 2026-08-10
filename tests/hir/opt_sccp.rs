//! SCCP (稀疏条件常量传播) 测试

use hdlsim::driver::vhir_check;
use hdlsim::hir::CFGInfo;
use hdlsim::hir::cfg::BasicBlockId;
use hdlsim::hir::opt::{Pass, PassContext, PassResult, SCCPPass};
use hdlsim::hir::scanner::HIRScanner;
use hdlsim::hir::ssa::SSABuilder;
use hdlsim::vhir;

struct SCCPHarness {
    pub _pool: vhir::IRPool,
    pub result: PassResult,
    pub _cfg_info: CFGInfo,
}

fn run_sccp(src: &str) -> SCCPHarness {
    let out = vhir_check(src);
    assert!(
        out.ok(),
        "parse/sema 应通过: {:?} {:?}",
        out.parse_errors(),
        out.sema_errors()
    );

    let pool = out.vhir_pool;

    let reader_for_scan = pool.view();
    let mut scanner = HIRScanner::new(&reader_for_scan);
    let (_hierarchy, cfg_infos) = scanner.scan();
    assert_eq!(cfg_infos.len(), 1, "应只有一个进程");
    let cfg_info = cfg_infos.into_iter().next().unwrap();

    let (reader, mut proc) = pool.into_test_opt();
    let mut opt_pool = vhir::OptPool::new(&reader, &mut proc);

    let block_count = cfg_info.block_count();
    let preds_map = cfg_info.preds_map();
    let preds_map_saved = preds_map.clone();

    let block_nodes: Vec<_> =
        cfg_info.blocks.iter().map(|b| (b.id, b.all_node_ids())).collect();

    let get_nodes = |bid: BasicBlockId| -> Option<Vec<vhir::NodeId>> {
        cfg_info.get_block(bid).map(|b| b.all_node_ids())
    };

    let ssa_info = {
        let mut ssa_builder =
            SSABuilder::new(&mut opt_pool, get_nodes, block_count, preds_map);
        ssa_builder.build_ssa()
    };

    let mut ctx = PassContext {
        block_nodes: block_nodes.clone(),
        preds_map: preds_map_saved,
        ssa_info: Some(&ssa_info),
    };

    let mut pass = SCCPPass;
    let result = pass.run(&mut opt_pool, &mut ctx);

    let final_pool = vhir::IRPool::from_test_opt(proc);

    SCCPHarness { _pool: final_pool, result, _cfg_info: cfg_info }
}

// ================================================================
// 基础常量传播测试
// ================================================================

#[test]
fn sccp_const_assign_to_variable() {
    let harness = run_sccp(
        "module m;\n\
         logic [31:0] a, x;\n\
         always_comb begin\n\
             a = 32'd42;\n\
             x = a + 32'd1;\n\
         end\n\
         endmodule",
    );
    // a=42 → Ref(a) 解析为 Constant(42) → a+1 → Constant(43)
    assert!(
        harness.result.propagated > 0,
        "应传播常量, got {:?}",
        harness.result
    );
}

#[test]
fn sccp_const_through_chain() {
    let harness = run_sccp(
        "module m;\n\
         logic [31:0] a, b, x;\n\
         always_comb begin\n\
             a = 32'd1;\n\
             b = a;\n\
             x = b;\n\
         end\n\
         endmodule",
    );
    // a=1 → b=1 → x=1 通过 SSA 信息传播（不需要产生 replacement）
    assert!(harness.result.changed, "应传播常量链, got {:?}", harness.result);
}

// ================================================================
// 条件分支常量传播测试
// ================================================================

#[test]
fn sccp_const_condition_branch() {
    let harness = run_sccp(
        "module m;\n\
         logic [31:0] x;\n\
         always_comb begin\n\
             x = 32'd0;\n\
             if (32'd1) begin\n\
                 x = 32'd42;\n\
             end else begin\n\
                 x = 32'd99;\n\
             end\n\
         end\n\
         endmodule",
    );
    // if(1) → then 分支始终执行，else 分支死代码
    assert!(
        harness.result.dead_nodes > 0 || harness.result.propagated > 0,
        "常量条件应消除死代码或传播常量, got {:?}",
        harness.result
    );
}

#[test]
fn sccp_no_constants_no_propagation() {
    let harness = run_sccp(
        "module m;\n\
         logic [31:0] a, b, x;\n\
         always_comb begin\n\
             x = a + b;\n\
         end\n\
         endmodule",
    );
    // 没有常量，不应传播
    assert!(
        !harness.result.changed,
        "无常量不应传播, got {:?}",
        harness.result
    );
}

#[test]
fn sccp_expression_fold() {
    let harness = run_sccp(
        "module m;\n\
         logic [31:0] a, x;\n\
         always_comb begin\n\
             a = 32'd10;\n\
             x = a * 32'd2;\n\
         end\n\
         endmodule",
    );
    // a=10 → x=10*2=20
    assert!(
        harness.result.changed,
        "应折叠常量表达式, got {:?}",
        harness.result
    );
}
