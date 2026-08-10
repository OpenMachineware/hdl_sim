//! Constant Propagation 测试

use hdlsim::driver::vhir_check;
use hdlsim::hir::HIRScanner;
use hdlsim::hir::opt::{ConstProp, Pass, PassContext};

fn run_const_prop(src: &str) -> hdlsim::hir::opt::PassResult {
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
        let mut pass = ConstProp;
        total.accumulate(pass.run(&mut opt_pool, &mut ctx));
    }
    total
}

// ================================================================
// 常量的直接使用
// ================================================================

#[test]
fn const_prop_single_chain() {
    let result = run_const_prop(
        "module m;\n\
         logic [31:0] a, b;\n\
         always_comb begin\n\
             a = 32'd42;\n\
             b = a;\n\
         end\n\
         endmodule",
    );
    // a=42, b=a → b 应被传播为 42
    assert!(result.propagated >= 1, "b=a 应传播为 b=42, got {:?}", result);
}

#[test]
fn const_prop_arithmetic_chain() {
    let result = run_const_prop(
        "module m;\n\
         logic [31:0] x, y, z;\n\
         always_comb begin\n\
             x = 32'd10;\n\
             y = x + 32'd5;\n\
             z = y * 32'd2;\n\
         end\n\
         endmodule",
    );
    // x=10 应在 y=x+5 中被替换
    assert!(result.propagated >= 1, "常量链应有传播效果, got {:?}", result);
}

// ================================================================
// 边界情况
// ================================================================

#[test]
fn const_prop_no_constants() {
    let result = run_const_prop(
        "module m;\n\
         logic [31:0] a, b, c;\n\
         always_comb c = a + b;\n\
         endmodule",
    );
    // 无常量可传播
    assert_eq!(result.propagated, 0, "无常量可传播, got {:?}", result);
}

#[test]
fn const_prop_empty_body() {
    let result = run_const_prop(
        "module m;\n\
         logic a;\n\
         always_comb begin end\n\
         endmodule",
    );
    assert_eq!(result.propagated, 0);
}

#[test]
fn const_prop_in_loop() {
    let result = run_const_prop(
        "module m;\n\
         logic [7:0] a, b;\n\
         always_comb begin\n\
             a = 8'd0;\n\
             b = 8'd1;\n\
             while (a < b)\n\
                 a = a + 8'd1;\n\
         end\n\
         endmodule",
    );
    // 循环中至少初始化的常量应可传播
    assert!(result.propagated >= 1, "循环中初始常量应可传播, got {:?}", result);
}
