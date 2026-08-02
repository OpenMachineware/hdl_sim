//! SystemVerilog 递归下降解析器
//!
//! 所有 AST 节点在 DroplessArena 中分配，生命周期绑定到 'a
//! 基于 Pratt Parser 处理表达式，递归下降处理语句和声明

use crate::ast::*;
use crate::base::{DroplessArena, FileRepo, Span, SymbolId};
use crate::lex::LexToken;
use crate::lex::token::{Token, TokenKind};
use crate::parser::error::{
    ParserError, ParserErrorCollector, ParserErrorKind,
};
use crate::parser::grammar::Grammar;
use crate::parser::precedence::Precedence;

// ============================================================================
// Parser 结构
// ============================================================================

pub struct Parser<'a> {
    lex: LexToken<'a>,
    arena: &'a DroplessArena,
    current: Token,
    next: Option<Token>,
    eof: bool,
    errors: ParserErrorCollector,
}

impl<'a> Parser<'a> {
    pub fn new(lex: LexToken<'a>, arena: &'a DroplessArena) -> Self {
        let mut parser = Parser {
            lex,
            arena,
            current: Token::new(
                TokenKind::Eof,
                Span::new(crate::base::FileId::INVALID, 0, 0),
            ),
            next: None, // 初始化为 None
            eof: false,
            errors: ParserErrorCollector::new(),
        };
        parser.fill_next(); // 先预读第一个 next
        parser.advance(); // next → current，再预读下一个 next
        parser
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
    // Token 管理
    // ========================================================================

    fn fill_next(&mut self) {
        let repo = self.file_repo();
        match self.lex.next_token_drive(|path| repo.get_file_id_by_path(path)) {
            Some(Ok(token)) => {
                self.next = Some(token); // 即使是 Eof 也放进去，不在这里设 eof
            }
            Some(Err(lex_err)) => {
                let span = lex_err.span;
                let kind =
                    ParserErrorKind::SyntaxError { message: lex_err.message() };
                self.errors.push(ParserError::new(kind, span));
                self.next = Some(Token::new(TokenKind::Error, span));
            }
            None => {
                // 文件结束，放一个 Eof token，不设 eof
                self.next = Some(Token::new(
                    TokenKind::Eof,
                    Span::new(crate::base::FileId::INVALID, 0, 0),
                ));
            }
        }
    }

    fn advance(&mut self) {
        // 把预读的 next 移入 current
        if let Some(next) = self.next.take() {
            self.current = next;
            if matches!(self.current.kind, TokenKind::Eof) {
                self.eof = true; // 只有 current 真的是 Eof 时才设
            }
        } else {
            // next 已经是 None（说明流结束了），current 置为 Eof
            self.current = Token::new(
                TokenKind::Eof,
                Span::new(crate::base::FileId::INVALID, 0, 0),
            );
            self.eof = true;
        }
        // 再从 lexer 填一个新的 next
        self.fill_next();
    }

    fn file_repo(&self) -> &'a FileRepo {
        self.lex.file_repo()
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
    // 辅助分配方法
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
    // 解析设计单元
    // ========================================================================

    fn parse_design_unit(&mut self) -> Result<AstNode<'a>, ParserError> {
        let span = self.current_span();

        match self.current_kind() {
            TokenKind::KwModule => {
                let module = self.parse_module(span)?;
                Ok(AstNode::Decl(module, span))
            }
            TokenKind::KwInterface => {
                let interface = self.parse_interface(span)?;
                Ok(AstNode::Decl(interface, span))
            }
            TokenKind::KwProgram => {
                let program = self.parse_program(span)?;
                Ok(AstNode::Decl(program, span))
            }
            TokenKind::KwPackage => {
                let package = self.parse_package(span)?;
                Ok(AstNode::Decl(package, span))
            }
            TokenKind::KwVirtual => {
                let span = self.current_span();
                self.advance(); // 只吃 virtual，留下 class 给 parse_class 吃
                let class = self.parse_class(true, span)?;
                Ok(AstNode::Decl(class, span))
            }
            TokenKind::KwClass => {
                let span = self.current_span();
                let class = self.parse_class(false, span)?;
                Ok(AstNode::Decl(class, span))
            }
            TokenKind::KwPrimitive => {
                let primitive = self.parse_primitive(span)?;
                Ok(AstNode::Decl(primitive, span))
            }
            TokenKind::KwConfig => {
                let config = self.parse_config(span)?;
                Ok(AstNode::Decl(config, span))
            }
            TokenKind::KwBind => {
                let bind = self.parse_bind(span)?;
                Ok(AstNode::Decl(bind, span))
            }
            _ => {
                let found = self.current_kind();
                Err(self.error(ParserErrorKind::UnexpectedToken { found }))
            }
        }
    }

    // ========================================================================
    // 模块解析
    // ========================================================================

    fn parse_module(
        &mut self,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        self.advance();

        let name = self.parse_identifier()?;

        // 解析参数端口列表 #(parameter W = 8, parameter D = 1) 或 #(.W(8))
        let params: &'a [(SymbolId, Option<&'a AstExpr<'a>>)] =
            if self.eat(TokenKind::Hash) {
                self.expect(TokenKind::LParen)?;
                let mut ps = Vec::new();
                while !self.is(TokenKind::RParen) && !self.eof {
                    // 跳过可选的 'parameter' 关键字
                    self.eat(TokenKind::KwParameter);
                    // 也支持 #(.W(8)) 这种位置参数形式
                    if self.is(TokenKind::Dot) {
                        // #(.W(8)) 形式：吃掉 .W(8)
                        self.advance(); // 吃 .
                        let pname = self.parse_identifier()?;
                        self.expect(TokenKind::LParen)?;
                        let pexpr = self.parse_expression()?;
                        self.expect(TokenKind::RParen)?;
                        ps.push((pname, Some(pexpr)));
                    } else {
                        // #(parameter W = 8) 形式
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
                    items
                        .push(AstModuleItem::TimeUnit { value, span: tu_span });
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
                        value,
                        span: tp_span,
                    });
                }
                TokenKind::KwFinal => {
                    let span = self.current_span();
                    self.advance();
                    let body =
                        self.parse_statement_opt()?.ok_or_else(|| {
                            self.error(ParserErrorKind::InvalidModuleDecl)
                        })?;
                    let body = self.alloc_stmt(body);
                    items.push(AstModuleItem::Stmt(
                        self.alloc_stmt(AstStmt::Final { body, span }),
                        span,
                    ));
                }
                TokenKind::KwClocking => {
                    let (name, event, clocking_items, span) =
                        self.parse_clocking_body()?;
                    items.push(AstModuleItem::Clocking {
                        name,
                        event,
                        items: clocking_items,
                        span,
                    });
                }
                TokenKind::KwGenvar => {
                    self.advance(); // 吃掉 genvar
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
                    items
                        .push(AstModuleItem::Decl(nested, self.current_span()));
                    continue;
                }
                // ========== 显式拦截模块实例化 ==========
                TokenKind::Identifier(sym) => {
                    if matches!(
                        self.peek_kind(),
                        Some(TokenKind::Identifier(_))
                            | Some(TokenKind::Hash)
                            | Some(TokenKind::LParen)
                    ) {
                        self.advance();
                        items.push(self.parse_module_instantiation(sym)?);
                        continue;
                    }
                    // 不是实例化 → 走通用逻辑
                    if let Some(decl) = self.parse_declaration_opt()? {
                        items.push(AstModuleItem::Decl(
                            decl,
                            self.current_span(),
                        ));
                    } else if let Some(stmt) = self.parse_statement_opt()? {
                        items.push(AstModuleItem::Stmt(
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
                // ========== 兜底所有其他 token ==========
                _ => {
                    if let Some(decl) = self.parse_declaration_opt()? {
                        items.push(AstModuleItem::Decl(
                            decl,
                            self.current_span(),
                        ));
                    } else if let Some(stmt) = self.parse_statement_opt()? {
                        items.push(AstModuleItem::Stmt(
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
        let decl =
            AstDecl::Module { name, params, ports, items: items_slice, span };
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
            loop {
                self.expect(TokenKind::Dot)?;
                let port = self.parse_identifier()?;
                self.expect(TokenKind::LParen)?;
                let expr = self.parse_expression()?;
                self.expect(TokenKind::RParen)?;
                conns.push(AstPortConnection {
                    port,
                    expr,
                    span: self.current_span(),
                });
                if !self.eat(TokenKind::Comma) {
                    break;
                }
            }
        }
        self.expect(TokenKind::RParen)?;
        self.expect(TokenKind::Semicolon)?;
        let decl = AstDecl::Instance {
            module,
            name,
            params,
            conns: self.arena.alloc_slice(&conns),
            span: self.current_span(),
        };
        Ok(AstModuleItem::Decl(self.alloc_decl(decl), self.current_span()))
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
        // 解析 @(posedge clk)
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
                        Some(self.alloc_expr(AstExpr::LiteralTime {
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
                        Some(self.alloc_expr(AstExpr::LiteralTime {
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
                    input_skew,
                    output_skew,
                    span: self.current_span(),
                });
            } else if self.eat(TokenKind::KwInput) {
                let skew = if self.eat(TokenKind::Hash) {
                    if let TokenKind::TimeLiteral(tv) = self.current_kind() {
                        let time_val = tv;
                        self.advance();
                        Some(self.alloc_expr(AstExpr::LiteralTime {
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
                        Some(self.alloc_expr(AstExpr::LiteralTime {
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
                    name,
                    skew,
                    default_value,
                    span: self.current_span(),
                });
            } else if self.eat(TokenKind::KwInout) {
                let name = self.parse_identifier()?;
                self.expect(TokenKind::Semicolon)?;
                items.push(AstClockingItem::Inout {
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
    // 接口解析
    // ========================================================================

    fn parse_interface(
        &mut self,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        self.advance();
        let name = self.parse_identifier()?;

        // 解析参数端口列表 #(parameter W = 8, parameter D = 1) 或 #(.W(8))
        let params: &'a [(SymbolId, Option<&'a AstExpr<'a>>)] =
            if self.eat(TokenKind::Hash) {
                self.expect(TokenKind::LParen)?;
                let mut ps = Vec::new();
                while !self.is(TokenKind::RParen) && !self.eof {
                    // 跳过可选的 'parameter' 关键字
                    self.eat(TokenKind::KwParameter);
                    // 也支持 #(.W(8)) 这种位置参数形式
                    if self.is(TokenKind::Dot) {
                        // #(.W(8)) 形式：吃掉 .W(8)
                        self.advance(); // 吃 .
                        let pname = self.parse_identifier()?;
                        self.expect(TokenKind::LParen)?;
                        let pexpr = self.parse_expression()?;
                        self.expect(TokenKind::RParen)?;
                        ps.push((pname, Some(pexpr)));
                    } else {
                        // #(parameter W = 8) 形式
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

        let ports = if self.eat(TokenKind::LParen) {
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
                        name,
                        event,
                        items: clocking_items,
                        span,
                    });
                }
                _ => {
                    if let Some(decl) = self.parse_declaration_opt()? {
                        items.push(AstInterfaceItem::Decl(
                            decl,
                            self.current_span(),
                        ));
                    } else if let Some(stmt) = self.parse_statement_opt()? {
                        items.push(AstInterfaceItem::Stmt(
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
        let decl = AstDecl::Interface {
            name,
            params,
            ports,
            items: items_slice,
            span,
        };
        Ok(self.alloc_decl(decl))
    }

    // ========================================================================
    // Program 解析
    // ========================================================================

    fn parse_program(
        &mut self,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        self.advance();

        // 可选的 automatic
        let _ = self.eat(TokenKind::KwAutomatic);

        let name = self.parse_identifier()?;

        // 可选端口列表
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
                        value,
                        span: prec_span,
                    });
                }
                _ => {
                    if let Some(decl) = self.parse_declaration_opt()? {
                        items.push(AstProgramItem::Decl(
                            decl,
                            self.current_span(),
                        ));
                    } else if let Some(stmt) = self.parse_statement_opt()? {
                        items.push(AstProgramItem::Stmt(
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
        let decl = AstDecl::Program { name, ports, items: items_slice, span };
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
                // `.port_name(inner_expr)` 形式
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
        Ok(AstInterfaceItem::Modport { name, ports: ports_slice, span })
    }

    // ========================================================================
    // Package 解析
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
                    items.push(AstPackageItem::Import(
                        import_name,
                        self.current_span(),
                    ));
                    self.expect(TokenKind::Semicolon)?;
                }
                TokenKind::KwExport => {
                    self.advance();
                    let export_name = self.parse_identifier()?;
                    items.push(AstPackageItem::Export(
                        export_name,
                        self.current_span(),
                    ));
                    self.expect(TokenKind::Semicolon)?;
                }
                _ => {
                    if let Some(decl) = self.parse_declaration_opt()? {
                        items.push(AstPackageItem::Decl(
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
        let decl = AstDecl::Package { name, items: items_slice, span };
        Ok(self.alloc_decl(decl))
    }

    // ========================================================================
    // Class 解析
    // ========================================================================

    fn parse_class(
        &mut self,
        virtual_: bool,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        // 明确吃 class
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

        // 吃掉可选的 ';'（SV 允许 class my_class; ... endclass）
        // 不管有没有 extends/implements/params，统一吃分号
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
                        items.push(AstClassItem::Decl(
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

        let decl = AstDecl::Class {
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
    // Primitive 解析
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
            // Primitive 端口类型在 SV 里通常是隐含的（1-bit）
            let ty = self.alloc_type(AstType::Placeholder { span: port_span });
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
        let decl = AstDecl::Primitive {
            name,
            ports: ports_slice,
            table: table_slice,
            span,
        };
        Ok(self.alloc_decl(decl))
    }

    // ========================================================================
    // Config 解析（占位）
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
        let decl = AstDecl::Config { name, span };
        Ok(self.alloc_decl(decl))
    }

    // ========================================================================
    // 端口列表解析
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

        // NOTE: 下面的 match 分支必须和 TokenKind::is_type_keyword() 保持同步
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
            // SV 1800-2017 § 23.2.2: 未声明方向的 ANSI 端口默认 inout
            // 当前实现暂定为 Input，Sema 阶段应校验
            _ => PortDirection::Input,
        };

        // SV: 如果后面跟的是标识符（不是类型关键字），就是隐式 logic
        let (ty, name) = if self.is_type_keyword() {
            let ty = self.parse_type()?;
            let name = self.parse_identifier()?;
            (ty, name)
        } else {
            // 隐式类型：logic
            let name = self.parse_identifier()?;
            let ty = self.alloc_type(AstType::Logic {
                signed: false,
                width: None,
                span,
            });
            (ty, name)
        };

        Ok(AstPort { direction, name, ty, span })
    }

    // ========================================================================
    // Generate 解析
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
                    let decl = AstDecl::Generate {
                        items: body,
                        span: self.current_span(),
                    };
                    items.push(AstGenItem::Generate(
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
                        cond,
                        then_items,
                        else_items,
                        span: self.current_span(),
                    });
                }

                // ========== KwFor：支持 i = 0（无类型）和 genvar i = 0（有类型）==========
                TokenKind::KwFor => {
                    let for_span = self.current_span();
                    self.advance(); // consume 'for'
                    self.expect(TokenKind::LParen)?;

                    // init: 判断是有类型(genvar/int)还是无类型(i)
                    let init = if self.is_type_keyword()
                        || self.is(TokenKind::KwGenvar)
                    {
                        // for (genvar i = 0; ...) 或 for (int i = 0; ...)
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
                        // for (i = 0; ...) — i 已在外部声明为 genvar
                        let name = self.parse_identifier()?;
                        self.expect(TokenKind::OpAssign)?;
                        let init_val = self.parse_expression()?;
                        let var_type = self.alloc_type(AstType::Logic {
                            signed: false,
                            width: None,
                            span: self.current_span(),
                        });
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

                    // step: i++ 或 i = i + 1
                    let step_lhs = self.parse_expression()?;
                    let step = if self.eat(TokenKind::OpAssign) {
                        let rhs = self.parse_expression()?;
                        self.alloc_stmt(AstStmt::BlockingAssign {
                            lhs: step_lhs,
                            rhs,
                            span: self.current_span(),
                        })
                    } else if self.eat(TokenKind::OpIncrement) {
                        let inc = self.alloc_expr(AstExpr::PostIncrement {
                            operand: step_lhs,
                            span: self.current_span(),
                        });
                        self.alloc_stmt(AstStmt::ExprStmt {
                            expr: inc,
                            span: self.current_span(),
                        })
                    } else {
                        self.alloc_stmt(AstStmt::ExprStmt {
                            expr: step_lhs,
                            span: self.current_span(),
                        })
                    };

                    self.expect(TokenKind::RParen)?;
                    let body = self.parse_generate_body()?;

                    items.push(AstGenItem::For {
                        init,
                        cond,
                        step,
                        body,
                        span: for_span,
                    });
                }

                // ========== KwCase：保持不变 ==========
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
                            let branch = AstGenCaseItem {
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
                            let branch = AstGenCaseItem {
                                patterns: self.arena.alloc_slice(&patterns),
                                items: self.arena.alloc_slice(&body),
                                span: self.current_span(),
                            };
                            case_items.push(branch);
                        }
                    }
                    self.expect(TokenKind::KwEndcase)?;

                    let case_decl = AstDecl::GenerateCase {
                        expr,
                        items: self.arena.alloc_slice(&case_items),
                        span: case_span,
                    };
                    items.push(AstGenItem::Generate(
                        self.alloc_decl(case_decl),
                        case_span,
                    ));
                }

                // ========== 兜底 ==========
                _ => {
                    if let Some(decl) = self.parse_declaration_opt()? {
                        items.push(AstGenItem::Decl(decl, self.current_span()));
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
        let decl = AstDecl::Generate { items: items_slice, span };
        Ok(self.alloc_decl(decl))
    }

    fn parse_generate_body(
        &mut self,
    ) -> Result<&'a [AstGenItem<'a>], ParserError> {
        if self.eat(TokenKind::KwBegin) {
            let mut body_items = Vec::new();
            while !self.is(TokenKind::KwEnd) && !self.eof {
                if let Some(decl) = self.parse_declaration_opt()? {
                    body_items
                        .push(AstGenItem::Decl(decl, self.current_span()));
                } else if let Some(stmt) = self.parse_statement_opt()? {
                    body_items.push(AstGenItem::Stmt(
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
            // 单行 generate item
            let item = if let Some(decl) = self.parse_declaration_opt()? {
                AstGenItem::Decl(decl, self.current_span())
            } else if let Some(stmt) = self.parse_statement_opt()? {
                AstGenItem::Stmt(self.alloc_stmt(stmt), self.current_span())
            } else {
                return Err(self.error(ParserErrorKind::InvalidModuleDecl));
            };
            Ok(self.arena.alloc_slice(&[item]))
        }
    }

    // ========================================================================
    // 声明解析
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
            _ => Ok(None),
        }
    }

    fn parse_bind(
        &mut self,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        self.advance(); // consume 'bind'
        let target = self.parse_identifier()?; // DUT 模块/实例名
        let module = self.parse_identifier()?; // 要绑的模块名
        let instance = self.parse_identifier()?; // 绑定实例名

        // 可选参数: #(.W(8))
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

        // 端口连接: (.clk(clk), .rst(rst))
        let mut conns = Vec::new();
        if self.eat(TokenKind::LParen) {
            while !self.is(TokenKind::RParen) && !self.eof {
                self.expect(TokenKind::Dot)?;
                let port = self.parse_identifier()?;
                self.expect(TokenKind::LParen)?;
                let expr = self.parse_expression()?;
                self.expect(TokenKind::RParen)?;
                conns.push(AstPortConnection {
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

        Ok(self.alloc_decl(AstDecl::Bind {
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
        // TODO: 以后 TokenKind 加了 KwContext 就在这里 self.eat(KwContext)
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
        Ok(self.alloc_decl(AstDecl::DpiImport {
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
        // 跳过可选的 'function' / 'task' 关键字
        let _ = self.eat(TokenKind::KwFunction) || self.eat(TokenKind::KwTask);
        let name = self.parse_identifier()?;
        let alias = if self.eat(TokenKind::OpAssign) {
            Some(self.parse_identifier()?)
        } else {
            None
        };
        self.expect(TokenKind::Semicolon)?;
        Ok(self.alloc_decl(AstDecl::DpiExport { spec, name, alias, span }))
    }

    fn parse_assertion(
        &mut self,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        let kind = self.current_kind();
        self.advance(); // 吃掉 assert / assume / cover

        // ===== 并发断言: assert property (...) =====
        if self.eat(TokenKind::KwProperty) {
            let label = if self.eat(TokenKind::Colon) {
                let id = self.parse_identifier()?;
                Some(id)
            } else {
                None
            };

            let has_parens = self.eat(TokenKind::LParen);
            // 跳过可选的 @(posedge clk)
            if self.eat(TokenKind::At) {
                self.expect(TokenKind::LParen)?;
                let _ = self.eat(TokenKind::KwPosedge)
                    || self.eat(TokenKind::KwNegedge);
                let _ = self.parse_expression()?;
                self.expect(TokenKind::RParen)?;
            }

            // 一元前缀
            let mut expr = if self.eat(TokenKind::OpLogicalNot) {
                let sub = self.parse_primary_expr()?;
                self.alloc_expr(AstExpr::UnaryOp {
                    op: UnaryOp::LogicalNot,
                    operand: sub,
                    span: self.current_span(),
                })
            } else if self.eat(TokenKind::OpBitNot) {
                let sub = self.parse_primary_expr()?;
                self.alloc_expr(AstExpr::UnaryOp {
                    op: UnaryOp::BitNot,
                    operand: sub,
                    span: self.current_span(),
                })
            } else if self.eat(TokenKind::OpBitAnd) {
                let sub = self.parse_primary_expr()?;
                self.alloc_expr(AstExpr::UnaryOp {
                    op: UnaryOp::ReductionAnd,
                    operand: sub,
                    span: self.current_span(),
                })
            } else {
                self.parse_primary_expr()?
            };

            // ## 延迟: req ##1 ack
            while self.is(TokenKind::OpDelay) {
                self.advance(); // 吃掉 ##
                let delay = self.parse_primary_expr()?; // 吃掉 1
                let right = self.parse_primary_expr()?; // 吃掉 b
                expr = self.alloc_expr(AstExpr::SeqDelay {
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
                expr = self.alloc_expr(AstExpr::BinaryOp {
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
                    // 处理 |-> 或 |=>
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
                expr = self.alloc_expr(AstExpr::BinaryOp {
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
                    AstDecl::AssertProperty { expr, label, span }
                }
                TokenKind::KwAssume => {
                    AstDecl::AssumeProperty { expr, label, span }
                }
                TokenKind::KwCover => {
                    AstDecl::CoverProperty { expr, label, span }
                }
                _ => unreachable!(),
            };
            return Ok(self.alloc_decl(decl));
        }

        // ===== 即时断言: assert (a == b); =====
        let label = if self.eat(TokenKind::Colon) {
            Some(self.parse_identifier()?)
        } else {
            None
        };
        let expr = self.parse_expression()?;
        self.expect(TokenKind::Semicolon)?;
        let decl = match kind {
            TokenKind::KwAssert => AstDecl::Assert { expr, label, span },
            TokenKind::KwAssume => AstDecl::Assume { expr, label, span },
            TokenKind::KwCover => AstDecl::Cover { expr, label, span },
            TokenKind::KwRestrict => AstDecl::Restrict { expr, label, span },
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
                self.alloc_expr(AstExpr::UnaryOp {
                    op: UnaryOp::LogicalNot,
                    operand: sub,
                    span: self.current_span(),
                })
            } else if self.eat(TokenKind::OpBitNot) {
                let sub = self.parse_primary_expr()?;
                self.alloc_expr(AstExpr::UnaryOp {
                    op: UnaryOp::BitNot,
                    operand: sub,
                    span: self.current_span(),
                })
            } else if self.eat(TokenKind::OpBitAnd) {
                let sub = self.parse_primary_expr()?;
                self.alloc_expr(AstExpr::UnaryOp {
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
                e = self.alloc_expr(AstExpr::SeqDelay {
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
                e = self.alloc_expr(AstExpr::BinaryOp {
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
                e = self.alloc_expr(AstExpr::BinaryOp {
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
        Ok(self.alloc_decl(AstDecl::Property { name, expr, span }))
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
                self.alloc_expr(AstExpr::UnaryOp {
                    op: UnaryOp::LogicalNot,
                    operand: sub,
                    span: self.current_span(),
                })
            } else if self.eat(TokenKind::OpBitNot) {
                let sub = self.parse_primary_expr()?;
                self.alloc_expr(AstExpr::UnaryOp {
                    op: UnaryOp::BitNot,
                    operand: sub,
                    span: self.current_span(),
                })
            } else if self.eat(TokenKind::OpBitAnd) {
                let sub = self.parse_primary_expr()?;
                self.alloc_expr(AstExpr::UnaryOp {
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
                e = self.alloc_expr(AstExpr::SeqDelay {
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
                e = self.alloc_expr(AstExpr::BinaryOp {
                    op,
                    left: e,
                    right,
                    span: self.current_span(),
                });
            }

            // 处理 req |-> ack 或 req |=| ack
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
                e = self.alloc_expr(AstExpr::BinaryOp {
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
        Ok(self.alloc_decl(AstDecl::Sequence { name, expr, span }))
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
        let decl = AstDecl::Let { name, expr, span };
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
            self.expect(TokenKind::Semicolon)?; // 分号结尾
            body.push(expr);
        }

        self.expect(TokenKind::RBrace)?;
        Ok(self.alloc_decl(AstDecl::Constraint {
            name,
            body: self.arena.alloc_slice(&body),
            span,
        }))
    }

    /// 解析一条约束表达式，支持:
    ///   expr
    ///   expr inside { range_list }
    ///   expr dist { dist_list }
    ///   expr -> expr          (implication, 如 soft x < 5 -> y > 0;)
    ///   !expr / expr && expr / expr || expr
    fn parse_constraint_expr(
        &mut self,
    ) -> Result<&'a AstExpr<'a>, ParserError> {
        // 一元 !
        if self.eat(TokenKind::OpLogicalNot) {
            let sub = self.parse_constraint_expr()?;
            return Ok(self.alloc_expr(AstExpr::UnaryOp {
                op: UnaryOp::LogicalNot,
                operand: sub,
                span: self.current_span(),
            }));
        }

        // 解析基础操作数（支持括号包裹）
        let mut left = if self.is(TokenKind::LParen) {
            self.advance();
            let expr = self.parse_constraint_expr()?;
            self.expect(TokenKind::RParen)?;
            expr
        } else {
            self.parse_primary_expr()?
        };

        // 关系运算符: ==  !=  <  >  <=  >=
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
            left = self.alloc_expr(AstExpr::BinaryOp {
                op,
                left,
                right,
                span: self.current_span(),
            });
        }

        // 蕴含 ->
        if self.eat(TokenKind::OpImpl) || self.eat(TokenKind::OpArrow) {
            let right = self.parse_constraint_expr()?;
            return Ok(self.alloc_expr(AstExpr::BinaryOp {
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
                // 显式范围 [lo:hi]
                if self.eat(TokenKind::LBrack) {
                    let lo = self.parse_expression()?;
                    self.expect(TokenKind::Colon)?;
                    let hi = self.parse_expression()?;
                    self.expect(TokenKind::RBrack)?;
                    let range = self.arena.alloc(AstRange {
                        msb: lo,
                        lsb: hi,
                        span: self.current_span(),
                    });
                    items.push(self.alloc_expr(AstExpr::Range {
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
            return Ok(self.alloc_expr(AstExpr::BinaryOp {
                op: BinaryOp::Inside,
                left,
                right: self.alloc_expr(AstExpr::Concatenate {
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
                // dist 里也可能有 [lo:hi]
                if self.eat(TokenKind::LBrack) {
                    let lo = self.parse_expression()?;
                    self.expect(TokenKind::Colon)?;
                    let hi = self.parse_expression()?;
                    self.expect(TokenKind::RBrack)?;
                    let range = self.arena.alloc(AstRange {
                        msb: lo,
                        lsb: hi,
                        span: self.current_span(),
                    });
                    let range_expr = self.alloc_expr(AstExpr::Range {
                        range,
                        span: self.current_span(),
                    });
                    // 检查后面的权重: := w 或 :/ w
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
                    items.push(self.alloc_expr(AstExpr::DistItem {
                        value: range_expr,
                        weight,
                        span: self.current_span(),
                    }));
                } else {
                    // 原有的普通 value 解析逻辑（不动）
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
                    items.push(self.alloc_expr(AstExpr::DistItem {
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
            return Ok(self.alloc_expr(AstExpr::BinaryOp {
                op: BinaryOp::Dist,
                left,
                right: self.alloc_expr(AstExpr::Concatenate {
                    elems: self.arena.alloc_slice(&items),
                    span: self.current_span(),
                }),
                span: self.current_span(),
            }));
        }

        // 逻辑与/或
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
            left = self.alloc_expr(AstExpr::BinaryOp {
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
        let decl = AstDecl::Import { pkg, target, span };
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
        let decl = AstDecl::Typedef { name, ty, span };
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
        let decl =
            AstDecl::StructDef { name, fields: fields_slice, packed, span };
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
        let decl = AstDecl::UnionDef {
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
        let decl = AstDecl::EnumDef {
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

        self.advance(); // 吃掉 function
        let automatic = self.eat(TokenKind::KwAutomatic);

        let return_ty = if self.eat(TokenKind::KwVoid) {
            self.alloc_type(AstType::Void { span: self.current_span() })
        } else {
            self.parse_type()?
        };

        let name = self.parse_identifier()?;

        // 可选参数列表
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
            // 无函数体，直接返回
            let decl = AstDecl::Function {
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

        // 非 pure：正常解析函数体
        let mut stmts = Vec::new();
        while !self.is(TokenKind::KwEndfunction) && !self.eof {
            if let Some(stmt) = self.parse_statement_opt()? {
                stmts.push(stmt);
            } else {
                // 在 return 修复后会很少触发，但留着无害
                self.advance();
            }
        }
        self.expect(TokenKind::KwEndfunction)?;

        let stmts_slice = self.arena.alloc_slice(&stmts);

        let decl = AstDecl::Function {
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

        // 可选参数列表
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

        let mut stmts = Vec::new();
        while !self.is(TokenKind::KwEndtask) && !self.eof {
            if let Some(stmt) = self.parse_statement_opt()? {
                stmts.push(stmt);
            } else {
                self.advance();
            }
        }
        self.expect(TokenKind::KwEndtask)?;

        let params_slice = self.arena.alloc_slice(&params);
        let stmts_slice = self.arena.alloc_slice(&stmts);

        let decl = AstDecl::Task {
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
                let expr = self.parse_expression()?; // 吃掉 x（或任意表达式）

                // 可选名称：如果后面是标识符且不是 { 或 ;，那就是显式名称
                let name =
                    if matches!(self.current_kind(), TokenKind::Identifier(_))
                        && !self.is(TokenKind::LBrace)
                        && !self.is(TokenKind::Semicolon)
                    {
                        self.parse_identifier()?
                    } else {
                        SymbolId::INVALID // 或从 expr 里提取，暂时用 INVALID
                    };

                // 可选的覆盖块 { bins ... }
                if self.eat(TokenKind::LBrace) {
                    while !self.is(TokenKind::RBrace) && !self.eof {
                        self.advance(); // 以后细化 bins 解析
                    }
                    self.expect(TokenKind::RBrace)?;
                } else {
                    self.expect(TokenKind::Semicolon)?;
                }

                items.push(AstCoverItem::Coverpoint {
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
                items.push(AstCoverItem::Cross {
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
        let decl = AstDecl::Covergroup { name, items: items_slice, span };
        Ok(self.alloc_decl(decl))
    }

    fn parse_var_decl(
        &mut self,
        span: Span,
    ) -> Result<&'a AstDecl<'a>, ParserError> {
        // 吃可选的 rand / randc 修饰符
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
        let decl = AstDecl::Var { names: names_slice, ty, rand_modifier, span };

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

        let decl = AstDecl::Param { name, ty, default, span };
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

        let decl = AstDecl::LocalParam { name, ty, value, span };
        Ok(self.alloc_decl(decl))
    }

    // ========================================================================
    // 参数声明（用于函数/任务/类）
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

        // 类型可选
        let ty = if self.current.is_type_keyword() {
            Some(self.parse_type()?)
        } else {
            None
        };
        let name = self.parse_identifier()?;
        // 默认值可选
        let default = if self.eat(TokenKind::OpAssign) {
            Some(self.parse_expression()?)
        } else {
            None
        };

        Ok(AstParam { name, ty, default, direction, span })
    }

    // ========================================================================
    // 语句解析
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
                Ok(Some(AstStmt::Break { span }))
            }
            TokenKind::KwContinue => {
                self.advance();
                self.expect(TokenKind::Semicolon)?;
                Ok(Some(AstStmt::Continue { span }))
            }
            TokenKind::KwReturn => self.parse_return(span).map(Some),
            TokenKind::KwDisable => self.parse_disable(span).map(Some),
            TokenKind::KwDisableFork => {
                self.advance();
                self.expect(TokenKind::Semicolon)?;
                Ok(Some(AstStmt::DisableFork { span }))
            }
            TokenKind::KwWait => self.parse_wait(span).map(Some),
            TokenKind::KwWaitFork => {
                self.advance();
                self.expect(TokenKind::Semicolon)?;
                Ok(Some(AstStmt::WaitFork { span }))
            }
            TokenKind::KwWaitOrder => self.parse_wait_order(span).map(Some),
            TokenKind::KwForce => self.parse_force(span).map(Some),
            TokenKind::KwRelease => self.parse_release(span).map(Some),
            TokenKind::KwDeassign => self.parse_deassign(span).map(Some),
            TokenKind::Semicolon => {
                self.advance();
                Ok(Some(AstStmt::Empty { span }))
            }
            TokenKind::KwAssign => self.parse_assign_stmt(span).map(Some),
            TokenKind::KwAlways => {
                let span = self.current_span();
                self.advance(); // 吃掉 always
                let event = self.parse_event_control(span)?;
                let body = self.parse_statement_opt()?.ok_or_else(|| {
                    self.error(ParserErrorKind::InvalidStatement)
                })?;
                let body = self.alloc_stmt(body);
                Ok(Some(AstStmt::Always { event, body, span }))
            }
            TokenKind::KwInitial => {
                let span = self.current_span();
                self.advance(); // consume 'initial'
                let body = self.parse_statement_opt()?.ok_or_else(|| {
                    self.error(ParserErrorKind::InvalidStatement)
                })?;
                let body = self.alloc_stmt(body);
                Ok(Some(AstStmt::Initial { body, span }))
            }
            TokenKind::KwFinal => {
                let span = self.current_span();
                self.advance(); // consume 'final'
                let body = self.parse_statement_opt()?.ok_or_else(|| {
                    self.error(ParserErrorKind::InvalidStatement)
                })?;
                let body = self.alloc_stmt(body);
                Ok(Some(AstStmt::Final { body, span }))
            }
            TokenKind::KwAssert => self.parse_immediate_assert(span).map(Some),
            TokenKind::KwAlwaysComb => self.parse_always_comb(span).map(Some),
            TokenKind::KwAlwaysFf => self.parse_always_ff(span).map(Some),
            TokenKind::KwAlwaysLatch => self.parse_always_latch(span).map(Some),
            TokenKind::Hash => self.parse_delay_control(span).map(Some),
            _ => {
                if let Ok(lhs) = self.parse_expression() {
                    if self.is(TokenKind::OpAssign) {
                        // 阻塞赋值: a = b;
                        self.advance(); // 吃掉 =
                        let mut rhs = self.parse_expression()?;
                        // 处理后缀索引: arr[i], arr[i][j], 等等
                        while self.eat(TokenKind::LBrack) {
                            let idx = self.parse_expression()?;
                            self.expect(TokenKind::RBrack)?;
                            rhs = self.alloc_expr(AstExpr::Index {
                                array: rhs,
                                index: idx,
                                span: self.current_span(),
                            });
                        }
                        self.expect(TokenKind::Semicolon)?;
                        Ok(Some(AstStmt::BlockingAssign { lhs, rhs, span }))
                    } else if self.is(TokenKind::OpLe) {
                        // 非阻塞赋值: a <= b;
                        self.advance(); // 吃掉 <=
                        let mut rhs = self.parse_expression()?;
                        while self.eat(TokenKind::LBrack) {
                            let idx = self.parse_expression()?;
                            self.expect(TokenKind::RBrack)?;
                            rhs = self.alloc_expr(AstExpr::Index {
                                array: rhs,
                                index: idx,
                                span: self.current_span(),
                            });
                        }
                        self.expect(TokenKind::Semicolon)?;
                        Ok(Some(AstStmt::NonblockingAssign { lhs, rhs, span }))
                    } else {
                        // 普通表达式语句: func_call();
                        self.expect(TokenKind::Semicolon)?;
                        Ok(Some(AstStmt::ExprStmt { expr: lhs, span }))
                    }
                } else {
                    Ok(None) // 解析失败返回 None
                }
            }
        }
    }

    fn parse_delay_control(
        &mut self,
        span: Span,
    ) -> Result<AstStmt<'a>, ParserError> {
        self.advance(); // consume '#'

        // #10 或 #(CLK_PERIOD/2)
        let delay = if self.eat(TokenKind::LParen) {
            let expr = self.parse_expression()?;
            self.expect(TokenKind::RParen)?;
            expr
        } else {
            self.parse_expression()? // 直接吃数字/标识符
        };

        let body = self
            .parse_statement_opt()?
            .ok_or_else(|| self.error(ParserErrorKind::InvalidStatement))?;
        let body = self.alloc_stmt(body);

        Ok(AstStmt::DelayControl { delay, body, span })
    }

    fn parse_always_ff(
        &mut self,
        span: Span,
    ) -> Result<AstStmt<'a>, ParserError> {
        self.advance(); // consume 'always_ff'
        let event = self.parse_event_control(span)?; // 复用已有的事件控制解析
        let body = self
            .parse_statement_opt()?
            .ok_or_else(|| self.error(ParserErrorKind::InvalidStatement))?;
        let body = self.alloc_stmt(body);
        Ok(AstStmt::AlwaysFf { event, body, span })
    }

    fn parse_always_latch(
        &mut self,
        span: Span,
    ) -> Result<AstStmt<'a>, ParserError> {
        self.advance();
        // 没有 event control，直接解析 body
        let body = self
            .parse_statement_opt()?
            .ok_or_else(|| self.error(ParserErrorKind::InvalidStatement))?;
        let body = self.alloc_stmt(body);
        Ok(AstStmt::AlwaysLatch { body, span })
    }

    fn parse_always_comb(
        &mut self,
        span: Span,
    ) -> Result<AstStmt<'a>, ParserError> {
        self.advance(); // consume 'always_comb'
        // 没有 event control，直接解析 body
        let body = self
            .parse_statement_opt()?
            .ok_or_else(|| self.error(ParserErrorKind::InvalidStatement))?;
        let body = self.alloc_stmt(body);
        Ok(AstStmt::AlwaysComb { body, span })
    }

    fn parse_immediate_assert(
        &mut self,
        span: Span,
    ) -> Result<AstStmt<'a>, ParserError> {
        self.advance(); // consume 'assert'
        self.expect(TokenKind::LParen)?;
        let cond = self.parse_expression()?;
        self.expect(TokenKind::RParen)?;

        // then branch: 如果下一个不是 else，就解析一条语句作为 then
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

        Ok(AstStmt::ImmediateAssert { cond, then_branch, else_branch, span })
    }

    fn parse_event_control(
        &mut self,
        _span: Span,
    ) -> Result<&'a AstEvent<'a>, ParserError> {
        self.expect(TokenKind::At)?;
        self.expect(TokenKind::LParen)?;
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
        self.expect(TokenKind::RParen)?;
        Ok(self.arena.alloc(AstEvent { edge, expr, span: self.current_span() }))
    }

    fn parse_begin(&mut self, span: Span) -> Result<AstStmt<'a>, ParserError> {
        self.advance();

        let mut items = Vec::new();
        while !self.is(TokenKind::KwEnd) && !self.eof {
            if let Some(stmt) = self.parse_statement_opt()? {
                items.push(stmt);
            } else {
                self.advance();
            }
        }
        self.expect(TokenKind::KwEnd)?;

        let items_slice = self.arena.alloc_slice(&items);
        Ok(AstStmt::Begin { items: items_slice, span })
    }

    fn parse_fork(&mut self, span: Span) -> Result<AstStmt<'a>, ParserError> {
        self.advance();

        // 可选标签: fork : label
        let _label = if self.eat(TokenKind::Colon) {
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

        let items_slice = self.arena.alloc_slice(&items);
        Ok(AstStmt::Fork { items: items_slice, join_type, span })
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

        Ok(AstStmt::If { cond, then_block, else_block, span })
    }

    fn parse_case(&mut self, span: Span) -> Result<AstStmt<'a>, ParserError> {
        self.advance();
        self.expect(TokenKind::LParen)?; // 吃掉 (
        let expr = self.parse_expression()?; // 解析 sel
        self.expect(TokenKind::RParen)?; // 吃掉 )

        let mut items = Vec::new();
        while !self.is(TokenKind::KwEndcase) && !self.eof {
            if self.eat(TokenKind::KwDefault) {
                let default_span = self.current_span();
                self.expect(TokenKind::Colon)?;
                let stmt = self.parse_statement_opt()?.ok_or_else(|| {
                    self.error(ParserErrorKind::InvalidStatement)
                })?;
                let stmt = self.alloc_stmt(stmt);
                items.push(AstCaseItem {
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
                items.push(AstCaseItem {
                    patterns: pattern_slice,
                    stmt,
                    span: pattern_span,
                });
            }
        }
        self.expect(TokenKind::KwEndcase)?;

        let items_slice = self.arena.alloc_slice(&items);
        Ok(AstStmt::Case { expr, items: items_slice, span })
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
                self.alloc_stmt(AstStmt::BlockingAssign {
                    lhs,
                    rhs,
                    span: self.current_span(),
                })
            } else {
                self.alloc_stmt(AstStmt::ExprStmt {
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
                self.alloc_stmt(AstStmt::BlockingAssign {
                    lhs,
                    rhs,
                    span: self.current_span(),
                })
            } else if self.eat(TokenKind::OpIncrement) {
                let inc = self.alloc_expr(AstExpr::PostIncrement {
                    operand: lhs,
                    span: self.current_span(),
                });
                self.alloc_stmt(AstStmt::ExprStmt {
                    expr: inc,
                    span: self.current_span(),
                })
            } else {
                self.alloc_stmt(AstStmt::ExprStmt {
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

        Ok(AstStmt::For { init, cond, step, body, span })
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

        Ok(AstStmt::While { cond, body, span })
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

        Ok(AstStmt::DoWhile { body, cond, span })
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

        Ok(AstStmt::Repeat { count, body, span })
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

        Ok(AstStmt::Forever { body, span })
    }

    fn parse_foreach(
        &mut self,
        span: Span,
    ) -> Result<AstStmt<'a>, ParserError> {
        self.advance(); // consume 'foreach'

        self.expect(TokenKind::LParen)?;

        let array_span = self.current_span();
        let array_name = self.parse_identifier()?; // 只吃标识符，不吃 [i]
        let array = self.alloc_expr(AstExpr::Identifier {
            name: array_name,
            span: array_span,
        });

        self.expect(TokenKind::LBrack)?; // 吃 [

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
        Ok(AstStmt::Foreach { array, vars: vars_slice, body, span })
    }

    fn parse_return(&mut self, span: Span) -> Result<AstStmt<'a>, ParserError> {
        self.advance();
        let expr = if self.is(TokenKind::Semicolon) {
            None
        } else {
            Some(self.parse_expression()?)
        };
        self.expect(TokenKind::Semicolon)?;

        Ok(AstStmt::Return { expr, span })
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
        Ok(AstStmt::Disable { target, span })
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

        Ok(AstStmt::Wait { cond, stmt, span })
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
        Ok(AstStmt::WaitOrder { events: events_slice, span })
    }

    fn parse_force(&mut self, span: Span) -> Result<AstStmt<'a>, ParserError> {
        self.advance();
        let lhs = self.parse_expression()?;
        self.expect(TokenKind::OpAssign)?;
        let rhs = self.parse_expression()?;
        self.expect(TokenKind::Semicolon)?;

        Ok(AstStmt::Force { lhs, rhs, span })
    }

    fn parse_release(
        &mut self,
        span: Span,
    ) -> Result<AstStmt<'a>, ParserError> {
        self.advance();
        let lhs = self.parse_expression()?;
        self.expect(TokenKind::Semicolon)?;

        Ok(AstStmt::Release { lhs, span })
    }

    fn parse_deassign(
        &mut self,
        span: Span,
    ) -> Result<AstStmt<'a>, ParserError> {
        self.advance();
        let lhs = self.parse_expression()?;
        self.expect(TokenKind::Semicolon)?;

        Ok(AstStmt::Deassign { lhs, span })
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
        Ok(AstStmt::Assign { lhs, rhs, span })
    }

    // ========================================================================
    // 类型解析
    // ========================================================================

    fn parse_type(&mut self) -> Result<&'a AstType<'a>, ParserError> {
        let span = self.current_span();

        match self.current_kind() {
            TokenKind::KwBit => {
                self.advance();
                let signed = self.eat(TokenKind::KwSigned);
                let mut ty =
                    self.alloc_type(AstType::Bit { signed, width: None, span });
                while self.is(TokenKind::LBrack) {
                    self.expect(TokenKind::LBrack)?;
                    let msb = self.parse_expression()?;
                    self.expect(TokenKind::Colon)?;
                    let lsb = self.parse_expression()?;
                    self.expect(TokenKind::RBrack)?;
                    ty = self.alloc_type(AstType::PackedArray {
                        elem_ty: ty,
                        msb,
                        lsb,
                        span,
                    });
                }
                Ok(ty)
            }
            TokenKind::KwLogic => {
                self.advance();
                let signed = self.eat(TokenKind::KwSigned);
                let mut ty = self.alloc_type(AstType::Logic {
                    signed,
                    width: None,
                    span,
                });
                while self.is(TokenKind::LBrack) {
                    self.expect(TokenKind::LBrack)?;
                    let msb = self.parse_expression()?;
                    self.expect(TokenKind::Colon)?;
                    let lsb = self.parse_expression()?;
                    self.expect(TokenKind::RBrack)?;
                    ty = self.alloc_type(AstType::PackedArray {
                        elem_ty: ty,
                        msb,
                        lsb,
                        span,
                    });
                }
                Ok(ty)
            }
            TokenKind::KwReg => {
                self.advance();
                let signed = self.eat(TokenKind::KwSigned);
                let mut ty =
                    self.alloc_type(AstType::Reg { signed, width: None, span });
                while self.is(TokenKind::LBrack) {
                    self.expect(TokenKind::LBrack)?;
                    let msb = self.parse_expression()?;
                    self.expect(TokenKind::Colon)?;
                    let lsb = self.parse_expression()?;
                    self.expect(TokenKind::RBrack)?;
                    ty = self.alloc_type(AstType::PackedArray {
                        elem_ty: ty,
                        msb,
                        lsb,
                        span,
                    });
                }
                Ok(ty)
            }
            TokenKind::KwWire => {
                self.advance();
                let signed = self.eat(TokenKind::KwSigned);
                let mut ty = self.alloc_type(AstType::Wire {
                    signed,
                    width: None,
                    span,
                });
                while self.is(TokenKind::LBrack) {
                    self.expect(TokenKind::LBrack)?;
                    let msb = self.parse_expression()?;
                    self.expect(TokenKind::Colon)?;
                    let lsb = self.parse_expression()?;
                    self.expect(TokenKind::RBrack)?;
                    ty = self.alloc_type(AstType::PackedArray {
                        elem_ty: ty,
                        msb,
                        lsb,
                        span,
                    });
                }
                Ok(ty)
            }
            TokenKind::KwInt => {
                self.advance();
                let signed = self.eat(TokenKind::KwSigned);
                let ty = AstType::Int { signed, span };
                Ok(self.alloc_type(ty))
            }
            TokenKind::KwByte => {
                self.advance();
                let signed = self.eat(TokenKind::KwSigned);
                let ty = AstType::Byte { signed, span };
                Ok(self.alloc_type(ty))
            }
            TokenKind::KwShortint => {
                self.advance();
                let signed = self.eat(TokenKind::KwSigned);
                let ty = AstType::ShortInt { signed, span };
                Ok(self.alloc_type(ty))
            }
            TokenKind::KwLongint => {
                self.advance();
                let signed = self.eat(TokenKind::KwSigned);
                let ty = AstType::LongInt { signed, span };
                Ok(self.alloc_type(ty))
            }
            TokenKind::KwInteger => {
                self.advance();
                let signed = self.eat(TokenKind::KwSigned);
                let ty = AstType::Integer { signed, span };
                Ok(self.alloc_type(ty))
            }
            TokenKind::KwTime => {
                self.advance();
                let ty = AstType::Time { span };
                Ok(self.alloc_type(ty))
            }
            TokenKind::KwReal => {
                self.advance();
                let ty = AstType::Real { span };
                Ok(self.alloc_type(ty))
            }
            TokenKind::KwShortreal => {
                self.advance();
                let ty = AstType::ShortReal { span };
                Ok(self.alloc_type(ty))
            }
            TokenKind::KwString => {
                self.advance();
                let ty = AstType::String { span };
                Ok(self.alloc_type(ty))
            }
            TokenKind::KwVoid => {
                self.advance();
                let ty = AstType::Void { span };
                Ok(self.alloc_type(ty))
            }
            TokenKind::KwChandle => {
                self.advance();
                let ty = AstType::Chandle { span };
                Ok(self.alloc_type(ty))
            }
            TokenKind::KwEvent => {
                self.advance();
                let ty = AstType::Event { span };
                Ok(self.alloc_type(ty))
            }
            TokenKind::KwMailbox => {
                self.advance();
                let ty = AstType::Mailbox { span };
                Ok(self.alloc_type(ty))
            }
            TokenKind::KwSemaphore => {
                self.advance();
                let ty = AstType::Semaphore { span };
                Ok(self.alloc_type(ty))
            }
            TokenKind::KwGenvar => {
                let span = self.current_span();
                self.advance(); // 吃掉 genvar
                Ok(self.alloc_type(AstType::Genvar { span }))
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
                let ty = AstType::Struct { fields: fields_slice, packed, span };
                Ok(self.alloc_type(ty))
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
                let ty = AstType::Union {
                    fields: fields_slice,
                    packed,
                    tagged,
                    span,
                };
                Ok(self.alloc_type(ty))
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
                let ty = AstType::Enum {
                    base_ty,
                    values: values_slice,
                    packed,
                    span,
                };
                Ok(self.alloc_type(ty))
            }
            TokenKind::KwVirtual => {
                self.advance(); // consume 'virtual'
                // 后面跟的是 interface 名（或 class 名，但 virtual class 是声明修饰，这里是类型）
                let name = self.parse_identifier()?;
                Ok(self.alloc_type(AstType::VirtualInterface { name, span }))
            }
            _ => {
                let name = self.parse_identifier()?;
                let ty = AstType::Named { name, span };
                Ok(self.alloc_type(ty))
            }
        }
    }

    // ========================================================================
    // 标识符解析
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
    // 表达式解析 (Pratt Parser)
    // ========================================================================

    fn parse_expression(&mut self) -> Result<&'a AstExpr<'a>, ParserError> {
        self.parse_expr_with_precedence(Precedence::Assignment)
    }

    fn parse_expr_with_precedence(
        &mut self,
        min_prec: Precedence,
    ) -> Result<&'a AstExpr<'a>, ParserError> {
        let mut left = self.parse_primary_expr()?;

        while let Some(op) = self.peek_operator() {
            let prec = self.get_precedence(&op);
            if prec.value() < min_prec.value() {
                break;
            }

            self.advance();

            let right = self.parse_expr_with_precedence(prec.next())?;

            left = self.alloc_expr(AstExpr::BinaryOp {
                op,
                left,
                right,
                span: self.current_span(),
            });
        }

        while self.eat(TokenKind::LBrack) {
            let msb = self.parse_expression()?;
            if self.eat(TokenKind::Colon) {
                // 范围选取: a[3:0] → PartSelect
                let lsb = self.parse_expression()?;
                self.expect(TokenKind::RBrack)?;
                left = self.alloc_expr(AstExpr::PartSelect {
                    array: left,
                    msb,
                    lsb,
                    span: self.current_span(),
                });
            } else {
                // 单比特选取: a[3] → Index
                self.expect(TokenKind::RBrack)?;
                left = self.alloc_expr(AstExpr::Index {
                    array: left,
                    index: msb,
                    span: self.current_span(),
                });
            }
        }

        Ok(left)
    }

    fn parse_primary_expr(&mut self) -> Result<&'a AstExpr<'a>, ParserError> {
        let span = self.current_span();

        match self.current_kind() {
            TokenKind::IntegerLiteral(iv) => {
                let expr = AstExpr::LiteralInt {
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
                let expr = AstExpr::LiteralReal { value: v, span };
                Ok(self.alloc_expr(expr))
            }
            TokenKind::StringLiteral(v) => {
                self.advance();
                let expr = AstExpr::LiteralString { value: v, span };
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
                    let func = self
                        .alloc_expr(AstExpr::Identifier { name: sym, span });
                    let args_slice = self.arena.alloc_slice(&args);
                    let expr = AstExpr::Call { func, args: args_slice, span };
                    Ok(self.alloc_expr(expr))
                } else {
                    let expr = AstExpr::Identifier { name: sym, span };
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
                let expr =
                    AstExpr::SystemCall { name: sym, args: args_slice, span };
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
                    // 复制拼接: {count {expr}}
                    let expr = self.parse_expression()?;
                    self.expect(TokenKind::RBrace)?; // 内层 }
                    self.expect(TokenKind::RBrace)?; // 外层 }
                    let replicate =
                        AstExpr::Replicate { count: first, expr, span };
                    Ok(self.alloc_expr(replicate))
                } else {
                    // 普通拼接: {a, b, c}
                    let mut elems = vec![first];
                    while !self.is(TokenKind::RBrace) && !self.eof {
                        if !self.eat(TokenKind::Comma) {
                            break;
                        }
                        elems.push(self.parse_expression()?);
                    }
                    self.expect(TokenKind::RBrace)?;
                    let elems_slice = self.arena.alloc_slice(&elems);
                    let expr =
                        AstExpr::Concatenate { elems: elems_slice, span };
                    Ok(self.alloc_expr(expr))
                }
            }
            TokenKind::Quote => {
                self.advance();
                let ty = self.parse_type()?;
                let expr = self.parse_expression()?;
                let expr = AstExpr::Cast { ty, expr, span };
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
    // 错误处理
    // ========================================================================

    pub fn errors(&self) -> &ParserErrorCollector {
        &self.errors
    }

    pub fn take_errors(&mut self) -> ParserErrorCollector {
        std::mem::take(&mut self.errors)
    }

    // ========================================================================
    // 辅助函数
    // ========================================================================
    pub fn is_type_keyword(&self) -> bool {
        self.current.is_type_keyword()
    }
}

// ========================================================================
// 实现 Grammar trait
// ========================================================================

impl<'a> Grammar for Parser<'a> {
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
