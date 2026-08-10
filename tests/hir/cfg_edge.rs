//! CFG 边界情况测试：case/switch、事件控制、多 process、边计数等

use hdlsim::driver::vhir_check;
use hdlsim::hir::{CFGInfo, HIRScanner, Terminator};

fn build_cfg(src: &str) -> CFGInfo {
    let out = vhir_check(src);
    assert!(
        out.ok(),
        "parse/sema 应通过: {:?} {:?}",
        out.parse_errors(),
        out.sema_errors()
    );
    let pool = out.vhir_pool;
    let reader = pool.view();
    let mut scanner = HIRScanner::new(&reader);
    let (_hierarchy, cfg_infos) = scanner.scan();
    assert!(!cfg_infos.is_empty(), "应有 CFG");
    cfg_infos.into_iter().next().unwrap()
}

// ================================================================
// case / switch
// ================================================================

#[test]
fn case_statement_basic() {
    let info = build_cfg(
        "module m;\n\
         logic [1:0] sel;\n\
         logic a, b, c, d, out;\n\
         always_comb begin\n\
             case (sel)\n\
                 2'd0: out = a;\n\
                 2'd1: out = b;\n\
                 2'd2: out = c;\n\
                 default: out = d;\n\
             endcase\n\
         end\n\
         endmodule",
    );
    assert!(
        info.blocks.len() >= 2,
        "case 语句至少 2 个块, got {}",
        info.blocks.len()
    );
    // 应有 Switch 终止符
    let has_switch = info
        .blocks
        .iter()
        .any(|b| matches!(b.terminator, Some(Terminator::Switch { .. })));
    assert!(has_switch, "case 语句应有 Switch 终止符");
}

#[test]
fn casez_statement() {
    let info = build_cfg(
        "module m;\n\
         logic [1:0] sel;\n\
         logic a, b, out;\n\
         always_comb begin\n\
             casez (sel)\n\
                 2'b0?: out = a;\n\
                 2'b1?: out = b;\n\
                 default: out = 1'b0;\n\
             endcase\n\
         end\n\
         endmodule",
    );
    assert!(!info.blocks.is_empty(), "casez 应正常构建 CFG");
}

#[test]
fn case_statement_no_default() {
    let info = build_cfg(
        "module m;\n\
         logic [1:0] sel;\n\
         logic out;\n\
         always_comb begin\n\
             case (sel)\n\
                 2'd0: out = 1'b0;\n\
                 2'd1: out = 1'b1;\n\
             endcase\n\
         end\n\
         endmodule",
    );
    assert!(!info.blocks.is_empty(), "无 default 的 case 不片错");
}

#[test]
fn case_statement_single_branch() {
    let info = build_cfg(
        "module m;\n\
         logic sel, a, out;\n\
         always_comb begin\n\
             case (sel)\n\
                 1'b1: out = a;\n\
                 default: out = 1'b0;\n\
             endcase\n\
         end\n\
         endmodule",
    );
    assert!(
        info.blocks.len() >= 2,
        "单分支 case 至少 2 块, got {}",
        info.blocks.len()
    );
}

// ================================================================
// 多 process
// ================================================================

#[test]
fn two_processes_in_module() {
    let out = vhir_check(
        "module m;\n\
         logic clk, rst, a, b;\n\
         always_ff @(posedge clk) a <= b;\n\
         always_comb b = a;\n\
         endmodule",
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let pool = out.vhir_pool;
    let reader = pool.view();
    let mut scanner = HIRScanner::new(&reader);
    let (_hierarchy, cfg_infos) = scanner.scan();

    // 应有 2 个 process 的 CFG
    assert!(
        cfg_infos.len() >= 2,
        "应有 ≥2 个 CFGInfo, got {}",
        cfg_infos.len()
    );
}

#[test]
fn always_and_initial() {
    let out = vhir_check(
        "module m;\n\
         logic a;\n\
         initial a = 1'b1;\n\
         always_comb a = ~a;\n\
         endmodule",
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let pool = out.vhir_pool;
    let reader = pool.view();
    let mut scanner = HIRScanner::new(&reader);
    let (_hierarchy, cfg_infos) = scanner.scan();
    assert!(
        cfg_infos.len() >= 2,
        "initial + always_comb 应产生 ≥2 个 CFGInfo, got {}",
        cfg_infos.len()
    );
}

// ================================================================
// 边计数
// ================================================================

#[test]
fn edges_are_computed() {
    let info = build_cfg(
        "module m;\n\
         logic a, cond, b, c;\n\
         always_comb begin\n\
             if (cond) a = b;\n\
             else a = c;\n\
         end\n\
         endmodule",
    );
    // 验证每个块都有 succs（除了 Return 终止的块）
    for block in &info.blocks {
        let has_succs_or_terminal = !block.succs.is_empty()
            || matches!(block.terminator, Some(Terminator::Return));
        assert!(
            has_succs_or_terminal,
            "块 {} 有 terminator 则应有 succs 或是 Return, terminator={:?} succs={:?}",
            block.id.0, block.terminator, block.succs
        );
    }
}

#[test]
fn preds_are_computed() {
    let info = build_cfg(
        "module m;\n\
         logic a, cond, b, c;\n\
         always_comb begin\n\
             if (cond) a = b;\n\
             else a = c;\n\
             a = c;\n\
         end\n\
         endmodule",
    );
    // 合并块应有多个前驱
    let merge_blocks: Vec<_> =
        info.blocks.iter().filter(|b| b.preds.len() >= 2).collect();
    assert!(!merge_blocks.is_empty(), "if/else 后合并块应有 ≥2 前驱");
}

// ================================================================
// 块 ID / 节点列表完整性
// ================================================================

#[test]
fn block_ids_are_unique() {
    let info = build_cfg(
        "module m;\n\
         logic a, b, c, cond;\n\
         always_comb begin\n\
             if (cond) a = b;\n\
             else a = c;\n\
             if (!cond) b = a;\n\
             else c = a;\n\
         end\n\
         endmodule",
    );
    let mut ids: Vec<_> = info.blocks.iter().map(|b| b.id).collect();
    ids.sort_by_key(|id| id.0);
    ids.dedup_by_key(|id| id.0);
    assert_eq!(ids.len(), info.blocks.len(), "块 ID 应唯一");
}

#[test]
fn each_block_has_node_list() {
    let info = build_cfg(
        "module m;\n\
         logic a, b;\n\
         always_comb begin a = b; b = ~a; end\n\
         endmodule",
    );
    for block in &info.blocks {
        let all_nodes = block.all_node_ids();
        assert!(
            !all_nodes.is_empty() || block.terminator.is_some(),
            "每个块应有节点或终止符"
        );
    }
}

// ================================================================
// 复杂控制流混合
// ================================================================

#[test]
fn if_inside_while() {
    let info = build_cfg(
        "module m;\n\
         logic [7:0] a, b;\n\
         always_comb begin\n\
             a = 0;\n\
             while (a < 8'd10) begin\n\
                 if (a[0]) b = a;\n\
                 else b = ~a;\n\
                 a = a + 1;\n\
             end\n\
         end\n\
         endmodule",
    );
    assert!(
        info.blocks.len() >= 4,
        "while + if/else 至少 4 块, got {}",
        info.blocks.len()
    );
}

#[test]
fn case_inside_while() {
    let info = build_cfg(
        "module m;\n\
         logic [3:0] a, b;\n\
         always_comb begin\n\
             a = 0;\n\
             while (a < 4'd8) begin\n\
                 case (a[1:0])\n\
                     2'd0: b = 4'd1;\n\
                     2'd1: b = 4'd2;\n\
                     default: b = 4'd0;\n\
                 endcase\n\
                 a = a + 1;\n\
             end\n\
         end\n\
         endmodule",
    );
    assert!(!info.blocks.is_empty(), "while + case 不片错");
}

// ================================================================
// CFGInfo 元数据
// ================================================================

#[test]
fn cfg_info_block_count() {
    let info = build_cfg(
        "module m;\n\
         logic a, cond, b, c;\n\
         always_comb begin\n\
             if (cond) a = b;\n\
             else a = c;\n\
         end\n\
         endmodule",
    );
    assert_eq!(info.block_count() as usize, info.blocks.len());
}

#[test]
fn get_block_by_id() {
    let info = build_cfg(
        "module m;\n\
         logic a;\n\
         always_comb a = 1'b1;\n\
         endmodule",
    );
    let first_id = info.blocks[0].id;
    let got = info.get_block(first_id);
    assert!(got.is_some(), "get_block 应返回存在的块的引用");
}
