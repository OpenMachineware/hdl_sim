//! 接口（interface / modport）测试
//!
//! 覆盖：interface 声明、modport 定义、clocking 块、
//! interface 信号声明

use hdlsim::driver::sema_check;

// ── 基础 interface ────────────────────────────────────

#[test]
fn basic_interface() {
    let out = sema_check(
        r#"
interface bus_if;
    logic req;
    logic [7:0] addr;
    logic ack;
endinterface
module top;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

#[test]
fn interface_with_modport() {
    let out = sema_check(
        r#"
interface bus_if;
    logic req;
    logic [7:0] addr;
    logic ack;
    modport master(
        output req,
        output addr,
        input ack
    );
    modport slave(
        input req,
        input addr,
        output ack
    );
endinterface
module top;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

#[test]
#[ignore = "parser gap: clocking 块在 interface 内暂未实现"]
fn interface_with_clocking() {
    let out = sema_check(
        r#"
interface bus_if(input logic clk);
    logic req;
    logic [7:0] addr;
    clocking cb @(posedge clk);
        output req;
        output addr;
    endclocking
endinterface
module top;
    logic clk;
    bus_if bf(clk);
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

#[test]
fn interface_with_internal_wires() {
    let out = sema_check(
        r#"
interface mem_if;
    logic clk;
    logic rst_n;
    logic [31:0] addr;
    logic [31:0] wdata;
    wire [31:0] rdata;
    logic wen;
endinterface
module top;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

// ── interface 内类型 ──────────────────────────────────

#[test]
#[ignore = "parser gap: typedef 在 interface 内暂未实现"]
fn interface_with_typedef() {
    let out = sema_check(
        r#"
interface typed_if;
    typedef logic [7:0] byte_t;
    byte_t data;
endinterface
module top;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}
