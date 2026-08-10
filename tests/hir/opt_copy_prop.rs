//! Copy Propagation 测试

use hdlsim::driver::vhir_check;
use hdlsim::hir::HIRScanner;
use hdlsim::hir::opt::{CopyProp, Pass, PassContext};

fn run_copy_prop(src: &str) -> hdlsim::hir::opt::PassResult {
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
        let mut pass = CopyProp;
        total.accumulate(pass.run(&mut opt_pool, &mut ctx));
    }
    total
}

// ================================================================
// 拷贝链接
// ================================================================

#[test]
fn copy_prop_direct() {
    let result = run_copy_prop(
        "module m;\n\
         logic [31:0] x, y, z;\n\
         always_comb begin\n\
             x = y;\n\
             z = x;\n\
         end\n\
         endmodule",
    );
    // x = y (x 是 y 的拷贝), z = x → z = y
    assert!(result.propagated >= 1, "z=x 应传播为 z=y, got {:?}", result);
}

#[test]
fn copy_prop_chain() {
    let result = run_copy_prop(
        "module m;\n\
         logic [31:0] a, b, c, d;\n\
         always_comb begin\n\
             a = b;\n\
             c = a;\n\
             d = c;\n\
         end\n\
         endmodule",
    );
    // a=b, c=a, d=c → 链式传播 (d=c→d=a, c=a→c=b, a=b)
    assert!(result.propagated >= 1, "链式拷贝传播应有效果, got {:?}", result);
}

// ================================================================
// 边界情况
// ================================================================

#[test]
fn copy_prop_no_copies() {
    let result = run_copy_prop(
        "module m;\n\
         logic [31:0] a, b, c;\n\
         always_comb c = a + b;\n\
         endmodule",
    );
    assert_eq!(result.propagated, 0, "无拷贝可传播, got {:?}", result);
}

#[test]
fn copy_prop_self_assign() {
    let result = run_copy_prop(
        "module m;\n\
         logic [31:0] a;\n\
         always_comb a = a;\n\
         endmodule",
    );
    // 自赋值：不应无限循环，也不应有传播
    assert_eq!(result.propagated, 0, "自赋值不应传播, got {:?}", result);
}

#[test]
fn copy_prop_empty_body() {
    let result = run_copy_prop(
        "module m;\n\
         logic a;\n\
         always_comb begin end\n\
         endmodule",
    );
    assert_eq!(result.propagated, 0);
}
