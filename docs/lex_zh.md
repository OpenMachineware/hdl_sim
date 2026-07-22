# lex 模块设计文档

## 概述

`lex` 模块是 HDLSim 前端的**词法分析 + 预处理统一入口**，负责将 SystemVerilog 源文件（UTF‑8）转换为干净的 `Token` 流，供后续 Parser 使用。

它不是一个“纯 Lexer”，而是一个**经过 Preprocessor 清洗后的 Token 生产者**，内部隐式完成了：

- 字符流管理（`CharStream` / `FileRepo` / include 文件栈）
- SystemVerilog 预处理（`define` / `ifdef` / `include` / 宏展开）
- 条件编译分支控制（`ifdef_stack` / `active`）
- UTF‑8 安全切片与 `Span` 计算
- 宏递归防护与重定义检查

Parser 看到的世界是：
> **干净的 Token(kind, span)，没有 `` `define ``、没有 `` `ifdef ``、没有 include。**

---

## 高层结构

```
Source File(s)
│
▼
CharStream  ──→ FileRepo (多文件管理, UTF‑8)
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
Parser (只消费 Token)
```

---

## 核心设计要点

### 1. Span 与文件管理
- `Span` 绑定 `FileId`，支持 include 嵌套
- `CharStream` 不拥有数据，只借入 `FileRepo`
- 文件切换由 `push_include_file` / `pop_include_file` 管理

### 2. 预处理与 Lex 耦合但分界清晰
- **Preprocessor**：处理所有 `` ` `` 开头的指令、宏展开、条件编译
- **LexToken**：在 `current_text` 上做字符级 Tokenize（Keyword / Ident / Literal / Operator 等）
- 两者通过 `load_next_text()` 衔接：
  - Preprocessor 产出文本片段
  - LexToken 将其转为 Token

### 含 `pending_include` 的特殊流控
- 遇到 `` `include `` 时，`load_next_text` 返回 `None`
- `next_token` 消费 `pending_include`，切换文件后继续
- 对 Parser 来说**透明**，不会打断 Token 流

### 4. 错误模型
- 词法与预处理错误统一为 `LexError { kind, span, context }`
- 宏重定义、未定义宏、include 文件不存在、递归展开等均有独立 `LexErrorKind`
- Parser 之后看到的多半是 ICE，但 Lex 阶段必须精确报 Span

---

## 统一对外接口（使用方式）

### 主要类型（概念）

```rust
pub struct LexToken<'a> {
    stream: CharStream<'a>,
    preprocessor: Preprocessor<'a>,
    lexer: Lexer<'a>,           // 纯字符→Token 的逻辑
    symbols: &'a mut SymbolPool<'a>,

    current_text: String,       // 当前待 tokenize 的文本
    current_pos: usize,         // 在 current_text 中的位置
    current_text_span: Span,    // current_text 对应的 Span
    scan_buffer: Vec<char>,     // 扫描缓冲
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
    // ... 其他 SystemVerilog Token
}

pub struct Span {
    pub file: FileId,
    pub start: usize,
    pub end: usize,
}
```

---

## 使用 Lex 模块的标准流程

### 1. 准备基础设施

```rust
use hdl_sim::lex::{LexToken, SymbolPool};
use hdl_sim::source::{FileRepo, FileId};

let mut repo = FileRepo::new();
let main_file: FileId = repo.add_file(
    PathBuf::from("top.sv"),
    "\n`define ENABLE_B 1\n`include \"sub.sv\"\nmodule top; endmodule\n".into(),
);
repo.add_file(
    PathBuf::from("sub.sv"),
    "\n`ifdef ENABLE_B\n`define B 1\n`endif\n".into(),
);

let mut symbols = SymbolPool::new();
```

### 2. 创建 LexToken 并驱动

> **目前 LexToken 的构造依赖内部字段组装（尚未提供单一 public constructor），**
> 下面是对外“概念接口”，对应你现有 `next_token` 的实际调用方式。

```rust
// 伪代码，表达使用语义，不直接编译（你现有代码通过测试组装）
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

// 逐个取 Token（这是你现有 next_token 的语义）
while let Some(result) = lexer.next_token() {
    match result {
        Ok(token) => {
            // token: Token
            // 可直接交给 Parser
            if token.kind == TokenKind::Eof {
                break;
            }
        }
        Err(err) => {
            // err: LexError { kind, span, context }
            eprintln!("lex error: {:?}", err);
            break;
        }
    }
}
```

### 3. 集成测试里的典型用法（你现在已经在用的）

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

## 关键方法语义

### `next_token(&mut self) -> Option<Result<Token, LexError>>`

- **职责**：对外唯一 Token 生产接口
- **行为**：
    1. 先消费 `current_text` 中已 tokenize 的内容
    2. 消费完后清空，调用 `load_next_text()` 从 Preprocessor 获取下一段文本
    3. 若遇到 `pending_include`，切换文件并继续
    4. 调用内部 `lexer.tokenize_single_token_from_str` 产出 Token
    5. 返回 `Some(Ok(Token))` / `Some(Err(LexError))` / `None`（内部流控，对外最终到 Eof）
- **Parser 只调用这一个方法**

### `load_next_text(&mut self)`

- 内部方法，不对外
- 驱动 `Preprocessor::pp_next`
- 处理 `Text` / `Include` / `MacroCall` / `Eof`
- 填充 `current_text` 与 `current_text_span`

### `push_include_file(&mut self, new_file_id: FileId)`

- 保存当前文件状态到 `file_stack`
- 切换 `CharStream` 到新文件
- 重置 `current_text`，保证 include 边界干净

---

## 设计约束

- **Zero‑copy 尽量**：`Span` 用字节偏移，不复制源文本
- **UTF‑8 安全**：`CharStream` 用 `char` 迭代，避免截断
- **文件栈 LIFO**：include 结束后正确回到父文件、父位置
- **条件编译状态机正确**：`ifdef/else/endif` 不泄露 `active` 状态
- **宏展开不产 directive**：`MacroExpandsToInclude` 明确拒绝

---

## 后续预期

- Parser 只依赖 `next_token()` 与 `Token { kind, span }`
- Span 在 Parser 中仅作 AST 节点标签与诊断定位
- Lex / PP 内部的复杂状态（expansion / ifdef_stack / pending_include）**不对 Parser 暴露**

---

> **一句话总结**  
> `lex` 模块 = CharStream + Preprocessor + LexToken 的封装，  
> 对外只有一个有意义的概念接口：`next_token()`，  
> 里面把 SystemVerilog 最恶心的字符、宏、条件编译、include 全部吃完，
> 吐出来给 Parser 的是**干净、带 Span、可复用的 Token 流**。
