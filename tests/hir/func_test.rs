// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu & HDLSim Contributors
// SPDX-License-Identifier: AGPL-3.0-or-later
//
// This file is part of hdl_sim.
//
// hdl_sim is free software: you can redistribute it and/or modify
// it under the terms of the GNU Affero General Public License as
// published by the Free Software Foundation, either version 3 of
// the License, or (at your option) any later version.
//
// hdl_sim is also available under a commercial license.
// See COMMERCIAL-LICENSE.md for details.
// For commercial licensing inquiries, please contact the author.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
// GNU Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public
// License along with this program. If not, see
// <https://www.gnu.org/licenses/>.

//! Edge-case tests: HIR structure for Function / Task declarations.
//!
//! Goals:
//! 1. Function produces `IRKind::Function`, Task likewise (return_ty == INVALID).
//! 2. Formal parameter front nodes are `IRKind::Param`, distinguishable by param_cnt.
//! 3. Function body statements appear normally in data_in.
//! 4. Empty params / empty body / multiple functions / nested calls.

use hdlsim::base::TypeId;
use hdlsim::driver::hir_check;
use hdlsim::hir::{IRKind, PortDirection};

// --- Function ------------------------------------------------------------

#[test]
fn func_empty_body() {
    let out = hir_check("module t; function int f(); endfunction endmodule");
    assert!(out.ok());
    let f = out.find(|k| matches!(k, IRKind::Function { .. }));
    assert!(
        f.is_some(),
        "Empty function body should still produce a Function node"
    );
}

#[test]
fn func_no_params() {
    let out = hir_check(
        "module t; function int id(); return 0; endfunction endmodule",
    );
    assert!(out.ok());
    let f = out.find(|k| matches!(k, IRKind::Function { .. })).unwrap();
    let kind = out.hir_pool.kind(f);
    if let IRKind::Function { param_cnt, .. } = kind {
        assert_eq!(*param_cnt, 0, "param_cnt == 0 when no formal params");
    } else {
        unreachable!();
    }
}

#[test]
fn func_one_param() {
    let out = hir_check(
        "module t; function int twice(input int x); return x * 2; endfunction endmodule",
    );
    assert!(out.ok());

    let f = out.find(|k| matches!(k, IRKind::Function { .. })).unwrap();
    let kind = out.hir_pool.kind(f);
    if let IRKind::Function { param_cnt, .. } = kind {
        assert_eq!(*param_cnt, 1);
    } else {
        unreachable!();
    }

    let children = out.hir_pool.data_in(f);
    assert_eq!(children.len(), 2, "1 param + 1 return stmt");
    let p = out.hir_pool.kind(children[0]);
    assert!(
        matches!(p, IRKind::Param { direction: PortDirection::Input, .. }),
        "First child should be Param(Input)"
    );
}

#[test]
fn func_multi_param() {
    let out = hir_check(
        "module t; function int sum(input int a, input int b, input int c); return a + b + c; endfunction endmodule",
    );
    assert!(out.ok());

    let f = out.find(|k| matches!(k, IRKind::Function { .. })).unwrap();
    let kind = out.hir_pool.kind(f);
    if let IRKind::Function { param_cnt, .. } = kind {
        assert_eq!(*param_cnt, 3, "3 formal params");
    } else {
        unreachable!();
    }
}

#[test]
fn func_output_param() {
    let out = hir_check(
        "module t; function void copy(input int x, output int y); y = x; endfunction endmodule",
    );
    assert!(out.ok());

    let f = out.find(|k| matches!(k, IRKind::Function { .. })).unwrap();
    let children = out.hir_pool.data_in(f);
    assert!(children.len() >= 2);

    let p1 = out.hir_pool.kind(children[1]);
    assert!(
        matches!(p1, IRKind::Param { direction: PortDirection::Output, .. }),
        "output param should have Output direction"
    );
}

#[test]
fn func_return_ty_int() {
    let out = hir_check(
        "module t; function int add(input int a, input int b); return a + b; endfunction endmodule",
    );
    assert!(out.ok());

    let f = out.find(|k| matches!(k, IRKind::Function { .. })).unwrap();
    let kind = out.hir_pool.kind(f);
    if let IRKind::Function { return_ty, .. } = kind {
        assert_ne!(
            *return_ty,
            TypeId::INVALID,
            "int function return_ty should not be INVALID"
        );
    }
}

#[test]
fn func_void_return() {
    let out = hir_check(
        "module t; function void print(input int v); endfunction endmodule",
    );
    assert!(out.ok());

    let f = out.find(|k| matches!(k, IRKind::Function { .. })).unwrap();
    let kind = out.hir_pool.kind(f);
    if let IRKind::Function { return_ty, .. } = kind {
        assert!(
            return_ty.is_valid(),
            "void function returns the real void type (not INVALID)"
        );
    }
}

#[test]
fn func_automatic() {
    let out = hir_check(
        "module t; function automatic int fact(input int n); if (n <= 1) return 1; else return n * fact(n - 1); endfunction endmodule",
    );
    assert!(out.ok());

    let f = out.find(|k| matches!(k, IRKind::Function { .. })).unwrap();
    let kind = out.hir_pool.kind(f);
    if let IRKind::Function { automatic, .. } = kind {
        assert!(*automatic, "automatic function automatic == true");
    }
}

// --- Task ----------------------------------------------------------------

#[test]
fn task_basic() {
    let out = hir_check("module t; task clr(); endtask endmodule");
    assert!(out.ok());

    let f = out.find(|k| matches!(k, IRKind::Function { .. })).unwrap();
    let kind = out.hir_pool.kind(f);
    if let IRKind::Function { return_ty, param_cnt, .. } = kind {
        assert_eq!(*return_ty, TypeId::INVALID, "task return_ty == INVALID");
        assert_eq!(*param_cnt, 0);
    }
}

#[test]
fn task_with_stmts() {
    let out = hir_check(
        "module t; logic a; task toggle(); a = ~a; endtask endmodule",
    );
    assert!(out.ok());

    let f = out.find(|k| matches!(k, IRKind::Function { .. })).unwrap();
    let kind = out.hir_pool.kind(f);
    let param_cnt = if let IRKind::Function { param_cnt, .. } = kind {
        *param_cnt
    } else {
        unreachable!()
    };
    let children = out.hir_pool.data_in(f);
    assert_eq!(children.len(), 1, "1 stmt, 0 params");
    assert_eq!(param_cnt, 0);
}

#[test]
fn task_with_params() {
    let out = hir_check("module t; task drive(input int v); endtask endmodule");
    assert!(out.ok());

    let f = out.find(|k| matches!(k, IRKind::Function { .. })).unwrap();
    let children = out.hir_pool.data_in(f);
    assert_eq!(children.len(), 1, "1 param, 0 stmts");

    let p = out.hir_pool.kind(children[0]);
    assert!(matches!(p, IRKind::Param { .. }));
}

// --- Multiple functions / multiple tasks ---------------------------------

#[test]
fn multiple_funcs() {
    let out = hir_check(
        "module t;
            function int f1(); return 1; endfunction
            function int f2(); return 2; endfunction
            function int f3(); return 3; endfunction
        endmodule",
    );
    assert!(out.ok());

    let funcs = out.find_all(|k| matches!(k, IRKind::Function { .. }));
    assert_eq!(funcs.len(), 3, "3 Function nodes");
}

#[test]
fn mixed_func_task() {
    let out = hir_check(
        "module t;
            function int calc(input int x); return x + 1; endfunction
            task log(input int v); endtask
        endmodule",
    );
    assert!(out.ok());

    let funcs = out.find_all(|k| matches!(k, IRKind::Function { .. }));
    assert_eq!(funcs.len(), 2, "1 function + 1 task == 2 Function nodes");
}

#[test]
fn func_with_local_var() {
    let out = hir_check(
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
    let children = out.hir_pool.data_in(f);
    // 2 params + local var decl + assign + return = at least 4 nodes
    assert!(children.len() >= 4, "params + local var decl + assign + return");

    let has_assign = children
        .iter()
        .any(|&id| matches!(out.hir_pool.kind(id), IRKind::Assign { .. }));
    assert!(has_assign, "Function body should have Assign node");
}

#[test]
fn func_with_return_jump() {
    let out = hir_check(
        "module t; function int get(); return 42; endfunction endmodule",
    );
    assert!(out.ok());

    let jumps = out.find_all(|k| {
        matches!(k, IRKind::Jump { kind: hdlsim::hir::JumpKind::Return, .. })
    });
    assert!(!jumps.is_empty(), "Should have Jump::Return node");
}

// --- Empty param edge cases ----------------------------------------------

#[test]
fn func_param_default_direction() {
    let out = hir_check(
        "module t; function int plus(int a, int b); return a + b; endfunction endmodule",
    );
    assert!(out.ok());

    let f = out.find(|k| matches!(k, IRKind::Function { .. })).unwrap();
    let children = out.hir_pool.data_in(f);
    if children.len() >= 2 {
        let p0 = out.hir_pool.kind(children[0]);
        assert!(
            matches!(p0, IRKind::Param { direction: PortDirection::Input, .. }),
            "No direction defaults to Input"
        );
    }
}

#[test]
fn func_param_no_type() {
    let out = hir_check(
        "module t; function int f(input a); return a; endfunction endmodule",
    );
    assert!(out.ok());
    // Not crashing is pass
}

// --- Other edge cases ----------------------------------------------------

#[test]
fn func_call_within_module_body() {
    // Function called in module body (non-procedural call, just verify sema
    // does not error)
    let out = hir_check(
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
    assert!(!calls.is_empty(), "Function call should produce Call node");
}

#[test]
fn func_no_body_at_all() {
    // Empty function declaration (extern style, may be treated as forward
    // declaration). Only verify no panic.
    let out = hir_check("module t; function int f(); endfunction endmodule");
    assert!(out.ok());

    let f = out.find(|k| matches!(k, IRKind::Function { .. }));
    assert!(f.is_some());
}

#[test]
fn task_automatic() {
    // Automatic storage class task
    let out = hir_check("module t; task automatic show(); endtask endmodule");
    assert!(out.ok());

    let f = out.find(|k| matches!(k, IRKind::Function { .. })).unwrap();
    let kind = out.hir_pool.kind(f);
    if let IRKind::Function { automatic, .. } = kind {
        assert!(*automatic, "automatic task automatic == true");
    }
}

#[test]
fn func_in_class() {
    // Class method (may go through a different sema path)
    let out = hir_check(
        "module t;
            class Foo;
                function int val();
                    return 10;
                endfunction
            endclass
        endmodule",
    );
    // Function declaration inside a class is on the class_item path,
    // may not enter build_decl. At least ensure no crash.
    assert!(!out.hir_pool.iter().next().is_none(), "At least a module node");
}
