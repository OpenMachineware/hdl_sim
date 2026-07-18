use hdlsim::base::{DroplessArena, FileMgr, StringPool, SymbolPool};
use hdlsim::lex::LexToken;

#[test]
fn it_links_lib() {
    let arena = DroplessArena::new();
    let mut strings = StringPool::new(&arena);
    let mut symbols = SymbolPool::new(&mut strings);
    let mut fm = FileMgr::new();
    let file_id = fm.add_memory_file(
        std::path::PathBuf::from("test.sv"),
        "module top; endmodule".to_string(),
    );

    let _lt = LexToken::new(&mut fm, file_id, &mut symbols, vec![]);
}
