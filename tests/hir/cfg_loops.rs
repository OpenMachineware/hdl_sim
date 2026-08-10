//! CFG 循环构建测试：while / for / repeat / forever / do-while / 嵌套循环 / break / continue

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
// while 循环
// ================================================================

#[test]
fn while_loop_minimal() {
    let info = build_cfg(
        "module m;\n\
         logic a, cond;\n\
         always_comb begin\n\
             while (cond) a = a + 1;\n\
         end\n\
         endmodule",
    );
    // while: cond_block + body_block + merge_block (最少 3 个)
    assert!(
        info.blocks.len() >= 3,
        "while 循环至少 3 个基本块, got {}",
        info.blocks.len()
    );
}

#[test]
fn while_loop_with_body_block() {
    let info = build_cfg(
        "module m;\n\
         logic [7:0] a;\n\
         always_comb begin\n\
             a = 0;\n\
             while (a < 8'd10) begin\n\
                 a = a + 1;\n\
             end\n\
         end\n\
         endmodule",
    );
    assert!(
        info.blocks.len() >= 3,
        "while + body block 至少 3 块, got {}",
        info.blocks.len()
    );
}

#[test]
fn while_loop_nested() {
    let info = build_cfg(
        "module m;\n\
         logic [7:0] i, j, sum;\n\
         always_comb begin\n\
             i = 0;\n\
             while (i < 8'd4) begin\n\
                 j = 0;\n\
                 while (j < 8'd4) begin\n\
                     sum = sum + 1;\n\
                     j = j + 1;\n\
                 end\n\
                 i = i + 1;\n\
             end\n\
         end\n\
         endmodule",
    );
    assert!(
        info.blocks.len() >= 5,
        "嵌套 while 至少 5 个块, got {}",
        info.blocks.len()
    );
}

// ================================================================
// for 循环
// ================================================================

#[test]
fn for_loop_simple() {
    let info = build_cfg(
        "module m;\n\
         integer i;\n\
         logic [7:0] a;\n\
         always_comb begin\n\
             for (i = 0; i < 32'd8; i = i + 1)\n\
                 a = a + 1;\n\
         end\n\
         endmodule",
    );
    assert!(
        info.blocks.len() >= 4,
        "for 循环: init + cond + body + step, 至少 4 块, got {}",
        info.blocks.len()
    );
}

#[test]
fn for_loop_with_empty_body() {
    let info = build_cfg(
        "module m;\n\
         integer i;\n\
         always_comb begin\n\
             for (i = 0; i < 32'd10; i = i + 1) ;\n\
         end\n\
         endmodule",
    );
    assert!(!info.blocks.is_empty(), "空 body for 循环不片错");
}

#[test]
fn for_loop_without_step() {
    let info = build_cfg(
        "module m;\n\
         integer i;\n\
         logic a;\n\
         always_comb begin\n\
             for (i = 0; i < 32'd8;)\n\
                 a = a ^ 1'b1;\n\
         end\n\
         endmodule",
    );
    assert!(!info.blocks.is_empty(), "无 step 的 for 循环不片错");
}

// ================================================================
// repeat 循环
// ================================================================

#[test]
fn repeat_loop() {
    let info = build_cfg(
        "module m;\n\
         logic [7:0] a;\n\
         always_comb begin\n\
             repeat (8'd4) a = a + 1;\n\
         end\n\
         endmodule",
    );
    assert!(
        info.blocks.len() >= 2,
        "repeat 循环至少 2 个块, got {}",
        info.blocks.len()
    );
}

// ================================================================
// forever 循环
// ================================================================

#[test]
fn forever_loop() {
    let info = build_cfg(
        "module m;\n\
         logic a, b;\n\
         always_comb begin\n\
             forever a = a ^ b;\n\
         end\n\
         endmodule",
    );
    assert!(
        info.blocks.len() >= 2,
        "forever 至少 2 个块, got {}",
        info.blocks.len()
    );
}

// ================================================================
// do-while 循环
// ================================================================

#[test]
fn do_while_loop() {
    let info = build_cfg(
        "module m;\n\
         logic a, cond;\n\
         always_comb begin\n\
             do a = a + 1; while (cond);\n\
         end\n\
         endmodule",
    );
    assert!(
        info.blocks.len() >= 2,
        "do-while 至少 2 个块, got {}",
        info.blocks.len()
    );
}

// ================================================================
// break / continue
// ================================================================

#[test]
fn while_loop_with_break() {
    let info = build_cfg(
        "module m;\n\
         logic [7:0] a, x;\n\
         always_comb begin\n\
             a = 0;\n\
             while (a < 8'd10) begin\n\
                 a = a + 1;\n\
                 if (a == 8'd5) break;\n\
             end\n\
         end\n\
         endmodule",
    );
    assert!(!info.blocks.is_empty(), "while + break 不片错");
}

#[test]
fn while_loop_with_continue() {
    let info = build_cfg(
        "module m;\n\
         logic [7:0] a;\n\
         always_comb begin\n\
             a = 0;\n\
             while (a < 8'd10) begin\n\
                 if (a == 8'd5) begin\n\
                     a = a + 1;\n\
                     continue;\n\
                 end\n\
                 a = a + 1;\n\
             end\n\
         end\n\
         endmodule",
    );
    assert!(!info.blocks.is_empty(), "while + continue 不片错");
}

#[test]
fn for_loop_with_break_continue() {
    let info = build_cfg(
        "module m;\n\
         integer i;\n\
         logic [7:0] a, x;\n\
         always_comb begin\n\
             for (i = 0; i < 32'd8; i = i + 1) begin\n\
                 if (i == 32'd2) continue;\n\
                 if (i == 32'd6) break;\n\
                 a = a + 1;\n\
             end\n\
         end\n\
         endmodule",
    );
    assert!(!info.blocks.is_empty(), "for + break/continue 不片错");
}

// ================================================================
// 循环的 terminator
// ================================================================

#[test]
fn while_loop_has_correct_terminator() {
    let info = build_cfg(
        "module m;\n\
         logic a, cond;\n\
         always_comb begin\n\
             a = 0;\n\
             while (cond) a = a + 1;\n\
             a = 0;\n\
         end\n\
         endmodule",
    );
    // 检查是否有 loop 相关的终止符 (Branch, Jump)
    let has_jump = info.blocks.iter().any(|b| {
        matches!(
            b.terminator,
            Some(Terminator::Branch { .. }) | Some(Terminator::Jump { .. })
        )
    });
    assert!(has_jump, "while 循环应有跳转终止符");

    // 最后一个块应有 Return
    let last = info.blocks.last().unwrap();
    assert!(
        matches!(last.terminator, Some(Terminator::Return)),
        "最后块应以 Return 终止, got {:?}",
        last.terminator
    );
}

// ================================================================
// 边界情况
// ================================================================

#[test]
fn infinite_loop_with_no_exit() {
    let info = build_cfg(
        "module m;\n\
         logic a;\n\
         always_comb begin\n\
             a = 1'b1;\n\
             forever a = ~a;\n\
         end\n\
         endmodule",
    );
    assert!(!info.blocks.is_empty(), "无限循环不片错");
}
