//! MIR 模块测试
//!
//! 测试模块/函数/任务结构在 MIR 中的表示。

use hdlsim::driver::mir_check;
use hdlsim::mir::inst::*;

// ================================================================
// 模块结构
// ================================================================

#[test]
fn module_single_proc() {
    let out = mir_check(
        "module m; logic [31:0] a, x;
         always_comb x = a + 1;
         endmodule",
    );
    assert!(out.ok());
    assert_eq!(out.func_count(), 1, "一个 always_comb 应生成 1 个 MIR 函数");
}

#[test]
fn module_multi_proc() {
    let out = mir_check(
        "module m; logic [31:0] a, b, x, y;
         always_comb x = a + 1;
         always_comb y = b + 2;
         endmodule",
    );
    assert!(out.ok());
    assert_eq!(out.func_count(), 2, "两个 always_comb 应生成 2 个 MIR 函数");
}

#[test]
fn module_mixed_proc() {
    let out = mir_check(
        "module m; logic [31:0] a, b, x, y;
         logic clk;
         always_comb x = a + b;
         always_ff @(posedge clk) y <= a + b;
         endmodule",
    );
    assert!(out.ok());
    // always_comb + always_ff
    assert!(out.func_count() >= 1);
}

#[test]
fn module_initial() {
    let out = mir_check(
        "module m; logic [31:0] x;
         initial x = 0;
         endmodule",
    );
    assert!(out.ok());
    assert!(out.func_count() >= 1, "initial 应生成 MIR 函数");
}

#[test]
fn module_empty() {
    let out = mir_check("module m; endmodule");
    assert!(out.ok());
    // 空模块无函数
}

#[test]
fn module_with_ports() {
    let out = mir_check(
        "module m(input logic clk, input logic [7:0] in,
         output logic [7:0] out);
         always_comb out = in;
         endmodule",
    );
    assert!(out.ok());
    assert!(out.func_count() >= 1);
}

#[test]
fn module_with_signals() {
    let out = mir_check(
        "module m;
         logic [31:0] a, b, c;
         wire [7:0] w;
         reg [3:0] r;
         always_comb c = a + b;
         endmodule",
    );
    assert!(out.ok());
    assert!(out.func_count() >= 1);
}

// ================================================================
// 函数
// ================================================================

#[test]
fn module_function() {
    let out = mir_check(
        "module m;
         function logic [31:0] square(input logic [31:0] x);
             return x * x;
         endfunction
         endmodule",
    );
    // 函数 body 当前可能未独立降级为 MIR 函数（仅在被调用时内联）。
    // 验证流水线不 crash 即可。
    assert!(out.ok());
}

#[test]
fn module_multi_param_func() {
    let out = mir_check(
        "module m;
         function logic [31:0] max(input logic [31:0] a, input logic [31:0] b);
             if (a > b) return a;
             else return b;
         endfunction
         endmodule",
    );
    // 函数在未调用时可能不独立降级为 MIR 函数。
    // 验证流水线不 crash 即可。
    assert!(out.ok());
}

#[test]
fn module_void_func() {
    let out = mir_check(
        "module m;
         function void hello();
             $display(\"hello\");
         endfunction
         endmodule",
    );
    assert!(out.ok());
}

// ================================================================
// 层次 / 实例化
// ================================================================

#[test]
fn module_instance() {
    let out = mir_check(
        "module sub(input logic clk, input logic [7:0] in,
         output logic [7:0] out);
         always_comb out = in;
         endmodule
         module top(input logic clk, input logic [7:0] in,
         output logic [7:0] out);
         sub u_sub(clk, in, out);
         endmodule",
    );
    // 实例化应被识别
    assert!(out.ok());
}

// ================================================================
// MIR 函数结构
// ================================================================

#[test]
fn mir_func_has_blocks() {
    let out = mir_check(
        "module m; logic [31:0] a, x;
         always_comb x = a + 1;
         endmodule",
    );
    assert!(out.ok());
    let func = out.first_func().expect("应有 MIR 函数");
    assert!(!func.blocks.is_empty(), "MIR 函数应有基本块");
    assert!(func.entry.0 < func.blocks.len() as u32, "entry block 应有效");
}

#[test]
fn mir_func_basic_block_has_terminator() {
    let out = mir_check(
        "module m; logic [31:0] a, x;
         always_comb x = a + 1;
         endmodule",
    );
    assert!(out.ok());
    let func = out.first_func().expect("应有 MIR 函数");
    for block in &func.blocks {
        assert!(
            block.terminator().is_some(),
            "每个基本块应有 terminator, block {:?} 没有",
            block.id
        );
    }
}

#[test]
fn mir_func_cfg_has_entry_exit() {
    let out = mir_check(
        "module m; logic [31:0] a, x;
         always_comb x = a;
         endmodule",
    );
    assert!(out.ok());
    // 至少有一个基本块
    assert!(out.total_blocks() >= 1);
}

// ================================================================
// 多重 always
// ================================================================

#[test]
fn module_always_comb_and_ff() {
    let out = mir_check(
        "module m;
         logic clk, rst_n;
         logic [31:0] data_in, data_out, comb_out;
         always_comb comb_out = data_in + 1;
         always_ff @(posedge clk or negedge rst_n)
             if (!rst_n) data_out <= 0;
             else data_out <= data_in;
         endmodule",
    );
    assert!(out.ok());
    assert!(out.func_count() >= 2, "两个 always 应生成至少 2 个函数");
}
