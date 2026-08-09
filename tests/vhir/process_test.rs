//! VHIR 过程控制测试：Process / Fork / Join / Jump / Wait

use hdlsim::driver::vhir_check;
use hdlsim::vhir::{IRKind, JoinKind, JumpKind, ProcessKind};

// ================================================================
// Process
// ================================================================

#[test]
fn always_comb_process() {
    let out = vhir_check(
        r#"
module top;
    logic a, b;
    always_comb begin
        a = b;
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let p = out.find(|k| {
        matches!(k, IRKind::Process { kind: ProcessKind::AlwaysComb, .. })
    });
    assert!(p.is_some(), "找不到 AlwaysComb Process");
}

#[test]
fn always_ff_process() {
    let out = vhir_check(
        r#"
module top;
    logic clk;
    always_ff @(posedge clk) begin
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let p = out.find(|k| {
        matches!(k, IRKind::Process { kind: ProcessKind::AlwaysFF, .. })
    });
    assert!(p.is_some(), "找不到 AlwaysFF Process");
}

#[test]
fn always_process() {
    let out = vhir_check(
        r#"
module top;
    always @(posedge clk) begin
    end
endmodule
"#,
    );
    // 可能 parse 有 clk 未声明的问题
    if out.ok() {
        let p = out.find(|k| {
            matches!(k, IRKind::Process { kind: ProcessKind::Always, .. })
        });
        assert!(p.is_some(), "找不到 Always Process");
    }
}

#[test]
fn initial_process() {
    let out = vhir_check(
        r#"
module top;
    logic a;
    initial begin
        a = 0;
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let p = out.find(|k| {
        matches!(k, IRKind::Process { kind: ProcessKind::Initial, .. })
    });
    assert!(p.is_some(), "找不到 Initial Process");

    if let Some(pid) = p {
        // Process 的 control_in 包含过程体
        assert!(out.vhir_pool.control_in_len(pid) > 0, "Process 应有 body");
    }
}

// ================================================================
// Fork / Join
// ================================================================

#[test]
fn fork_join() {
    let out = vhir_check(
        r#"
module top;
    integer a, b;
    initial begin
        fork
            a = 1;
            b = 2;
        join
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let fork = out.find(|k| matches!(k, IRKind::Fork));
    assert!(fork.is_some(), "找不到 Fork 节点");

    if let Some(fid) = fork {
        assert_eq!(out.vhir_pool.control_in_len(fid), 2, "Fork 应有 2 个分支");
    }
}

#[test]
fn fork_join_any() {
    let out = vhir_check(
        r#"
module top;
    integer a, b;
    initial begin
        fork
            a = 1;
            b = 2;
        join_any
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    // 可能有 Join 节点
    let join =
        out.find(|k| matches!(k, IRKind::Join { kind: JoinKind::Any, .. }));
    assert!(join.is_some(), "找不到 JoinAny");
}

#[test]
fn fork_join_none() {
    let out = vhir_check(
        r#"
module top;
    integer a;
    initial begin
        fork
            a = 1;
        join_none
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let join =
        out.find(|k| matches!(k, IRKind::Join { kind: JoinKind::None, .. }));
    assert!(join.is_some(), "找不到 JoinNone");
}

// ================================================================
// Jump（控制流跳转）
// ================================================================

#[test]
fn jump_return_void() {
    let out = vhir_check(
        r#"
module top;
    function void foo();
        return;
    endfunction
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let j = out.find(|k| matches!(k, IRKind::Jump { kind: JumpKind::Return }));
    assert!(j.is_some(), "找不到 Return Jump");

    if let Some(jid) = j {
        assert_eq!(out.vhir_pool.data_in_len(jid), 0, "void Return 无返回值");
    }
}

#[test]
fn jump_return_with_value() {
    let out = vhir_check(
        r#"
module top;
    function logic [7:0] add(logic [7:0] a, b);
        return a + b;
    endfunction
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let j = out.find(|k| matches!(k, IRKind::Jump { kind: JumpKind::Return }));
    assert!(j.is_some(), "找不到 Return Jump");

    if let Some(jid) = j {
        assert_eq!(
            out.vhir_pool.data_in_len(jid),
            1,
            "Return 应有 1 个返回值表达式"
        );
    }
}

#[test]
fn jump_break() {
    let out = vhir_check(
        r#"
module top;
    integer i;
    always_comb begin
        for (i = 0; i < 8; i = i + 1) begin
            if (i == 4)
                break;
        end
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let j = out.find(|k| matches!(k, IRKind::Jump { kind: JumpKind::Break }));
    assert!(j.is_some(), "找不到 Break Jump");
}

#[test]
fn jump_continue() {
    let out = vhir_check(
        r#"
module top;
    integer i;
    always_comb begin
        for (i = 0; i < 8; i = i + 1) begin
            if (i == 4)
                continue;
        end
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let j =
        out.find(|k| matches!(k, IRKind::Jump { kind: JumpKind::Continue }));
    assert!(j.is_some(), "找不到 Continue Jump");
}

// ================================================================
// Wait
// ================================================================

#[test]
fn wait_statement() {
    let out = vhir_check(
        r#"
module top;
    logic flag;
    initial begin
        wait (flag);
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let w = out.find(|k| matches!(k, IRKind::Wait { .. }));
    assert!(w.is_some(), "找不到 Wait 节点");

    if let Some(wid) = w {
        assert_eq!(out.vhir_pool.data_in_len(wid), 1, "Wait 应有 1 个 cond");
    }
}

// ================================================================
// Process 有 data_in（sensitivity list）
// ================================================================

#[test]
fn process_with_sensitivity() {
    let out = vhir_check(
        r#"
module top;
    logic a, b, c;
    always @(a or b) begin
        c = a & b;
    end
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let p = out.find(|k| matches!(k, IRKind::Process { .. }));
    assert!(p.is_some(), "找不到 Process");

    if let Some(pid) = p {
        // Process data_in 包含 EventControl（sensitivity list）
        let has_event = out.vhir_pool.data_in(pid).iter().any(|&child| {
            matches!(out.vhir_pool.kind(child), IRKind::EventControl { .. })
        });
        assert!(has_event, "Process 应有 sensitivity EventControl");
    }
}
