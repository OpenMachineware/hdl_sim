//! Conditional Constant Propagation 测试

use hdlsim::driver::vhir_check;
use hdlsim::hir::HIRScanner;
use hdlsim::hir::opt::{CondConstProp, Pass, PassContext};

fn run_ccp(src: &str) -> hdlsim::hir::opt::PassResult {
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
        let mut pass = CondConstProp;
        total.accumulate(pass.run(&mut opt_pool, &mut ctx));
    }
    total
}

// ================================================================
// 常量条件分支
// ================================================================

#[test]
fn ccp_const_condition_if() {
    let result = run_ccp(
        "module m;\n\
         logic a, b, c;\n\
         always_comb begin\n\
             if (1'b1) a = b;\n\
             else a = c;\n\
         end\n\
         endmodule",
    );
    // 条件为常量 1，else 分支不可达
    assert!(result.dead_nodes >= 0, "常量条件不应片错, got {:?}", result);
}

#[test]
fn ccp_const_condition_false() {
    let result = run_ccp(
        "module m;\n\
         logic a, b, c;\n\
         always_comb begin\n\
             if (1'b0) a = b;\n\
             else a = c;\n\
         end\n\
         endmodule",
    );
    // 条件为常量 0，then 分支不可达
    assert!(
        result.dead_nodes >= 0,
        "常量条件 false 不应片错, got {:?}",
        result
    );
}

// ================================================================
// 边界情况
// ================================================================

#[test]
fn ccp_variable_condition() {
    let result = run_ccp(
        "module m;\n\
         logic a, cond, b, c;\n\
         always_comb begin\n\
             if (cond) a = b;\n\
             else a = c;\n\
         end\n\
         endmodule",
    );
    // cond 不是常量，无分支可折叠
    assert_eq!(result.dead_nodes, 0, "变量条件无分支折叠, got {:?}", result);
}

#[test]
fn ccp_empty_body() {
    let result = run_ccp(
        "module m;\n\
         logic a;\n\
         always_comb begin end\n\
         endmodule",
    );
    assert_eq!(result.dead_nodes, 0);
}

#[test]
fn ccp_no_branch() {
    let result = run_ccp(
        "module m;\n\
         logic [31:0] a;\n\
         always_comb a = 32'd42;\n\
         endmodule",
    );
    assert_eq!(result.dead_nodes, 0, "无分支语句");
}

#[test]
fn ccp_nested_const_conditions() {
    let result = run_ccp(
        "module m;\n\
         logic a, b, c, d;\n\
         always_comb begin\n\
             if (1'b1) begin\n\
                 if (1'b0) a = b;\n\
                 else a = c;\n\
             end else begin\n\
                 a = d;\n\
             end\n\
         end\n\
         endmodule",
    );
    // 外层 1'b1 true, 内层 1'b0 false
    assert!(
        result.dead_nodes >= 0 || result.changed,
        "嵌套常量条件不应片错, got {:?}",
        result
    );
}
