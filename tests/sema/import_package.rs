// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU Affero General Public
// License version 3 (AGPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

//! package / import tests
//!
//! Coverage: package declarations, package-internal types/functions,
//! parameters, import ::*

use hdlsim::driver::sema_check;

// ── basic package ───────────────────────────────────────

#[test]
fn basic_package_with_typedef() {
    let out = sema_check(
        r#"
package my_pkg;
    typedef logic [7:0] byte_t;
endpackage
module m;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

#[test]
fn package_with_parameter() {
    let out = sema_check(
        r#"
package pkg;
    parameter W = 8;
    typedef logic [W-1:0] word_t;
endpackage
module m;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

#[test]
fn package_with_function() {
    let out = sema_check(
        r#"
package math_pkg;
    function logic [7:0] plus_one(logic [7:0] v);
        return v + 1;
    endfunction
endpackage
module m;
endmodule
"#,
    );
    assert!(out.ok(), "{:?} {:?}", out.parse_errors(), out.sema_errors());
}

#[test]
fn empty_package() {
    let out = sema_check(
        r#"
package empty_pkg;
endpackage
module m;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

// ── import wildcard ─────────────────────────────────────

#[test]
fn import_wildcard_from_package() {
    let out = sema_check(
        r#"
package pkg;
    typedef logic [7:0] byte_t;
endpackage
module m;
    import pkg::*;
    byte_t a;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

#[test]
fn import_specific_name() {
    let out = sema_check(
        r#"
package pkg;
    typedef logic [7:0] byte_t;
    parameter W = 8;
endpackage
module m;
    import pkg::byte_t;
    byte_t a;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

// ── multiple imports ────────────────────────────────────

#[test]
fn multiple_imports() {
    let out = sema_check(
        r#"
package types_pkg;
    typedef logic [7:0] byte_t;
endpackage
package consts_pkg;
    parameter W = 8;
endpackage
module m;
    import types_pkg::*;
    import consts_pkg::*;
    byte_t a;
    assign a = 8'd0;
endmodule
"#,
    );
    assert!(out.ok(), "{:?}", out.sema_errors());
}

// ── negative tests ──────────────────────────────────────

#[test]
fn import_nonexistent_package() {
    let out = sema_check(
        r#"
module m;
    import nonexistent::*;
endmodule
"#,
    );
    assert!(!out.ok());
}
