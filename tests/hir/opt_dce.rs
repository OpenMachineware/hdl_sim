//! Dead Code Elimination (DCE) 测试

use hdlsim::driver::vhir_check;
use hdlsim::hir::HIRScanner;
use hdlsim::hir::opt::{DCEPass, Pass, PassContext};

fn run_dce(src: &str) -> hdlsim::hir::opt::PassResult {
    let out = vhir_check(src);
    assert!(
        out.ok(),
        "parse/sema 应通过: {:?} {:?}",
        out.parse_errors(),
        out.sema_errors()
    );
    let pool = out.vhir_pool;
    let (reader, mut proc) = pool.into_test_opt();
    let mut opt_pool = hdlsim::vhir::OptPool::new(&reader, &mut proc);

    let mut scanner = HIRScanner::new(&reader);
    let (_hierarchy, cfg_infos) = scanner.scan();

    let mut total = hdlsim::hir::opt::PassResult::default();
    for cfg_info in &cfg_infos {
        let block_nodes: Vec<_> =
            cfg_info.blocks.iter().map(|b| (b.id, b.all_node_ids())).collect();
        let mut ctx = PassContext {
            block_nodes,
            preds_map: Default::default(),
            ssa_info: None,
        };
        let mut pass = DCEPass;
        total.accumulate(pass.run(&mut opt_pool, &mut ctx));
    }
    total
}

// ================================================================
// 无死代码
// ================================================================

#[test]
fn no_dead_code_single_assign() {
    let result = run_dce(
        "module m;\n\
         logic a, b;\n\
         always_comb a = b;\n\
         endmodule",
    );
    assert_eq!(result.dead_nodes, 0, "无死代码, got {:?}", result);
}

#[test]
fn all_code_is_live() {
    let result = run_dce(
        "module m;\n\
         logic [7:0] a, b, c;\n\
         always_comb begin\n\
             a = 8'd1;\n\
             b = a + 8'd2;\n\
             c = b & 8'hFF;\n\
         end\n\
         endmodule",
    );
    assert_eq!(result.dead_nodes, 0, "所有代码都活跃, got {:?}", result);
}

// ================================================================
// 边界情况
// ================================================================

#[test]
fn dce_empty_body() {
    let result = run_dce(
        "module m;\n\
         logic a;\n\
         always_comb begin end\n\
         endmodule",
    );
    assert_eq!(result.dead_nodes, 0, "空 body 无死代码");
}

#[test]
fn dce_preserves_control_structure() {
    let result = run_dce(
        "module m;\n\
         logic a, cond, b, c;\n\
         always_comb begin\n\
             if (cond) a = b;\n\
             else a = c;\n\
         end\n\
         endmodule",
    );
    // 控制结构节点不应被消除
    assert_eq!(result.dead_nodes, 0, "控制结构应被保留, got {:?}", result);
}

#[test]
fn dce_loop_structure_preserved() {
    let result = run_dce(
        "module m;\n\
         logic [7:0] a;\n\
         always_comb begin\n\
             a = 0;\n\
             while (a < 8'd10) a = a + 1;\n\
         end\n\
         endmodule",
    );
    // 循环结构应保留
    assert_eq!(result.dead_nodes, 0, "循环结构应保留, got {:?}", result);
}
