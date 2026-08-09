//! 边界条件测试：Function / Task 声明的 VHIR 结构。
//!
//! 目标：
//! 1. Function 产生 `IRKind::Function`，Task 同样（return_ty == INVALID）。
//! 2. 形参前部节点为 `IRKind::Param`，可通过 param_cnt 区分。
//! 3. 函数体语句正常出现在 data_in 中。
//! 4. 空参数 / 空函数体 / 多函数 / 嵌套调用。

use hdlsim::base::TypeId;
use hdlsim::driver::vhir_check;
use hdlsim::vhir::{IRKind, PortDirection};

// ─── Function ────────────────────────────────────────────────────────

#[test]
fn func_empty_body() {
    let out = vhir_check("module t; function int f(); endfunction endmodule");
    assert!(out.ok());
    let f = out.find(|k| matches!(k, IRKind::Function { .. }));
    assert!(f.is_some(), "空函数体也应生成 Function 节点");
}

#[test]
fn func_no_params() {
    let out = vhir_check(
        "module t; function int id(); return 0; endfunction endmodule",
    );
    assert!(out.ok());
    let f = out.find(|k| matches!(k, IRKind::Function { .. })).unwrap();
    let kind = out.vhir_pool.kind(f);
    if let IRKind::Function { param_cnt, .. } = kind {
        assert_eq!(*param_cnt, 0, "无形参时 param_cnt == 0");
    } else {
        unreachable!();
    }
}

#[test]
fn func_one_param() {
    let out = vhir_check(
        "module t; function int twice(input int x); return x * 2; endfunction endmodule",
    );
    assert!(out.ok());

    let f = out.find(|k| matches!(k, IRKind::Function { .. })).unwrap();
    let kind = out.vhir_pool.kind(f);
    if let IRKind::Function { param_cnt, .. } = kind {
        assert_eq!(*param_cnt, 1);
    } else {
        unreachable!();
    }

    let children = out.vhir_pool.data_in(f);
    assert_eq!(children.len(), 2, "1 param + 1 return stmt");
    let p = out.vhir_pool.kind(children[0]);
    assert!(
        matches!(p, IRKind::Param { direction: PortDirection::Input, .. }),
        "第一个子节点应为 Param(Input)"
    );
}

#[test]
fn func_multi_param() {
    let out = vhir_check(
        "module t; function int sum(input int a, input int b, input int c); return a + b + c; endfunction endmodule",
    );
    assert!(out.ok());

    let f = out.find(|k| matches!(k, IRKind::Function { .. })).unwrap();
    let kind = out.vhir_pool.kind(f);
    if let IRKind::Function { param_cnt, .. } = kind {
        assert_eq!(*param_cnt, 3, "3 个形参");
    } else {
        unreachable!();
    }
}

#[test]
fn func_output_param() {
    let out = vhir_check(
        "module t; function void copy(input int x, output int y); y = x; endfunction endmodule",
    );
    assert!(out.ok());

    let f = out.find(|k| matches!(k, IRKind::Function { .. })).unwrap();
    let children = out.vhir_pool.data_in(f);
    assert!(children.len() >= 2);

    let p1 = out.vhir_pool.kind(children[1]);
    assert!(
        matches!(p1, IRKind::Param { direction: PortDirection::Output, .. }),
        "output 参数应有 Output 方向"
    );
}

#[test]
fn func_return_ty_int() {
    let out = vhir_check(
        "module t; function int add(input int a, input int b); return a + b; endfunction endmodule",
    );
    assert!(out.ok());

    let f = out.find(|k| matches!(k, IRKind::Function { .. })).unwrap();
    let kind = out.vhir_pool.kind(f);
    if let IRKind::Function { return_ty, .. } = kind {
        assert_ne!(
            *return_ty,
            TypeId::INVALID,
            "int 函数 return_ty 不为 INVALID"
        );
    }
}

#[test]
fn func_void_return() {
    let out = vhir_check(
        "module t; function void print(input int v); endfunction endmodule",
    );
    assert!(out.ok());

    let f = out.find(|k| matches!(k, IRKind::Function { .. })).unwrap();
    let kind = out.vhir_pool.kind(f);
    if let IRKind::Function { return_ty, .. } = kind {
        assert!(
            return_ty.is_valid(),
            "void 函数返回真实的 void 类型（不是 INVALID）"
        );
    }
}

#[test]
fn func_automatic() {
    let out = vhir_check(
        "module t; function automatic int fact(input int n); if (n <= 1) return 1; else return n * fact(n - 1); endfunction endmodule",
    );
    assert!(out.ok());

    let f = out.find(|k| matches!(k, IRKind::Function { .. })).unwrap();
    let kind = out.vhir_pool.kind(f);
    if let IRKind::Function { automatic, .. } = kind {
        assert!(*automatic, "automatic 函数 automatic == true");
    }
}

// ─── Task ────────────────────────────────────────────────────────────

#[test]
fn task_basic() {
    let out = vhir_check("module t; task clr(); endtask endmodule");
    assert!(out.ok());

    let f = out.find(|k| matches!(k, IRKind::Function { .. })).unwrap();
    let kind = out.vhir_pool.kind(f);
    if let IRKind::Function { return_ty, param_cnt, .. } = kind {
        assert_eq!(*return_ty, TypeId::INVALID, "task 的 return_ty == INVALID");
        assert_eq!(*param_cnt, 0);
    }
}

#[test]
fn task_with_stmts() {
    let out = vhir_check(
        "module t; logic a; task toggle(); a = ~a; endtask endmodule",
    );
    assert!(out.ok());

    let f = out.find(|k| matches!(k, IRKind::Function { .. })).unwrap();
    let kind = out.vhir_pool.kind(f);
    let param_cnt = if let IRKind::Function { param_cnt, .. } = kind {
        *param_cnt
    } else {
        unreachable!()
    };
    let children = out.vhir_pool.data_in(f);
    assert_eq!(children.len(), 1, "1 stmt, 0 params");
    assert_eq!(param_cnt, 0);
}

#[test]
fn task_with_params() {
    let out =
        vhir_check("module t; task drive(input int v); endtask endmodule");
    assert!(out.ok());

    let f = out.find(|k| matches!(k, IRKind::Function { .. })).unwrap();
    let children = out.vhir_pool.data_in(f);
    assert_eq!(children.len(), 1, "1 param, 0 stmts");

    let p = out.vhir_pool.kind(children[0]);
    assert!(matches!(p, IRKind::Param { .. }));
}

// ─── 多函数 / 多任务 ─────────────────────────────────────────────────

#[test]
fn multiple_funcs() {
    let out = vhir_check(
        "module t;
            function int f1(); return 1; endfunction
            function int f2(); return 2; endfunction
            function int f3(); return 3; endfunction
        endmodule",
    );
    assert!(out.ok());

    let funcs = out.find_all(|k| matches!(k, IRKind::Function { .. }));
    assert_eq!(funcs.len(), 3, "3 个 Function 节点");
}

#[test]
fn mixed_func_task() {
    let out = vhir_check(
        "module t;
            function int calc(input int x); return x + 1; endfunction
            task log(input int v); endtask
        endmodule",
    );
    assert!(out.ok());

    let funcs = out.find_all(|k| matches!(k, IRKind::Function { .. }));
    assert_eq!(funcs.len(), 2, "1 function + 1 task == 2 Function 节点");
}

#[test]
fn func_with_local_var() {
    let out = vhir_check(
        "module t;
            function int sum(input int a, input int b);
                int tmp;
                tmp = a + b;
                return tmp;
            endfunction
        endmodule",
    );
    assert!(out.ok());

    let f = out.find(|k| matches!(k, IRKind::Function { .. })).unwrap();
    let children = out.vhir_pool.data_in(f);
    // 2 params + local var decl + assign + return = 至少 5 个节点
    assert!(children.len() >= 4, "params + local var decl + assign + return");

    let has_assign = children
        .iter()
        .any(|&id| matches!(out.vhir_pool.kind(id), IRKind::Assign { .. }));
    assert!(has_assign, "函数体内应有 Assign 节点");
}

#[test]
fn func_with_return_jump() {
    let out = vhir_check(
        "module t; function int get(); return 42; endfunction endmodule",
    );
    assert!(out.ok());

    let jumps = out.find_all(|k| {
        matches!(k, IRKind::Jump { kind: hdlsim::vhir::JumpKind::Return, .. })
    });
    assert!(!jumps.is_empty(), "应有 Jump::Return 节点");
}

// ─── 空参数边界 ──────────────────────────────────────────────────────

#[test]
fn func_param_default_direction() {
    let out = vhir_check(
        "module t; function int plus(int a, int b); return a + b; endfunction endmodule",
    );
    assert!(out.ok());

    let f = out.find(|k| matches!(k, IRKind::Function { .. })).unwrap();
    let children = out.vhir_pool.data_in(f);
    if children.len() >= 2 {
        let p0 = out.vhir_pool.kind(children[0]);
        assert!(
            matches!(p0, IRKind::Param { direction: PortDirection::Input, .. }),
            "无 direction 默认为 Input"
        );
    }
}

#[test]
fn func_param_no_type() {
    let out = vhir_check(
        "module t; function int f(input a); return a; endfunction endmodule",
    );
    assert!(out.ok());
    // 不 crash 即为 pass
}

// ─── 其他边界 ────────────────────────────────────────────────────────

#[test]
fn func_call_within_module_body() {
    // 函数在模块体中被调用（非过程内调用，此处仅验证 sema 不报错）
    let out = vhir_check(
        "module t;
            function int addf(input int a, input int b);
                return a + b;
            endfunction
            int result;
            always_comb result = addf(2, 3);
        endmodule",
    );
    assert!(out.ok());
    let calls = out.find_all(|k| matches!(k, IRKind::Call { .. }));
    assert!(!calls.is_empty(), "函数调用应生成 Call 节点");
}

#[test]
fn func_no_body_at_all() {
    // 空函数声明（extern 风格，可能被当作 forward declaration）
    // 此处只验证不会 panic
    let out = vhir_check("module t; function int f(); endfunction endmodule");
    assert!(out.ok());

    let f = out.find(|k| matches!(k, IRKind::Function { .. }));
    assert!(f.is_some());
}

#[test]
fn task_automatic() {
    // 自动存储 class task
    let out = vhir_check("module t; task automatic show(); endtask endmodule");
    assert!(out.ok());

    let f = out.find(|k| matches!(k, IRKind::Function { .. })).unwrap();
    let kind = out.vhir_pool.kind(f);
    if let IRKind::Function { automatic, .. } = kind {
        assert!(*automatic, "automatic task automatic == true");
    }
}

#[test]
fn func_in_class() {
    // 类方法（可能有不同的 sema 路径）
    let out = vhir_check(
        "module t;
            class Foo;
                function int val();
                    return 10;
                endfunction
            endclass
        endmodule",
    );
    // 类内部的函数声明在 class_item 路径中，不一定进入 build_decl
    // 至少确保不 crash
    assert!(!out.vhir_pool.iter().next().is_none(), "至少有模块节点");
}
