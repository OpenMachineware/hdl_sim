# lex Module Design

## Overview

The `lex` module is the **unified lexing + preprocessing entry point**
for the HDLSim frontend. It is responsible for converting
SystemVerilog source files (UTF-8) into a clean `Token` stream for
the downstream Parser.

It is not a "pure lexer" but rather a **token producer cleaned by
the preprocessor**, internally handling:

- Character stream management (`CharStream` / `FileRepo` / include
  file stack)
- SystemVerilog preprocessing (`define` / `ifdef` / `include` / macro
  expansion)
- Conditional compilation branch control (`ifdef_stack` / `active`)
- UTF-8 safe slicing and `Span` computation
- Macro recursion protection and redefinition checking

What the Parser sees:

> **Clean `Token(kind, span)`, without `` `define ``, without
> `` `ifdef ``, without include.**

---

## High-Level Structure

```
Source File(s)
│
▼
CharStream  ──→ FileRepo (multi-file management, UTF‑8)
│
▼
Preprocessor  ──→ ifdef_stack / macros / expansion
│
▼
LexToken  ──→ current_text / scan_buffer / pending_include
│
▼
next_token() ──→ Option<Result<Token, LexError>>
│
▼
Parser (consumes only Token)
```

---

## Core Design Points

### 1. Span and File Management

- `Span` is bound to `FileId`, supports include nesting
- `CharStream` does not own data, only borrows `FileRepo`
- File switching is managed by `push_include_file` / `pop_include_file`

### 2. Preprocessing and Lexing Are Coupled but Cleanly Separated

- **Preprocessor**: handles all `` ` ``-prefixed directives, macro
  expansion, conditional compilation
- **LexToken**: performs character-level tokenisation on
  `current_text` (Keyword / Ident / Literal / Operator, etc.)
- The two are bridged by `load_next_text()`:
  - Preprocessor produces text fragments
  - LexToken converts them into tokens

### 3. Special Flow Control with `pending_include`

- When `` `include `` is encountered, `load_next_text` returns `None`
- `next_token` consumes `pending_include`, switches files, and
  continues
- **Transparent** to the Parser — the token stream is not interrupted

### 4. Error Model

- Lexing and preprocessing errors are unified as
  `LexError { kind, span, context }`
- Macro redefinition, undefined macros, missing include files,
  recursive expansion all have distinct `LexErrorKind`
- What the Parser sees afterward is mostly ICEs, but the Lex phase
  must report precise Spans

---

## Unified Public Interface (Usage)

### Key Types (Conceptual)

```rust
pub struct LexToken<'a> {
    stream: CharStream<'a>,
    preprocessor: Preprocessor<'a>,
    lexer: Lexer<'a>,           // pure char→Token logic
    symbols: &'a mut SymbolPool<'a>,

    current_text: String,       // text pending tokenisation
    current_pos: usize,         // position within current_text
    current_text_span: Span,    // Span for current_text
    scan_buffer: Vec<char>,     // scan buffer
    pending_include: Option<(PathBuf, Span)>,
    file_stack: Vec<FileStackEntry>,
}

pub struct CharStream<'a> {
    repo: &'a FileRepo,
    current_file: FileId,
    pos: usize,
    line: usize,
    col: usize,
    expansion_map: Vec<ExpansionEntry>,
}

pub struct Preprocessor<'a> {
    macros: FxHashMap<SymbolId, MacroDef>,
    ifdef_stack: Vec<IfdefStackEntry>,
    active: bool,
    expansion: MacroExpansionState,
    _marker: PhantomData<&'a ()>,
}

pub enum Token {
    KwModule,
    Identifier(SymbolId),
    IntegerLiteral(IntegerValue),
    Semicolon,
    Eof,
    // ... other SystemVerilog tokens
}

pub struct Span {
    pub file: FileId,
    pub start: usize,
    pub end: usize,
}
```

---

## Standard Lex Workflow

### 1. Prepare Infrastructure

```rust
use hdl_sim::lex::{LexToken, SymbolPool};
use hdl_sim::source::{FileRepo, FileId};

let mut repo = FileRepo::new();
let main_file: FileId = repo.add_file(
    PathBuf::from("top.sv"),
    "\n`define ENABLE_B 1\n`include \"sub.sv\"\n"
    "module top; endmodule\n".into(),
);
repo.add_file(
    PathBuf::from("sub.sv"),
    "\n`ifdef ENABLE_B\n`define B 1\n`endif\n".into(),
);

let mut symbols = SymbolPool::new();
```

### 2. Create LexToken and Drive It

> **Currently LexToken construction relies on internal field
> assembly (no single public constructor yet).** The following is
> the "conceptual interface" matching your existing `next_token`
> calling pattern.

```rust
// Pseudocode — expresses the usage semantics
let mut lexer = LexToken {
    stream: CharStream::new(&repo, main_file),
    preprocessor: Preprocessor::new(),
    lexer: Lexer::new(),
    symbols: &mut symbols,
    current_text: String::new(),
    current_pos: 0,
    current_text_span: Span::new(main_file, 0, 0),
    scan_buffer: Vec::new(),
    pending_include: None,
    file_stack: Vec::new(),
};

// Fetch tokens one by one (semantics of your next_token)
while let Some(result) = lexer.next_token() {
    match result {
        Ok(token) => {
            if token.kind == TokenKind::Eof {
                break;
            }
        }
        Err(err) => {
            eprintln!("lex error: {:?}", err);
            break;
        }
    }
}
```

### 3. Typical Integration Test Usage (what you already use)

```rust
fn collect_tokens(lexer: &mut LexToken) -> (Vec<Token>, Vec<LexError>) {
    let mut tokens = Vec::new();
    let mut errors = Vec::new();

    while let Some(result) = lexer.next_token() {
        match result {
            Ok(t) => {
                if t.kind == TokenKind::Eof {
                    tokens.push(t);
                    break;
                }
                tokens.push(t);
            }
            Err(e) => errors.push(e),
        }
    }
    (tokens, errors)
}
```

---

## Key Method Semantics

### `next_token(&mut self) -> Option<Result<Token, LexError>>`

- **Role**: the sole public token production interface
- **Behaviour**:
    1. First consumes already-tokenised content in `current_text`
    2. When exhausted, clears it and calls `load_next_text()` to get
       the next text segment from the Preprocessor
    3. If `pending_include` is set, switches files and continues
    4. Calls internal `lexer.tokenize_single_token_from_str` to produce
       a Token
    5. Returns `Some(Ok(Token))` / `Some(Err(LexError))` / `None`
- **The Parser only calls this one method**

### `load_next_text(&mut self)`

- Internal method, not exposed
- Drives `Preprocessor::pp_next`
- Handles `Text` / `Include` / `MacroCall` / `Eof`
- Fills `current_text` and `current_text_span`

### `push_include_file(&mut self, new_file_id: FileId)`

- Saves current file state to `file_stack`
- Switches `CharStream` to the new file
- Resets `current_text`, ensuring a clean include boundary

---

## Design Constraints

- **Zero-copy where possible**: `Span` uses byte offsets, no source
  text copying
- **UTF-8 safe**: `CharStream` uses `char` iteration, avoids
  truncation
- **File stack LIFO**: after include, correctly returns to parent
  file and position
- **Correct conditional compilation state machine**:
  `ifdef/else/endif` does not leak `active` state
- **Macro expansion does not produce directives**:
  `MacroExpandsToInclude` is explicitly rejected

---

## Future Expectations

- Parser depends only on `next_token()` and `Token { kind, span }`
- Span is used in the Parser only for AST node labeling and
  diagnostic positioning
- The complex internal state of Lex/PP (expansion / ifdef_stack /
  pending_include) is **not exposed to the Parser**

---

> **One-sentence summary**
> The `lex` module = CharStream + Preprocessor + LexToken encapsulation.
> It exposes only one meaningful conceptual interface: `next_token()`.
> Internally, it swallows all of SystemVerilog's most painful
> characters, macros, conditional compilation, and includes, and
> spits out a **clean, span-tagged, reusable Token stream** for the
> Parser.
