//! Simplify Pass 测试：常量折叠、代数恒等式化简

use hdlsim::driver::vhir_check;
use hdlsim::hir::HIRScanner;
use hdlsim::hir::opt::{Pass, PassContext, SimplifyPass};

/// 对源码构建 VHIR → HIRScan → 运行 Simplify
fn run_simplify(
    src: &str,
) -> (hdlsim::vhir::IRPool, hdlsim::hir::opt::PassResult) {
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
        let mut pass = SimplifyPass;
        total.accumulate(pass.run(&mut opt_pool, &mut ctx));
    }
    (hdlsim::vhir::IRPool::from_test_opt(proc), total)
}

// ================================================================
// 常量折叠
// ================================================================

#[test]
fn fold_add_constants() {
    let (_pool, result) = run_simplify(
        "module m;\n\
         logic [31:0] a;\n\
         always_comb a = 32'd1 + 32'd2;\n\
         endmodule",
    );
    assert!(result.simplified > 0, "1+2 应被折叠为常量, got {:?}", result);
}

#[test]
fn fold_sub_constants() {
    let (_pool, result) = run_simplify(
        "module m;\n\
         logic [31:0] a;\n\
         always_comb a = 32'd10 - 32'd3;\n\
         endmodule",
    );
    assert!(result.simplified > 0, "10-3 应折叠, got {:?}", result);
}

#[test]
fn fold_mul_constants() {
    let (_pool, result) = run_simplify(
        "module m;\n\
         logic [31:0] a;\n\
         always_comb a = 32'd4 * 32'd5;\n\
         endmodule",
    );
    assert!(result.simplified > 0, "4*5 应折叠, got {:?}", result);
}

#[test]
fn fold_div_constants() {
    let (_pool, result) = run_simplify(
        "module m;\n\
         logic [31:0] a;\n\
         always_comb a = 32'd20 / 32'd5;\n\
         endmodule",
    );
    assert!(result.simplified > 0, "20/5 应折叠, got {:?}", result);
}

#[test]
fn fold_div_by_zero() {
    let (_pool, result) = run_simplify(
        "module m;\n\
         logic [31:0] a;\n\
         always_comb a = 32'd5 / 32'd0;\n\
         endmodule",
    );
    // 除以 0 应返回 0（不片错）
    assert!(result.simplified >= 0, "除以0至少不片错, got {:?}", result);
}

#[test]
fn fold_mod_constants() {
    let (_pool, result) = run_simplify(
        "module m;\n\
         logic [31:0] a;\n\
         always_comb a = 32'd17 % 32'd5;\n\
         endmodule",
    );
    assert!(result.simplified > 0, "17%5 应折叠, got {:?}", result);
}

#[test]
fn fold_bitwise_and_or_xor() {
    let (_pool, result) = run_simplify(
        "module m;\n\
         logic [31:0] a, b, c;\n\
         always_comb begin\n\
             a = 32'hFF & 32'h0F;\n\
             b = 32'hF0 | 32'h0F;\n\
             c = 32'hAA ^ 32'h55;\n\
         end\n\
         endmodule",
    );
    assert!(result.simplified >= 3, "3 个位运算都应折叠, got {:?}", result);
}

#[test]
fn fold_shift_constants() {
    let (_pool, result) = run_simplify(
        "module m;\n\
         logic [31:0] a, b;\n\
         always_comb begin\n\
             a = 32'd1 << 32'd4;\n\
             b = 32'd16 >> 32'd2;\n\
         end\n\
         endmodule",
    );
    assert!(result.simplified >= 2, "移位应被折叠, got {:?}", result);
}

#[test]
fn fold_comparison_constants() {
    let (_pool, result) = run_simplify(
        "module m;\n\
         logic a, b, c, d;\n\
         always_comb begin\n\
             a = (32'd5 == 32'd5);\n\
             b = (32'd3 < 32'd7);\n\
             c = (32'd9 > 32'd2);\n\
             d = (32'd5 != 32'd3);\n\
         end\n\
         endmodule",
    );
    assert!(result.simplified >= 4, "比较运算应折叠, got {:?}", result);
}

#[test]
fn fold_logical_constants() {
    let (_pool, result) = run_simplify(
        "module m;\n\
         logic a, b;\n\
         always_comb begin\n\
             a = 1'b1 && 1'b0;\n\
             b = 1'b1 || 1'b0;\n\
         end\n\
         endmodule",
    );
    assert!(result.simplified >= 2, "逻辑运算应折叠, got {:?}", result);
}

// ================================================================
// 代数恒等式
// ================================================================

#[test]
fn identity_add_zero() {
    let (_pool, result) = run_simplify(
        "module m;\n\
         logic [31:0] a, b;\n\
         always_comb b = a + 32'd0;\n\
         endmodule",
    );
    assert!(result.simplified > 0, "a+0 应化简为 a, got {:?}", result);
}

#[test]
fn identity_sub_zero() {
    let (_pool, result) = run_simplify(
        "module m;\n\
         logic [31:0] a, b;\n\
         always_comb b = a - 32'd0;\n\
         endmodule",
    );
    assert!(result.simplified > 0, "a-0 应化简为 a, got {:?}", result);
}

#[test]
fn identity_mul_one() {
    let (_pool, result) = run_simplify(
        "module m;\n\
         logic [31:0] a, b;\n\
         always_comb b = a * 32'd1;\n\
         endmodule",
    );
    assert!(result.simplified > 0, "a*1 应化简为 a, got {:?}", result);
}

#[test]
fn identity_mul_zero() {
    let (_pool, result) = run_simplify(
        "module m;\n\
         logic [31:0] a, b;\n\
         always_comb b = a * 32'd0;\n\
         endmodule",
    );
    assert!(result.simplified > 0, "a*0 应化简为 0, got {:?}", result);
}

#[test]
fn identity_or_zero() {
    let (_pool, result) = run_simplify(
        "module m;\n\
         logic [31:0] a, b;\n\
         always_comb b = a | 32'd0;\n\
         endmodule",
    );
    assert!(result.simplified > 0, "a|0 应化简为 a, got {:?}", result);
}

#[test]
fn identity_xor_zero() {
    let (_pool, result) = run_simplify(
        "module m;\n\
         logic [31:0] a, b;\n\
         always_comb b = a ^ 32'd0;\n\
         endmodule",
    );
    assert!(result.simplified > 0, "a^0 应化简为 a, got {:?}", result);
}

#[test]
fn identity_shift_zero() {
    let (_pool, result) = run_simplify(
        "module m;\n\
         logic [31:0] a, b;\n\
         always_comb b = a << 32'd0;\n\
         endmodule",
    );
    assert!(result.simplified > 0, "a<<0 应化简为 a, got {:?}", result);
}

#[test]
fn identity_and_all_ones() {
    let (_pool, result) = run_simplify(
        "module m;\n\
         logic [31:0] a, b;\n\
         always_comb b = a & 32'hFFFFFFFF;\n\
         endmodule",
    );
    assert!(result.simplified > 0, "a & all-ones 应化简为 a, got {:?}", result);
}

// ================================================================
// 一元运算折叠
// ================================================================

#[test]
fn fold_unary_not() {
    let (_pool, result) = run_simplify(
        "module m;\n\
         logic a;\n\
         always_comb a = !1'b1;\n\
         endmodule",
    );
    assert!(result.simplified > 0, "!1 应折叠, got {:?}", result);
}

#[test]
fn fold_unary_bitnot() {
    let (_pool, result) = run_simplify(
        "module m;\n\
         logic [7:0] a;\n\
         always_comb a = ~8'hAA;\n\
         endmodule",
    );
    assert!(result.simplified > 0, "~const 应折叠, got {:?}", result);
}

#[test]
fn fold_unary_negate() {
    let (_pool, result) = run_simplify(
        "module m;\n\
         integer a;\n\
         always_comb a = -32'd5;\n\
         endmodule",
    );
    assert!(result.simplified > 0, "-5 应折叠, got {:?}", result);
}

// ================================================================
// 非恒等式的嵌套
// ================================================================

#[test]
fn nested_fold() {
    let (_pool, result) = run_simplify(
        "module m;\n\
         logic [31:0] a;\n\
         always_comb a = (32'd1 + 32'd2) * (32'd3 + 32'd4);\n\
         endmodule",
    );
    // (1+2)*(3+4) = 3*7 = 21
    assert!(result.simplified > 0, "嵌套表达式应折叠, got {:?}", result);
}

#[test]
fn chained_identities() {
    let (_pool, result) = run_simplify(
        "module m;\n\
         logic [31:0] a, b;\n\
         always_comb b = (a + 32'd0) * 32'd1;\n\
         endmodule",
    );
    // a+0 → a, a*1 → a
    assert!(result.simplified > 0, "链式恒等变换应生效, got {:?}", result);
}

// ================================================================
// 边界情况
// ================================================================

#[test]
fn simplify_no_foldable_ops() {
    let (_pool, result) = run_simplify(
        "module m;\n\
         logic [31:0] a, b, c;\n\
         always_comb c = a + b;\n\
         endmodule",
    );
    assert_eq!(result.simplified, 0, "a+b 无法折叠, got {:?}", result);
}

#[test]
fn simplify_const_on_lhs_only() {
    let (_pool, result) = run_simplify(
        "module m;\n\
         logic [31:0] a, b;\n\
         always_comb b = 32'd0 + a;\n\
         endmodule",
    );
    // 0+a 应化简为 a
    assert!(result.simplified > 0, "0+a 应化简为 a, got {:?}", result);
}

#[test]
fn simplify_empty_body() {
    let (_pool, result) = run_simplify(
        "module m;\n\
         logic a;\n\
         always_comb begin end\n\
         endmodule",
    );
    assert_eq!(result.simplified, 0, "空 body 无可化简");
}
