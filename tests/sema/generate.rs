//! generate 块：generate for / if / case
//! SystemVerilog 中 generate 块用于参数化构造硬件

use hdlsim::driver::sema_check;

// ==================== generate for ====================

#[test]
#[ignore = "sema gap: generate for 需要 genvar 常量求值与展开（HIR 阶段）"]
fn test_generate_for() {
    let src = r#"
    module m;
        genvar i;
        generate
            for (i = 0; i < 4; i = i + 1) begin : gen_loop
                logic x;
                assign x = 1'b0;
            end
        endgenerate
    endmodule
    "#;
    let out = sema_check(src);
    // generate 展开是 HIR 的工作，sema 至少应解析不崩溃
    assert!(
        out.parse_errors().is_empty(),
        "parse errors: {:?}",
        out.parse_errors()
    );
}

// ==================== generate if ====================

#[test]
#[ignore = "sema gap: generate if 需要常量条件求值（HIR 阶段）"]
fn test_generate_if() {
    let src = r#"
    module m #(parameter int W = 8);
        generate
            if (W == 8) begin : w8
                logic [7:0] r;
            end else begin : w16
                logic [15:0] r;
            end
        endgenerate
    endmodule
    "#;
    let out = sema_check(src);
    assert!(
        out.parse_errors().is_empty(),
        "parse errors: {:?}",
        out.parse_errors()
    );
}

// ==================== generate case ====================

#[test]
#[ignore = "sema gap: generate case 需要常量条件求值（HIR 阶段）"]
fn test_generate_case() {
    let src = r#"
    module m #(parameter int W = 8);
        generate
            case (W)
                8: begin : w8
                    logic [7:0] r;
                end
                16: begin : w16
                    logic [15:0] r;
                end
                default: begin : w_other
                    logic [31:0] r;
                end
            endcase
        endgenerate
    endmodule
    "#;
    let out = sema_check(src);
    assert!(
        out.parse_errors().is_empty(),
        "parse errors: {:?}",
        out.parse_errors()
    );
}

// ==================== genvar 声明 ====================

#[test]
fn test_genvar_declaration() {
    let src = r#"
    module m;
        genvar i, j;
    endmodule
    "#;
    let out = sema_check(src);
    assert!(out.ok(), "errors: {:?}", out.sema_errors());
}
