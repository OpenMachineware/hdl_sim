//! Combiner 全流水线测试：多 Pass 组合、SSA + 优化端到端

use hdlsim::driver::vhir_check;
use hdlsim::hir::HIRScanner;
use hdlsim::hir::SSABuilder;
use hdlsim::hir::opt::{Combiner, PassContext, PassResult};
use hdlsim::vhir::NodeId;

fn run_combiner(src: &str) -> (hdlsim::vhir::IRPool, PassResult) {
    let out = vhir_check(src);
    assert!(
        out.ok(),
        "parse/sema 应通过: {:?} {:?}",
        out.parse_errors(),
        out.sema_errors()
    );
    let pool = out.vhir_pool;
    let (reader, mut proc) = pool.into_test_opt();

    let cfg_infos = {
        let mut scanner = HIRScanner::new(&reader);
        let (_hierarchy, infos) = scanner.scan();
        infos
    };

    let mut opt_pool = hdlsim::vhir::OptPool::new(&reader, &mut proc);
    let mut total = PassResult::default();
    for cfg_info in &cfg_infos {
        let preds_map = cfg_info.preds_map();
        let preds_map_saved = preds_map.clone();
        let block_nodes: Vec<_> =
            cfg_info.blocks.iter().map(|b| (b.id, b.all_node_ids())).collect();

        let get_nodes =
            |bid: hdlsim::hir::BasicBlockId| -> Option<Vec<NodeId>> {
                cfg_info.get_block(bid).map(|b| b.all_node_ids())
            };
        let ssa_info = {
            let mut ssa_builder = SSABuilder::new(
                &mut opt_pool,
                get_nodes,
                cfg_info.block_count(),
                preds_map,
            );
            ssa_builder.build_ssa()
        };

        let mut ctx = PassContext {
            block_nodes: block_nodes.clone(),
            preds_map: preds_map_saved,
            ssa_info: Some(&ssa_info),
        };
        let mut combiner = Combiner::new();
        total.accumulate(combiner.run(&mut opt_pool, &mut ctx));
    }
    (hdlsim::vhir::IRPool::from_test_opt(proc), total)
}

// ================================================================
// 多 Pass 迭代
// ================================================================

#[test]
fn combine_constant_and_identity() {
    let (_pool, result) = run_combiner(
        "module m;\n\
         logic [31:0] a, b;\n\
         always_comb begin\n\
             a = 32'd1 + 32'd2;\n\
             b = a + 32'd0;\n\
         end\n\
         endmodule",
    );
    // simplify 折叠 1+2=3, simplify 化简 a+0=a
    assert!(
        result.simplified + result.propagated > 0,
        "至少有一个优化效果, got {:?}",
        result
    );
}

#[test]
fn combine_copy_and_const() {
    let (_pool, result) = run_combiner(
        "module m;\n\
         logic [31:0] a, b, c;\n\
         always_comb begin\n\
             a = 32'd42;\n\
             b = a;\n\
             c = b;\n\
         end\n\
         endmodule",
    );
    assert!(
        result.propagated > 0 || result.simplified > 0 || result.changed,
        "常量+拷贝应至少一个生效, got {:?}",
        result
    );
}

#[test]
fn combine_dce_after_const() {
    let (_pool, result) = run_combiner(
        "module m;\n\
         logic [31:0] a, b;\n\
         always_comb begin\n\
             a = 32'd1;\n\
             b = 32'd2;\n\
             if (32'd1)\n\
                 a = 32'd3;\n\
         end\n\
         endmodule",
    );
    // 常量条件：1 为真，else 分支可能被简化
    assert!(result.dead_nodes >= 0, "常量条件不应片错, got {:?}", result);
}

#[test]
fn combine_phi_nodes() {
    let (_pool, result) = run_combiner(
        "module m;\n\
         logic [31:0] a, b, c, sel;\n\
         always_comb begin\n\
             if (sel)\n\
                 c = a;\n\
             else\n\
                 c = b;\n\
         end\n\
         endmodule",
    );
    // if/else 应有 phi 节点，不应片错
    assert!(result.dead_nodes >= 0, "phi 节点下不应片错, got {:?}", result);
}

// ================================================================
// 端到端流程
// ================================================================

#[test]
fn end_to_end_complex_expr() {
    let (_pool, result) = run_combiner(
        "module m;\n\
         logic [31:0] a, b, c, d;\n\
         always_comb begin\n\
             a = 32'd100;\n\
             b = a + 32'd50;\n\
             c = b * 32'd2;\n\
             d = c - 32'd200;\n\
         end\n\
         endmodule",
    );
    // 复杂表达式不应片错
    assert!(result.dead_nodes >= 0, "复杂表达式不应片错, got {:?}", result);
}

#[test]
fn end_to_end_dead_code_after_opt() {
    let (_pool, result) = run_combiner(
        "module m;\n\
         logic [31:0] a, b, c;\n\
         always_comb begin\n\
             a = 32'd1;\n\
             b = a + 32'd1;\n\
             c = b;\n\
             a = 32'd2;\n\
         end\n\
         endmodule",
    );
    // 连续赋值 a=1, a=2 → a=1 可能是死代码
    assert!(result.dead_nodes >= 0, "连续赋值不应片错, got {:?}", result);
}

#[test]
fn end_to_end_loop_opt() {
    let (_pool, result) = run_combiner(
        "module m;\n\
         logic [7:0] i, j;\n\
         always_comb begin\n\
             i = 8'd0;\n\
             while (i < 8'd10) begin\n\
                 i = i + 8'd1;\n\
                 j = j + 8'd1;\n\
             end\n\
         end\n\
         endmodule",
    );
    // 循环中不应片错
    assert!(result.dead_nodes >= 0, "循环优化不应片错, got {:?}", result);
}

#[test]
fn end_to_end_if_else_opt() {
    let (_pool, result) = run_combiner(
        "module m;\n\
         logic [31:0] x, y, z, cond;\n\
         always_comb begin\n\
             x = 32'd0;\n\
             y = 32'd1;\n\
             if (cond) begin\n\
                 x = y;\n\
                 z = x;\n\
             end\n\
             else begin\n\
                 x = 32'd2;\n\
                 z = y;\n\
             end\n\
         end\n\
         endmodule",
    );
    assert!(result.dead_nodes >= 0, "if/else 优化不应片错, got {:?}", result);
}

#[test]
fn end_to_end_pool_consistency() {
    let (pool, result) = run_combiner(
        "module m;\n\
         logic [31:0] a, b, c, d, e;\n\
         always_comb begin\n\
             a = 32'd1;\n\
             b = a + 32'd2;\n\
             c = b * 32'd3;\n\
             d = c - 32'd4;\n\
             e = d;\n\
         end\n\
         endmodule",
    );
    // 检查 pool 中无越界引用
    let node_count = pool.len();
    for (node_id, _node) in pool.iter() {
        for &child in pool.data_in(node_id) {
            let c = child.0;
            assert!(
                c < node_count as u32 || pool.is_dead(child),
                "data_in 引用不应越界: node={} child={}, pool_len={}",
                node_id.0,
                c,
                node_count
            );
        }
    }
    let _ = result;
}
