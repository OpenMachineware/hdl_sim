// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

extern crate hdlsim;

use hdlsim::ast::node::AstNode;
use hdlsim::base::{DroplessArena, SourceDb, StringPool, SymbolPool};
use hdlsim::lex::LexToken;
use hdlsim::parser::error::{ParserError, ParserErrorCollector};
use std::collections::HashMap;
use std::path::PathBuf;

pub fn with_parser<F>(source: &str, extra_files: &[(&str, &str)], mut f: F)
where
    F: FnMut(
        Vec<AstNode>,
        ParserErrorCollector,
        &HashMap<PathBuf, hdlsim::base::FileId>,
    ),
{
    let arena = DroplessArena::new();
    let mut strings = StringPool::new();
    let mut db = SourceDb::new();
    let mut path_to_id: HashMap<PathBuf, hdlsim::base::FileId> = HashMap::new();
    for (path, content) in extra_files {
        let id = db.add_memory_file(PathBuf::from(path), content.to_string());
        path_to_id.insert(PathBuf::from(path), id);
    }
    let file_id =
        db.add_memory_file(PathBuf::from("test.sv"), source.to_string());

    let mut symbols = SymbolPool::new(&mut strings);
    let lt = LexToken::new(&db, file_id, &mut symbols);

    let mut parser = hdlsim::parser::Parser::new(lt, &arena);
    let units = parser.parse();
    let errors = parser.take_errors();

    f(units, errors, &path_to_id);
}

pub fn with_parser_simple<F>(source: &str, mut f: F)
where
    F: FnMut(Vec<AstNode>, ParserErrorCollector),
{
    with_parser(source, &[], |units, errors, _paths| {
        f(units, errors);
    });
}

pub fn assert_no_errors(errors: &ParserErrorCollector) {
    let errs: Vec<&ParserError> = errors.iter().collect();
    assert!(errs.is_empty(), "Parser errors: {:?}", errs);
}

pub fn assert_node_count(units: &[AstNode], n: usize) {
    assert_eq!(
        units.len(),
        n,
        "Expected {} AstNode(s), got {}: {:?}",
        n,
        units.len(),
        units
    );
}

pub fn assert_module_name(units: &[AstNode], expected: &str) {
    use hdlsim::ast::decl::AstDecl;
    use hdlsim::ast::node::AstNodeKind;
    let node = units.first().expect("No AstNode produced");
    match &node.kind {
        AstNodeKind::Decl(decl) => match decl {
            AstDecl::Module { name, .. } => {
                let s = format!("{:?}", name);
                assert!(
                    s.contains(expected),
                    "Expected module name '{}', got {:?}",
                    expected,
                    name
                );
            }
            other => panic!("Expected Module, got {:?}", other),
        },
        other => panic!("Expected Decl, got {:?}", other),
    }
}
