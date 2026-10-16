// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jia Liu

use super::common::*;

#[test]
fn test_sequence_with_delay() {
    let src = r#"
    module m;
        sequence s1; req ##1 ack; endsequence
    endmodule
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}

#[test]
fn test_property_with_delay_and_implication() {
    let src = r#"
    module m;
        property p1; req ##1 ack |-> grant; endproperty
    endmodule
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}

#[test]
fn test_sequence_chained_delay() {
    let src = r#"
    module m;
        sequence s1; a ##1 b ##2 c; endsequence
    endmodule
    "#;
    #[allow(unused_variables)]
    with_parser_simple(src, |units, errors| {
        assert_no_errors(&errors);
    });
}
