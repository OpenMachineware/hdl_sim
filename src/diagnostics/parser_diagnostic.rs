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

//! Parser-phase error to diagnostic conversion

use crate::base::Diagnostic;
use crate::base::string_pool::StringPool;
use crate::lex::token::TokenKind;
use crate::parser::error::{ParserError, ParserErrorKind};

impl ParserError {
    /// Convert ParserError to diagnostic information
    #[allow(unused_variables)]
    pub fn to_diagnostic(&self, strings: &StringPool) -> Diagnostic {
        let mut diag = match &self.kind {
            ParserErrorKind::UnexpectedToken { found } => {
                let found_str = Self::token_kind_to_string(found);
                Diagnostic::error(format!("unexpected token: {}", found_str))
                    .with_note("this token does not belong here according to SystemVerilog syntax")
                    .with_help("check for missing semicolons, parentheses, or operators")
            }

            ParserErrorKind::UnexpectedEof { expected } => {
                let expected_str = Self::token_kinds_to_string(expected);
                Diagnostic::error("unexpected end of file")
                    .with_note(format!("expected one of: {}", expected_str))
                    .with_help("the file is incomplete or missing a closing delimiter")
            }

            ParserErrorKind::InvalidTokenSequence => {
                Diagnostic::error("invalid token sequence")
                    .with_note("the token sequence does not form a valid SystemVerilog construct")
                    .with_help("check for missing or extra tokens")
            }

            ParserErrorKind::InvalidExpression => {
                Diagnostic::error("invalid expression")
                    .with_note("the expression could not be parsed")
                    .with_help("check for missing operands or operators")
            }

            ParserErrorKind::InvalidOperator { op } => {
                Diagnostic::error(format!("invalid operator: {}", op))
                    .with_note("this operator is not valid in this context")
                    .with_help("check the operator usage")
            }

            ParserErrorKind::PrecedenceError => {
                Diagnostic::error("operator precedence error")
                    .with_note("ambiguous operator precedence")
                    .with_help("use parentheses to clarify the order of operations")
            }

            ParserErrorKind::UnclosedParen => {
                Diagnostic::error("unclosed parenthesis")
                    .with_note("opening '(' must be closed with ')'")
                    .with_help("add a closing ')'")
            }

            ParserErrorKind::UnclosedBracket => {
                Diagnostic::error("unclosed bracket")
                    .with_note("opening '[' must be closed with ']'")
                    .with_help("add a closing ']'")
            }

            ParserErrorKind::UnclosedBrace => {
                Diagnostic::error("unclosed brace")
                    .with_note("opening '{' must be closed with '}'")
                    .with_help("add a closing '}'")
            }

            ParserErrorKind::InvalidModuleDecl => {
                Diagnostic::error("invalid module declaration")
                    .with_note("module declaration is malformed")
                    .with_help("check the module name, ports, and body")
            }

            ParserErrorKind::InvalidProgramDecl => {
                Diagnostic::error("invalid program declaration")
                    .with_note("program declaration is malformed")
                    .with_help("check the program name, ports, and body")
            }

            ParserErrorKind::InvalidPackageDecl => {
                Diagnostic::error("invalid package declaration")
                    .with_note("package declaration is malformed")
                    .with_help("check the package name, ports, and body")
            }

            ParserErrorKind::InvalidInterfaceDecl => {
                Diagnostic::error("invalid interface declaration")
                    .with_note("interface declaration is malformed")
                    .with_help("check the interface name, ports, and body")
            }

            ParserErrorKind::InvalidClassDecl => {
                Diagnostic::error("invalid class declaration")
                    .with_note("class declaration is malformed")
                    .with_help("check the class name, extends, implements, and body")
            }

            ParserErrorKind::InvalidSubroutineDecl => {
                Diagnostic::error("invalid function/task declaration")
                    .with_note("function or task declaration is malformed")
                    .with_help("check the return type, name, parameters, and body")
            }

            ParserErrorKind::InvalidTypeDecl => {
                Diagnostic::error("invalid type declaration")
                    .with_note("type declaration is malformed")
                    .with_help("check the type definition")
            }

            ParserErrorKind::InvalidType => {
                Diagnostic::error("invalid type")
                    .with_note("the type could not be parsed")
                    .with_help("check the type syntax")
            }

            ParserErrorKind::UnknownType { name } => {
                Diagnostic::error(format!("unknown type: {}", name))
                    .with_note("this type name is not defined in the current scope")
                    .with_help("check for typos or missing typedefs")
            }

            ParserErrorKind::InvalidTypeParam => {
                Diagnostic::error("invalid type parameter")
                    .with_note("type parameter declaration is malformed")
                    .with_help("check the type parameter syntax")
            }

            ParserErrorKind::InvalidStatement => {
                Diagnostic::error("invalid statement")
                    .with_note("the statement could not be parsed")
                    .with_help("check the statement syntax")
            }

            ParserErrorKind::InvalidControlFlow => {
                Diagnostic::error("invalid control flow statement")
                    .with_note("the control flow statement is malformed")
                    .with_help("check for missing conditions or bodies")
            }

            ParserErrorKind::InvalidAssignment => {
                Diagnostic::error("invalid assignment")
                    .with_note("the assignment is malformed")
                    .with_help("check the left-hand side and right-hand side")
            }

            ParserErrorKind::SyntaxError { message } => {
                Diagnostic::error(format!("syntax error: {}", message))
            }

            ParserErrorKind::MissingSeparator { expected } => {
                Diagnostic::error(format!("missing separator: '{}'", expected))
                    .with_note("a separator is required")
                    .with_help(format!("add a '{}'", expected))
            }

            ParserErrorKind::ExtraToken { found } => {
                let found_str = Self::token_kind_to_string(found);
                Diagnostic::error(format!("extra token: {}", found_str))
                    .with_note("this token does not belong here")
                    .with_help("remove the extra token")
            }
        };

        // add primary Span
        diag = diag.with_span(self.span);

        // if there is an expected token list, add to note
        if !self.context.expected_tokens.is_empty() {
            let expected_str =
                Self::token_kinds_to_string(&self.context.expected_tokens);
            diag = diag.with_note(format!("expected: {}", expected_str));
        }

        // if there is an additional note
        if let Some(note) = &self.context.note {
            diag = diag.with_note(note);
        }

        diag
    }

    /// Convert TokenKind to a human-readable string
    fn token_kind_to_string(kind: &TokenKind) -> String {
        match kind {
            TokenKind::Identifier(_) => "identifier".to_string(),
            TokenKind::EscapedIdentifier(_) => "escaped identifier".to_string(),
            TokenKind::SystemName(_) => "system name".to_string(),
            TokenKind::IntegerLiteral(_) => "integer literal".to_string(),
            TokenKind::RealLiteral(_) => "real literal".to_string(),
            TokenKind::StringLiteral(_) => "string literal".to_string(),
            TokenKind::TimeLiteral(_) => "time literal".to_string(),
            TokenKind::Comment(_) => "comment".to_string(),
            TokenKind::Whitespace => "whitespace".to_string(),
            TokenKind::Eof => "end of file".to_string(),
            TokenKind::Error => "invalid token".to_string(),
            // keywords
            TokenKind::KwModule => "module".to_string(),
            TokenKind::KwEndmodule => "endmodule".to_string(),
            TokenKind::KwInterface => "interface".to_string(),
            TokenKind::KwEndinterface => "endinterface".to_string(),
            TokenKind::KwProgram => "program".to_string(),
            TokenKind::KwEndprogram => "endprogram".to_string(),
            TokenKind::KwPackage => "package".to_string(),
            TokenKind::KwEndpackage => "endpackage".to_string(),
            TokenKind::KwClass => "class".to_string(),
            TokenKind::KwEndclass => "endclass".to_string(),
            TokenKind::KwFunction => "function".to_string(),
            TokenKind::KwEndfunction => "endfunction".to_string(),
            TokenKind::KwTask => "task".to_string(),
            TokenKind::KwEndtask => "endtask".to_string(),
            TokenKind::KwBegin => "begin".to_string(),
            TokenKind::KwEnd => "end".to_string(),
            TokenKind::KwIf => "if".to_string(),
            TokenKind::KwElse => "else".to_string(),
            TokenKind::KwFor => "for".to_string(),
            TokenKind::KwWhile => "while".to_string(),
            TokenKind::KwReturn => "return".to_string(),
            TokenKind::KwBreak => "break".to_string(),
            TokenKind::KwContinue => "continue".to_string(),
            TokenKind::KwCase => "case".to_string(),
            TokenKind::KwEndcase => "endcase".to_string(),
            TokenKind::KwDefault => "default".to_string(),
            TokenKind::KwStruct => "struct".to_string(),
            TokenKind::KwUnion => "union".to_string(),
            TokenKind::KwEnum => "enum".to_string(),
            TokenKind::KwTypedef => "typedef".to_string(),
            TokenKind::KwPacked => "packed".to_string(),
            TokenKind::KwSigned => "signed".to_string(),
            TokenKind::KwUnsigned => "unsigned".to_string(),
            TokenKind::KwVar => "var".to_string(),
            TokenKind::KwConst => "const".to_string(),
            TokenKind::KwInput => "input".to_string(),
            TokenKind::KwOutput => "output".to_string(),
            TokenKind::KwInout => "inout".to_string(),
            TokenKind::KwRef => "ref".to_string(),
            TokenKind::KwPort => "port".to_string(),
            TokenKind::KwModport => "modport".to_string(),
            TokenKind::KwImport => "import".to_string(),
            TokenKind::KwExport => "export".to_string(),
            TokenKind::KwAssert => "assert".to_string(),
            TokenKind::KwAssume => "assume".to_string(),
            TokenKind::KwCover => "cover".to_string(),
            TokenKind::KwRestrict => "restrict".to_string(),
            TokenKind::KwCovergroup => "covergroup".to_string(),
            TokenKind::KwEndgroup => "endgroup".to_string(),
            TokenKind::KwGenerate => "generate".to_string(),
            TokenKind::KwEndgenerate => "endgenerate".to_string(),
            // operators
            TokenKind::OpPlus => "+".to_string(),
            TokenKind::OpMinus => "-".to_string(),
            TokenKind::OpStar => "*".to_string(),
            TokenKind::OpSlash => "/".to_string(),
            TokenKind::OpPercent => "%".to_string(),
            TokenKind::OpAssign => "=".to_string(),
            TokenKind::OpEq => "==".to_string(),
            TokenKind::OpNeq => "!=".to_string(),
            TokenKind::OpLt => "<".to_string(),
            TokenKind::OpGt => ">".to_string(),
            TokenKind::OpLe => "<=".to_string(),
            TokenKind::OpGe => ">=".to_string(),
            TokenKind::OpLogicalAnd => "&&".to_string(),
            TokenKind::OpLogicalOr => "||".to_string(),
            TokenKind::OpLogicalNot => "!".to_string(),
            TokenKind::OpBitAnd => "&".to_string(),
            TokenKind::OpBitOr => "|".to_string(),
            TokenKind::OpBitXor => "^".to_string(),
            TokenKind::OpBitNot => "~".to_string(),
            TokenKind::LParen => "(".to_string(),
            TokenKind::RParen => ")".to_string(),
            TokenKind::LBrack => "[".to_string(),
            TokenKind::RBrack => "]".to_string(),
            TokenKind::LBrace => "{".to_string(),
            TokenKind::RBrace => "}".to_string(),
            TokenKind::Semicolon => ";".to_string(),
            TokenKind::Comma => ",".to_string(),
            TokenKind::Colon => ":".to_string(),
            TokenKind::DoubleColon => "::".to_string(),
            TokenKind::Dot => ".".to_string(),
            TokenKind::Hash => "#".to_string(),
            TokenKind::At => "@".to_string(),
            TokenKind::Question => "?".to_string(),
            TokenKind::Quote => "'".to_string(),
            TokenKind::Dollar => "$".to_string(),
            _ => format!("{:?}", kind),
        }
    }

    /// Convert TokenKind list to a human-readable string
    fn token_kinds_to_string(kinds: &[TokenKind]) -> String {
        if kinds.is_empty() {
            return "nothing".to_string();
        }
        kinds
            .iter()
            .map(|k| Self::token_kind_to_string(k))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

/// Batch convert Parser errors
pub fn convert_parser_errors(
    errors: Vec<ParserError>,
    strings: &StringPool,
) -> Vec<Diagnostic> {
    errors.into_iter().map(|e| e.to_diagnostic(strings)).collect()
}
