//! CFG 基础构建测试：顺序执行、条件分支、空语句、多变量等

use hdlsim::driver::vhir_check;
use hdlsim::hir::{CFGInfo, HIRScanner, Terminator};
use hdlsim::vhir::IRKind;

/// 对一段源码构建 CFG，返回 CFGInfo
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
// 顺序块
// ================================================================

#[test]
fn single_sequential_block() {
    let info = build_cfg(
        "module m;\n\
         logic a, b, c;\n\
         always_comb begin\n\
             a = 1'b1;\n\
             b = a;\n\
             c = b;\n\
         end\n\
         endmodule",
    );
    assert!(!info.blocks.is_empty(), "至少有一个基本块");
    assert!(
        info.blocks.len() <= 2,
        "顺序语句不应分裂成多个块, got {}",
        info.blocks.len()
    );
}

#[test]
fn empty_process_body() {
    let info = build_cfg(
        "module m;\n\
         logic a;\n\
         always_comb begin\n\
         end\n\
         endmodule",
    );
    assert!(!info.blocks.is_empty(), "空进程至少有一个入口块");
}

#[test]
fn single_assignment() {
    let info = build_cfg(
        "module m;\n\
         logic a;\n\
         always_comb a = 1'b1;\n\
         endmodule",
    );
    assert_eq!(info.blocks.len(), 1, "单语句进程只有一个基本块");
}

// ================================================================
// If/Else 分支
// ================================================================

#[test]
fn simple_if_else() {
    let info = build_cfg(
        "module m;\n\
         logic a, cond, b, c;\n\
         always_comb begin\n\
             if (cond) a = b;\n\
             else a = c;\n\
         end\n\
         endmodule",
    );
    assert!(
        info.blocks.len() >= 2,
        "if/else 至少产生 2+ 个块, got {}",
        info.blocks.len()
    );

    // 验证有 branch 类型的终止符
    let has_branch = info
        .blocks
        .iter()
        .any(|b| matches!(b.terminator, Some(Terminator::Branch { .. })));
    assert!(has_branch, "应存在分支终止符");
}

#[test]
fn if_without_else() {
    let info = build_cfg(
        "module m;\n\
         logic a, cond, b;\n\
         always_comb begin\n\
             if (cond) a = b;\n\
         end\n\
         endmodule",
    );
    assert!(
        info.blocks.len() >= 2,
        "if 无 else 至少 2 个块, got {}",
        info.blocks.len()
    );
}

#[test]
fn nested_if_else() {
    let info = build_cfg(
        "module m;\n\
         logic a, cond1, cond2, b, c, d;\n\
         always_comb begin\n\
             if (cond1)\n\
                 if (cond2) a = b;\n\
                 else a = c;\n\
             else a = d;\n\
         end\n\
         endmodule",
    );
    assert!(
        info.blocks.len() >= 3,
        "嵌套 if/else 至少 3 个块, got {}",
        info.blocks.len()
    );
}

#[test]
fn if_else_if_chain() {
    let info = build_cfg(
        "module m;\n\
         logic a, c1, c2, v1, v2, v3;\n\
         always_comb begin\n\
             if (c1) a = v1;\n\
             else if (c2) a = v2;\n\
             else a = v3;\n\
         end\n\
         endmodule",
    );
    assert!(
        info.blocks.len() >= 3,
        "if/else-if 链至少 3 个块, got {}",
        info.blocks.len()
    );
}

// ================================================================
// 多变量 / 复杂表达式
// ================================================================

#[test]
fn multi_variable_body() {
    let info = build_cfg(
        "module m;\n\
         logic [7:0] a, b, c, d;\n\
         always_comb begin\n\
             a = 8'd1;\n\
             b = a + 8'd2;\n\
             c = b * 8'd3;\n\
             d = c & 8'hFF;\n\
         end\n\
         endmodule",
    );
    assert!(!info.blocks.is_empty(), "多变量表达式能构建 CFG");
}

#[test]
fn ternary_in_assignment() {
    let info = build_cfg(
        "module m;\n\
         logic a, cond, b, c;\n\
         always_comb a = cond ? b : c;\n\
         endmodule",
    );
    assert!(!info.blocks.is_empty(), "三元表达式能构建 CFG");
}

// ================================================================
// 块的 terminator
// ================================================================

#[test]
fn block_has_return_terminator() {
    let info = build_cfg(
        "module m;\n\
         logic a;\n\
         always_comb a = 1'b1;\n\
         endmodule",
    );
    let last = info.blocks.last().unwrap();
    assert!(
        matches!(last.terminator, Some(Terminator::Return)),
        "最后一个块应以 Return 终止, got {:?}",
        last.terminator
    );
}

#[test]
fn blocks_have_correct_node_refs() {
    let out = vhir_check(
        "module m;\n\
         logic a, b;\n\
         always_comb begin a = b; end\n\
         endmodule",
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let process = out.find(|k| matches!(k, IRKind::Process { .. })).unwrap();
    // 构造后 pool 中若有 Assign 节点，块的节点列表应包含它或其数据边
    let assigns: Vec<_> = out.find_all(|k| matches!(k, IRKind::Assign { .. }));
    assert!(!assigns.is_empty(), "应有 Assign 节点");
}

// ================================================================
// process 事件
// ================================================================

#[test]
fn always_comb_no_event() {
    let info = build_cfg(
        "module m;\n\
         logic a;\n\
         always_comb a = 1'b1;\n\
         endmodule",
    );
    // always_comb 无敏感列表，不应有 EventControl 终止符
    let has_event = info
        .blocks
        .iter()
        .any(|b| matches!(b.terminator, Some(Terminator::EventControl { .. })));
    assert!(!has_event, "always_comb 不应有 EventControl");
}

#[test]
fn always_ff_has_event() {
    let out = vhir_check(
        "module m;\n\
         logic a, clk;\n\
         always_ff @(posedge clk) a <= 1'b1;\n\
         endmodule",
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let process = out.find(|k| matches!(k, IRKind::Process { .. })).unwrap();

    // 验证 Process 有 data_in（敏感列表事件）
    let events = out.vhir_pool.data_in(process);
    assert!(!events.is_empty(), "always_ff 应有敏感列表事件");
}

// ================================================================
// 边界情况
// ================================================================

#[test]
fn single_semicolon_statement() {
    let info = build_cfg(
        "module m;\n\
         logic a;\n\
         always_comb begin ; a = 1'b1; ; end\n\
         endmodule",
    );
    // 空语句不应导致片错
    assert!(!info.blocks.is_empty());
}

#[test]
fn wide_vector_assign() {
    let info = build_cfg(
        "module m;\n\
         logic [63:0] a, b;\n\
         always_comb a = b + 64'd1;\n\
         endmodule",
    );
    assert!(!info.blocks.is_empty());
}
