//! 网络类型（net types）测试
//!
//! 覆盖：wire 声明（含向量）、连续赋值到 wire、输入端口隐式 wire、
//! 同模块内 wire/logic 交互、reg 与 logic 等价

use hdlsim::driver::sema_check;

// ── wire 声明与赋值 ───────────────────────────────────

#[test]
fn wire_scalar() {
    let out = sema_check(
        r#"
module m;
    wire a;
    assign a = 1'b1;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

#[test]
fn wire_vector_8bit() {
    let out = sema_check(
        r#"
module m;
    wire [7:0] data;
    assign data = 8'hFF;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

#[test]
fn wire_vector_32bit() {
    let out = sema_check(
        r#"
module m;
    wire [31:0] bus;
    assign bus = 32'hDEAD_BEEF;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

// ── wire 互连 ────────────────────────────────────────

#[test]
fn wire_to_wire_assignment() {
    let out = sema_check(
        r#"
module m;
    wire [7:0] a, b;
    assign a = b;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

// ── 输入端口隐式 wire 行为 ────────────────────────────

#[test]
fn input_port_as_wire_read() {
    let out = sema_check(
        r#"
module m(input logic clk, input logic rst_n);
    wire internal;
    assign internal = clk & rst_n;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

// ── wire 向量 bit-select ─────────────────────────────

#[test]
fn wire_bit_select_assign() {
    let out = sema_check(
        r#"
module m;
    wire [7:0] data;
    wire bit0;
    assign bit0 = data[0];
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

// ── wire part-select ──────────────────────────────────

#[test]
fn wire_part_select_assign() {
    let out = sema_check(
        r#"
module m;
    wire [7:0] data;
    wire [3:0] nibble;
    assign nibble = data[3:0];
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

// ── 重定义 wire ──────────────────────────────────────

#[test]
fn wire_redefined() {
    let out = sema_check(
        r#"
module m;
    wire a;
    wire a;
endmodule
"#,
    );
    assert!(!out.ok());
}

// ── logic 作为寄存器类型 ──────────────────────────────

#[test]
fn logic_in_proc_block() {
    let out = sema_check(
        r#"
module m;
    logic clk;
    logic [3:0] cnt;
    always_ff @(posedge clk) begin
        cnt <= cnt + 1;
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}
