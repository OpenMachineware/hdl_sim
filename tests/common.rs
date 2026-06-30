// tests/common.rs
//! 集成测试共享辅助函数

use hdlsim::base::{SourceMap, Diagnostics};
use hdlsim::lex::{VerilogLexer, LexerConfig, Token, TokenKind};
use hdlsim::lex::file_manager::FileManager;
use hdlsim::lex::Preprocessor;

/// 测试辅助：对源码进行词法分析，返回所有 Token
pub fn tokenize(source: &str) -> Vec<Token> {
    let mut source_map = SourceMap::new();
    let mut diagnostics = Diagnostics::new();
    let mut file_manager = FileManager::new();

    // 添加 include 路径
    file_manager.add_include_path("tests/fixtures");

    let file_id = source_map.add_file("test.sv".to_string(), source.to_string());

    let mut preprocessor = Preprocessor::new(
        &mut source_map,
        &mut file_manager,
    );

    let processed_source = preprocessor.process(file_id, source, &mut diagnostics).unwrap();
    eprintln!("[DEBUG] processed_source:\n{}", processed_source);

    let mut lexer = VerilogLexer::new(
        file_id,
        processed_source,
        &mut diagnostics,
        LexerConfig {
            system_verilog: true,
            preprocess: false,
            ..Default::default()
        },
        Some(&mut preprocessor),
    );

    let mut tokens = Vec::new();
    loop {
        let token = lexer.next_token();
        if token.is_eof() {
            break;
        }
        tokens.push(token);
    }
    tokens
}

/// 测试辅助：只返回 Token 的类型（忽略 span 和 text）
pub fn token_kinds(source: &str) -> Vec<TokenKind> {
    tokenize(source).into_iter().map(|t| t.kind).collect()
}
