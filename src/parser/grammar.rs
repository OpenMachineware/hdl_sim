//! 语法辅助方法
//!
//! 提供 eat, expect, peek, checkpoint 等基础操作

use crate::base::Span;
use crate::lex::token::{Token, TokenKind};
use crate::parser::error::{ParserError, ParserErrorKind};

/// 语法辅助 trait
pub trait Grammar {
    /// 当前位置的 Token（借用）
    fn current(&self) -> &Token;

    /// 当前位置的 Token 类型
    fn current_kind(&self) -> TokenKind;

    /// 查看下一个 Token（不消费）
    fn peek(&self) -> Option<&Token>;

    /// 查看下一个 Token 类型
    fn peek_kind(&self) -> Option<TokenKind>;

    /// 2级前瞻：查看 next+1 位置的 Token 类型
    fn peek_kind_2(&mut self) -> Option<TokenKind>;

    /// 检查当前位置是否为指定 Token 类型
    fn is(&self, kind: TokenKind) -> bool;

    /// 检查下一个 Token 是否为指定类型
    fn is_next(&self, kind: TokenKind) -> bool;

    /// 消费当前 Token
    fn bump(&mut self) -> Token;

    /// 消费当前 Token 并返回其 Span
    fn bump_span(&mut self) -> Span;

    /// 检查当前 Token 是否为指定类型，如果是则消费
    fn eat(&mut self, kind: TokenKind) -> bool;

    /// 期望当前 Token 为指定类型，否则报错
    fn expect(&mut self, kind: TokenKind) -> Result<Token, ParserError>;

    /// 期望当前 Token 为指定类型之一，否则报错
    fn expect_one_of(
        &mut self,
        kinds: &[TokenKind],
    ) -> Result<Token, ParserError>;

    /// 检查当前 Token 是否为指定类型，如果是则消费并返回 Span
    fn eat_span(&mut self, kind: TokenKind) -> Option<Span>;

    /// 获取当前 Span
    fn current_span(&self) -> Span;

    /// 创建错误
    fn error(&self, kind: ParserErrorKind) -> ParserError;

    /// 创建错误并期望某些 Token
    fn error_expected(&self, expected: Vec<TokenKind>) -> ParserError;
}
