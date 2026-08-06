//! 诊断发射器
//!
//! 统一收集和输出 Lex、Parser、Sema 阶段的错误

use crate::base::{FileMgr, StringPool};
use crate::diagnostics::lex_diagnostic;
use crate::diagnostics::parser_diagnostic;
use crate::diagnostics::sema_diagnostic;
use crate::lex::LexError;
use crate::parser::ParserError;
use crate::sema::SemaError;

/// 诊断发射器
///
/// 收集所有阶段的错误，统一输出
pub struct DiagnosticEmitter<'a> {
    file_mgr: &'a FileMgr,
    string_pool: &'a StringPool<'a>,
    has_errors: bool,
    error_count: usize,
    warning_count: usize,
}

impl<'a> DiagnosticEmitter<'a> {
    pub fn new(file_mgr: &'a FileMgr, string_pool: &'a StringPool<'a>) -> Self {
        DiagnosticEmitter {
            file_mgr,
            string_pool,
            has_errors: false,
            error_count: 0,
            warning_count: 0,
        }
    }

    // ========================================================================
    // 错误发射
    // ========================================================================

    pub fn emit_lex_error(&mut self, error: &LexError) {
        self.has_errors = true;
        self.error_count += 1;
        let diag = error.to_diagnostic(self.string_pool);
        diag.emit(self.file_mgr);
    }

    pub fn emit_lex_errors(&mut self, errors: &[LexError]) {
        for error in errors {
            self.emit_lex_error(error);
        }
    }

    pub fn emit_lex_errors_collector(
        &mut self,
        collector: &crate::lex::LexErrorCollector,
    ) {
        for error in collector.iter() {
            self.emit_lex_error(error);
        }
    }

    pub fn emit_parser_error(&mut self, error: &ParserError) {
        self.has_errors = true;
        self.error_count += 1;
        let diag = error.to_diagnostic(self.string_pool);
        diag.emit(self.file_mgr);
    }

    pub fn emit_parser_errors(&mut self, errors: &[ParserError]) {
        for error in errors {
            self.emit_parser_error(error);
        }
    }

    pub fn emit_parser_errors_collector(
        &mut self,
        collector: &crate::parser::error::ParserErrorCollector,
    ) {
        for error in collector.iter() {
            self.emit_parser_error(error);
        }
    }

    pub fn emit_sema_error(&mut self, error: &SemaError) {
        self.has_errors = true;
        self.error_count += 1;
        let diag = error.to_diagnostic();
        diag.emit(self.file_mgr);
    }

    pub fn emit_sema_errors(&mut self, errors: &[SemaError]) {
        for error in errors {
            self.emit_sema_error(error);
        }
    }

    pub fn emit_sema_errors_collector(
        &mut self,
        collector: &crate::sema::SemaErrorCollector,
    ) {
        for error in collector.iter() {
            self.emit_sema_error(error);
        }
    }

    // ========================================================================
    // 状态查询
    // ========================================================================

    /// 是否有错误
    pub fn has_errors(&self) -> bool {
        self.has_errors
    }

    /// 错误数量
    pub fn error_count(&self) -> usize {
        self.error_count
    }

    /// 警告数量
    pub fn warning_count(&self) -> usize {
        self.warning_count
    }

    /// 重置状态
    pub fn reset(&mut self) {
        self.has_errors = false;
        self.error_count = 0;
        self.warning_count = 0;
    }

    /// 输出统计摘要
    pub fn emit_summary(&self) {
        if self.error_count > 0 {
            eprintln!(
                "{}",
                crate::base::StyledString::styled(
                    format!(
                        "Compilation failed: {} errors, {} warnings",
                        self.error_count, self.warning_count
                    ),
                    crate::base::Style::error()
                )
            );
        } else if self.warning_count > 0 {
            eprintln!(
                "{}",
                crate::base::StyledString::styled(
                    format!(
                        "Compilation successful with {} warnings",
                        self.warning_count
                    ),
                    crate::base::Style::warning()
                )
            );
        } else {
            eprintln!("Compilation successful");
        }
    }
}
