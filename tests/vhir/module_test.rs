//! VHIR module 结构测试：Module / Port / Signal / Instance / Connection

use hdlsim::driver::vhir_check;
use hdlsim::vhir::{IRKind, NodeId, PortDirection};

// ================================================================
// 辅助
// ================================================================

fn first_module(out: &hdlsim::driver::VhirTestOutput) -> NodeId {
    assert!(!out.module_ids.is_empty(), "没有顶层 module");
    out.module_ids[0]
}

// ================================================================
// Module 基础结构
// ================================================================

#[test]
fn empty_module() {
    let out = vhir_check("module top; endmodule");
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());
    assert!(!out.module_ids.is_empty());

    let m = first_module(&out);
    let kind = out.vhir_pool.kind(m);
    assert!(
        matches!(kind, IRKind::Module { .. }),
        "expected Module, got {:?}",
        kind
    );
    // port_cnt=0, signal_cnt=0
    assert_eq!(out.vhir_pool.data_in_len(m), 0);
}

#[test]
fn module_with_ports() {
    let out =
        vhir_check("module top(input logic a, output logic b); endmodule");
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let m = first_module(&out);
    let kind = out.vhir_pool.kind(m);
    if let IRKind::Module { port_cnt, .. } = kind {
        assert_eq!(*port_cnt, 2, "expected 2 ports");
    } else {
        panic!("not a Module");
    }
    // data_in[0..port_cnt] 是 port 节点
    assert!(out.vhir_pool.data_in_len(m) >= 2);

    // 检查 port 节点
    let ports: Vec<NodeId> = out.vhir_pool.data_in(m).to_vec();
    assert!(ports.len() >= 2);

    // 第一个是 input（Port 有 direction 字段）
    for &pid in &ports[..2] {
        if let IRKind::Port { direction, .. } = out.vhir_pool.kind(pid) {
            assert!(matches!(
                direction,
                PortDirection::Input | PortDirection::Output
            ));
        } else {
            panic!("expected Port, got {:?}", out.vhir_pool.kind(pid));
        }
    }
}

#[test]
fn module_with_signal_decl() {
    let out = vhir_check("module top; logic [7:0] a; logic b; endmodule");
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    let m = first_module(&out);
    let kind = out.vhir_pool.kind(m);
    if let IRKind::Module { signal_cnt, .. } = kind {
        assert_eq!(*signal_cnt, 2, "expected 2 signals");
    } else {
        panic!("not a Module");
    }
}

#[test]
fn module_with_instance() {
    let out = vhir_check(
        r#"
module sub(input logic a, output logic b);
    assign b = a;
endmodule
module top;
    logic x, y;
    sub u0(.a(x), .b(y));
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());

    // top 模块应有 Instance 节点
    let top_ids: Vec<_> = out.find_all(|k| matches!(k, IRKind::Module { .. }));
    assert!(top_ids.len() >= 2, "expected at least 2 modules");

    // 找含 Instance 的模块
    let top = top_ids.into_iter().find(|&mid| {
        out.vhir_pool.data_in(mid).iter().any(|&child| {
            matches!(out.vhir_pool.kind(child), IRKind::Instance { .. })
        })
    });
    assert!(top.is_some(), "找不到含 Instance 的模块");

    // 验证 Instance 子节点
    let inst = out.find(|k| matches!(k, IRKind::Instance { .. }));
    assert!(inst.is_some(), "找不到 Instance 节点");

    if let Some(inst_id) = inst {
        // Instance data_in 应含 Connection 子节点
        let conns: Vec<_> = out
            .vhir_pool
            .data_in(inst_id)
            .iter()
            .filter(|&&c| {
                matches!(out.vhir_pool.kind(c), IRKind::Connection { .. })
            })
            .collect();
        assert!(!conns.is_empty(), "Instance 应有 Connection 子节点");
    }
}
