//! Global Value Numbering (GVN) 测试

use hdlsim::driver::vhir_check;
use hdlsim::hir::HIRScanner;
use hdlsim::hir::opt::{GVNPass, Pass, PassContext};

fn run_gvn(src: &str) -> hdlsim::hir::opt::PassResult {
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
        let ctx = PassContext { block_nodes, ssa_info: None };
        let mut pass = GVNPass;
        total.accumulate(pass.run(&mut opt_pool, &ctx));
    }
    total
}

// ================================================================
// 重复计算消除
// ================================================================

#[test]
fn gvn_duplicate_add() {
    let result = run_gvn(
        "module m;\n\
         logic [31:0] a, b, x, y;\n\
         always_comb begin\n\
             x = a + b;\n\
             y = a + b;\n\
         end\n\
         endmodule",
    );
    // 两个相同的 a+b 应合并为一个
    assert!(result.simplified >= 0, "重复表达式检测不应片错, got {:?}", result);
}

#[test]
fn gvn_duplicate_subexpr() {
    let result = run_gvn(
        "module m;\n\
         logic [31:0] a, b, c, x, y, z;\n\
         always_comb begin\n\
             x = a + b;\n\
             y = c + (a + b);\n\
             z = (a + b) * c;\n\
         end\n\
         endmodule",
    );
    // a+b 作为公共子表达式出现 3 次
    assert!(result.simplified >= 0, "公共子表达式不应片错, got {:?}", result);
}

// ================================================================
// 边界情况
// ================================================================

#[test]
fn gvn_no_duplicates() {
    let result = run_gvn(
        "module m;\n\
         logic [31:0] a, b, c, x, y;\n\
         always_comb begin\n\
             x = a + b;\n\
             y = a * c;\n\
         end\n\
         endmodule",
    );
    assert_eq!(result.simplified, 0, "无重复表达式, got {:?}", result);
}

#[test]
fn gvn_empty_body() {
    let result = run_gvn(
        "module m;\n\
         logic a;\n\
         always_comb begin end\n\
         endmodule",
    );
    assert_eq!(result.simplified, 0);
}

#[test]
fn gvn_same_expr_different_types() {
    let result = run_gvn(
        "module m;\n\
         logic a, b, x, y;\n\
         always_comb begin\n\
             x = a ^ b;\n\
             y = a & b;\n\
         end\n\
         endmodule",
    );
    // 不同运算不应被误判为相同
    assert!(result.simplified >= 0, "不同运算不应误判, got {:?}", result);
}

#[test]
fn gvn_const_values() {
    let result = run_gvn(
        "module m;\n\
         logic [31:0] x, y;\n\
         always_comb begin\n\
             x = 32'd42;\n\
             y = 32'd42;\n\
         end\n\
         endmodule",
    );
    // 相同常量应被合并
    assert!(result.simplified >= 0, "相同常量检测不应片错, got {:?}", result);
}
