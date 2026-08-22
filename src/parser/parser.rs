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

//! SystemVerilog recursive descent parser
//!
//! All AST nodes are allocated in the DroplessArena with lifetime bound to 'a
//! Expressions are handled with a Pratt parser; statements and declarations
//! are handled with recursive descent.

use crate::ast::*;
use crate::base::{DroplessArena, SourceDb, Span, SymbolId, SyntaxId};
use crate::lex::LexToken;
use crate::lex::token::{Token, TokenKind};
use crate::parser::error::{
    ParserError, ParserErrorCollector, ParserErrorKind,
};
use crate::parser::grammar::Grammar;
use crate::parser::precedence::Precedence;

// ============================================================================
// Parser struct
// ============================================================================

pub struct Parser<'a, 's> {
    lex: LexToken<'a, 's>,
    arena: &'a DroplessArena,
    current: Token,
    next: Option<Token>,
    eof: bool,
    errors: ParserErrorCollector,
    next_syntax_id: u32,
    /// Extra lookahead buffer (supports 2-level lookahead)
    lookahead: Option<Token>,
}

impl<'a, 's> Parser<'a, 's> {
    pub fn new(lex: LexToken<'a, 's>, arena: &'a DroplessArena) -> Self {
        let mut parser = Parser {
            lex,
            arena,
            current: Token::new(
                TokenKind::Eof,
                Span::new(crate::base::FileId::INVALID, 0, 0),
            ),
            next: None,
            eof: false,
            errors: ParserErrorCollector::new(),
            next_syntax_id: 0,
            lookahead: None,
        };
        parser.fill_next(); // read the first next in advance
        parser.advance(); // next -> current, then read another next in advance
        parser
    }

    /// Allocate the next AST node ID; only called when the Parser creates
    /// an AST node
    fn next_syntax_id(&mut self) -> SyntaxId {
        SyntaxId::next(&mut self.next_syntax_id)
    }

    pub fn parse(&mut self) -> Vec<AstNode<'a>> {
        let mut units = Vec::new();

        while !self.eof {
            if self.current_kind() == TokenKind::Error {
                self.errors
                    .push(self.error(ParserErrorKind::InvalidTokenSequence));
                self.advance();
                continue;
            }

            match self.parse_design_unit() {
                Ok(node) => units.push(node),
                Err(err) => {
                    self.errors.push(err);
                    self.recover_after_error();
                }
            }
        }

        units
    }

    // ========================================================================
    // Token management
    // ========================================================================

    fn fill_next(&mut self) {
        // prefer a token from the lookahead buffer
        if let Some(token) = self.lookahead.take() {
            self.next = Some(token);
            return;
        }
        let db = self.db();
        match self.lex.next_token_drive(|path| db.find_by_path(path)) {
            Some(Ok(token)) => {
                self.next = Some(token); // store even Eof here; eof is not
                // set here
            }
            Some(Err(lex_err)) => {
                let span = lex_err.span;
                let kind =
                    ParserErrorKind::SyntaxError { message: lex_err.message() };
                self.errors.push(ParserError::new(kind, span));
                self.next = Some(Token::new(TokenKind::Error, span));
            }
            None => {
                // end of file: put an Eof token here without setting eof
                self.next = Some(Token::new(
                    TokenKind::Eof,
                    Span::new(crate::base::FileId::INVALID, 0, 0),
                ));
            }
        }
    }

    fn advance(&mut self) {
        // move the pre-read next into current
        if let Some(next) = self.next.take() {
            self.current = next;
            if matches!(self.current.kind, TokenKind::Eof) {
                self.eof = true; // only set when current really is Eof
            }
        } else {
            // next is already None (stream ended); set current to Eof
            self.current = Token::new(
                TokenKind::Eof,
                Span::new(crate::base::FileId::INVALID, 0, 0),
            );
            self.eof = true;
        }
        // fill a new next from the lexer
        self.fill_next();
    }

    fn db(&self) -> &'a SourceDb {
        self.lex.db()
    }

    fn recover_after_error(&mut self) {
        let mut depth = 0;
        while !self.eof {
            match self.current_kind() {
                TokenKind::Semicolon => {
                    self.advance();
                    break;
                }
                TokenKind::KwEndmodule
                | TokenKind::KwEndinterface
                | TokenKind::KwEndclass => {
                    self.advance();
                    break;
                }
                TokenKind::LBrace | TokenKind::LParen => depth += 1,
                TokenKind::RBrace | TokenKind::RParen => {
                    if depth == 0 {
                        self.advance();
                        break;
                    }
                    depth -= 1;
                }
                _ => {}
            }
            self.advance();
        }
    }

    // ========================================================================
    // Helper allocation methods
    // ========================================================================

    fn alloc_type(&self, ty: AstType<'a>) -> &'a AstType<'a> {
        self.arena.alloc(ty)
    }

    fn alloc_expr(&self, expr: AstExpr<'a>) -> &'a AstExpr<'a> {
        self.arena.alloc(expr)
    }

    fn alloc_stmt(&self, stmt: AstStmt<'a>) -> &'a AstStmt<'a> {
        self.arena.alloc(stmt)
    }

    fn alloc_decl(&self, decl: AstDecl<'a>) -> &'a AstDecl<'a> {
        self.arena.alloc(decl)
    }

    // ========================================================================
    // Parse design units
    // ========================================================================

    fn parse_design_unit(&mut self) -> Result<AstNode<'a>, ParserError> {
        let span = self.current_span();

        match self.current_kind() {
            TokenKind::KwModule => {
                let module = self.parse_module(span)?;
                Ok(AstNode::new(
                    self.next_syntax_id(),
                    AstNodeKind::Decl(module),
                    span,
                ))
            }
            TokenKind::KwInterface => {
                let interface = self.parse_interface(span)?;
                Ok(AstNode::new(
                    self.next_syntax_id(),
                    AstNodeKind::Decl(interface),
                    span,
                ))
            }
            TokenKind::KwProgram => {
                let program = self.parse_program(span)?;
                Ok(AstNode::new(
                    self.next_syntax_id(),
                    AstNodeKind::Decl(program),
                    span,
                ))
            }
            TokenKind::KwPackage => {
                let package = self.parse_package(span)?;
                Ok(AstNode::new(
                    self.next_syntax_id(),
                    AstNodeKind::Decl(package),
                    span,
                ))
            }
            TokenKind::KwVirtual => {
                let span = self.current_span();
                self.advance(); // only consume virtual; leave class for
                // parse_class
                let class = self.parse_class(true, span)?;
                Ok(AstNode::new(
                    self.next_syntax_id(),
                    AstNodeKind::Decl(class),
                    span,
                ))
            }
            TokenKind::KwClass => {
                let span = self.current_span();
                let class = self.parse_class(false, span)?;
                Ok(AstNode::new(
                    self.next_syntax_id(),
                    AstNodeKind::Decl(class),
                    span,
                ))
            }
            TokenKind::KwPrimitive => {
                let primitive = self.parse_primitive(span)?;
                Ok(AstNode::new(
                    self.next_syntax_id(),
                    AstNodeKind::Decl(primitive),
                    span,
                ))
            }
            TokenKind::KwConfig => {
                let config = self.parse_config(span)?;
                Ok(AstNode::new(
                    self.next_syntax_id(),
                    AstNodeKind::Decl(config),
                    span,
                ))
            }
            TokenKind::KwBind => {
                let bind = self.parse_bind(span)?;
                Ok(AstNode::new(
                    self.next_syntax_id(),
                    AstNodeKind::Decl(bind),
                    span,
                ))
            }
            _ => {
                let found = self.current_kind();
                Err(self.error(ParserErrorKind::UnexpectedToken { found }))
            }
        }
    }

    // ========================================================================
    // Module parsing
    // ========================================================================

    fn parse_module(
        &mut self,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        self.advance();

        let name = self.parse_identifier()?;

        // Parse the parameter port list
        // #(parameter W = 8, parameter D = 1) or #(.W(8))
        let params: &'a [(SymbolId, Option<&'a AstExpr<'a>>)] =
            if self.eat(TokenKind::Hash) {
                self.expect(TokenKind::LParen)?;
                let mut ps = Vec::new();
                while !self.is(TokenKind::RParen) && !self.eof {
                    // skip the optional 'parameter' keyword
                    self.eat(TokenKind::KwParameter);
                    // skip the optional parameter type (e.g. int, logic, bit)
                    self.is_type_keyword().then(|| self.advance());
                    // also supports the #(.W(8)) positional parameter form
                    if self.is(TokenKind::Dot) {
                        // #(.W(8)) form: consume .W(8)
                        self.advance(); // consume .
                        let pname = self.parse_identifier()?;
                        self.expect(TokenKind::LParen)?;
                        let pexpr = self.parse_expression()?;
                        self.expect(TokenKind::RParen)?;
                        ps.push((pname, Some(pexpr)));
                    } else {
                        // #(parameter W = 8) or #(parameter int W = 8) form
                        let pname = self.parse_identifier()?;
                        let init = if self.eat(TokenKind::OpAssign) {
                            Some(self.parse_expression()?)
                        } else {
                            None
                        };
                        ps.push((pname, init));
                    }
                    if !self.eat(TokenKind::Comma) {
                        break;
                    }
                }
                self.expect(TokenKind::RParen)?;
                self.arena.alloc_slice(&ps)
            } else {
                &[]
            };

        let ports = if self.is(TokenKind::LParen) {
            self.parse_port_list()?
        } else {
            &[]
        };
        self.expect(TokenKind::Semicolon)?;

        let mut items = Vec::new();
        let mut saw_endmodule = false;
        while !self.eof {
            match self.current_kind() {
                TokenKind::KwEndmodule => {
                    self.advance();
                    saw_endmodule = true;
                    break;
                }
                TokenKind::KwGenerate => {
                    let r#gen = self.parse_generate()?;
                    items.push(AstModuleItem::Generate(
                        self.next_syntax_id(),
                        r#gen,
                        self.current_span(),
                    ));
                }
                TokenKind::KwTimeUnit => {
                    let tu_span = self.current_span();
                    self.advance();
                    let value = if let TokenKind::TimeLiteral(tv) =
                        self.current_kind()
                    {
                        tv
                    } else {
                        return Err(self.error(
                            ParserErrorKind::UnexpectedToken {
                                found: self.current_kind(),
                            },
                        ));
                    };
                    self.advance();
                    self.expect(TokenKind::Semicolon)?;
                    items.push(AstModuleItem::TimeUnit {
                        syntax_id: self.next_syntax_id(),
                        value,
                        span: tu_span,
                    });
                }
                TokenKind::KwTimePrecision => {
                    let tp_span = self.current_span();
                    self.advance();
                    let value = if let TokenKind::TimeLiteral(tv) =
                        self.current_kind()
                    {
                        tv
                    } else {
                        return Err(self.error(
                            ParserErrorKind::UnexpectedToken {
                                found: self.current_kind(),
                            },
                        ));
                    };
                    self.advance();
                    self.expect(TokenKind::Semicolon)?;
                    items.push(AstModuleItem::TimePrecision {
                        syntax_id: self.next_syntax_id(),
                        value,
                        span: tp_span,
                    });
                }
                TokenKind::KwFinal => {
                    let span = self.current_span();
                    self.advance();
                    // 1. first take the on-stack body AST node (not yet
                    // allocated into the arena)
                    let body_ast =
                        self.parse_statement_opt()?.ok_or_else(|| {
                            self.error(ParserErrorKind::InvalidModuleDecl)
                        })?;
                    // 2. [key] take the two syntax_ids in advance (consecutive
                    // mutable borrows of self, fully legal)
                    // syntax_id for the outer AstModuleItem::Stmt
                    let item_syntax_id = self.next_syntax_id();
                    // syntax_id for the inner AstStmt::Final
                    let final_syntax_id = self.next_syntax_id();
                    // 3. allocate the body into the arena (immutable borrow of
                    // self; the previous mutable borrow has ended, no conflict)
                    let body = self.alloc_stmt(body_ast);
                    // 4. build the Final statement node (body is now
                    // &'a AstStmt, types match)
                    let final_stmt = self.alloc_stmt(AstStmt::Final {
                        syntax_id: final_syntax_id,
                        body,
                        span,
                    });
                    // 5. push it onto the module item list
                    items.push(AstModuleItem::Stmt(
                        item_syntax_id,
                        final_stmt,
                        span,
                    ));
                }
                TokenKind::KwClocking => {
                    let (name, event, clocking_items, span) =
                        self.parse_clocking_body()?;
                    items.push(AstModuleItem::Clocking {
                        syntax_id: self.next_syntax_id(),
                        name,
                        event,
                        items: clocking_items,
                        span,
                    });
                }
                TokenKind::KwGenvar => {
                    self.advance(); // consume genvar
                    loop {
                        self.parse_identifier()?;
                        if !self.eat(TokenKind::Comma) {
                            break;
                        }
                    }
                    self.expect(TokenKind::Semicolon)?;
                    continue;
                }
                TokenKind::KwModule => {
                    let nested = self.parse_module(self.current_span())?;
                    items.push(AstModuleItem::Decl(
                        self.next_syntax_id(),
                        nested,
                        self.current_span(),
                    ));
                    continue;
                }
                // ========== explicitly intercept module instantiation =====
                TokenKind::Identifier(sym) => {
                    if matches!(
                        self.peek_kind(),
                        Some(TokenKind::Hash) | Some(TokenKind::LParen)
                    ) {
                        self.advance();
                        items.push(self.parse_module_instantiation(sym)?);
                        continue;
                    }
                    if matches!(
                        self.peek_kind(),
                        Some(TokenKind::Identifier(_))
                    ) {
                        // ident ident — could be "type var;" or
                        // "module inst ();"
                        // use 2-level lookahead to distinguish: if ident is
                        // immediately followed by (, it is an instantiation
                        if matches!(
                            self.peek_kind_2(),
                            Some(TokenKind::LParen) | Some(TokenKind::Hash)
                        ) {
                            self.advance();
                            items.push(self.parse_module_instantiation(sym)?);
                            continue;
                        }
                        // otherwise fall through to the generic
                        // declaration/statement logic
                    }
                    // not an instantiation -> use the generic logic
                    if let Some(decl) = self.parse_declaration_opt()? {
                        items.push(AstModuleItem::Decl(
                            self.next_syntax_id(),
                            decl,
                            self.current_span(),
                        ));
                    } else if let Some(stmt) = self.parse_statement_opt()? {
                        items.push(AstModuleItem::Stmt(
                            self.next_syntax_id(),
                            self.alloc_stmt(stmt),
                            self.current_span(),
                        ));
                    } else {
                        self.errors.push(
                            self.error(ParserErrorKind::InvalidModuleDecl),
                        );
                        self.advance();
                    }
                }
                // ========== fallback for all other tokens ==========
                _ => {
                    if let Some(decl) = self.parse_declaration_opt()? {
                        items.push(AstModuleItem::Decl(
                            self.next_syntax_id(),
                            decl,
                            self.current_span(),
                        ));
                    } else if let Some(stmt) = self.parse_statement_opt()? {
                        items.push(AstModuleItem::Stmt(
                            self.next_syntax_id(),
                            self.alloc_stmt(stmt),
                            self.current_span(),
                        ));
                    } else {
                        self.errors.push(
                            self.error(ParserErrorKind::InvalidModuleDecl),
                        );
                        self.advance();
                    }
                }
            }
        }
        if !saw_endmodule {
            self.errors.push(self.error(ParserErrorKind::InvalidModuleDecl));
        }

        let items_slice = self.arena.alloc_slice(&items);
        let module_syntax_id = self.next_syntax_id();
        let decl = AstDecl::Module {
            syntax_id: module_syntax_id,
            name,
            params,
            ports,
            items: items_slice,
            span,
        };
        Ok(self.alloc_decl(decl))
    }

    fn parse_module_instantiation(
        &mut self,
        module: SymbolId,
    ) -> Result<AstModuleItem<'a>, ParserError> {
        let mut ps = Vec::new();
        if self.eat(TokenKind::Hash) {
            self.expect(TokenKind::LParen)?;
            loop {
                self.expect(TokenKind::Dot)?;
                let pname = self.parse_identifier()?;
                self.expect(TokenKind::LParen)?;
                let pexpr = self.parse_expression()?;
                self.expect(TokenKind::RParen)?;
                ps.push(AstInstanceParam {
                    name: pname,
                    expr: pexpr,
                    span: self.current_span(),
                });
                if !self.eat(TokenKind::Comma) {
                    break;
                }
            }
            self.expect(TokenKind::RParen)?;
        }
        let params = self.arena.alloc_slice(&ps);
        let name = self.parse_identifier()?;
        self.expect(TokenKind::LParen)?;
        let mut conns = Vec::new();
        if !self.is(TokenKind::RParen) {
            let is_named = self.is(TokenKind::Dot);
            loop {
                if is_named {
                    self.expect(TokenKind::Dot)?;
                    let port = self.parse_identifier()?;
                    self.expect(TokenKind::LParen)?;
                    let expr = self.parse_expression()?;
                    self.expect(TokenKind::RParen)?;
                    conns.push(AstPortConnection {
                        syntax_id: self.next_syntax_id(),
                        port,
                        expr,
                        span: self.current_span(),
                    });
                } else {
                    // positional connection: connect port expressions in order
                    let expr = self.parse_expression()?;
                    conns.push(AstPortConnection {
                        syntax_id: self.next_syntax_id(),
                        port: SymbolId::INVALID,
                        expr,
                        span: self.current_span(),
                    });
                }
                if !self.eat(TokenKind::Comma) {
                    break;
                }
            }
        }
        self.expect(TokenKind::RParen)?;
        self.expect(TokenKind::Semicolon)?;
        let instance_syntax_id = self.next_syntax_id();
        let decl = AstDecl::Instance {
            syntax_id: instance_syntax_id,
            module,
            name,
            params,
            conns: self.arena.alloc_slice(&conns),
            span: self.current_span(),
        };
        Ok(AstModuleItem::Decl(
            self.next_syntax_id(),
            self.alloc_decl(decl),
            self.current_span(),
        ))
    }

    fn parse_clocking_body(
        &mut self,
    ) -> Result<
        (SymbolId, &'a AstEvent<'a>, &'a [AstClockingItem<'a>], Span),
        ParserError,
    > {
        let span = self.current_span();
        self.advance(); // consume 'clocking'
        let name = self.parse_identifier()?;
        // parse @(posedge clk)
        self.expect(TokenKind::At)?;
        self.expect(TokenKind::LParen)?;
        let edge = if self.eat(TokenKind::KwPosedge) {
            Some(EdgeKind::Posedge)
        } else if self.eat(TokenKind::KwNegedge) {
            Some(EdgeKind::Negedge)
        } else {
            None
        };
        let expr = self.parse_expression()?;
        self.expect(TokenKind::RParen)?;
        let event = self.arena.alloc(AstEvent {
            syntax_id: self.next_syntax_id(),
            edge,
            expr,
            span: self.current_span(),
        });
        self.expect(TokenKind::Semicolon)?;
        let mut items = Vec::new();
        while !self.is(TokenKind::KwEndclocking) && !self.eof {
            if self.eat(TokenKind::KwDefault) {
                self.expect(TokenKind::KwInput)?;
                let input_skew = if self.eat(TokenKind::Hash) {
                    if let TokenKind::TimeLiteral(tv) = self.current_kind() {
                        let time_val = tv;
                        self.advance();
                        let lit_syntax_id = self.next_syntax_id();
                        Some(self.alloc_expr(AstExpr::LiteralTime {
                            syntax_id: lit_syntax_id,
                            value: time_val.value,
                            unit: self.token_time_unit_to_ast(time_val.unit),
                            span: self.current_span(),
                        }))
                    } else {
                        Some(self.parse_expression()?)
                    }
                } else {
                    None
                };

                self.expect(TokenKind::KwOutput)?;
                let output_skew = if self.eat(TokenKind::Hash) {
                    if let TokenKind::TimeLiteral(tv) = self.current_kind() {
                        let time_val = tv;
                        self.advance();
                        let lit_syntax_id = self.next_syntax_id();
                        Some(self.alloc_expr(AstExpr::LiteralTime {
                            syntax_id: lit_syntax_id,
                            value: time_val.value,
                            unit: self.token_time_unit_to_ast(time_val.unit),
                            span: self.current_span(),
                        }))
                    } else {
                        Some(self.parse_expression()?)
                    }
                } else {
                    None
                };
                self.expect(TokenKind::Semicolon)?;
                items.push(AstClockingItem::Default {
                    syntax_id: self.next_syntax_id(),
                    input_skew,
                    output_skew,
                    span: self.current_span(),
                });
            } else if self.eat(TokenKind::KwInput) {
                let skew = if self.eat(TokenKind::Hash) {
                    if let TokenKind::TimeLiteral(tv) = self.current_kind() {
                        let time_val = tv;
                        self.advance();
                        let lit_syntax_id = self.next_syntax_id();
                        Some(self.alloc_expr(AstExpr::LiteralTime {
                            syntax_id: lit_syntax_id,
                            value: time_val.value,
                            unit: self.token_time_unit_to_ast(time_val.unit),
                            span: self.current_span(),
                        }))
                    } else {
                        Some(self.parse_expression()?)
                    }
                } else {
                    None
                };
                let name = self.parse_identifier()?;
                let default_value = if self.eat(TokenKind::OpAssign) {
                    Some(self.parse_expression()?)
                } else {
                    None
                };
                self.expect(TokenKind::Semicolon)?;
                items.push(AstClockingItem::Input {
                    syntax_id: self.next_syntax_id(),
                    name,
                    skew,
                    default_value,
                    span: self.current_span(),
                });
            } else if self.eat(TokenKind::KwOutput) {
                let skew = if self.eat(TokenKind::Hash) {
                    if let TokenKind::TimeLiteral(tv) = self.current_kind() {
                        let time_val = tv;
                        self.advance();
                        let lit_syntax_id = self.next_syntax_id();
                        Some(self.alloc_expr(AstExpr::LiteralTime {
                            syntax_id: lit_syntax_id,
                            value: time_val.value,
                            unit: self.token_time_unit_to_ast(time_val.unit),
                            span: self.current_span(),
                        }))
                    } else {
                        Some(self.parse_expression()?)
                    }
                } else {
                    None
                };
                let name = self.parse_identifier()?;
                let default_value = if self.eat(TokenKind::OpAssign) {
                    Some(self.parse_expression()?)
                } else {
                    None
                };
                self.expect(TokenKind::Semicolon)?;
                items.push(AstClockingItem::Output {
                    syntax_id: self.next_syntax_id(),
                    name,
                    skew,
                    default_value,
                    span: self.current_span(),
                });
            } else if self.eat(TokenKind::KwInout) {
                let name = self.parse_identifier()?;
                self.expect(TokenKind::Semicolon)?;
                items.push(AstClockingItem::Inout {
                    syntax_id: self.next_syntax_id(),
                    name,
                    span: self.current_span(),
                });
            } else {
                return Err(self.error(ParserErrorKind::InvalidModuleDecl));
            }
        }
        self.expect(TokenKind::KwEndclocking)?;
        let items_slice = self.arena.alloc_slice(&items);
        Ok((name, event, items_slice, span))
    }

    fn token_time_unit_to_ast(
        &self,
        tu: crate::lex::token::TimeUnit,
    ) -> crate::ast::literal::TimeUnit {
        use crate::ast::literal::TimeUnit as L;
        use crate::lex::token::TimeUnit as T;
        match tu {
            T::S => L::S,
            T::Ms => L::Ms,
            T::Us => L::Us,
            T::Ns => L::Ns,
            T::Ps => L::Ps,
            T::Fs => L::Fs,
            T::Step => L::Step,
        }
    }

    // ========================================================================
    // Interface parsing
    // ========================================================================

    fn parse_interface(
        &mut self,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        self.advance();
        let name = self.parse_identifier()?;

        // Parse the parameter port list
        // #(parameter W = 8, parameter D = 1) or #(.W(8))
        let params: &'a [(SymbolId, Option<&'a AstExpr<'a>>)] =
            if self.eat(TokenKind::Hash) {
                self.expect(TokenKind::LParen)?;
                let mut ps = Vec::new();
                while !self.is(TokenKind::RParen) && !self.eof {
                    // skip the optional 'parameter' keyword
                    self.eat(TokenKind::KwParameter);
                    // skip the optional parameter type (e.g. int, logic, bit)
                    self.is_type_keyword().then(|| self.advance());
                    // also supports the #(.W(8)) positional parameter form
                    if self.is(TokenKind::Dot) {
                        // #(.W(8)) form: consume .W(8)
                        self.advance(); // consume .
                        let pname = self.parse_identifier()?;
                        self.expect(TokenKind::LParen)?;
                        let pexpr = self.parse_expression()?;
                        self.expect(TokenKind::RParen)?;
                        ps.push((pname, Some(pexpr)));
                    } else {
                        // #(parameter W = 8) or #(parameter int W = 8) form
                        let pname = self.parse_identifier()?;
                        let init = if self.eat(TokenKind::OpAssign) {
                            Some(self.parse_expression()?)
                        } else {
                            None
                        };
                        ps.push((pname, init));
                    }
                    if !self.eat(TokenKind::Comma) {
                        break;
                    }
                }
                self.expect(TokenKind::RParen)?;
                self.arena.alloc_slice(&ps)
            } else {
                &[]
            };

        let ports = if self.is(TokenKind::LParen) {
            self.parse_port_list()?
        } else {
            &[]
        };

        let mut items = Vec::new();
        let mut saw_endinterface = false;

        while !self.eof {
            match self.current_kind() {
                TokenKind::KwEndinterface => {
                    self.advance();
                    saw_endinterface = true;
                    break;
                }
                TokenKind::KwModport => {
                    let modport = self.parse_modport()?;
                    items.push(modport);
                }
                TokenKind::KwClocking => {
                    let (name, event, clocking_items, span) =
                        self.parse_clocking_body()?;
                    items.push(AstInterfaceItem::Clocking {
                        syntax_id: self.next_syntax_id(),
                        name,
                        event,
                        items: clocking_items,
                        span,
                    });
                }
                _ => {
                    if let Some(decl) = self.parse_declaration_opt()? {
                        items.push(AstInterfaceItem::Decl(
                            self.next_syntax_id(),
                            decl,
                            self.current_span(),
                        ));
                    } else if let Some(stmt) = self.parse_statement_opt()? {
                        items.push(AstInterfaceItem::Stmt(
                            self.next_syntax_id(),
                            self.alloc_stmt(stmt),
                            self.current_span(),
                        ));
                    } else {
                        self.errors.push(
                            self.error(ParserErrorKind::InvalidInterfaceDecl),
                        );
                        self.advance();
                    }
                }
            }
        }
        if !saw_endinterface {
            self.errors.push(self.error(ParserErrorKind::InvalidInterfaceDecl));
        }

        let items_slice = self.arena.alloc_slice(&items);
        let interface_syntax_id = self.next_syntax_id();
        let decl = AstDecl::Interface {
            syntax_id: interface_syntax_id,
            name,
            params,
            ports,
            items: items_slice,
            span,
        };
        Ok(self.alloc_decl(decl))
    }

    // ========================================================================
    // Program parsing
    // ========================================================================

    fn parse_program(
        &mut self,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        self.advance();

        // optional automatic
        let _ = self.eat(TokenKind::KwAutomatic);

        let name = self.parse_identifier()?;

        // optional port list
        let ports = if self.is(TokenKind::LParen) {
            self.parse_port_list()?
        } else {
            &[]
        };

        let mut items = Vec::new();
        let mut saw_endprogram = false;
        while !self.eof {
            match self.current_kind() {
                TokenKind::KwEndprogram => {
                    self.advance();
                    saw_endprogram = true;
                    break;
                }
                TokenKind::KwTimeUnit => {
                    let unit_span = self.current_span();
                    self.advance();
                    let value = if let TokenKind::TimeLiteral(tv) =
                        self.current_kind()
                    {
                        tv
                    } else {
                        return Err(self.error(
                            ParserErrorKind::UnexpectedToken {
                                found: self.current_kind(),
                            },
                        ));
                    };
                    self.advance();
                    self.expect(TokenKind::Semicolon)?;
                    items.push(AstProgramItem::TimeUnit {
                        syntax_id: self.next_syntax_id(),
                        value,
                        span: unit_span,
                    });
                }
                TokenKind::KwTimePrecision => {
                    let prec_span = self.current_span();
                    self.advance();
                    let value = if let TokenKind::TimeLiteral(tv) =
                        self.current_kind()
                    {
                        tv
                    } else {
                        return Err(self.error(
                            ParserErrorKind::UnexpectedToken {
                                found: self.current_kind(),
                            },
                        ));
                    };
                    self.advance();
                    self.expect(TokenKind::Semicolon)?;
                    items.push(AstProgramItem::TimePrecision {
                        syntax_id: self.next_syntax_id(),
                        value,
                        span: prec_span,
                    });
                }
                _ => {
                    if let Some(decl) = self.parse_declaration_opt()? {
                        items.push(AstProgramItem::Decl(
                            self.next_syntax_id(),
                            decl,
                            self.current_span(),
                        ));
                    } else if let Some(stmt) = self.parse_statement_opt()? {
                        items.push(AstProgramItem::Stmt(
                            self.next_syntax_id(),
                            self.alloc_stmt(stmt),
                            self.current_span(),
                        ));
                    } else {
                        self.errors.push(
                            self.error(ParserErrorKind::InvalidProgramDecl),
                        );
                        self.advance();
                    }
                }
            }
        }
        if !saw_endprogram {
            self.errors.push(self.error(ParserErrorKind::InvalidProgramDecl));
        }

        let items_slice = self.arena.alloc_slice(&items);
        let program_syntax_id = self.next_syntax_id();
        let decl = AstDecl::Program {
            syntax_id: program_syntax_id,
            name,
            ports,
            items: items_slice,
            span,
        };
        Ok(self.alloc_decl(decl))
    }

    fn parse_modport(&mut self) -> Result<AstInterfaceItem<'a>, ParserError> {
        let span = self.current_span();
        self.advance(); // consume 'modport'
        let name = self.parse_identifier()?;
        self.expect(TokenKind::LParen)?;
        let mut ports = Vec::new();
        while !self.is(TokenKind::RParen) && !self.eof {
            let port_span = self.current_span();
            let direction = match self.current_kind() {
                TokenKind::KwInput => {
                    self.advance();
                    PortDirection::Input
                }
                TokenKind::KwOutput => {
                    self.advance();
                    PortDirection::Output
                }
                TokenKind::KwInout => {
                    self.advance();
                    PortDirection::Inout
                }
                TokenKind::KwClocking => {
                    self.advance();
                    PortDirection::Clocking
                }
                _ => {
                    let found = self.current_kind();
                    return Err(
                        self.error(ParserErrorKind::UnexpectedToken { found })
                    );
                }
            };
            let port_name = self.parse_identifier()?;
            let expr = if self.eat(TokenKind::Dot) {
                // `.port_name(inner_expr)` form
                Some(self.parse_expression()?)
            } else {
                None
            };
            ports.push(AstModportPort {
                direction,
                name: port_name,
                expr,
                span: port_span,
            });
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        self.expect(TokenKind::RParen)?;
        self.expect(TokenKind::Semicolon)?;
        let ports_slice = self.arena.alloc_slice(&ports);
        Ok(AstInterfaceItem::Modport {
            syntax_id: self.next_syntax_id(),
            name,
            ports: ports_slice,
            span,
        })
    }

    // ========================================================================
    // Package parsing
    // ========================================================================

    fn parse_package(
        &mut self,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        self.advance();
        let name = self.parse_identifier()?;
        self.expect(TokenKind::Semicolon)?;

        let mut items = Vec::new();
        while !self.eof {
            match self.current_kind() {
                TokenKind::KwEndpackage => {
                    self.advance();
                    break;
                }
                TokenKind::KwImport => {
                    self.advance();
                    let import_name = self.parse_identifier()?;
                    self.expect(TokenKind::Semicolon)?;
                    let import_syntax_id = self.next_syntax_id();
                    items.push(AstPackageItem::Import(
                        import_syntax_id,
                        import_name,
                        self.current_span(),
                    ));
                    self.expect(TokenKind::Semicolon)?;
                }
                TokenKind::KwExport => {
                    self.advance();
                    let export_name = self.parse_identifier()?;
                    self.expect(TokenKind::Semicolon)?;
                    let export_syntax_id = self.next_syntax_id();
                    items.push(AstPackageItem::Export(
                        export_syntax_id,
                        export_name,
                        self.current_span(),
                    ));
                    self.expect(TokenKind::Semicolon)?;
                }
                _ => {
                    if let Some(decl) = self.parse_declaration_opt()? {
                        let pkg_item_syntax_id = self.next_syntax_id();
                        items.push(AstPackageItem::Decl(
                            pkg_item_syntax_id,
                            decl,
                            self.current_span(),
                        ));
                    } else {
                        self.errors.push(
                            self.error(ParserErrorKind::InvalidPackageDecl),
                        );
                        self.advance();
                    }
                }
            }
        }

        let items_slice = self.arena.alloc_slice(&items);
        let pkg_syntax_id = self.next_syntax_id();
        let decl = AstDecl::Package {
            syntax_id: pkg_syntax_id,
            name,
            items: items_slice,
            span,
        };
        Ok(self.alloc_decl(decl))
    }

    // ========================================================================
    // Class parsing
    // ========================================================================

    fn parse_class(
        &mut self,
        virtual_: bool,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        // explicitly consume 'class'
        self.expect(TokenKind::KwClass)?;
        let name = self.parse_identifier()?;

        let extends = if self.eat(TokenKind::KwExtends) {
            Some(self.parse_identifier()?)
        } else {
            None
        };

        let mut implements = Vec::new();
        if self.eat(TokenKind::KwImplements) {
            implements.push(self.parse_identifier()?);
            while self.eat(TokenKind::Comma) {
                implements.push(self.parse_identifier()?);
            }
        }

        let mut params = Vec::new();
        if self.eat(TokenKind::Hash) && self.eat(TokenKind::LParen) {
            while !self.is(TokenKind::RParen) && !self.eof {
                params.push(self.parse_param_decl()?);
                if !self.eat(TokenKind::Comma) {
                    break;
                }
            }
            self.expect(TokenKind::RParen)?;
        }

        // consume the optional ';' (SV allows class my_class; ... endclass)
        // consume the semicolon regardless of extends/implements/params
        let _ = self.eat(TokenKind::Semicolon);

        let mut items = Vec::new();
        while !self.eof {
            match self.current_kind() {
                TokenKind::KwEndclass => {
                    self.advance();
                    break;
                }
                _ => {
                    if let Some(decl) = self.parse_declaration_opt()? {
                        let class_item_syntax_id = self.next_syntax_id();
                        items.push(AstClassItem::Decl(
                            class_item_syntax_id,
                            decl,
                            self.current_span(),
                        ));
                    } else {
                        self.errors.push(
                            self.error(ParserErrorKind::InvalidClassDecl),
                        );
                        self.advance();
                    }
                }
            }
        }

        let implements_slice = self.arena.alloc_slice(&implements);
        let params_slice = self.arena.alloc_slice(&params);
        let items_slice = self.arena.alloc_slice(&items);
        let class_syntax_id = self.next_syntax_id();

        let decl = AstDecl::Class {
            syntax_id: class_syntax_id,
            name,
            virtual_,
            extends,
            implements: implements_slice,
            params: params_slice,
            items: items_slice,
            span,
        };
        Ok(self.alloc_decl(decl))
    }

    // ========================================================================
    // Primitive parsing
    // ========================================================================

    fn parse_primitive(
        &mut self,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        self.advance();
        let name = self.parse_identifier()?;

        self.expect(TokenKind::LParen)?;
        let mut ports = Vec::new();
        while !self.is(TokenKind::RParen) && !self.eof {
            let port_name = self.parse_identifier()?;
            let port_span = self.current_span();
            // Primitive port types are usually implicit in SV (1-bit)
            let placeholder_syntax_id = self.next_syntax_id();
            let ty = self.alloc_type(AstType::new(
                placeholder_syntax_id,
                AstTypeKind::Placeholder,
                port_span,
            ));
            ports.push(AstPort {
                direction: PortDirection::Input,
                name: port_name,
                ty,
                span: port_span,
            });
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        self.expect(TokenKind::RParen)?;

        let table = Vec::new();
        if self.eat(TokenKind::KwTable) {
            while !self.is(TokenKind::KwEndprimitive) && !self.eof {
                self.advance();
            }
        }

        self.expect(TokenKind::KwEndprimitive)?;

        let ports_slice = self.arena.alloc_slice(&ports);
        let table_slice = self.arena.alloc_slice(&table);
        let primitive_syntax_id = self.next_syntax_id();
        let decl = AstDecl::Primitive {
            syntax_id: primitive_syntax_id,
            name,
            ports: ports_slice,
            table: table_slice,
            span,
        };
        Ok(self.alloc_decl(decl))
    }

    // ========================================================================
    // Config parsing (placeholder)
    // ========================================================================

    fn parse_config(
        &mut self,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        self.advance();
        let name = self.parse_identifier()?;
        while !self.is(TokenKind::KwEndconfig) && !self.eof {
            self.advance();
        }
        self.expect(TokenKind::KwEndconfig)?;
        let config_syntax_id = self.next_syntax_id();
        let decl = AstDecl::Config { syntax_id: config_syntax_id, name, span };
        Ok(self.alloc_decl(decl))
    }

    // ========================================================================
    // Port list parsing
    // ========================================================================

    fn parse_port_list(&mut self) -> Result<&'a [AstPort<'a>], ParserError> {
        self.expect(TokenKind::LParen)?;

        let mut ports = Vec::new();
        if self.is(TokenKind::RParen) {
            self.advance();
            return Ok(&[]);
        }

        while !self.is(TokenKind::RParen) && !self.eof {
            let port = self.parse_port()?;
            ports.push(port);
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }

        self.expect(TokenKind::RParen)?;
        Ok(self.arena.alloc_slice(&ports))
    }

    fn parse_port(&mut self) -> Result<AstPort<'a>, ParserError> {
        let span = self.current_span();

        // NOTE: the match branches below must stay in sync with
        // TokenKind::is_type_keyword()
        let direction = match self.current_kind() {
            TokenKind::KwInput => {
                self.advance();
                PortDirection::Input
            }
            TokenKind::KwOutput => {
                self.advance();
                PortDirection::Output
            }
            TokenKind::KwInout => {
                self.advance();
                PortDirection::Inout
            }
            TokenKind::KwRef => {
                self.advance();
                PortDirection::Ref
            }
            // SV 1800-2017 § 23.2.2: ANSI ports without a declared direction
            // default to inout; this implementation uses Input for now and the
            // Sema phase should validate it.
            _ => PortDirection::Input,
        };

        // SV: if the next token is an identifier (not a type keyword), the
        // type is implicit logic
        let (ty, name) = if self.is_type_keyword() {
            let ty = self.parse_type()?;
            let name = self.parse_identifier()?;
            (ty, name)
        } else {
            // implicit type: logic
            let name = self.parse_identifier()?;
            let logic_syntax_id = self.next_syntax_id();
            let ty = self.alloc_type(AstType::new(
                logic_syntax_id,
                AstTypeKind::Logic { signed: false, width: None },
                span,
            ));
            (ty, name)
        };

        Ok(AstPort { direction, name, ty, span })
    }

    // ========================================================================
    // Generate parsing
    // ========================================================================

    fn parse_generate(&mut self) -> Result<&'a AstDecl<'a>, ParserError> {
        let span = self.current_span();
        self.advance();

        let mut items = Vec::new();
        while !self.is(TokenKind::KwEndgenerate) && !self.eof {
            match self.current_kind() {
                // ========== generate begin ... end ==========
                TokenKind::KwBegin => {
                    let body = self.parse_generate_body()?;
                    let generate_syntax_id = self.next_syntax_id();
                    let decl = AstDecl::Generate {
                        syntax_id: generate_syntax_id,
                        items: body,
                        span: self.current_span(),
                    };
                    items.push(AstGenItem::Generate(
                        self.next_syntax_id(),
                        self.alloc_decl(decl),
                        self.current_span(),
                    ));
                }

                TokenKind::KwIf => {
                    self.advance();
                    self.expect(TokenKind::LParen)?;
                    let cond = self.parse_expression()?;
                    self.expect(TokenKind::RParen)?;

                    let then_items = self.parse_generate_body()?;
                    let else_items = if self.eat(TokenKind::KwElse) {
                        Some(self.parse_generate_body()?)
                    } else {
                        None
                    };

                    items.push(AstGenItem::If {
                        syntax_id: self.next_syntax_id(),
                        cond,
                        then_items,
                        else_items,
                        span: self.current_span(),
                    });
                }

                // ========== KwFor: supports i = 0 (untyped) and
                // genvar i = 0 (typed) ==========
                TokenKind::KwFor => {
                    let for_span = self.current_span();
                    self.advance(); // consume 'for'
                    self.expect(TokenKind::LParen)?;

                    // init: decide whether it is typed (genvar/int) or untyped
                    // (i)
                    let init = if self.is_type_keyword()
                        || self.is(TokenKind::KwGenvar)
                    {
                        // for (genvar i = 0; ...) or for (int i = 0; ...)
                        let var_type = self.parse_type()?;
                        let name = self.parse_identifier()?;
                        self.expect(TokenKind::OpAssign)?;
                        let init_val = self.parse_expression()?;
                        AstGenForInit {
                            var_type,
                            name,
                            init: init_val,
                            span: self.current_span(),
                        }
                    } else {
                        // for (i = 0; ...) — i was already declared as genvar
                        // outside
                        let name = self.parse_identifier()?;
                        self.expect(TokenKind::OpAssign)?;
                        let init_val = self.parse_expression()?;
                        let logic_syntax_id = self.next_syntax_id();
                        let var_type = self.alloc_type(AstType::new(
                            logic_syntax_id,
                            AstTypeKind::Logic { signed: false, width: None },
                            self.current_span(),
                        ));
                        AstGenForInit {
                            var_type,
                            name,
                            init: init_val,
                            span: self.current_span(),
                        }
                    };

                    self.expect(TokenKind::Semicolon)?;
                    let cond = self.parse_expression()?;
                    self.expect(TokenKind::Semicolon)?;

                    // step: i++ or i = i + 1
                    let step_lhs = self.parse_expression()?;
                    let step = if self.eat(TokenKind::OpAssign) {
                        let rhs = self.parse_expression()?;
                        let blocking_assign_syntax_id = self.next_syntax_id();
                        self.alloc_stmt(AstStmt::BlockingAssign {
                            syntax_id: blocking_assign_syntax_id,
                            lhs: step_lhs,
                            rhs,
                            span: self.current_span(),
                        })
                    } else if self.eat(TokenKind::OpIncrement) {
                        let post_increment_syntax_id = self.next_syntax_id();
                        let inc = self.alloc_expr(AstExpr::PostIncrement {
                            syntax_id: post_increment_syntax_id,
                            operand: step_lhs,
                            span: self.current_span(),
                        });
                        let expr_stmt_syntax_id = self.next_syntax_id();
                        self.alloc_stmt(AstStmt::ExprStmt {
                            syntax_id: expr_stmt_syntax_id,
                            expr: inc,
                            span: self.current_span(),
                        })
                    } else {
                        let expr_stmt_syntax_id = self.next_syntax_id();
                        self.alloc_stmt(AstStmt::ExprStmt {
                            syntax_id: expr_stmt_syntax_id,
                            expr: step_lhs,
                            span: self.current_span(),
                        })
                    };

                    self.expect(TokenKind::RParen)?;
                    let body = self.parse_generate_body()?;

                    let for_syntax_id = self.next_syntax_id();
                    items.push(AstGenItem::For {
                        syntax_id: for_syntax_id,
                        init,
                        cond,
                        step,
                        body,
                        span: for_span,
                    });
                }

                // ========== KwCase: unchanged ==========
                TokenKind::KwCase => {
                    let case_span = self.current_span();
                    self.advance();
                    self.expect(TokenKind::LParen)?;
                    let expr = self.parse_expression()?;
                    self.expect(TokenKind::RParen)?;

                    let mut case_items = Vec::new();
                    while !self.is(TokenKind::KwEndcase) && !self.eof {
                        if self.eat(TokenKind::KwDefault) {
                            self.expect(TokenKind::Colon)?;
                            let body = self.parse_generate_body()?;
                            let branch_syntax_id = self.next_syntax_id();
                            let branch = AstGenCaseItem {
                                syntax_id: branch_syntax_id,
                                patterns: &[],
                                items: self.arena.alloc_slice(&body),
                                span: self.current_span(),
                            };
                            case_items.push(branch);
                        } else {
                            let mut patterns = Vec::new();
                            patterns.push(self.parse_expression()?);
                            while self.eat(TokenKind::Comma) {
                                patterns.push(self.parse_expression()?);
                            }
                            self.expect(TokenKind::Colon)?;
                            let body = self.parse_generate_body()?;
                            let branch_syntax_id = self.next_syntax_id();
                            let branch = AstGenCaseItem {
                                syntax_id: branch_syntax_id,
                                patterns: self.arena.alloc_slice(&patterns),
                                items: self.arena.alloc_slice(&body),
                                span: self.current_span(),
                            };
                            case_items.push(branch);
                        }
                    }
                    self.expect(TokenKind::KwEndcase)?;

                    let generate_case_syntax_id = self.next_syntax_id();
                    let case_decl = AstDecl::GenerateCase {
                        syntax_id: generate_case_syntax_id,
                        expr,
                        items: self.arena.alloc_slice(&case_items),
                        span: case_span,
                    };
                    let gen_item_syntax_id = self.next_syntax_id();
                    items.push(AstGenItem::Generate(
                        gen_item_syntax_id,
                        self.alloc_decl(case_decl),
                        case_span,
                    ));
                }

                // ========== fallback ==========
                _ => {
                    if let Some(decl) = self.parse_declaration_opt()? {
                        items.push(AstGenItem::Decl(
                            self.next_syntax_id(),
                            decl,
                            self.current_span(),
                        ));
                    } else {
                        self.errors.push(
                            self.error(ParserErrorKind::InvalidModuleDecl),
                        );
                        self.advance();
                    }
                }
            }
        }

        self.expect(TokenKind::KwEndgenerate)?;

        let items_slice = self.arena.alloc_slice(&items);
        let generated_id = self.next_syntax_id();
        let decl = AstDecl::Generate {
            syntax_id: generated_id,
            items: items_slice,
            span,
        };
        Ok(self.alloc_decl(decl))
    }

    fn parse_generate_body(
        &mut self,
    ) -> Result<&'a [AstGenItem<'a>], ParserError> {
        if self.eat(TokenKind::KwBegin) {
            // optional label: begin : label_name
            if self.eat(TokenKind::Colon) {
                self.parse_identifier()?;
            }
            let mut body_items = Vec::new();
            while !self.is(TokenKind::KwEnd) && !self.eof {
                if let Some(decl) = self.parse_declaration_opt()? {
                    body_items.push(AstGenItem::Decl(
                        self.next_syntax_id(),
                        decl,
                        self.current_span(),
                    ));
                } else if let Some(stmt) = self.parse_statement_opt()? {
                    body_items.push(AstGenItem::Stmt(
                        self.next_syntax_id(),
                        self.alloc_stmt(stmt),
                        self.current_span(),
                    ));
                } else {
                    break;
                }
            }
            self.expect(TokenKind::KwEnd)?;
            Ok(self.arena.alloc_slice(&body_items))
        } else {
            // single-line generate item
            let item = if let Some(decl) = self.parse_declaration_opt()? {
                AstGenItem::Decl(
                    self.next_syntax_id(),
                    decl,
                    self.current_span(),
                )
            } else if let Some(stmt) = self.parse_statement_opt()? {
                AstGenItem::Stmt(
                    self.next_syntax_id(),
                    self.alloc_stmt(stmt),
                    self.current_span(),
                )
            } else {
                return Err(self.error(ParserErrorKind::InvalidModuleDecl));
            };
            Ok(self.arena.alloc_slice(&[item]))
        }
    }

    // ========================================================================
    // Declaration parsing
    // ========================================================================

    fn parse_declaration_opt(
        &mut self,
    ) -> Result<Option<&'a AstDecl<'a>>, ParserError> {
        let span = self.current_span();

        match self.current_kind() {
            TokenKind::KwTypedef => self.parse_typedef(span).map(Some),
            TokenKind::KwStruct => self.parse_struct_def(span).map(Some),
            TokenKind::KwUnion => self.parse_union_def(span).map(Some),
            TokenKind::KwEnum => self.parse_enum_def(span).map(Some),
            TokenKind::KwPure => self.parse_function(span).map(Some),
            TokenKind::KwExtern => self.parse_function(span).map(Some),
            TokenKind::KwVirtual => {
                if matches!(
                    self.peek_kind(),
                    Some(TokenKind::KwFunction) | Some(TokenKind::KwTask)
                ) {
                    self.parse_function(span).map(Some)
                } else {
                    self.parse_var_decl(span).map(Some)
                }
            }
            TokenKind::KwFinal => self.parse_function(span).map(Some),
            TokenKind::KwFunction => self.parse_function(span).map(Some),
            TokenKind::KwTask => self.parse_task(span).map(Some),
            TokenKind::KwClass => self.parse_class_decl(span).map(Some),
            TokenKind::KwInterface => self.parse_interface(span).map(Some),
            TokenKind::KwImport => {
                if matches!(self.peek_kind(), Some(TokenKind::StringLiteral(_)))
                {
                    self.parse_dpi_import(span).map(Some)
                } else {
                    self.parse_import(span).map(Some)
                }
            }
            TokenKind::KwExport => self.parse_dpi_export(span).map(Some),
            TokenKind::KwBind => self.parse_bind(span).map(Some),
            TokenKind::KwAssert
            | TokenKind::KwAssume
            | TokenKind::KwCover
            | TokenKind::KwRestrict => self.parse_assertion(span).map(Some),
            TokenKind::KwSequence => self.parse_sequence(span).map(Some),
            TokenKind::KwProperty => self.parse_property_decl(span).map(Some),
            TokenKind::KwCovergroup => self.parse_covergroup(span).map(Some),
            TokenKind::KwVar => self.parse_var_decl(span).map(Some),
            TokenKind::KwParam | TokenKind::KwParameter => {
                self.parse_param(span).map(Some)
            }
            TokenKind::KwLocalparam => self.parse_localparam(span).map(Some),
            TokenKind::KwConstraint => self.parse_constraint(span).map(Some),
            TokenKind::KwLogic
            | TokenKind::KwBit
            | TokenKind::KwReg
            | TokenKind::KwWire
            | TokenKind::KwInt
            | TokenKind::KwByte
            | TokenKind::KwShortint
            | TokenKind::KwLongint
            | TokenKind::KwInteger
            | TokenKind::KwTime
            | TokenKind::KwReal
            | TokenKind::KwShortreal
            | TokenKind::KwString
            | TokenKind::KwChandle
            | TokenKind::KwVoid
            | TokenKind::KwEvent => self.parse_var_decl(span).map(Some),
            TokenKind::KwRand | TokenKind::KwRandc => {
                self.parse_var_decl(span).map(Some)
            }
            TokenKind::KwLet => self.parse_let(span).map(Some),
            TokenKind::Identifier(type_name) => {
                if matches!(self.peek_kind(), Some(TokenKind::Colon)) {
                    // Labeled item: a_ok: assert property (...);
                    self.advance(); // consume identifier
                    self.advance(); // consume colon
                    self.parse_declaration_opt()
                } else if matches!(
                    self.peek_kind(),
                    Some(TokenKind::Identifier(_))
                ) {
                    self.parse_var_decl_with_user_type(span, type_name)
                        .map(Some)
                } else {
                    Ok(None)
                }
            }
            _ => Ok(None),
        }
    }

    fn parse_bind(
        &mut self,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        self.advance(); // consume 'bind'
        let target = self.parse_identifier()?; // DUT module/instance name
        let module = self.parse_identifier()?; // module name to bind
        let instance = self.parse_identifier()?; // binding instance name

        // optional parameters: #(.W(8))
        let mut params = Vec::new();
        if self.eat(TokenKind::Hash) {
            self.expect(TokenKind::LParen)?;
            while !self.is(TokenKind::RParen) && !self.eof {
                self.expect(TokenKind::Dot)?;
                let pname = self.parse_identifier()?;
                self.expect(TokenKind::LParen)?;
                let pexpr = self.parse_expression()?;
                self.expect(TokenKind::RParen)?;
                params.push(AstInstanceParam {
                    name: pname,
                    expr: pexpr,
                    span: self.current_span(),
                });
                if !self.eat(TokenKind::Comma) {
                    break;
                }
            }
            self.expect(TokenKind::RParen)?;
        }

        // port connection: (.clk(clk), .rst(rst))
        let mut conns = Vec::new();
        if self.eat(TokenKind::LParen) {
            while !self.is(TokenKind::RParen) && !self.eof {
                self.expect(TokenKind::Dot)?;
                let port = self.parse_identifier()?;
                self.expect(TokenKind::LParen)?;
                let expr = self.parse_expression()?;
                self.expect(TokenKind::RParen)?;
                conns.push(AstPortConnection {
                    syntax_id: self.next_syntax_id(),
                    port,
                    expr,
                    span: self.current_span(),
                });
                if !self.eat(TokenKind::Comma) {
                    break;
                }
            }
            self.expect(TokenKind::RParen)?;
        }
        self.expect(TokenKind::Semicolon)?;

        let bind_syntax_id = self.next_syntax_id();
        Ok(self.alloc_decl(AstDecl::Bind {
            syntax_id: bind_syntax_id,
            target,
            module,
            instance,
            params: self.arena.alloc_slice(&params),
            conns: self.arena.alloc_slice(&conns),
            span,
        }))
    }

    fn parse_dpi_import(
        &mut self,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        self.advance(); // consume 'import'
        let spec = if let TokenKind::StringLiteral(sym) = self.current_kind() {
            self.advance();
            sym
        } else {
            return Err(self.error(ParserErrorKind::UnexpectedToken {
                found: self.current_kind(),
            }));
        };
        // TODO: once TokenKind adds KwContext, self.eat(KwContext) here
        let pure = self.eat(TokenKind::KwPure);
        let is_task = if self.eat(TokenKind::KwTask) {
            true
        } else if self.eat(TokenKind::KwFunction) {
            false
        } else {
            return Err(self.error(ParserErrorKind::UnexpectedToken {
                found: self.current_kind(),
            }));
        };
        let return_ty = if is_task { None } else { Some(self.parse_type()?) };
        let name = self.parse_identifier()?;
        let mut params = Vec::new();
        if self.eat(TokenKind::LParen) {
            while !self.is(TokenKind::RParen) && !self.eof {
                params.push(self.parse_param_decl()?);
                if !self.eat(TokenKind::Comma) {
                    break;
                }
            }
            self.expect(TokenKind::RParen)?;
        }
        self.expect(TokenKind::Semicolon)?;
        let params_slice = self.arena.alloc_slice(&params);
        let dpi_import_syntax_id = self.next_syntax_id();
        Ok(self.alloc_decl(AstDecl::DpiImport {
            syntax_id: dpi_import_syntax_id,
            spec,
            context_: false,
            pure,
            is_task,
            return_ty,
            name,
            params: params_slice,
            span,
        }))
    }

    fn parse_dpi_export(
        &mut self,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        self.advance(); // consume 'export'
        let spec = if let TokenKind::StringLiteral(sym) = self.current_kind() {
            self.advance();
            sym
        } else {
            return Err(self.error(ParserErrorKind::UnexpectedToken {
                found: self.current_kind(),
            }));
        };
        // skip the optional 'function' / 'task' keywords
        let _ = self.eat(TokenKind::KwFunction) || self.eat(TokenKind::KwTask);
        let name = self.parse_identifier()?;
        let alias = if self.eat(TokenKind::OpAssign) {
            Some(self.parse_identifier()?)
        } else {
            None
        };
        self.expect(TokenKind::Semicolon)?;
        let dpi_export_syntax_id = self.next_syntax_id();
        Ok(self.alloc_decl(AstDecl::DpiExport {
            syntax_id: dpi_export_syntax_id,
            spec,
            name,
            alias,
            span,
        }))
    }

    fn parse_assertion(
        &mut self,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        let kind = self.current_kind();
        self.advance(); // consume assert / assume / cover

        // ===== concurrent assertion: assert property (...) =====
        if self.eat(TokenKind::KwProperty) {
            let label = if self.eat(TokenKind::Colon) {
                let id = self.parse_identifier()?;
                Some(id)
            } else {
                None
            };

            let has_parens = self.eat(TokenKind::LParen);
            // skip the optional @(posedge clk)
            if self.eat(TokenKind::At) {
                self.expect(TokenKind::LParen)?;
                let _ = self.eat(TokenKind::KwPosedge)
                    || self.eat(TokenKind::KwNegedge);
                let _ = self.parse_expression()?;
                self.expect(TokenKind::RParen)?;
            }

            // unary prefix
            let mut expr = if self.eat(TokenKind::OpLogicalNot) {
                let sub = self.parse_primary_expr()?;
                let logic_not_syntax_id = self.next_syntax_id();
                self.alloc_expr(AstExpr::UnaryOp {
                    syntax_id: logic_not_syntax_id,
                    op: UnaryOp::LogicalNot,
                    operand: sub,
                    span: self.current_span(),
                })
            } else if self.eat(TokenKind::OpBitNot) {
                let sub = self.parse_primary_expr()?;
                let bit_not_syntax_id = self.next_syntax_id();
                self.alloc_expr(AstExpr::UnaryOp {
                    syntax_id: bit_not_syntax_id,
                    op: UnaryOp::BitNot,
                    operand: sub,
                    span: self.current_span(),
                })
            } else if self.eat(TokenKind::OpBitAnd) {
                let sub = self.parse_primary_expr()?;
                let reduction_and_syntax_id = self.next_syntax_id();
                self.alloc_expr(AstExpr::UnaryOp {
                    syntax_id: reduction_and_syntax_id,
                    op: UnaryOp::ReductionAnd,
                    operand: sub,
                    span: self.current_span(),
                })
            } else {
                self.parse_primary_expr()?
            };

            // ## delay: req ##1 ack
            while self.is(TokenKind::OpDelay) {
                self.advance(); // consume ##
                let delay = self.parse_primary_expr()?; // consume 1
                let right = self.parse_primary_expr()?; // consume b
                let seq_delay_syntax_id = self.next_syntax_id();
                expr = self.alloc_expr(AstExpr::SeqDelay {
                    syntax_id: seq_delay_syntax_id,
                    left: expr,
                    delay,
                    right,
                    span: self.current_span(),
                });
            }

            // && / ||
            while matches!(
                self.current_kind(),
                TokenKind::OpLogicalAnd | TokenKind::OpLogicalOr
            ) {
                let op = if self.eat(TokenKind::OpLogicalAnd) {
                    BinaryOp::LogicalAnd
                } else if self.eat(TokenKind::OpLogicalOr) {
                    BinaryOp::LogicalOr
                } else {
                    unreachable!()
                };
                let right = self.parse_primary_expr()?;
                let binary_op_syntax_id = self.next_syntax_id();
                expr = self.alloc_expr(AstExpr::BinaryOp {
                    syntax_id: binary_op_syntax_id,
                    op,
                    left: expr,
                    right,
                    span: self.current_span(),
                });
            }

            // |-> / |=>
            while self.is(TokenKind::OpArrow)
                || self.is(TokenKind::OpImpl)
                || self.is(TokenKind::OpBitOr)
            {
                let op = if self.eat(TokenKind::OpArrow) {
                    BinaryOp::Implication
                } else if self.eat(TokenKind::OpImpl) {
                    BinaryOp::Implication
                } else if self.eat(TokenKind::OpBitOr) {
                    // handle |-> or |=>
                    if self.eat(TokenKind::OpArrow)
                        || self.eat(TokenKind::OpImpl)
                    {
                        BinaryOp::Implication
                    } else {
                        return Err(self.error(
                            ParserErrorKind::UnexpectedToken {
                                found: self.current_kind(),
                            },
                        ));
                    }
                } else {
                    unreachable!()
                };

                let right = self.parse_primary_expr()?;
                let binary_op_syntax_id = self.next_syntax_id();
                expr = self.alloc_expr(AstExpr::BinaryOp {
                    syntax_id: binary_op_syntax_id,
                    op,
                    left: expr,
                    right,
                    span: self.current_span(),
                });
            }

            if has_parens {
                self.expect(TokenKind::RParen)?;
            }

            self.expect(TokenKind::Semicolon)?;
            let decl = match kind {
                TokenKind::KwAssert => {
                    let assert_syntax_id = self.next_syntax_id();
                    AstDecl::AssertProperty {
                        syntax_id: assert_syntax_id,
                        expr,
                        label,
                        span,
                    }
                }
                TokenKind::KwAssume => {
                    let assume_property_syntax_id = self.next_syntax_id();
                    AstDecl::AssumeProperty {
                        syntax_id: assume_property_syntax_id,
                        expr,
                        label,
                        span,
                    }
                }
                TokenKind::KwCover => {
                    let cover_syntax_id = self.next_syntax_id();
                    AstDecl::CoverProperty {
                        syntax_id: cover_syntax_id,
                        expr,
                        label,
                        span,
                    }
                }
                _ => unreachable!(),
            };
            return Ok(self.alloc_decl(decl));
        }

        // ===== immediate assertion: assert (a == b); =====
        let label = if self.eat(TokenKind::Colon) {
            Some(self.parse_identifier()?)
        } else {
            None
        };
        let expr = self.parse_expression()?;
        self.expect(TokenKind::Semicolon)?;
        let decl = match kind {
            TokenKind::KwAssert => {
                let assert_syntax_id = self.next_syntax_id();
                AstDecl::Assert {
                    syntax_id: assert_syntax_id,
                    expr,
                    label,
                    span,
                }
            }
            TokenKind::KwAssume => {
                let assume_syntax_id = self.next_syntax_id();
                AstDecl::Assume {
                    syntax_id: assume_syntax_id,
                    expr,
                    label,
                    span,
                }
            }
            TokenKind::KwCover => {
                let cover_syntax_id = self.next_syntax_id();
                AstDecl::Cover { syntax_id: cover_syntax_id, expr, label, span }
            }
            TokenKind::KwRestrict => {
                let restrict_syntax_id = self.next_syntax_id();
                AstDecl::Restrict {
                    syntax_id: restrict_syntax_id,
                    expr,
                    label,
                    span,
                }
            }
            _ => unreachable!(),
        };
        Ok(self.alloc_decl(decl))
    }

    fn parse_property_decl(
        &mut self,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        self.advance(); // consume 'property'
        let name = self.parse_identifier()?;
        self.expect(TokenKind::Semicolon)?;

        if self.eat(TokenKind::At) {
            self.expect(TokenKind::LParen)?;
            let _ = self.eat(TokenKind::KwPosedge)
                || self.eat(TokenKind::KwNegedge);
            let _ = self.parse_expression()?;
            self.expect(TokenKind::RParen)?;
        }

        let expr = if !self.is(TokenKind::KwEndproperty) {
            let mut e = if self.eat(TokenKind::OpLogicalNot) {
                let sub = self.parse_primary_expr()?;
                let logic_not_syntax_id = self.next_syntax_id();
                self.alloc_expr(AstExpr::UnaryOp {
                    syntax_id: logic_not_syntax_id,
                    op: UnaryOp::LogicalNot,
                    operand: sub,
                    span: self.current_span(),
                })
            } else if self.eat(TokenKind::OpBitNot) {
                let sub = self.parse_primary_expr()?;
                let bit_not_syntax_id = self.next_syntax_id();
                self.alloc_expr(AstExpr::UnaryOp {
                    syntax_id: bit_not_syntax_id,
                    op: UnaryOp::BitNot,
                    operand: sub,
                    span: self.current_span(),
                })
            } else if self.eat(TokenKind::OpBitAnd) {
                let sub = self.parse_primary_expr()?;
                let reduction_and_syntax_id = self.next_syntax_id();
                self.alloc_expr(AstExpr::UnaryOp {
                    syntax_id: reduction_and_syntax_id,
                    op: UnaryOp::ReductionAnd,
                    operand: sub,
                    span: self.current_span(),
                })
            } else {
                self.parse_primary_expr()?
            };

            while self.is(TokenKind::OpDelay) {
                self.advance();
                let delay = self.parse_primary_expr()?;
                let right = self.parse_primary_expr()?;
                let seq_delay_syntax_id = self.next_syntax_id();
                e = self.alloc_expr(AstExpr::SeqDelay {
                    syntax_id: seq_delay_syntax_id,
                    left: e,
                    delay,
                    right,
                    span: self.current_span(),
                });
            }

            while matches!(
                self.current_kind(),
                TokenKind::OpLogicalAnd | TokenKind::OpLogicalOr
            ) {
                let op = if self.eat(TokenKind::OpLogicalAnd) {
                    BinaryOp::LogicalAnd
                } else if self.eat(TokenKind::OpLogicalOr) {
                    BinaryOp::LogicalOr
                } else {
                    unreachable!()
                };

                let right = self.parse_primary_expr()?;
                let binary_op_syntax_id = self.next_syntax_id();
                e = self.alloc_expr(AstExpr::BinaryOp {
                    syntax_id: binary_op_syntax_id,
                    op,
                    left: e,
                    right,
                    span: self.current_span(),
                });
            }

            while self.is(TokenKind::OpArrow)
                || self.is(TokenKind::OpImpl)
                || self.is(TokenKind::OpBitOr)
            {
                let op = if self.eat(TokenKind::OpArrow) {
                    BinaryOp::Implication
                } else if self.eat(TokenKind::OpImpl) {
                    BinaryOp::Implication
                } else if self.eat(TokenKind::OpBitOr) {
                    if self.eat(TokenKind::OpArrow)
                        || self.eat(TokenKind::OpImpl)
                    {
                        BinaryOp::Implication
                    } else {
                        return Err(self.error(
                            ParserErrorKind::UnexpectedToken {
                                found: self.current_kind(),
                            },
                        ));
                    }
                } else {
                    unreachable!()
                };

                let right = self.parse_primary_expr()?;
                let binary_op_syntax_id = self.next_syntax_id();
                e = self.alloc_expr(AstExpr::BinaryOp {
                    syntax_id: binary_op_syntax_id,
                    op,
                    left: e,
                    right,
                    span: self.current_span(),
                });
            }

            let _ = self.eat(TokenKind::Semicolon);
            Some(e)
        } else {
            None
        };

        self.expect(TokenKind::KwEndproperty)?;
        let property_syntax_id = self.next_syntax_id();
        Ok(self.alloc_decl(AstDecl::Property {
            syntax_id: property_syntax_id,
            name,
            expr,
            span,
        }))
    }

    fn parse_sequence(
        &mut self,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        self.advance(); // consume 'sequence'
        let name = self.parse_identifier()?;
        self.expect(TokenKind::Semicolon)?;

        if self.eat(TokenKind::At) {
            self.expect(TokenKind::LParen)?;
            let _ = self.eat(TokenKind::KwPosedge)
                || self.eat(TokenKind::KwNegedge);
            let _ = self.parse_expression()?;
            self.expect(TokenKind::RParen)?;
        }

        let expr = if !self.is(TokenKind::KwEndsequence) {
            let mut e = if self.eat(TokenKind::OpLogicalNot) {
                let sub = self.parse_primary_expr()?;
                let logic_not_syntax_id = self.next_syntax_id();
                self.alloc_expr(AstExpr::UnaryOp {
                    syntax_id: logic_not_syntax_id,
                    op: UnaryOp::LogicalNot,
                    operand: sub,
                    span: self.current_span(),
                })
            } else if self.eat(TokenKind::OpBitNot) {
                let sub = self.parse_primary_expr()?;
                let bit_not_syntax_id = self.next_syntax_id();
                self.alloc_expr(AstExpr::UnaryOp {
                    syntax_id: bit_not_syntax_id,
                    op: UnaryOp::BitNot,
                    operand: sub,
                    span: self.current_span(),
                })
            } else if self.eat(TokenKind::OpBitAnd) {
                let sub = self.parse_primary_expr()?;
                let reduction_and_syntax_id = self.next_syntax_id();
                self.alloc_expr(AstExpr::UnaryOp {
                    syntax_id: reduction_and_syntax_id,
                    op: UnaryOp::ReductionAnd,
                    operand: sub,
                    span: self.current_span(),
                })
            } else {
                self.parse_primary_expr()?
            };

            while self.is(TokenKind::OpDelay) {
                self.advance();
                let delay = self.parse_primary_expr()?;
                let right = self.parse_primary_expr()?;
                let seq_delay_syntax_id = self.next_syntax_id();
                e = self.alloc_expr(AstExpr::SeqDelay {
                    syntax_id: seq_delay_syntax_id,
                    left: e,
                    delay,
                    right,
                    span: self.current_span(),
                });
            }

            while matches!(
                self.current_kind(),
                TokenKind::OpLogicalAnd | TokenKind::OpLogicalOr
            ) {
                let op = if self.eat(TokenKind::OpLogicalAnd) {
                    BinaryOp::LogicalAnd
                } else if self.eat(TokenKind::OpLogicalOr) {
                    BinaryOp::LogicalOr
                } else {
                    unreachable!()
                };

                let right = self.parse_primary_expr()?;
                let binary_op_syntax_id = self.next_syntax_id();
                e = self.alloc_expr(AstExpr::BinaryOp {
                    syntax_id: binary_op_syntax_id,
                    op,
                    left: e,
                    right,
                    span: self.current_span(),
                });
            }

            // handle req |-> ack or req |=| ack
            while self.is(TokenKind::OpArrow)
                || self.is(TokenKind::OpImpl)
                || self.is(TokenKind::OpBitOr)
            {
                let op = if self.eat(TokenKind::OpArrow) {
                    BinaryOp::Implication
                } else if self.eat(TokenKind::OpImpl) {
                    BinaryOp::Implication
                } else if self.eat(TokenKind::OpBitOr) {
                    if self.eat(TokenKind::OpArrow)
                        || self.eat(TokenKind::OpImpl)
                    {
                        BinaryOp::Implication
                    } else {
                        return Err(self.error(
                            ParserErrorKind::UnexpectedToken {
                                found: self.current_kind(),
                            },
                        ));
                    }
                } else {
                    unreachable!()
                };

                let right = self.parse_primary_expr()?;
                let binary_op_syntax_id = self.next_syntax_id();
                e = self.alloc_expr(AstExpr::BinaryOp {
                    syntax_id: binary_op_syntax_id,
                    op,
                    left: e,
                    right,
                    span: self.current_span(),
                });
            }

            let _ = self.eat(TokenKind::Semicolon);
            Some(e)
        } else {
            None
        };

        self.expect(TokenKind::KwEndsequence)?;
        let sequence_syntax_id = self.next_syntax_id();
        Ok(self.alloc_decl(AstDecl::Sequence {
            syntax_id: sequence_syntax_id,
            name,
            expr,
            span,
        }))
    }

    fn parse_let(
        &mut self,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        self.advance(); // consume 'let'
        let name = self.parse_identifier()?;
        self.expect(TokenKind::OpAssign)?;
        let expr = self.parse_expression()?;
        self.expect(TokenKind::Semicolon)?;
        let let_syntax_id = self.next_syntax_id();
        let decl = AstDecl::Let { syntax_id: let_syntax_id, name, expr, span };
        Ok(self.alloc_decl(decl))
    }

    fn parse_constraint(
        &mut self,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        self.advance(); // consume 'constraint'
        let name = self.parse_identifier()?;
        self.expect(TokenKind::LBrace)?;

        let mut body = Vec::new();
        while !self.is(TokenKind::RBrace) && !self.eof {
            let expr = self.parse_constraint_expr()?; // data > 0
            self.expect(TokenKind::Semicolon)?; // ends with a semicolon
            body.push(expr);
        }

        self.expect(TokenKind::RBrace)?;
        let constraint_syntax_id = self.next_syntax_id();
        Ok(self.alloc_decl(AstDecl::Constraint {
            syntax: constraint_syntax_id,
            name,
            body: self.arena.alloc_slice(&body),
            span,
        }))
    }

    /// Parse a single constraint expression, supporting:
    ///   expr
    ///   expr inside { range_list }
    ///   expr dist { dist_list }
    ///   expr -> expr          (implication, e.g. soft x < 5 -> y > 0;)
    ///   !expr / expr && expr / expr || expr
    fn parse_constraint_expr(
        &mut self,
    ) -> Result<&'a AstExpr<'a>, ParserError> {
        // unary !
        if self.eat(TokenKind::OpLogicalNot) {
            let sub = self.parse_constraint_expr()?;
            let logic_not_syntax_id = self.next_syntax_id();
            return Ok(self.alloc_expr(AstExpr::UnaryOp {
                syntax_id: logic_not_syntax_id,
                op: UnaryOp::LogicalNot,
                operand: sub,
                span: self.current_span(),
            }));
        }

        // parse the base operand (supporting parentheses)
        let mut left = if self.is(TokenKind::LParen) {
            self.advance();
            let expr = self.parse_constraint_expr()?;
            self.expect(TokenKind::RParen)?;
            expr
        } else {
            self.parse_primary_expr()?
        };

        // relational operators: ==  !=  <  >  <=  >=
        while matches!(
            self.current_kind(),
            TokenKind::OpEq
                | TokenKind::OpNeq
                | TokenKind::OpLt
                | TokenKind::OpGt
                | TokenKind::OpLe
                | TokenKind::OpGe
        ) {
            let op = if self.eat(TokenKind::OpEq) {
                BinaryOp::Eq
            } else if self.eat(TokenKind::OpNeq) {
                BinaryOp::Neq
            } else if self.eat(TokenKind::OpLt) {
                BinaryOp::Lt
            } else if self.eat(TokenKind::OpGt) {
                BinaryOp::Gt
            } else if self.eat(TokenKind::OpLe) {
                BinaryOp::Le
            } else {
                BinaryOp::Ge
            };
            let right = if self.is(TokenKind::LParen) {
                self.advance();
                let e = self.parse_constraint_expr()?;
                self.expect(TokenKind::RParen)?;
                e
            } else {
                self.parse_primary_expr()?
            };
            let binary_op_syntax_id = self.next_syntax_id();
            left = self.alloc_expr(AstExpr::BinaryOp {
                syntax_id: binary_op_syntax_id,
                op,
                left,
                right,
                span: self.current_span(),
            });
        }

        // implication ->
        if self.eat(TokenKind::OpImpl) || self.eat(TokenKind::OpArrow) {
            let right = self.parse_constraint_expr()?;
            let implication_syntax_id = self.next_syntax_id();
            return Ok(self.alloc_expr(AstExpr::BinaryOp {
                syntax_id: implication_syntax_id,
                op: BinaryOp::Implication,
                left,
                right,
                span: self.current_span(),
            }));
        }

        // inside
        if self.eat(TokenKind::KwInside) {
            self.expect(TokenKind::LBrace)?;
            let mut items = Vec::new();
            while !self.is(TokenKind::RBrace) && !self.eof {
                // explicit range [lo:hi]
                if self.eat(TokenKind::LBrack) {
                    let lo = self.parse_expression()?;
                    self.expect(TokenKind::Colon)?;
                    let hi = self.parse_expression()?;
                    self.expect(TokenKind::RBrack)?;
                    let range_syntax_id = self.next_syntax_id();
                    let range = self.arena.alloc(AstRange {
                        syntax_id: range_syntax_id,
                        msb: lo,
                        lsb: hi,
                        span: self.current_span(),
                    });
                    let range_syntax_id = self.next_syntax_id();
                    items.push(self.alloc_expr(AstExpr::Range {
                        syntax_id: range_syntax_id,
                        range,
                        span: self.current_span(),
                    }));
                } else {
                    let val = self.parse_expression()?;
                    items.push(val);
                }
                if !self.eat(TokenKind::Comma) {
                    break;
                }
            }
            self.expect(TokenKind::RBrace)?;
            let binary_op_syntax_id = self.next_syntax_id();
            let concatenate_syntax_id = self.next_syntax_id();
            return Ok(self.alloc_expr(AstExpr::BinaryOp {
                syntax_id: binary_op_syntax_id,
                op: BinaryOp::Inside,
                left,
                right: self.alloc_expr(AstExpr::Concatenate {
                    syntax_id: concatenate_syntax_id,
                    elems: self.arena.alloc_slice(&items),
                    span: self.current_span(),
                }),
                span: self.current_span(),
            }));
        }

        // dist
        if self.eat(TokenKind::KwDist) {
            self.expect(TokenKind::LBrace)?;
            let mut items = Vec::new();
            while !self.is(TokenKind::RBrace) && !self.eof {
                // dist may also contain [lo:hi]
                if self.eat(TokenKind::LBrack) {
                    let lo = self.parse_expression()?;
                    self.expect(TokenKind::Colon)?;
                    let hi = self.parse_expression()?;
                    self.expect(TokenKind::RBrack)?;
                    let range_syntax_id = self.next_syntax_id();
                    let range = self.arena.alloc(AstRange {
                        syntax_id: range_syntax_id,
                        msb: lo,
                        lsb: hi,
                        span: self.current_span(),
                    });
                    let range_syntax_id = self.next_syntax_id();
                    let range_expr = self.alloc_expr(AstExpr::Range {
                        syntax_id: range_syntax_id,
                        range,
                        span: self.current_span(),
                    });
                    // check the weight that follows: := w or :/ w
                    let weight = if self.eat(TokenKind::Colon) {
                        if self.eat(TokenKind::OpAssign) {
                            Some(self.parse_expression()?)
                        } else if self.eat(TokenKind::OpSlash) {
                            Some(self.parse_expression()?)
                        } else {
                            return Err(self.error(
                                ParserErrorKind::UnexpectedToken {
                                    found: self.current_kind(),
                                },
                            ));
                        }
                    } else {
                        None
                    };
                    let dist_item_syntax_id = self.next_syntax_id();
                    items.push(self.alloc_expr(AstExpr::DistItem {
                        syntax_id: dist_item_syntax_id,
                        value: range_expr,
                        weight,
                        span: self.current_span(),
                    }));
                } else {
                    // original ordinary value parsing logic (unchanged)
                    let value = self.parse_expression()?;
                    let weight = if self.eat(TokenKind::Colon) {
                        if self.eat(TokenKind::OpAssign) {
                            Some(self.parse_expression()?)
                        } else if self.eat(TokenKind::OpSlash) {
                            Some(self.parse_expression()?)
                        } else {
                            return Err(self.error(
                                ParserErrorKind::UnexpectedToken {
                                    found: self.current_kind(),
                                },
                            ));
                        }
                    } else {
                        None
                    };
                    let dist_item_syntax_id = self.next_syntax_id();
                    items.push(self.alloc_expr(AstExpr::DistItem {
                        syntax_id: dist_item_syntax_id,
                        value,
                        weight,
                        span: self.current_span(),
                    }));
                }
                if !self.eat(TokenKind::Comma) {
                    break;
                }
            }
            self.expect(TokenKind::RBrace)?;
            let binary_op_syntax_id = self.next_syntax_id();
            let concatenate_syntax_id = self.next_syntax_id();
            return Ok(self.alloc_expr(AstExpr::BinaryOp {
                syntax_id: binary_op_syntax_id,
                op: BinaryOp::Dist,
                left,
                right: self.alloc_expr(AstExpr::Concatenate {
                    syntax_id: concatenate_syntax_id,
                    elems: self.arena.alloc_slice(&items),
                    span: self.current_span(),
                }),
                span: self.current_span(),
            }));
        }

        // logical AND/OR
        while matches!(
            self.current_kind(),
            TokenKind::OpLogicalAnd | TokenKind::OpLogicalOr
        ) {
            let op = if self.eat(TokenKind::OpLogicalAnd) {
                BinaryOp::LogicalAnd
            } else {
                BinaryOp::LogicalOr
            };
            let right = self.parse_constraint_expr()?;
            let binary_op_syntax_id = self.next_syntax_id();
            left = self.alloc_expr(AstExpr::BinaryOp {
                syntax_id: binary_op_syntax_id,
                op,
                left,
                right,
                span: self.current_span(),
            });
        }

        Ok(left)
    }

    fn parse_import(
        &mut self,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        self.advance(); // consume 'import'
        let pkg = self.parse_identifier()?;
        self.expect(TokenKind::DoubleColon)?; // ::

        let target = if self.eat(TokenKind::OpStar) {
            ImportTarget::All // pkg::*
        } else {
            let name = self.parse_identifier()?;
            ImportTarget::Named(name) // pkg::symbol
        };

        self.expect(TokenKind::Semicolon)?;
        let import_syntax_id = self.next_syntax_id();
        let decl =
            AstDecl::Import { syntax_id: import_syntax_id, pkg, target, span };
        Ok(self.alloc_decl(decl))
    }

    fn parse_typedef(
        &mut self,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        self.advance();
        let ty = self.parse_type()?;
        let name = self.parse_identifier()?;
        self.expect(TokenKind::Semicolon)?;
        let typedef_syntax_id = self.next_syntax_id();
        let decl =
            AstDecl::Typedef { syntax_id: typedef_syntax_id, name, ty, span };
        Ok(self.alloc_decl(decl))
    }

    fn parse_struct_def(
        &mut self,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        self.advance();
        let packed = self.eat(TokenKind::KwPacked);
        self.expect(TokenKind::LBrace)?;

        let mut fields = Vec::new();
        while !self.is(TokenKind::RBrace) && !self.eof {
            let ty = self.parse_type()?;
            let name = self.parse_identifier()?;
            self.expect(TokenKind::Semicolon)?;
            fields.push(AstStructField {
                name,
                ty,
                default: None,
                span: self.current_span(),
            });
        }
        self.expect(TokenKind::RBrace)?;

        let name = self.parse_identifier()?;
        self.expect(TokenKind::Semicolon)?;

        let fields_slice = self.arena.alloc_slice(&fields);
        let struct_def_syntax_id = self.next_syntax_id();
        let decl = AstDecl::StructDef {
            syntax_id: struct_def_syntax_id,
            name,
            fields: fields_slice,
            packed,
            span,
        };
        Ok(self.alloc_decl(decl))
    }

    fn parse_union_def(
        &mut self,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        self.advance();
        let packed = self.eat(TokenKind::KwPacked);
        let tagged = self.eat(TokenKind::KwTagged);
        self.expect(TokenKind::LBrace)?;

        let mut fields = Vec::new();
        while !self.is(TokenKind::RBrace) && !self.eof {
            let ty = self.parse_type()?;
            let name = self.parse_identifier()?;
            self.expect(TokenKind::Semicolon)?;
            fields.push(AstUnionField { name, ty, span: self.current_span() });
        }
        self.expect(TokenKind::RBrace)?;

        let name = self.parse_identifier()?;
        self.expect(TokenKind::Semicolon)?;

        let fields_slice = self.arena.alloc_slice(&fields);
        let union_def_syntax_id = self.next_syntax_id();
        let decl = AstDecl::UnionDef {
            syntax_id: union_def_syntax_id,
            name,
            fields: fields_slice,
            packed,
            tagged,
            span,
        };
        Ok(self.alloc_decl(decl))
    }

    fn parse_enum_def(
        &mut self,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        self.advance();
        let packed = self.eat(TokenKind::KwPacked);
        let base_ty =
            if self.is(TokenKind::KwLogic) || self.is(TokenKind::KwBit) {
                Some(self.parse_type()?)
            } else {
                None
            };

        self.expect(TokenKind::LBrace)?;

        let mut values = Vec::new();
        while !self.is(TokenKind::RBrace) && !self.eof {
            let name = self.parse_identifier()?;
            let value = if self.eat(TokenKind::OpAssign) {
                Some(self.parse_expression()?)
            } else {
                None
            };
            values.push(AstEnumValue {
                name,
                value,
                span: self.current_span(),
            });
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        self.expect(TokenKind::RBrace)?;

        let name = self.parse_identifier()?;
        self.expect(TokenKind::Semicolon)?;

        let values_slice = self.arena.alloc_slice(&values);
        let enum_def_syntax_id = self.next_syntax_id();
        let decl = AstDecl::EnumDef {
            syntax_id: enum_def_syntax_id,
            name,
            base_ty,
            values: values_slice,
            packed,
            span,
        };
        Ok(self.alloc_decl(decl))
    }

    fn parse_function(
        &mut self,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        let pure = self.eat(TokenKind::KwPure);
        let extern_ = self.eat(TokenKind::KwExtern);
        let virtual_ = self.eat(TokenKind::KwVirtual);
        let final_ = self.eat(TokenKind::KwFinal);

        self.advance(); // consume function
        let automatic = self.eat(TokenKind::KwAutomatic);

        let return_ty = if self.eat(TokenKind::KwVoid) {
            let viod_syntax_id = self.next_syntax_id();
            self.alloc_type(AstType::new(
                viod_syntax_id,
                AstTypeKind::Void,
                self.current_span(),
            ))
        } else {
            self.parse_type()?
        };

        let name = self.parse_identifier()?;

        // optional parameter list
        let mut params = Vec::new();
        if self.eat(TokenKind::LParen) {
            while !self.is(TokenKind::RParen) && !self.eof {
                params.push(self.parse_param_decl()?);
                if !self.eat(TokenKind::Comma) {
                    break;
                }
            }
            self.expect(TokenKind::RParen)?;
        }

        self.expect(TokenKind::Semicolon)?;

        let params_slice = self.arena.alloc_slice(&params);

        if pure || extern_ {
            // no function body; return directly
            let function_syntax_id = self.next_syntax_id();
            let decl = AstDecl::Function {
                syntax_id: function_syntax_id,
                name,
                return_ty,
                params: params_slice,
                stmts: &[],
                automatic,
                virtual_: virtual_,
                final_: final_,
                pure,
                extern_: extern_,
                span,
            };
            return Ok(self.alloc_decl(decl));
        }

        // non-pure: parse the function body normally
        // SV: inside a function body, variable/typedef/parameter declarations
        // may appear before any statement; declarations and statements are
        // interleaved (allowed by IEEE 1800). Try declaration first, then
        // statement.
        let mut stmts = Vec::new();
        while !self.is(TokenKind::KwEndfunction) && !self.eof {
            if let Some(decl) = self.parse_declaration_opt()? {
                let decl_stmt_syntax_id = self.next_syntax_id();
                stmts.push(AstStmt::Decl {
                    syntax_id: decl_stmt_syntax_id,
                    decl,
                    span: decl.span(),
                });
                continue;
            }
            if let Some(stmt) = self.parse_statement_opt()? {
                stmts.push(stmt);
            } else {
                self.advance();
            }
        }
        self.expect(TokenKind::KwEndfunction)?;

        let stmts_slice = self.arena.alloc_slice(&stmts);

        let function_syntax_id = self.next_syntax_id();
        let decl = AstDecl::Function {
            syntax_id: function_syntax_id,
            name,
            return_ty,
            params: params_slice,
            stmts: stmts_slice,
            automatic,
            virtual_: virtual_,
            final_: final_,
            pure,
            extern_: false,
            span,
        };
        Ok(self.alloc_decl(decl))
    }

    fn parse_task(
        &mut self,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        self.advance();
        let automatic = self.eat(TokenKind::KwAutomatic);

        let name = self.parse_identifier()?;

        // optional parameter list
        let mut params = Vec::new();
        if self.eat(TokenKind::LParen) {
            while !self.is(TokenKind::RParen) && !self.eof {
                params.push(self.parse_param_decl()?);
                if !self.eat(TokenKind::Comma) {
                    break;
                }
            }
            self.expect(TokenKind::RParen)?;
        }

        self.expect(TokenKind::Semicolon)?;

        // SV: declarations and statements may be interleaved inside a task
        // body; try declaration first, then statement.
        let mut stmts = Vec::new();
        while !self.is(TokenKind::KwEndtask) && !self.eof {
            if let Some(decl) = self.parse_declaration_opt()? {
                let decl_stmt_syntax_id = self.next_syntax_id();
                stmts.push(AstStmt::Decl {
                    syntax_id: decl_stmt_syntax_id,
                    decl,
                    span: decl.span(),
                });
                continue;
            }
            if let Some(stmt) = self.parse_statement_opt()? {
                stmts.push(stmt);
            } else {
                self.advance();
            }
        }
        self.expect(TokenKind::KwEndtask)?;

        let params_slice = self.arena.alloc_slice(&params);
        let stmts_slice = self.arena.alloc_slice(&stmts);

        let task_syntax_id = self.next_syntax_id();
        let decl = AstDecl::Task {
            syntax_id: task_syntax_id,
            name,
            params: params_slice,
            stmts: stmts_slice,
            automatic,
            span,
        };
        Ok(self.alloc_decl(decl))
    }

    fn parse_class_decl(
        &mut self,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        self.parse_class(false, span)
    }

    fn parse_covergroup(
        &mut self,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        self.advance();
        let name = self.parse_identifier()?;

        let mut items = Vec::new();
        while !self.is(TokenKind::KwEndgroup) && !self.eof {
            if self.eat(TokenKind::KwCoverpoint) {
                let expr = self.parse_expression()?; // consume x (or any expr)

                // optional name: if the next token is an identifier and not {
                // or ;, it is an explicit name
                let name =
                    if matches!(self.current_kind(), TokenKind::Identifier(_))
                        && !self.is(TokenKind::LBrace)
                        && !self.is(TokenKind::Semicolon)
                    {
                        self.parse_identifier()?
                    } else {
                        SymbolId::INVALID // or extract from expr; INVALID
                        // for now
                    };

                // optional coverage block { bins ... }
                if self.eat(TokenKind::LBrace) {
                    while !self.is(TokenKind::RBrace) && !self.eof {
                        self.advance(); // refine bins parsing later
                    }
                    self.expect(TokenKind::RBrace)?;
                } else {
                    self.expect(TokenKind::Semicolon)?;
                }

                let cp_syntax_id = self.next_syntax_id();
                items.push(AstCoverItem::Coverpoint {
                    syntax_id: cp_syntax_id,
                    name,
                    expr,
                    bins: &[],
                    span: self.current_span(),
                });
            } else if self.eat(TokenKind::KwCross) {
                let mut points = Vec::new();
                points.push(self.parse_identifier()?);
                while self.eat(TokenKind::Comma) {
                    points.push(self.parse_identifier()?);
                }
                let points_slice = self.arena.alloc_slice(&points);
                let cross_syntax_id = self.next_syntax_id();
                items.push(AstCoverItem::Cross {
                    syntax_id: cross_syntax_id,
                    name: SymbolId::INVALID,
                    points: points_slice,
                    bins: &[],
                    span: self.current_span(),
                });
            } else {
                self.advance();
            }
        }
        self.expect(TokenKind::KwEndgroup)?;

        let items_slice = self.arena.alloc_slice(&items);
        let covergroup_syntax_id = self.next_syntax_id();
        let decl = AstDecl::Covergroup {
            syntax_id: covergroup_syntax_id,
            name,
            items: items_slice,
            span,
        };
        Ok(self.alloc_decl(decl))
    }

    fn parse_var_decl(
        &mut self,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        // consume the optional rand / randc modifier
        let rand_modifier = if self.eat(TokenKind::KwRand) {
            RandModifier::Rand
        } else if self.eat(TokenKind::KwRandc) {
            RandModifier::Randc
        } else {
            RandModifier::None
        };

        let ty = self.parse_type()?;
        let mut names = Vec::new();
        loop {
            let name = self.parse_identifier()?;
            let init = if self.eat(TokenKind::OpAssign) {
                Some(self.parse_expression()?)
            } else {
                None
            };
            names.push((name, init));
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        self.expect(TokenKind::Semicolon)?;

        let names_slice = self.arena.alloc_slice(&names);
        let var_syntax_id = self.next_syntax_id();
        let decl = AstDecl::Var {
            syntax_id: var_syntax_id,
            names: names_slice,
            ty,
            rand_modifier,
            span,
        };

        Ok(self.alloc_decl(decl))
    }

    /// Parse a user-defined type variable declaration:
    /// type_name var_name [, ...];
    fn parse_var_decl_with_user_type(
        &mut self,
        span: Span,
        type_name: SymbolId,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        self.advance(); // consume type_name
        let named_type_kind = AstTypeKind::Named { name: type_name };
        let named_type_syntax_id = self.next_syntax_id();
        let ty = self.alloc_type(AstType::new(
            named_type_syntax_id,
            named_type_kind,
            span,
        ));

        let mut names = Vec::new();
        loop {
            let name = self.parse_identifier()?;
            let init = if self.eat(TokenKind::OpAssign) {
                Some(self.parse_expression()?)
            } else {
                None
            };
            names.push((name, init));
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        self.expect(TokenKind::Semicolon)?;

        let names_slice = self.arena.alloc_slice(&names);
        let var_syntax_id = self.next_syntax_id();
        let decl = AstDecl::Var {
            syntax_id: var_syntax_id,
            names: names_slice,
            ty,
            rand_modifier: RandModifier::None,
            span,
        };

        Ok(self.alloc_decl(decl))
    }

    fn parse_param(
        &mut self,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        self.advance();
        let ty = if self.is_type_keyword() {
            Some(self.parse_type()?)
        } else {
            None
        };

        let name = self.parse_identifier()?;

        let default = if self.eat(TokenKind::OpAssign) {
            Some(self.parse_expression()?)
        } else {
            None
        };

        self.expect(TokenKind::Semicolon)?;

        let param_syntax_id = self.next_syntax_id();
        let decl = AstDecl::Param {
            syntax_id: param_syntax_id,
            name,
            ty,
            default,
            span,
        };
        Ok(self.alloc_decl(decl))
    }

    fn parse_localparam(
        &mut self,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        self.advance();
        let ty = if self.current.is_type_keyword() {
            Some(self.parse_type()?)
        } else {
            None
        };

        let name = self.parse_identifier()?;
        self.expect(TokenKind::OpAssign)?;
        let value = self.parse_expression()?;
        self.expect(TokenKind::Semicolon)?;

        let local_param_syntax_id = self.next_syntax_id();
        let decl = AstDecl::LocalParam {
            syntax_id: local_param_syntax_id,
            name,
            ty,
            value,
            span,
        };
        Ok(self.alloc_decl(decl))
    }

    // ========================================================================
    // Parameter declaration (for functions/tasks/classes)
    // ========================================================================

    fn parse_param_decl(&mut self) -> Result<AstParam<'a>, ParserError> {
        let span = self.current_span();

        let direction = match self.current_kind() {
            TokenKind::KwInput => {
                self.advance();
                Some(PortDirection::Input)
            }
            TokenKind::KwOutput => {
                self.advance();
                Some(PortDirection::Output)
            }
            TokenKind::KwInout => {
                self.advance();
                Some(PortDirection::Inout)
            }
            TokenKind::KwRef => {
                self.advance();
                Some(PortDirection::Ref)
            }
            _ => None,
        };

        // type is optional
        let ty = if self.current.is_type_keyword() {
            Some(self.parse_type()?)
        } else {
            None
        };
        let name = self.parse_identifier()?;
        // default value is optional
        let default = if self.eat(TokenKind::OpAssign) {
            Some(self.parse_expression()?)
        } else {
            None
        };

        Ok(AstParam { name, ty, default, direction, span })
    }

    // ========================================================================
    // Statement parsing
    // ========================================================================

    fn parse_statement_opt(
        &mut self,
    ) -> Result<Option<AstStmt<'a>>, ParserError> {
        let span = self.current_span();

        match self.current_kind() {
            TokenKind::KwBegin => self.parse_begin(span).map(Some),
            TokenKind::KwFork => self.parse_fork(span).map(Some),
            TokenKind::KwIf => self.parse_if(span).map(Some),
            TokenKind::KwCase | TokenKind::KwCasez | TokenKind::KwCasex => {
                self.parse_case(span).map(Some)
            }
            TokenKind::KwFor => self.parse_for(span).map(Some),
            TokenKind::KwWhile => self.parse_while(span).map(Some),
            TokenKind::KwDo => self.parse_do_while(span).map(Some),
            TokenKind::KwRepeat => self.parse_repeat(span).map(Some),
            TokenKind::KwForever => self.parse_forever(span).map(Some),
            TokenKind::KwForeach => self.parse_foreach(span).map(Some),
            TokenKind::KwBreak => {
                self.advance();
                self.expect(TokenKind::Semicolon)?;
                let break_syntax_id = self.next_syntax_id();
                Ok(Some(AstStmt::Break { syntax_id: break_syntax_id, span }))
            }
            TokenKind::KwContinue => {
                self.advance();
                self.expect(TokenKind::Semicolon)?;
                let continue_syntax_id = self.next_syntax_id();
                Ok(Some(AstStmt::Continue {
                    syntax_id: continue_syntax_id,
                    span,
                }))
            }
            TokenKind::KwReturn => self.parse_return(span).map(Some),
            TokenKind::KwDisable => self.parse_disable(span).map(Some),
            TokenKind::KwDisableFork => {
                self.advance();
                self.expect(TokenKind::Semicolon)?;
                let disable_fork_syntax_id = self.next_syntax_id();
                Ok(Some(AstStmt::DisableFork {
                    syntax_id: disable_fork_syntax_id,
                    span,
                }))
            }
            TokenKind::KwWait => {
                // `wait fork;` and `wait (cond) stmt` share the KwWait token.
                // The SV lexer splits `wait fork` into two keywords; here we
                // peek at the next one first.
                if self.is_next(TokenKind::KwFork) {
                    self.advance(); // consume 'wait'
                    self.advance(); // consume 'fork'
                    self.expect(TokenKind::Semicolon)?;
                    let wait_fork_syntax_id = self.next_syntax_id();
                    Ok(Some(AstStmt::WaitFork {
                        syntax_id: wait_fork_syntax_id,
                        span,
                    }))
                } else {
                    self.parse_wait(span).map(Some)
                }
            }
            // backward compatibility for the old KwWaitFork token (if the
            // lexer merges `wait_fork`)
            TokenKind::KwWaitFork => {
                self.advance();
                self.expect(TokenKind::Semicolon)?;
                let wait_fork_syntax_id = self.next_syntax_id();
                Ok(Some(AstStmt::WaitFork {
                    syntax_id: wait_fork_syntax_id,
                    span,
                }))
            }
            TokenKind::KwWaitOrder => self.parse_wait_order(span).map(Some),
            TokenKind::KwForce => self.parse_force(span).map(Some),
            TokenKind::KwRelease => self.parse_release(span).map(Some),
            TokenKind::KwDeassign => self.parse_deassign(span).map(Some),
            TokenKind::Semicolon => {
                self.advance();
                let empty_syntax_id = self.next_syntax_id();
                Ok(Some(AstStmt::Empty { syntax_id: empty_syntax_id, span }))
            }
            TokenKind::KwAssign => self.parse_assign_stmt(span).map(Some),
            TokenKind::At => {
                // `@(event) stmt` — a standalone event control statement
                let event = self.parse_event_control(span)?;
                let stmt = self.parse_statement_opt()?.ok_or_else(|| {
                    self.error(ParserErrorKind::InvalidStatement)
                })?;
                let stmt = self.alloc_stmt(stmt);
                // AstEvent.edge: Option<EdgeKind> -> EventKind
                let kind = match event.edge {
                    Some(EdgeKind::Posedge) => EventKind::Posedge,
                    Some(EdgeKind::Negedge) => EventKind::Negedge,
                    Some(EdgeKind::Edge) => EventKind::Edge,
                    None => EventKind::Any,
                };
                let expr_ptr: &'a AstExpr<'a> = event.expr;
                let event_expr_syntax_id = self.next_syntax_id();
                let event_expr = self.alloc_expr(AstExpr::EventExpr {
                    syntax_id: event_expr_syntax_id,
                    kind,
                    expr: expr_ptr,
                    span,
                });
                let event_control_syntax_id = self.next_syntax_id();
                Ok(Some(AstStmt::EventControl {
                    syntax_id: event_control_syntax_id,
                    event: event_expr,
                    stmt,
                    span,
                }))
            }
            TokenKind::KwAlways => {
                let span = self.current_span();
                self.advance(); // consume always
                let event = if self.is(TokenKind::At) {
                    Some(self.parse_event_control(span)?)
                } else {
                    None
                };
                let body = self.parse_statement_opt()?.ok_or_else(|| {
                    self.error(ParserErrorKind::InvalidStatement)
                })?;
                let body = self.alloc_stmt(body);
                let always_syntax_id = self.next_syntax_id();
                Ok(Some(AstStmt::Always {
                    syntax_id: always_syntax_id,
                    event,
                    body,
                    span,
                }))
            }
            TokenKind::KwInitial => {
                let span = self.current_span();
                self.advance(); // consume 'initial'
                let body = self.parse_statement_opt()?.ok_or_else(|| {
                    self.error(ParserErrorKind::InvalidStatement)
                })?;
                let body = self.alloc_stmt(body);
                let initial_syntax_id = self.next_syntax_id();
                Ok(Some(AstStmt::Initial {
                    syntax_id: initial_syntax_id,
                    body,
                    span,
                }))
            }
            TokenKind::KwFinal => {
                let span = self.current_span();
                self.advance(); // consume 'final'
                let body = self.parse_statement_opt()?.ok_or_else(|| {
                    self.error(ParserErrorKind::InvalidStatement)
                })?;
                let body = self.alloc_stmt(body);
                let final_syntax_id = self.next_syntax_id();
                Ok(Some(AstStmt::Final {
                    syntax_id: final_syntax_id,
                    body,
                    span,
                }))
            }
            TokenKind::KwAssert => self.parse_immediate_assert(span).map(Some),
            TokenKind::KwAlwaysComb => self.parse_always_comb(span).map(Some),
            TokenKind::KwAlwaysFf => self.parse_always_ff(span).map(Some),
            TokenKind::KwAlwaysLatch => self.parse_always_latch(span).map(Some),
            TokenKind::Hash => self.parse_delay_control(span).map(Some),
            _ => {
                // stop before <= < > >= so a non-blocking assignment can be
                // recognized
                if let Ok(lhs) =
                    self.parse_expr_with_precedence(Precedence::Shift)
                {
                    if self.is(TokenKind::OpAssign) {
                        // blocking assignment: a = b;
                        self.advance(); // consume =
                        let mut rhs = self.parse_expression()?;
                        while self.eat(TokenKind::LBrack) {
                            let idx = self.parse_expression()?;
                            self.expect(TokenKind::RBrack)?;
                            let index_syntax_id = self.next_syntax_id();
                            rhs = self.alloc_expr(AstExpr::Index {
                                syntax_id: index_syntax_id,
                                array: rhs,
                                index: idx,
                                span: self.current_span(),
                            });
                        }
                        self.expect(TokenKind::Semicolon)?;
                        let blocking_assign_syntax_id = self.next_syntax_id();
                        Ok(Some(AstStmt::BlockingAssign {
                            syntax_id: blocking_assign_syntax_id,
                            lhs,
                            rhs,
                            span,
                        }))
                    } else if self.is(TokenKind::OpLe) {
                        // non-blocking assignment: a <= b;
                        self.advance(); // consume <=
                        let mut rhs = self.parse_expression()?;
                        while self.eat(TokenKind::LBrack) {
                            let idx = self.parse_expression()?;
                            self.expect(TokenKind::RBrack)?;
                            let index_syntax_id = self.next_syntax_id();
                            rhs = self.alloc_expr(AstExpr::Index {
                                syntax_id: index_syntax_id,
                                array: rhs,
                                index: idx,
                                span: self.current_span(),
                            });
                        }
                        self.expect(TokenKind::Semicolon)?;
                        let nonblocking_assign_syntax_id =
                            self.next_syntax_id();
                        Ok(Some(AstStmt::NonblockingAssign {
                            syntax_id: nonblocking_assign_syntax_id,
                            lhs,
                            rhs,
                            span,
                        }))
                    } else {
                        // ordinary expression statement; continue parsing the
                        // remaining operators
                        let expr = self
                            .parse_expr_continue(lhs, Precedence::Assignment)?;
                        self.expect(TokenKind::Semicolon)?;
                        let expr_stmt_syntax_id = self.next_syntax_id();
                        Ok(Some(AstStmt::ExprStmt {
                            syntax_id: expr_stmt_syntax_id,
                            expr,
                            span,
                        }))
                    }
                } else {
                    Ok(None) // return None on parse failure
                }
            }
        }
    }

    fn parse_delay_control(
        &mut self,
        span: Span,
    ) -> Result<AstStmt<'a>, ParserError> {
        self.advance(); // consume '#'

        // #10 or #(CLK_PERIOD/2)
        let delay = if self.eat(TokenKind::LParen) {
            let expr = self.parse_expression()?;
            self.expect(TokenKind::RParen)?;
            expr
        } else {
            self.parse_expression()? // consume the number/identifier directly
        };

        let body = self
            .parse_statement_opt()?
            .ok_or_else(|| self.error(ParserErrorKind::InvalidStatement))?;
        let body = self.alloc_stmt(body);

        let delay_control_syntax_id = self.next_syntax_id();
        Ok(AstStmt::DelayControl {
            syntax_id: delay_control_syntax_id,
            delay,
            body,
            span,
        })
    }

    fn parse_always_ff(
        &mut self,
        span: Span,
    ) -> Result<AstStmt<'a>, ParserError> {
        self.advance(); // consume 'always_ff'
        let event = self.parse_event_control(span)?; // reuse the event control parser
        let body = self
            .parse_statement_opt()?
            .ok_or_else(|| self.error(ParserErrorKind::InvalidStatement))?;
        let body = self.alloc_stmt(body);
        let always_ff_syntax_id = self.next_syntax_id();
        Ok(AstStmt::AlwaysFf {
            syntax_id: always_ff_syntax_id,
            event,
            body,
            span,
        })
    }

    fn parse_always_latch(
        &mut self,
        span: Span,
    ) -> Result<AstStmt<'a>, ParserError> {
        self.advance(); // consume 'always_latch'
        // Optional event control: `always_latch @(posedge clk) body` is
        // syntactically valid (though semantically equivalent to always_ff).
        // IEEE 1800 allows `@(...)` before procedural statement in
        // always_construct.
        let event: Option<&'a AstEvent<'a>> = if self.is(TokenKind::At) {
            Some(self.parse_event_control(span)?)
        } else {
            None
        };
        let body = self
            .parse_statement_opt()?
            .ok_or_else(|| self.error(ParserErrorKind::InvalidStatement))?;
        let body = self.alloc_stmt(body);
        let always_latch_syntax_id = self.next_syntax_id();
        Ok(AstStmt::AlwaysLatch {
            syntax_id: always_latch_syntax_id,
            event,
            body,
            span,
        })
    }

    fn parse_always_comb(
        &mut self,
        span: Span,
    ) -> Result<AstStmt<'a>, ParserError> {
        self.advance(); // consume 'always_comb'
        // no event control; parse the body directly
        let body = self
            .parse_statement_opt()?
            .ok_or_else(|| self.error(ParserErrorKind::InvalidStatement))?;
        let body = self.alloc_stmt(body);
        let always_comb_syntax_id = self.next_syntax_id();
        Ok(AstStmt::AlwaysComb { syntax_id: always_comb_syntax_id, body, span })
    }

    fn parse_immediate_assert(
        &mut self,
        span: Span,
    ) -> Result<AstStmt<'a>, ParserError> {
        self.advance(); // consume 'assert'
        self.expect(TokenKind::LParen)?;
        let cond = self.parse_expression()?;
        self.expect(TokenKind::RParen)?;

        // then branch: if the next token is not else, parse a statement as then
        let then_branch = if !self.is(TokenKind::KwElse) {
            let stmt = self.parse_statement_opt()?;
            stmt.map(|s| self.alloc_stmt(s))
        } else {
            None
        };

        // else branch
        let else_branch = if self.eat(TokenKind::KwElse) {
            let stmt = self
                .parse_statement_opt()?
                .ok_or_else(|| self.error(ParserErrorKind::InvalidStatement))?;
            Some(self.alloc_stmt(stmt))
        } else {
            None
        };

        let immediate_assertion_syntax_id = self.next_syntax_id();
        Ok(AstStmt::ImmediateAssert {
            syntax_id: immediate_assertion_syntax_id,
            cond,
            then_branch,
            else_branch,
            span,
        })
    }

    fn parse_event_control(
        &mut self,
        _span: Span,
    ) -> Result<&'a AstEvent<'a>, ParserError> {
        self.expect(TokenKind::At)?;

        // @* without parentheses: implicit wildcard sensitivity list
        if self.eat(TokenKind::OpStar) {
            let wildcard_syntax_id = self.next_syntax_id();
            let wildcard_expr = self.alloc_expr(AstExpr::EventWildcard {
                syntax_id: wildcard_syntax_id,
                span: self.current_span(),
            });
            let event_syntax_id = self.next_syntax_id();
            return Ok(self.arena.alloc(AstEvent {
                syntax_id: event_syntax_id,
                edge: None,
                expr: wildcard_expr,
                span: self.current_span(),
            }));
        }

        self.expect(TokenKind::LParen)?;

        // @(*) star inside parentheses: implicit wildcard sensitivity list
        if self.eat(TokenKind::OpStar) {
            self.expect(TokenKind::RParen)?;
            let wildcard_syntax_id = self.next_syntax_id();
            let wildcard_expr = self.alloc_expr(AstExpr::EventWildcard {
                syntax_id: wildcard_syntax_id,
                span: self.current_span(),
            });
            let event_syntax_id = self.next_syntax_id();
            return Ok(self.arena.alloc(AstEvent {
                syntax_id: event_syntax_id,
                edge: None,
                expr: wildcard_expr,
                span: self.current_span(),
            }));
        }

        // Parse the event expression list, separated by `or` / `,`.
        // SV grammar: the `or` keyword and `,` comma are equivalent here.
        // Note: the lexer does not register `or` as an event_control-only
        // keyword, but `or` is also the bitwise-OR operator (OpBitOr) in SV.
        // When OpBitOr appears between event_control expressions, it is
        // treated as a separator.
        let mut events: Vec<&'a AstEvent<'a>> = Vec::new();
        loop {
            let edge = match self.current_kind() {
                TokenKind::KwPosedge => {
                    self.advance();
                    Some(EdgeKind::Posedge)
                }
                TokenKind::KwNegedge => {
                    self.advance();
                    Some(EdgeKind::Negedge)
                }
                TokenKind::KwEdge => {
                    self.advance();
                    Some(EdgeKind::Edge)
                }
                _ => None,
            };
            let expr = self.parse_expression()?;
            let single_syntax_id = self.next_syntax_id();
            events.push(self.arena.alloc(AstEvent {
                syntax_id: single_syntax_id,
                edge,
                expr,
                span: self.current_span(),
            }));
            match self.current_kind() {
                // `or` / `|` is both a bitwise-OR operator and an event
                // separator in SV; here the context is an event_control list,
                // so OpBitOr / KwOr / Comma are all treated as separators
                TokenKind::OpBitOr => {
                    self.advance();
                }
                TokenKind::KwOr => {
                    self.advance();
                }
                TokenKind::Comma => {
                    self.advance();
                }
                _ => break,
            }
        }
        self.expect(TokenKind::RParen)?;

        // only a single event: return directly (avoid an extra EventList
        // wrapper layer)
        if events.len() == 1 {
            return Ok(events[0]);
        }
        // multiple events: wrap them into the outer AstEvent's expr = EventList
        let slice = self.arena.alloc_slice(&events);
        let list_syntax_id = self.next_syntax_id();
        let list_span = self.current_span();
        let list_expr = self.alloc_expr(AstExpr::EventList {
            syntax_id: list_syntax_id,
            events: slice,
            span: list_span,
        });
        let wrap_syntax_id = self.next_syntax_id();
        Ok(self.arena.alloc(AstEvent {
            syntax_id: wrap_syntax_id,
            edge: None,
            expr: list_expr,
            span: list_span,
        }))
    }

    fn parse_begin(&mut self, span: Span) -> Result<AstStmt<'a>, ParserError> {
        self.advance();

        // optional label: begin : label
        let label = if self.eat(TokenKind::Colon) {
            Some(self.parse_identifier()?)
        } else {
            None
        };

        let mut items = Vec::new();
        while !self.is(TokenKind::KwEnd) && !self.eof {
            if let Some(stmt) = self.parse_statement_opt()? {
                items.push(stmt);
            } else {
                self.advance();
            }
        }
        self.expect(TokenKind::KwEnd)?;
        // optional end : label (consistency not checked; just consumed)
        if self.eat(TokenKind::Colon) {
            let _ = self.parse_identifier()?;
        }

        let items_slice = self.arena.alloc_slice(&items);
        let begin_syntax_id = self.next_syntax_id();
        Ok(AstStmt::Begin {
            syntax_id: begin_syntax_id,
            label,
            items: items_slice,
            span,
        })
    }

    fn parse_fork(&mut self, span: Span) -> Result<AstStmt<'a>, ParserError> {
        self.advance();

        // optional label: fork : label
        let label = if self.eat(TokenKind::Colon) {
            Some(self.parse_identifier()?)
        } else {
            None
        };

        let mut items = Vec::new();
        while !self.eof
            && !self.is(TokenKind::KwJoin)
            && !self.is(TokenKind::KwJoinAny)
            && !self.is(TokenKind::KwJoinNone)
        {
            if let Some(stmt) = self.parse_statement_opt()? {
                items.push(stmt);
            } else {
                self.errors.push(self.error(ParserErrorKind::InvalidStatement));
                self.advance();
            }
        }

        let join_type = match self.current_kind() {
            TokenKind::KwJoin => {
                self.advance();
                JoinType::Join
            }
            TokenKind::KwJoinAny => {
                self.advance();
                JoinType::JoinAny
            }
            TokenKind::KwJoinNone => {
                self.advance();
                JoinType::JoinNone
            }
            _ => return Err(self.error(ParserErrorKind::InvalidStatement)),
        };
        // optional join : label (consistency is not checked yet; only
        // consumed)
        if self.eat(TokenKind::Colon) {
            let _ = self.parse_identifier()?;
        }

        let items_slice = self.arena.alloc_slice(&items);
        let fork_syntax_id = self.next_syntax_id();
        Ok(AstStmt::Fork {
            syntax_id: fork_syntax_id,
            label,
            items: items_slice,
            join_type,
            span,
        })
    }

    fn parse_if(&mut self, span: Span) -> Result<AstStmt<'a>, ParserError> {
        self.advance();
        self.expect(TokenKind::LParen)?;
        let cond = self.parse_expression()?;
        self.expect(TokenKind::RParen)?;

        let then_block = self
            .parse_statement_opt()?
            .ok_or_else(|| self.error(ParserErrorKind::InvalidStatement))?;
        let then_block = self.alloc_stmt(then_block);

        let else_block = if self.eat(TokenKind::KwElse) {
            let stmt = self
                .parse_statement_opt()?
                .ok_or_else(|| self.error(ParserErrorKind::InvalidStatement))?;
            Some(self.alloc_stmt(stmt))
        } else {
            None
        };

        let if_syntax_id = self.next_syntax_id();
        Ok(AstStmt::If {
            syntax_id: if_syntax_id,
            cond,
            then_block,
            else_block,
            span,
        })
    }

    fn parse_case(&mut self, span: Span) -> Result<AstStmt<'a>, ParserError> {
        self.advance();
        self.expect(TokenKind::LParen)?; // consume (
        let expr = self.parse_expression()?; // parse sel
        self.expect(TokenKind::RParen)?; // consume )

        let mut items = Vec::new();
        while !self.is(TokenKind::KwEndcase) && !self.eof {
            if self.eat(TokenKind::KwDefault) {
                let default_span = self.current_span();
                self.expect(TokenKind::Colon)?;
                let stmt = self.parse_statement_opt()?.ok_or_else(|| {
                    self.error(ParserErrorKind::InvalidStatement)
                })?;
                let stmt = self.alloc_stmt(stmt);
                let case_item_syntax_id = self.next_syntax_id();
                items.push(AstCaseItem {
                    syntax_id: case_item_syntax_id,
                    patterns: &[],
                    stmt,
                    span: default_span,
                });
            } else {
                let pattern_span = self.current_span();
                let mut patterns = Vec::new();
                loop {
                    let pat = self.parse_expression()?;
                    patterns.push(pat);
                    if !self.eat(TokenKind::Comma) {
                        break;
                    }
                }
                let pattern_slice = self.arena.alloc_slice(&patterns);
                self.expect(TokenKind::Colon)?;
                let stmt = self.parse_statement_opt()?.ok_or_else(|| {
                    self.error(ParserErrorKind::InvalidStatement)
                })?;
                let stmt = self.alloc_stmt(stmt);
                let case_item_syntax_id = self.next_syntax_id();
                items.push(AstCaseItem {
                    syntax_id: case_item_syntax_id,
                    patterns: pattern_slice,
                    stmt,
                    span: pattern_span,
                });
            }
        }
        self.expect(TokenKind::KwEndcase)?;

        let items_slice = self.arena.alloc_slice(&items);
        let case_syntax_id = self.next_syntax_id();
        Ok(AstStmt::Case {
            syntax_id: case_syntax_id,
            expr,
            items: items_slice,
            span,
        })
    }

    fn parse_for(&mut self, span: Span) -> Result<AstStmt<'a>, ParserError> {
        self.advance();
        self.expect(TokenKind::LParen)?;

        // ---- init ----
        let init = if self.is(TokenKind::Semicolon) {
            self.advance();
            None
        } else {
            let lhs = self.parse_expression()?;
            let stmt = if self.eat(TokenKind::OpAssign) {
                let rhs = self.parse_expression()?;
                let blocking_assign_syntax_id = self.next_syntax_id();
                self.alloc_stmt(AstStmt::BlockingAssign {
                    syntax_id: blocking_assign_syntax_id,
                    lhs,
                    rhs,
                    span: self.current_span(),
                })
            } else {
                let expr_stmt_syntax_id = self.next_syntax_id();
                self.alloc_stmt(AstStmt::ExprStmt {
                    syntax_id: expr_stmt_syntax_id,
                    expr: lhs,
                    span: self.current_span(),
                })
            };
            Some(stmt)
        };
        self.expect(TokenKind::Semicolon)?;

        // ---- cond ----
        let cond = if self.is(TokenKind::Semicolon) {
            None
        } else {
            Some(self.parse_expression()?)
        };
        self.expect(TokenKind::Semicolon)?;

        // ---- step ----
        let step = if self.is(TokenKind::RParen) {
            None
        } else {
            let lhs = self.parse_expression()?;
            let stmt = if self.eat(TokenKind::OpAssign) {
                let rhs = self.parse_expression()?;
                let blocking_assign_syntax_id = self.next_syntax_id();
                self.alloc_stmt(AstStmt::BlockingAssign {
                    syntax_id: blocking_assign_syntax_id,
                    lhs,
                    rhs,
                    span: self.current_span(),
                })
            } else if self.eat(TokenKind::OpIncrement) {
                let post_increment_syntax_id = self.next_syntax_id();
                let inc = self.alloc_expr(AstExpr::PostIncrement {
                    syntax_id: post_increment_syntax_id,
                    operand: lhs,
                    span: self.current_span(),
                });
                let expr_stmt_syntax_id = self.next_syntax_id();
                self.alloc_stmt(AstStmt::ExprStmt {
                    syntax_id: expr_stmt_syntax_id,
                    expr: inc,
                    span: self.current_span(),
                })
            } else {
                let expr_stmt_syntax_id = self.next_syntax_id();
                self.alloc_stmt(AstStmt::ExprStmt {
                    syntax_id: expr_stmt_syntax_id,
                    expr: lhs,
                    span: self.current_span(),
                })
            };
            Some(stmt)
        };
        self.expect(TokenKind::RParen)?;

        // ---- body ----
        let body = self
            .parse_statement_opt()?
            .ok_or_else(|| self.error(ParserErrorKind::InvalidStatement))?;
        let body = self.alloc_stmt(body);

        let for_syntax_id = self.next_syntax_id();
        Ok(AstStmt::For {
            syntax_id: for_syntax_id,
            init,
            cond,
            step,
            body,
            span,
        })
    }

    fn parse_while(&mut self, span: Span) -> Result<AstStmt<'a>, ParserError> {
        self.advance();
        self.expect(TokenKind::LParen)?;
        let cond = self.parse_expression()?;
        self.expect(TokenKind::RParen)?;

        let body = self
            .parse_statement_opt()?
            .ok_or_else(|| self.error(ParserErrorKind::InvalidStatement))?;
        let body = self.alloc_stmt(body);

        let while_syntax_id = self.next_syntax_id();
        Ok(AstStmt::While { syntax_id: while_syntax_id, cond, body, span })
    }

    fn parse_do_while(
        &mut self,
        span: Span,
    ) -> Result<AstStmt<'a>, ParserError> {
        self.advance();
        let body = self
            .parse_statement_opt()?
            .ok_or_else(|| self.error(ParserErrorKind::InvalidStatement))?;
        let body = self.alloc_stmt(body);

        self.expect(TokenKind::KwWhile)?;
        self.expect(TokenKind::LParen)?;
        let cond = self.parse_expression()?;
        self.expect(TokenKind::RParen)?;
        self.expect(TokenKind::Semicolon)?;

        let do_while_syntax_id = self.next_syntax_id();
        Ok(AstStmt::DoWhile { syntax_id: do_while_syntax_id, body, cond, span })
    }

    fn parse_repeat(&mut self, span: Span) -> Result<AstStmt<'a>, ParserError> {
        self.advance();
        self.expect(TokenKind::LParen)?;
        let count = self.parse_expression()?;
        self.expect(TokenKind::RParen)?;

        let body = self
            .parse_statement_opt()?
            .ok_or_else(|| self.error(ParserErrorKind::InvalidStatement))?;
        let body = self.alloc_stmt(body);

        let repeat_syntax_id = self.next_syntax_id();
        Ok(AstStmt::Repeat { syntax_id: repeat_syntax_id, count, body, span })
    }

    fn parse_forever(
        &mut self,
        span: Span,
    ) -> Result<AstStmt<'a>, ParserError> {
        self.advance();
        let body = self
            .parse_statement_opt()?
            .ok_or_else(|| self.error(ParserErrorKind::InvalidStatement))?;
        let body = self.alloc_stmt(body);

        let forever_syntax_id = self.next_syntax_id();
        Ok(AstStmt::Forever { syntax_id: forever_syntax_id, body, span })
    }

    fn parse_foreach(
        &mut self,
        span: Span,
    ) -> Result<AstStmt<'a>, ParserError> {
        self.advance(); // consume 'foreach'

        self.expect(TokenKind::LParen)?;

        let array_span = self.current_span();
        let array_name = self.parse_identifier()?; // only consume the identifier, not [i]
        let identifier_syntax_id = self.next_syntax_id();
        let array = self.alloc_expr(AstExpr::Identifier {
            syntax_id: identifier_syntax_id,
            name: array_name,
            span: array_span,
        });

        self.expect(TokenKind::LBrack)?; // consume [

        let mut vars = Vec::new();
        while !self.is(TokenKind::RBrack) && !self.eof {
            vars.push(self.parse_identifier()?);
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }

        self.expect(TokenKind::RBrack)?;
        self.expect(TokenKind::RParen)?;

        let body = self
            .parse_statement_opt()?
            .ok_or_else(|| self.error(ParserErrorKind::InvalidStatement))?;
        let body = self.alloc_stmt(body);
        let vars_slice = self.arena.alloc_slice(&vars);
        let foreach_syntax_id = self.next_syntax_id();
        Ok(AstStmt::Foreach {
            syntax_id: foreach_syntax_id,
            array,
            vars: vars_slice,
            body,
            span,
        })
    }

    fn parse_return(&mut self, span: Span) -> Result<AstStmt<'a>, ParserError> {
        self.advance();
        let expr = if self.is(TokenKind::Semicolon) {
            None
        } else {
            Some(self.parse_expression()?)
        };
        self.expect(TokenKind::Semicolon)?;

        let return_syntax_id = self.next_syntax_id();
        Ok(AstStmt::Return { syntax_id: return_syntax_id, expr, span })
    }

    fn parse_disable(
        &mut self,
        span: Span,
    ) -> Result<AstStmt<'a>, ParserError> {
        self.advance(); // consume 'disable'

        let target = if self.eat(TokenKind::KwFork) {
            DisableTarget::Fork
        } else if let Ok(label) = self.parse_identifier() {
            DisableTarget::Label(label)
        } else {
            let expr = self.parse_expression()?;
            DisableTarget::Expr(expr)
        };

        self.expect(TokenKind::Semicolon)?;
        let disable_syntax_id = self.next_syntax_id();
        Ok(AstStmt::Disable { syntax_id: disable_syntax_id, target, span })
    }

    fn parse_wait(&mut self, span: Span) -> Result<AstStmt<'a>, ParserError> {
        self.advance();
        self.expect(TokenKind::LParen)?;
        let cond = self.parse_expression()?;
        self.expect(TokenKind::RParen)?;

        let stmt = if self.is(TokenKind::Semicolon) {
            None
        } else {
            let stmt = self
                .parse_statement_opt()?
                .ok_or_else(|| self.error(ParserErrorKind::InvalidStatement))?;
            Some(self.alloc_stmt(stmt))
        };

        let wait_syntax_id = self.next_syntax_id();
        Ok(AstStmt::Wait { syntax_id: wait_syntax_id, cond, stmt, span })
    }

    fn parse_wait_order(
        &mut self,
        span: Span,
    ) -> Result<AstStmt<'a>, ParserError> {
        self.advance();
        self.expect(TokenKind::LParen)?;
        let mut events = Vec::new();
        while !self.is(TokenKind::RParen) && !self.eof {
            events.push(self.parse_expression()?);
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        self.expect(TokenKind::RParen)?;

        let events_slice = self.arena.alloc_slice(&events);
        let wait_order_syntax_id = self.next_syntax_id();
        Ok(AstStmt::WaitOrder {
            syntax_id: wait_order_syntax_id,
            events: events_slice,
            span,
        })
    }

    fn parse_force(&mut self, span: Span) -> Result<AstStmt<'a>, ParserError> {
        self.advance();
        let lhs = self.parse_expression()?;
        self.expect(TokenKind::OpAssign)?;
        let rhs = self.parse_expression()?;
        self.expect(TokenKind::Semicolon)?;

        let force_syntax_id = self.next_syntax_id();
        Ok(AstStmt::Force { syntax_id: force_syntax_id, lhs, rhs, span })
    }

    fn parse_release(
        &mut self,
        span: Span,
    ) -> Result<AstStmt<'a>, ParserError> {
        self.advance();
        let lhs = self.parse_expression()?;
        self.expect(TokenKind::Semicolon)?;

        let release_syntax_id = self.next_syntax_id();
        Ok(AstStmt::Release { syntax_id: release_syntax_id, lhs, span })
    }

    fn parse_deassign(
        &mut self,
        span: Span,
    ) -> Result<AstStmt<'a>, ParserError> {
        self.advance();
        let lhs = self.parse_expression()?;
        self.expect(TokenKind::Semicolon)?;

        let deassign_syntax_id = self.next_syntax_id();
        Ok(AstStmt::Deassign { syntax_id: deassign_syntax_id, lhs, span })
    }

    fn parse_assign_stmt(
        &mut self,
        span: Span,
    ) -> Result<AstStmt<'a>, ParserError> {
        self.advance();
        let lhs = self.parse_expression()?;
        self.expect(TokenKind::OpAssign)?;
        let rhs = self.parse_expression()?;
        self.expect(TokenKind::Semicolon)?;
        let assign_syntax_id = self.next_syntax_id();
        Ok(AstStmt::Assign { syntax_id: assign_syntax_id, lhs, rhs, span })
    }

    // ========================================================================
    // Type parsing
    // ========================================================================

    fn parse_type(&mut self) -> Result<&'a AstType<'a>, ParserError> {
        let span = self.current_span();

        match self.current_kind() {
            TokenKind::KwBit => {
                self.advance();
                let signed = self.eat(TokenKind::KwSigned);
                let kind = AstTypeKind::Bit { signed, width: None };
                let bit_syntax_id = self.next_syntax_id();
                let mut ty =
                    self.alloc_type(AstType::new(bit_syntax_id, kind, span));
                while self.is(TokenKind::LBrack) {
                    self.expect(TokenKind::LBrack)?;
                    let msb = self.parse_expression()?;
                    self.expect(TokenKind::Colon)?;
                    let lsb = self.parse_expression()?;
                    self.expect(TokenKind::RBrack)?;
                    let kind =
                        AstTypeKind::PackedArray { elem_ty: ty, msb, lsb };
                    let packed_array_syntax_id = self.next_syntax_id();
                    ty = self.alloc_type(AstType::new(
                        packed_array_syntax_id,
                        kind,
                        span,
                    ));
                }
                Ok(ty)
            }
            TokenKind::KwLogic => {
                self.advance();
                let signed = self.eat(TokenKind::KwSigned);
                let kind = AstTypeKind::Logic { signed, width: None };
                let logic_syntax_id = self.next_syntax_id();
                let mut ty =
                    self.alloc_type(AstType::new(logic_syntax_id, kind, span));
                while self.is(TokenKind::LBrack) {
                    self.expect(TokenKind::LBrack)?;
                    let msb = self.parse_expression()?;
                    self.expect(TokenKind::Colon)?;
                    let lsb = self.parse_expression()?;
                    self.expect(TokenKind::RBrack)?;
                    let kind =
                        AstTypeKind::PackedArray { elem_ty: ty, msb, lsb };
                    let packed_array_syntax_id = self.next_syntax_id();
                    ty = self.alloc_type(AstType::new(
                        packed_array_syntax_id,
                        kind,
                        span,
                    ));
                }
                Ok(ty)
            }
            TokenKind::KwReg => {
                self.advance();
                let signed = self.eat(TokenKind::KwSigned);
                let kind = AstTypeKind::Reg { signed, width: None };
                let reg_syntax_id = self.next_syntax_id();
                let mut ty =
                    self.alloc_type(AstType::new(reg_syntax_id, kind, span));
                while self.is(TokenKind::LBrack) {
                    self.expect(TokenKind::LBrack)?;
                    let msb = self.parse_expression()?;
                    self.expect(TokenKind::Colon)?;
                    let lsb = self.parse_expression()?;
                    self.expect(TokenKind::RBrack)?;
                    let kind =
                        AstTypeKind::PackedArray { elem_ty: ty, msb, lsb };
                    let packed_array_syntax_id = self.next_syntax_id();
                    ty = self.alloc_type(AstType::new(
                        packed_array_syntax_id,
                        kind,
                        span,
                    ));
                }
                Ok(ty)
            }
            TokenKind::KwWire => {
                self.advance();
                let signed = self.eat(TokenKind::KwSigned);
                let kind = AstTypeKind::Wire { signed, width: None };
                let wire_syntax_id = self.next_syntax_id();
                let mut ty =
                    self.alloc_type(AstType::new(wire_syntax_id, kind, span));
                while self.is(TokenKind::LBrack) {
                    self.expect(TokenKind::LBrack)?;
                    let msb = self.parse_expression()?;
                    self.expect(TokenKind::Colon)?;
                    let lsb = self.parse_expression()?;
                    self.expect(TokenKind::RBrack)?;
                    let kind =
                        AstTypeKind::PackedArray { elem_ty: ty, msb, lsb };
                    let packed_array_syntax_id = self.next_syntax_id();
                    ty = self.alloc_type(AstType::new(
                        packed_array_syntax_id,
                        kind,
                        span,
                    ));
                }
                Ok(ty)
            }
            TokenKind::KwInt => {
                self.advance();
                let signed = self.eat(TokenKind::KwSigned);
                let kind = AstTypeKind::Int { signed };
                let int_syntax_id = self.next_syntax_id();
                Ok(self.alloc_type(AstType::new(int_syntax_id, kind, span)))
            }
            TokenKind::KwByte => {
                self.advance();
                let signed = self.eat(TokenKind::KwSigned);
                let kind = AstTypeKind::Byte { signed };
                let byte_syntax_id = self.next_syntax_id();
                Ok(self.alloc_type(AstType::new(byte_syntax_id, kind, span)))
            }
            TokenKind::KwShortint => {
                self.advance();
                let signed = self.eat(TokenKind::KwSigned);
                let kind = AstTypeKind::ShortInt { signed };
                let short_int_syntax_id = self.next_syntax_id();
                Ok(self.alloc_type(AstType::new(
                    short_int_syntax_id,
                    kind,
                    span,
                )))
            }
            TokenKind::KwLongint => {
                self.advance();
                let signed = self.eat(TokenKind::KwSigned);
                let kind = AstTypeKind::LongInt { signed };
                let long_int_syntax_id = self.next_syntax_id();
                Ok(self.alloc_type(AstType::new(
                    long_int_syntax_id,
                    kind,
                    span,
                )))
            }
            TokenKind::KwInteger => {
                self.advance();
                let signed = self.eat(TokenKind::KwSigned);
                let kind = AstTypeKind::Integer { signed };
                let integer_syntax_id = self.next_syntax_id();
                Ok(self.alloc_type(AstType::new(integer_syntax_id, kind, span)))
            }
            TokenKind::KwTime => {
                self.advance();
                let time_syntax_id = self.next_syntax_id();
                Ok(self.alloc_type(AstType::new(
                    time_syntax_id,
                    AstTypeKind::Time,
                    span,
                )))
            }
            TokenKind::KwReal => {
                self.advance();
                let real_syntax_id = self.next_syntax_id();
                Ok(self.alloc_type(AstType::new(
                    real_syntax_id,
                    AstTypeKind::Real,
                    span,
                )))
            }
            TokenKind::KwShortreal => {
                self.advance();
                let short_real_syntax_id = self.next_syntax_id();
                Ok(self.alloc_type(AstType::new(
                    short_real_syntax_id,
                    AstTypeKind::ShortReal,
                    span,
                )))
            }
            TokenKind::KwString => {
                self.advance();
                let string_syntax_id = self.next_syntax_id();
                Ok(self.alloc_type(AstType::new(
                    string_syntax_id,
                    AstTypeKind::String,
                    span,
                )))
            }
            TokenKind::KwVoid => {
                self.advance();
                let void_syntax_id = self.next_syntax_id();
                Ok(self.alloc_type(AstType::new(
                    void_syntax_id,
                    AstTypeKind::Void,
                    span,
                )))
            }
            TokenKind::KwChandle => {
                self.advance();
                let chandle_syntax_id = self.next_syntax_id();
                Ok(self.alloc_type(AstType::new(
                    chandle_syntax_id,
                    AstTypeKind::Chandle,
                    span,
                )))
            }
            TokenKind::KwEvent => {
                self.advance();
                let event_syntax_id = self.next_syntax_id();
                Ok(self.alloc_type(AstType::new(
                    event_syntax_id,
                    AstTypeKind::Event,
                    span,
                )))
            }
            TokenKind::KwMailbox => {
                self.advance();
                let mailbox_syntax_id = self.next_syntax_id();
                Ok(self.alloc_type(AstType::new(
                    mailbox_syntax_id,
                    AstTypeKind::Mailbox,
                    span,
                )))
            }
            TokenKind::KwSemaphore => {
                self.advance();
                let semaphore_syntax_id = self.next_syntax_id();
                Ok(self.alloc_type(AstType::new(
                    semaphore_syntax_id,
                    AstTypeKind::Semaphore,
                    span,
                )))
            }
            TokenKind::KwGenvar => {
                let span = self.current_span();
                self.advance(); // consume genvar
                let genvar_syntax_id = self.next_syntax_id();
                Ok(self.alloc_type(AstType::new(
                    genvar_syntax_id,
                    AstTypeKind::Genvar,
                    span,
                )))
            }
            TokenKind::KwStruct => {
                self.advance();
                let packed = self.eat(TokenKind::KwPacked);
                self.expect(TokenKind::LBrace)?;

                let mut fields = Vec::new();
                while !self.is(TokenKind::RBrace) && !self.eof {
                    let ty = self.parse_type()?;
                    let name = self.parse_identifier()?;
                    self.expect(TokenKind::Semicolon)?;
                    fields.push(AstStructField {
                        name,
                        ty,
                        default: None,
                        span: self.current_span(),
                    });
                }
                self.expect(TokenKind::RBrace)?;

                let fields_slice = self.arena.alloc_slice(&fields);
                let kind = AstTypeKind::Struct { fields: fields_slice, packed };
                let struct_syntax_id = self.next_syntax_id();
                Ok(self.alloc_type(AstType::new(struct_syntax_id, kind, span)))
            }
            TokenKind::KwUnion => {
                self.advance();
                let packed = self.eat(TokenKind::KwPacked);
                let tagged = self.eat(TokenKind::KwTagged);
                self.expect(TokenKind::LBrace)?;

                let mut fields = Vec::new();
                while !self.is(TokenKind::RBrace) && !self.eof {
                    let ty = self.parse_type()?;
                    let name = self.parse_identifier()?;
                    self.expect(TokenKind::Semicolon)?;
                    fields.push(AstUnionField {
                        name,
                        ty,
                        span: self.current_span(),
                    });
                }
                self.expect(TokenKind::RBrace)?;

                let fields_slice = self.arena.alloc_slice(&fields);
                let kind =
                    AstTypeKind::Union { fields: fields_slice, packed, tagged };
                let union_syntax_id = self.next_syntax_id();
                Ok(self.alloc_type(AstType::new(union_syntax_id, kind, span)))
            }
            TokenKind::KwEnum => {
                self.advance();
                let packed = self.eat(TokenKind::KwPacked);
                let base_ty = if self.is(TokenKind::KwLogic)
                    || self.is(TokenKind::KwBit)
                {
                    Some(self.parse_type()?)
                } else {
                    None
                };

                self.expect(TokenKind::LBrace)?;

                let mut values = Vec::new();
                while !self.is(TokenKind::RBrace) && !self.eof {
                    let name = self.parse_identifier()?;
                    let value = if self.eat(TokenKind::OpAssign) {
                        Some(self.parse_expression()?)
                    } else {
                        None
                    };
                    values.push(AstEnumValue {
                        name,
                        value,
                        span: self.current_span(),
                    });
                    if !self.eat(TokenKind::Comma) {
                        break;
                    }
                }
                self.expect(TokenKind::RBrace)?;

                let values_slice = self.arena.alloc_slice(&values);
                let kind =
                    AstTypeKind::Enum { base_ty, values: values_slice, packed };
                let enum_syntax_id = self.next_syntax_id();
                Ok(self.alloc_type(AstType::new(enum_syntax_id, kind, span)))
            }
            TokenKind::KwVirtual => {
                self.advance();
                let name = self.parse_identifier()?;
                let kind = AstTypeKind::VirtualInterface { name };
                let virtual_syntax_id = self.next_syntax_id();
                Ok(self.alloc_type(AstType::new(virtual_syntax_id, kind, span)))
            }
            _ => {
                let name = self.parse_identifier()?;
                let kind = AstTypeKind::Named { name };
                let name_syntax_id = self.next_syntax_id();
                Ok(self.alloc_type(AstType::new(name_syntax_id, kind, span)))
            }
        }
    }

    // ========================================================================
    // Identifier parsing
    // ========================================================================

    fn parse_identifier(&mut self) -> Result<SymbolId, ParserError> {
        let name = match self.current_kind() {
            TokenKind::Identifier(sym) => sym,
            TokenKind::EscapedIdentifier(sym) => sym,
            TokenKind::SystemName(sym) => sym,
            TokenKind::MacroCall(sym) => sym,
            _ => {
                let found = self.current_kind();
                return Err(
                    self.error(ParserErrorKind::UnexpectedToken { found })
                );
            }
        };
        self.advance();
        Ok(name)
    }

    // ========================================================================
    // Expression parsing (Pratt Parser)
    // ========================================================================

    fn parse_expression(&mut self) -> Result<&'a AstExpr<'a>, ParserError> {
        self.parse_expr_with_precedence(Precedence::Assignment)
    }

    fn parse_expr_with_precedence(
        &mut self,
        min_prec: Precedence,
    ) -> Result<&'a AstExpr<'a>, ParserError> {
        let left = self.parse_unary_expr()?;
        self.parse_expr_continue(left, min_prec)
    }

    fn parse_expr_continue(
        &mut self,
        mut left: &'a AstExpr<'a>,
        min_prec: Precedence,
    ) -> Result<&'a AstExpr<'a>, ParserError> {
        while let Some(op) = self.peek_operator() {
            let prec = self.get_precedence(&op);
            if prec.value() < min_prec.value() {
                break;
            }

            self.advance();

            let right = self.parse_expr_with_precedence(prec.next())?;

            let binary_op_syntax_id = self.next_syntax_id();
            left = self.alloc_expr(AstExpr::BinaryOp {
                syntax_id: binary_op_syntax_id,
                op,
                left,
                right,
                span: self.current_span(),
            });
        }

        // ternary conditional operator `cond ? then : else`
        if self.is(TokenKind::Question)
            && min_prec.value() <= Precedence::Conditional.value()
        {
            self.advance();
            let then_expr =
                self.parse_expr_with_precedence(Precedence::Conditional)?;
            self.expect(TokenKind::Colon)?;
            let else_expr =
                self.parse_expr_with_precedence(Precedence::Conditional)?;
            let conditional_syntax_id = self.next_syntax_id();
            left = self.alloc_expr(AstExpr::Conditional {
                syntax_id: conditional_syntax_id,
                cond: left,
                then_expr,
                else_expr,
                span: self.current_span(),
            });
        }

        while self.eat(TokenKind::LBrack) {
            let msb = self.parse_expression()?;
            if self.eat(TokenKind::Colon) {
                let lsb = self.parse_expression()?;
                self.expect(TokenKind::RBrack)?;
                let pasrt_select_syntax_id = self.next_syntax_id();
                left = self.alloc_expr(AstExpr::PartSelect {
                    syntax_id: pasrt_select_syntax_id,
                    array: left,
                    msb,
                    lsb,
                    span: self.current_span(),
                });
            } else {
                self.expect(TokenKind::RBrack)?;
                let index_syntax_id = self.next_syntax_id();
                left = self.alloc_expr(AstExpr::Index {
                    syntax_id: index_syntax_id,
                    array: left,
                    index: msb,
                    span: self.current_span(),
                });
            }
        }

        // inside / dist suffix
        if self.is(TokenKind::KwInside) {
            self.advance();
            self.expect(TokenKind::LBrace)?;
            let mut set_items: Vec<&AstExpr> = Vec::new();
            if !self.is(TokenKind::RBrace) {
                loop {
                    set_items.push(self.parse_expression()?);
                    if self.eat(TokenKind::Comma) {
                        continue;
                    }
                    break;
                }
            }
            self.expect(TokenKind::RBrace)?;
            let slice = self.arena.alloc_slice(&set_items);
            let sid = self.next_syntax_id();
            left = self.alloc_expr(AstExpr::Inside {
                syntax_id: sid,
                expr: left,
                set: slice,
                span: self.current_span(),
            });
        } else if self.is(TokenKind::KwDist) {
            self.advance();
            self.expect(TokenKind::LBrace)?;
            let mut dist_items: Vec<AstDistItem> = Vec::new();
            if !self.is(TokenKind::RBrace) {
                loop {
                    let value_expr = self.parse_expression()?;
                    let weight_kind = if self.eat(TokenKind::Colon) {
                        if self.eat(TokenKind::OpAssign) {
                            Some("=")
                        } else if self.eat(TokenKind::OpSlash) {
                            Some("/")
                        } else {
                            self.errors.push(self.error(
                                ParserErrorKind::UnexpectedToken {
                                    found: self.current_kind(),
                                },
                            ));
                            None
                        }
                    } else {
                        self.errors.push(self.error(
                            ParserErrorKind::UnexpectedToken {
                                found: self.current_kind(),
                            },
                        ));
                        None
                    };
                    let weight_expr = self.parse_expression()?;
                    let _ = weight_kind; // TODO store weight kind
                    let dist_sid = self.next_syntax_id();
                    dist_items.push(AstDistItem {
                        syntax_id: dist_sid,
                        expr: value_expr,
                        weight: weight_expr,
                        span: self.current_span(),
                    });
                    if self.eat(TokenKind::Comma) {
                        continue;
                    }
                    break;
                }
            }
            self.expect(TokenKind::RBrace)?;
            let slice = self.arena.alloc_slice(&dist_items);
            let sid = self.next_syntax_id();
            left = self.alloc_expr(AstExpr::Dist {
                syntax_id: sid,
                expr: left,
                dist_list: slice,
                span: self.current_span(),
            });
        }

        Ok(left)
    }

    /// Unary prefix expression layer: handles prefix operators plus
    /// parenthesized sub-expressions; otherwise falls through to primary.
    ///
    /// SV prefix unary operators: `+ - ! ~ & ~& | ~| ^ ~^ ^~`
    /// and the reduction operators: `& | ^` applied to a single operand.
    /// Also handles `(expr)` parenthesized sub-expressions (the N part of a
    /// replication `{N{expr}}` is handled by primary; only parentheses are
    /// handled here).
    fn parse_unary_expr(&mut self) -> Result<&'a AstExpr<'a>, ParserError> {
        let span = self.current_span();
        let op = match self.current_kind() {
            TokenKind::OpPlus => Some(UnaryOp::Plus),
            TokenKind::OpMinus => Some(UnaryOp::Minus),
            TokenKind::OpLogicalNot => Some(UnaryOp::LogicalNot),
            TokenKind::OpBitNot => Some(UnaryOp::BitNot),
            TokenKind::OpBitAnd => Some(UnaryOp::ReductionAnd),
            TokenKind::OpBitOr => Some(UnaryOp::ReductionOr),
            TokenKind::OpBitXor => Some(UnaryOp::ReductionXor),
            // reduction variants ~& ~| ~^ ^~ to be added after lexer support
            _ => None,
        };
        if let Some(uop) = op {
            self.advance();
            let operand = self.parse_unary_expr()?;
            let unary_op_syntax_id = self.next_syntax_id();
            return Ok(self.alloc_expr(AstExpr::UnaryOp {
                syntax_id: unary_op_syntax_id,
                op: uop,
                operand,
                span,
            }));
        }
        // parenthesized sub-expression `(expr)`: distinguish from concat
        // `{...}` (concat is handled by primary)
        if self.is(TokenKind::LParen) {
            self.advance();
            let inner = self.parse_expression()?;
            self.expect(TokenKind::RParen)?;
            return Ok(inner);
        }
        self.parse_primary_expr()
    }

    fn parse_primary_expr(&mut self) -> Result<&'a AstExpr<'a>, ParserError> {
        let span = self.current_span();

        match self.current_kind() {
            TokenKind::IntegerLiteral(iv) => {
                let literal_int_syntax_id = self.next_syntax_id();
                let expr = AstExpr::LiteralInt {
                    syntax_id: literal_int_syntax_id,
                    value: iv.digits,
                    width: iv.width,
                    signed: iv.signed,
                    base: match iv.base {
                        crate::lex::token::IntegerBase::Binary => {
                            crate::ast::literal::IntegerBase::Binary
                        }
                        crate::lex::token::IntegerBase::Octal => {
                            crate::ast::literal::IntegerBase::Octal
                        }
                        crate::lex::token::IntegerBase::Decimal => {
                            crate::ast::literal::IntegerBase::Decimal
                        }
                        crate::lex::token::IntegerBase::Hex => {
                            crate::ast::literal::IntegerBase::Hex
                        }
                        crate::lex::token::IntegerBase::Unbased => {
                            crate::ast::literal::IntegerBase::Decimal
                        }
                    },
                    span,
                };
                self.advance();
                Ok(self.alloc_expr(expr))
            }
            TokenKind::RealLiteral(v) => {
                self.advance();
                let literal_real_syntax_id = self.next_syntax_id();
                let expr = AstExpr::LiteralReal {
                    syntax_id: literal_real_syntax_id,
                    value: v,
                    span,
                };
                Ok(self.alloc_expr(expr))
            }
            TokenKind::StringLiteral(v) => {
                self.advance();
                let literal_string_syntax_id = self.next_syntax_id();
                let expr = AstExpr::LiteralString {
                    syntax_id: literal_string_syntax_id,
                    value: v,
                    span,
                };
                Ok(self.alloc_expr(expr))
            }
            TokenKind::Identifier(sym) => {
                self.advance();
                if self.is(TokenKind::LParen) {
                    self.advance();
                    let mut args = Vec::new();
                    while !self.is(TokenKind::RParen) && !self.eof {
                        args.push(self.parse_expression()?);
                        if !self.eat(TokenKind::Comma) {
                            break;
                        }
                    }
                    self.expect(TokenKind::RParen)?;
                    let identifier_syntax_id = self.next_syntax_id();
                    let func = self.alloc_expr(AstExpr::Identifier {
                        syntax_id: identifier_syntax_id,
                        name: sym,
                        span,
                    });
                    let args_slice = self.arena.alloc_slice(&args);
                    let call_syntax_id = self.next_syntax_id();
                    let expr = AstExpr::Call {
                        syntax_id: call_syntax_id,
                        func,
                        args: args_slice,
                        span,
                    };
                    Ok(self.alloc_expr(expr))
                } else {
                    let identifier_syntax_id = self.next_syntax_id();
                    let expr = AstExpr::Identifier {
                        syntax_id: identifier_syntax_id,
                        name: sym,
                        span,
                    };
                    Ok(self.alloc_expr(expr))
                }
            }
            TokenKind::SystemName(sym) => {
                self.advance();
                let mut args = Vec::new();
                if self.is(TokenKind::LParen) {
                    self.advance();
                    while !self.is(TokenKind::RParen) && !self.eof {
                        args.push(self.parse_expression()?);
                        if !self.eat(TokenKind::Comma) {
                            break;
                        }
                    }
                    self.expect(TokenKind::RParen)?;
                }
                let args_slice = self.arena.alloc_slice(&args);
                let systemcall_syntax_id = self.next_syntax_id();
                let expr = AstExpr::SystemCall {
                    syntax_id: systemcall_syntax_id,
                    name: sym,
                    args: args_slice,
                    span,
                };
                Ok(self.alloc_expr(expr))
            }
            TokenKind::LParen => {
                self.advance();
                let expr = self.parse_expression()?;
                self.expect(TokenKind::RParen)?;
                Ok(expr)
            }
            TokenKind::LBrace => {
                self.advance();
                let first = self.parse_expression()?;
                if self.eat(TokenKind::LBrace) {
                    // replication concat: {count {expr}}
                    let expr = self.parse_expression()?;
                    self.expect(TokenKind::RBrace)?; // inner }
                    self.expect(TokenKind::RBrace)?; // outer }
                    let replicate_syntax_id = self.next_syntax_id();
                    let replicate = AstExpr::Replicate {
                        syntax_id: replicate_syntax_id,
                        count: first,
                        expr,
                        span,
                    };
                    Ok(self.alloc_expr(replicate))
                } else {
                    // ordinary concat: {a, b, c}
                    let mut elems = vec![first];
                    while !self.is(TokenKind::RBrace) && !self.eof {
                        if !self.eat(TokenKind::Comma) {
                            break;
                        }
                        elems.push(self.parse_expression()?);
                    }
                    self.expect(TokenKind::RBrace)?;
                    let elems_slice = self.arena.alloc_slice(&elems);
                    let concatenate_syntax_id = self.next_syntax_id();
                    let expr = AstExpr::Concatenate {
                        syntax_id: concatenate_syntax_id,
                        elems: elems_slice,
                        span,
                    };
                    Ok(self.alloc_expr(expr))
                }
            }
            TokenKind::Quote => {
                self.advance();
                let ty = self.parse_type()?;
                let expr = self.parse_expression()?;
                let cast_syntax_id = self.next_syntax_id();
                let expr =
                    AstExpr::Cast { syntax_id: cast_syntax_id, ty, expr, span };
                Ok(self.alloc_expr(expr))
            }
            _ => {
                let found = self.current_kind();
                Err(self.error(ParserErrorKind::UnexpectedToken { found }))
            }
        }
    }

    fn peek_operator(&self) -> Option<BinaryOp> {
        use TokenKind::*;
        match self.current_kind() {
            OpPlus => Some(BinaryOp::Add),
            OpMinus => Some(BinaryOp::Sub),
            OpStar => Some(BinaryOp::Mul),
            OpSlash => Some(BinaryOp::Div),
            OpPercent => Some(BinaryOp::Mod),
            OpPower => Some(BinaryOp::Power),
            OpLshift => Some(BinaryOp::LShift),
            OpRshift => Some(BinaryOp::RShift),
            OpArithLshift => Some(BinaryOp::ArithLShift),
            OpArithRshift => Some(BinaryOp::ArithRShift),
            OpEq => Some(BinaryOp::Eq),
            OpNeq => Some(BinaryOp::Neq),
            OpWildcardEq => Some(BinaryOp::WildcardEq),
            OpWildcardNeq => Some(BinaryOp::WildcardNeq),
            OpLt => Some(BinaryOp::Lt),
            OpGt => Some(BinaryOp::Gt),
            OpLe => Some(BinaryOp::Le),
            OpGe => Some(BinaryOp::Ge),
            OpCaseEq => Some(BinaryOp::CaseEq),
            OpCaseNeq => Some(BinaryOp::CaseNeq),
            OpLogicalAnd => Some(BinaryOp::LogicalAnd),
            OpLogicalOr => Some(BinaryOp::LogicalOr),
            OpBitAnd => Some(BinaryOp::BitAnd),
            OpBitOr => Some(BinaryOp::BitOr),
            OpBitXor => Some(BinaryOp::BitXor),
            OpBitXnor => Some(BinaryOp::BitXnor),
            KwInside => Some(BinaryOp::Inside),
            KwDist => Some(BinaryOp::Dist),
            KwMatches => Some(BinaryOp::Matches),
            OpImpl => Some(BinaryOp::Implication), // |=>
            OpArrow => Some(BinaryOp::Implication), // |->
            OpEquiv => Some(BinaryOp::Equivalence),
            _ => None,
        }
    }

    fn get_precedence(&self, op: &BinaryOp) -> Precedence {
        use BinaryOp::*;
        match op {
            Implication | Equivalence => Precedence::Conditional,
            LogicalOr => Precedence::LogicalOr,
            LogicalAnd => Precedence::LogicalAnd,
            BitOr => Precedence::BitOr,
            BitXor | BitXnor => Precedence::BitXor,
            BitAnd => Precedence::BitAnd,
            Eq | Neq | WildcardEq | WildcardNeq | CaseEq | CaseNeq
            | WildcardCaseEq | WildcardCaseNeq => Precedence::Equality,
            Lt | Gt | Le | Ge | Inside | Dist | Matches => {
                Precedence::Relational
            }
            LShift | RShift | ArithLShift | ArithRShift => Precedence::Shift,
            Add | Sub => Precedence::Additive,
            Mul | Div | Mod => Precedence::Multiplicative,
            Power => Precedence::Power,
        }
    }

    // ========================================================================
    // Error handling
    // ========================================================================

    pub fn errors(&self) -> &ParserErrorCollector {
        &self.errors
    }

    pub fn take_errors(&mut self) -> ParserErrorCollector {
        std::mem::take(&mut self.errors)
    }

    // ========================================================================
    // Helper functions
    // ========================================================================
    pub fn is_type_keyword(&self) -> bool {
        self.current.is_type_keyword()
    }
}

// ========================================================================
// Implement the Grammar trait
// ========================================================================

impl<'a, 's> Grammar for Parser<'a, 's> {
    fn current(&self) -> &Token {
        &self.current
    }

    fn current_kind(&self) -> TokenKind {
        self.current.kind.clone()
    }

    fn peek(&self) -> Option<&Token> {
        self.next.as_ref()
    }

    fn peek_kind(&self) -> Option<TokenKind> {
        self.next.as_ref().map(|t| t.kind.clone())
    }

    /// 2-level lookahead: inspect the token type after self.next
    fn peek_kind_2(&mut self) -> Option<TokenKind> {
        // if the lookahead buffer already has a token, return it directly
        if let Some(tok) = &self.lookahead {
            return Some(tok.kind.clone());
        }
        // if next does not exist either (N+1 is already EOF), N+2 is
        // necessarily None
        if self.next.is_none() {
            return None;
        }
        // read one token from the lexer into lookahead
        let db = self.db();
        match self.lex.next_token_drive(|path| db.find_by_path(path)) {
            Some(Ok(token)) => {
                let kind = token.kind.clone();
                self.lookahead = Some(token);
                Some(kind)
            }
            _ => None,
        }
    }

    fn is(&self, kind: TokenKind) -> bool {
        self.current.kind == kind
    }

    fn is_next(&self, kind: TokenKind) -> bool {
        self.peek_kind() == Some(kind)
    }

    fn bump(&mut self) -> Token {
        let token = self.current.clone();
        self.advance();
        token
    }

    fn bump_span(&mut self) -> Span {
        let span = self.current.span;
        self.advance();
        span
    }

    fn eat(&mut self, kind: TokenKind) -> bool {
        if self.is(kind) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect(&mut self, kind: TokenKind) -> Result<Token, ParserError> {
        if self.is(kind.clone()) {
            let token = self.current.clone();
            self.advance();
            Ok(token)
        } else {
            Err(self.error_expected(vec![kind]))
        }
    }

    fn expect_one_of(
        &mut self,
        kinds: &[TokenKind],
    ) -> Result<Token, ParserError> {
        for kind in kinds {
            if self.is(kind.clone()) {
                let token = self.current.clone();
                self.advance();
                return Ok(token);
            }
        }
        Err(self.error_expected(kinds.to_vec()))
    }

    fn eat_span(&mut self, kind: TokenKind) -> Option<Span> {
        if self.is(kind) {
            let span = self.current.span;
            self.advance();
            Some(span)
        } else {
            None
        }
    }

    fn current_span(&self) -> Span {
        self.current.span
    }

    fn error(&self, kind: ParserErrorKind) -> ParserError {
        ParserError::new(kind, self.current.span)
    }

    fn error_expected(&self, expected: Vec<TokenKind>) -> ParserError {
        let kind =
            ParserErrorKind::UnexpectedToken { found: self.current_kind() };
        ParserError::new(kind, self.current.span).with_expected(expected)
    }
}
