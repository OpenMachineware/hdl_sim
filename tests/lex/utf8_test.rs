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

extern crate hdlsim;

use super::common::{Tokens, with_lexer};
use hdlsim::{LexToken, SourceDb, StringPool, SymbolPool};
use std::path::PathBuf;

#[test]
fn test_utf8_chinese_identifier_and_comment() {
    let src = r#"
module 顶层;
    reg [7:0] 数据;
    initial begin
        数据 <= 8'hFF;
    end
endmodule
"#;
    with_lexer(src, &[], |lt, _path_to_id| {
        let tokens = Tokens::collect_simple(lt);
        tokens.assert_no_errors();
        tokens.assert_last_is_eof();
    });
}

#[test]
fn test_utf8_multibyte_boundary() {
    let src = "reg [7:0] 数据 = \"😄\";";

    // 1. SourceDb
    let mut db = SourceDb::new();
    let file_id = db.add_memory_file(PathBuf::from("test.sv"), src.into());

    // 2. StringPool + SymbolPool
    let mut string_pool = StringPool::new();
    let mut symbols = SymbolPool::new(&mut string_pool);

    // 3. LexToken
    let mut lt = LexToken::new(&db, file_id, &mut symbols);

    // 4. collect tokens
    let tokens = Tokens::collect_simple(&mut lt);
    tokens.assert_no_errors();
    tokens.assert_last_is_eof();

    // 5. verify spans
    let file_content = db.content(file_id);
    let file_bytes = file_content.as_bytes();

    let spans_ok =
        tokens.tokens.iter().filter_map(|t| t.as_ref().ok()).all(|t| {
            if t.span.start > t.span.end || t.span.end > file_bytes.len() {
                eprintln!(
                    "Span out of range: {:?}, file_len={}",
                    t.span,
                    file_bytes.len()
                );
                return false;
            }
            let span_bytes = &file_bytes[t.span.start..t.span.end];
            if std::str::from_utf8(span_bytes).is_err() {
                eprintln!(
                    "Invalid UTF-8 in span {:?}: {:?}",
                    t.span, span_bytes
                );
                return false;
            }
            true
        });

    assert!(spans_ok, "Span invariant broken with UTF-8");
}
