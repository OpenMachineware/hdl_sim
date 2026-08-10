//! LICM (循环不变代码外提) 测试

use hdlsim::driver::vhir_check;
use hdlsim::hir::CFGInfo;
use hdlsim::hir::cfg::BasicBlockId;
use hdlsim::hir::opt::{LicsPass, Pass, PassContext, PassResult};
use hdlsim::hir::scanner::HIRScanner;
use hdlsim::hir::ssa::SSABuilder;
use hdlsim::vhir;

struct LICMHarness {
    pub _pool: vhir::IRPool,
    pub result: PassResult,
    pub _cfg_info: CFGInfo,
}

/// 完整走一遍 VHIR → CFG → SSA → LICM
fn run_licm(src: &str) -> LICMHarness {
    let out = vhir_check(src);
    assert!(
        out.ok(),
        "parse/sema 应通过: {:?} {:?}",
        out.parse_errors(),
        out.sema_errors()
    );

    let pool = out.vhir_pool;

    // 先扫描 CFG，再消费 pool
    let reader_for_scan = pool.view();
    let mut scanner = HIRScanner::new(&reader_for_scan);
    let (_hierarchy, cfg_infos) = scanner.scan();
    assert_eq!(cfg_infos.len(), 1, "应只有一个进程");
    let cfg_info = cfg_infos.into_iter().next().unwrap();

    // 构造 OptPool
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

    // 构建 SSA
    let ssa_info = {
        let mut ssa_builder =
            SSABuilder::new(&mut opt_pool, get_nodes, block_count, preds_map);
        ssa_builder.build_ssa()
    };

    // 运行 LICM
    let mut ctx = PassContext {
        block_nodes: block_nodes.clone(),
        preds_map: preds_map_saved,
        ssa_info: Some(&ssa_info),
    };

    let mut pass = LicsPass;
    let result = pass.run(&mut opt_pool, &mut ctx);

    // 合并回 IRPool
    let final_pool = vhir::IRPool::from_test_opt(proc);

    LICMHarness { _pool: final_pool, result, _cfg_info: cfg_info }
}

// ================================================================
// 基本测试：循环内有不变的加法
// ================================================================

#[test]
fn licm_while_loop_invariant_add() {
    let src = r#"
module top;
    logic [7:0] a, b, x, y;
    always_comb begin
        y = b + 8'd1;
        a = 0;
        while (a < 8'd10) begin
            x = b + 8'd5;
            a = a + 1;
        end
    end
endmodule
"#;
    let harness = run_licm(src);
    // b + 5 是循环不变量，应被外提
    assert!(
        harness.result.moved > 0,
        "应外提至少一个不变表达式，但 moved={}",
        harness.result.moved
    );
}

// ================================================================
// 无不变量的循环
// ================================================================

#[test]
fn licm_no_invariant() {
    let src = r#"
module top;
    logic [7:0] a;
    always_comb begin
        a = 0;
        while (a < 8'd10) begin
            a = a + 1;
        end
    end
endmodule
"#;
    let harness = run_licm(src);
    assert_eq!(harness.result.moved, 0, "不应外提任何节点");
}

// ================================================================
// 多不变量的循环
// ================================================================

#[test]
fn licm_multiple_invariants() {
    let src = r#"
module top;
    logic [7:0] a, b, c, x, y;
    always_comb begin
        a = 0;
        while (a < 8'd10) begin
            x = b + c;
            y = b * c;
            a = a + 1;
        end
    end
endmodule
"#;
    let harness = run_licm(src);
    assert!(
        harness.result.moved >= 2,
        "应外提至少 2 个不变表达式，但 moved={}",
        harness.result.moved
    );
}

// ================================================================
// 嵌套循环中的不变量
// ================================================================

#[test]
fn licm_nested_loop_invariant() {
    let src = r#"
module top;
    logic [7:0] i, j, a, b, c;
    always_comb begin
        i = 0;
        while (i < 8'd5) begin
            j = 0;
            while (j < 8'd5) begin
                c = a + b;
                j = j + 1;
            end
            i = i + 1;
        end
    end
endmodule
"#;
    let harness = run_licm(src);
    // a + b 在内层循环中是不变量，应被外提
    assert!(
        harness.result.moved > 0,
        "嵌套循环应有可外提节点，但 moved={}",
        harness.result.moved
    );
}

// ================================================================
// 无循环时 LICM 不做任何事
// ================================================================

#[test]
fn licm_no_loop() {
    let src = r#"
module top;
    logic [7:0] a, b, c;
    always_comb begin
        a = b + c;
        c = a + 1;
    end
endmodule
"#;
    let harness = run_licm(src);
    assert_eq!(harness.result.moved, 0, "无循环时不应外提");
    assert!(!harness.result.changed, "无循环时不应改变");
}
