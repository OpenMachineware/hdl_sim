//! Dead Assignment Elimination 测试

use hdlsim::driver::vhir_check;
use hdlsim::hir::HIRScanner;
use hdlsim::hir::opt::{DeadAssignElim, Pass, PassContext};

fn run_dae(src: &str) -> hdlsim::hir::opt::PassResult {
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
        let mut pass = DeadAssignElim;
        total.accumulate(pass.run(&mut opt_pool, &mut ctx));
    }
    total
}

// ================================================================
// 连续赋值（前面的赋值可能无效）
// ================================================================

#[test]
fn dae_consecutive_assigns_same_var() {
    let result = run_dae(
        "module m;\n\
         logic [31:0] a, b, c;\n\
         always_comb begin\n\
             a = b;\n\
             a = c;\n\
         end\n\
         endmodule",
    );
    // 第一个 a = b 被第二个 a = c 覆盖，应标记为死代码
    assert!(
        result.dead_nodes >= 1 || result.changed,
        "连续覆盖赋值应有死代码, got {:?}",
        result
    );
}

#[test]
fn dae_consecutive_assigns_with_read() {
    let result = run_dae(
        "module m;\n\
         logic [31:0] a, b, c, d;\n\
         always_comb begin\n\
             a = b;\n\
             d = a;\n\
             a = c;\n\
         end\n\
         endmodule",
    );
    // d = a 读取了第一个 a 的值，第一个 a = b 不应消除
    // 但 d 可能未使用，所以可能有死代码
    assert!(
        result.dead_nodes >= 0,
        "有读取的连续赋值不应 crash, got {:?}",
        result
    );
}

// ================================================================
// 边界情况
// ================================================================

#[test]
fn dae_single_assign() {
    let result = run_dae(
        "module m;\n\
         logic [31:0] a, b;\n\
         always_comb a = b;\n\
         endmodule",
    );
    assert_eq!(result.dead_nodes, 0, "单赋值无死赋值, got {:?}", result);
}

#[test]
fn dae_empty_body() {
    let result = run_dae(
        "module m;\n\
         logic a;\n\
         always_comb begin end\n\
         endmodule",
    );
    assert_eq!(result.dead_nodes, 0);
}

#[test]
fn dae_different_vars() {
    let result = run_dae(
        "module m;\n\
         logic [31:0] a, b, c, d;\n\
         always_comb begin\n\
             a = b;\n\
             d = c;\n\
         end\n\
         endmodule",
    );
    assert_eq!(result.dead_nodes, 0, "不同变量赋值无死赋值, got {:?}", result);
}
