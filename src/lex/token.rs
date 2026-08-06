//! SystemVerilog Token 定义（完整标准）

use crate::base::{Span, StringId, SymbolId};

// ============================================================================
// TokenKind — 所有 token 类型
// ============================================================================

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // ========================================================================
    // 标识符和字面量
    // ========================================================================
    /// 普通标识符 (e.g., `my_signal`)
    Identifier(SymbolId),
    /// 转义标识符 (e.g., `\my signal `)
    EscapedIdentifier(SymbolId),
    /// 系统任务/函数名 (e.g., `$display`, `$time`)
    SystemName(SymbolId),

    /// 整数字面量 (e.g., `42`, `'h1A`, `8'b1010_1010`)
    IntegerLiteral(IntegerValue),
    /// 实数字面量 (e.g., `3.14`, `1.2e-5`)
    RealLiteral(f64),
    /// 字符串字面量 (e.g., `"hello"`)
    StringLiteral(StringId),
    /// 未闭合字符串 (错误)
    UnclosedString(StringId),
    /// 时间字面量 (e.g., `10ns`, `1.2us`)
    TimeLiteral(TimeValue),

    /// 空白字符 (通常跳过)
    Whitespace,
    /// 注释
    Comment(StringId),

    // ========================================================================
    // 关键字 (全部 100+ 个)
    // ========================================================================

    // ----- 模块/设计关键字 -----
    KwModule,
    KwEndmodule,
    KwMacromodule,
    KwProgram,
    KwEndprogram,
    KwInterface,
    KwEndinterface,
    KwPackage,
    KwEndpackage,
    KwPrimitive,
    KwEndprimitive,
    KwConfig,
    KwEndconfig,
    KwCell,
    KwBind, // bind

    // ----- 数据类型关键字 -----
    KwBit,
    KwLogic,
    KwReg,
    KwWire,
    KwInteger,
    KwTime,
    KwReal,
    KwShortreal,
    KwRealtime,
    KwByte,
    KwShortint,
    KwInt,
    KwLongint,
    KwString,
    KwChandle,
    KwVoid,
    KwEvent,
    KwMailbox,
    KwSemaphore,

    // ----- 结构化关键字 -----
    KwStruct,
    KwUnion,
    KwEnum,
    KwTypedef,
    KwPacked,
    KwUnsigned,
    KwSigned,
    KwVar,
    KwConst,
    KwTagged,
    KwGenvar,

    // ----- 过程块关键字 -----
    KwAlways,
    KwAlwaysComb,
    KwAlwaysLatch,
    KwAlwaysFf,
    KwInitial,
    KwFinal,
    KwGenerate,
    KwEndgenerate,
    KwFork,
    KwJoin,
    KwJoinAny,
    KwJoinNone,
    KwBegin,
    KwEnd,
    KwIf,
    KwElse,
    KwCase,
    KwCasez,
    KwCasex,
    KwEndcase,
    KwFor,
    KwDo,
    KwWhile,
    KwRepeat,
    KwForever,
    KwForeach,
    KwBreak,
    KwContinue,
    KwReturn,
    KwPosedge,
    KwNegedge,
    KwEdge,
    KwDisable,
    KwDisableFork,
    KwWait,
    KwWaitFork,
    KwWaitOrder,
    KwForce,
    KwRelease,
    KwDeassign,
    KwAssign,

    // ----- OOP 关键字 -----
    KwClass,
    KwEndclass,
    KwExtends,
    KwImplements,
    KwVirtual,
    KwSuper,
    KwNew,
    KwThis,
    KwStatic,
    KwLocal,
    KwProtected,
    KwRand,
    KwRandc,
    KwConstraint,
    KwEndconstraint,
    KwSoft,
    KwSolve,
    KwBefore,
    KwInside,
    KwDist,
    KwOr,
    KwUnique,
    KwPriority,
    KwWildcard,
    KwRandomize,
    KwPostRandomize,
    KwPreRandomize,
    KwOn,

    // ----- 模块/端口关键字 -----
    KwInput,
    KwOutput,
    KwInout,
    KwRef,
    KwPort,
    KwModport,
    KwImport,
    KwExport,
    KwParam,
    KwParameter,
    KwLocalparam,

    // ----- 函数/任务关键字 -----
    KwFunction,
    KwEndfunction,
    KwTask,
    KwEndtask,
    KwAutomatic,
    KwPure,
    KwExtern,

    // ----- 断言关键字 -----
    KwAssert,
    KwAssume,
    KwCover,
    KwRestrict,
    KwAssertProperty,
    KwAssumeProperty,
    KwCoverProperty,
    KwExpectProperty,
    KwSequence,
    KwEndsequence,
    KwProperty,
    KwEndproperty,

    // ----- 覆盖率关键字 -----
    KwCovergroup,
    KwEndgroup,
    KwCoverpoint,
    KwBins,
    KwIllegalBins,
    KwIgnoreBins,
    KwCross,
    KwWith,
    KwSample,

    // ----- 其他关键字 -----
    KwSpecify,
    KwEndspecify,
    KwPulldown,
    KwPullup,
    KwDefparam,
    KwAlias,
    KwLets,
    KwLet,
    KwMatches,
    KwFirstMatch,
    KwNettype,
    KwClocktime,
    KwClocking,
    KwEndclocking,
    KwDefault,
    KwEndclocktime,
    KwTimeUnit,
    KwTimePrecision,
    KwShow,
    KwTable,
    KwUdp,
    KwDistribution,
    KwSet,
    KwTypeOption,

    // ----- 外部/DPI 关键字 -----
    KwDpi,
    KwC,
    KwCpp,
    KwSystemC,
    KwVpi,
    KwTf,
    KwContext,

    // ========================================================================
    // 运算符 (全部)
    // ========================================================================

    // ----- 赋值运算符 -----
    OpAssign,            // =
    OpPlusAssign,        // +=
    OpMinusAssign,       // -=
    OpStarAssign,        // *=
    OpSlashAssign,       // /=
    OpPercentAssign,     // %=
    OpAndAssign,         // &=
    OpOrAssign,          // |=
    OpXorAssign,         // ^=
    OpLshiftAssign,      // <<=
    OpRshiftAssign,      // >>=
    OpArithLshiftAssign, // <<<=
    OpArithRshiftAssign, // >>>=

    // ----- 关系运算符 -----
    OpEq,              // ==
    OpNeq,             // !=  !~
    OpWildcardEq,      // ==?
    OpWildcardNeq,     // !=?
    OpLt,              // <
    OpGt,              // >
    OpLe,              // <=
    OpGe,              // >=
    OpCaseEq,          // ===
    OpCaseNeq,         // !==
    OpWildcardCaseEq,  // ==?=   (SV 特有的)
    OpWildcardCaseNeq, // !=?=   (SV 特有的)

    // ----- 逻辑运算符 -----
    OpLogicalAnd, // &&
    OpLogicalOr,  // ||
    OpLogicalNot, // !
    OpImpl,       // ->    (implication)
    OpEquiv,      // <->   (equivalence)

    // ----- 位运算符 -----
    OpBitAnd,  // &
    OpBitOr,   // |
    OpBitXor,  // ^
    OpBitXnor, // ^~ 或 ~^
    OpBitNot,  // ~
    OpBitNand, // ~&
    OpBitNor,  // ~|

    // ----- 移位运算符 -----
    OpLshift,      // <<
    OpRshift,      // >>
    OpArithLshift, // <<<
    OpArithRshift, // >>>

    // ----- 算数运算符 -----
    OpPlus,    // +
    OpMinus,   // -
    OpStar,    // *
    OpSlash,   // /
    OpPercent, // %
    OpPower,   // **

    // ----- 其它运算符 -----
    OpConcatenate, // {}
    OpReplicate,   // { }
    OpCast,        // '
    OpStreamLsh,   // <<  (streaming)
    OpStreamRsh,   // >>  (streaming)
    OpConditional, // ?:
    OpDelay,       // ##

    // ----- 增量运算符 -----
    OpIncrement,  // ++
    OpDecrement,  // --
    OpPlusPlus,   // ++
    OpMinusMinus, // --

    // ----- 成员运算符 -----
    OpDot,        // .
    OpArrow,      // ->   (for class pointers)
    OpColonColon, // ::   (scope resolution)

    // ========================================================================
    // 分隔符 / 标点符号
    // ========================================================================
    Semicolon,   // ;
    Comma,       // ,
    Colon,       // :
    DoubleColon, // ::   (scope resolution)
    LParen,      // (
    RParen,      // )
    LBrack,      // [
    RBrack,      // ]
    LBrace,      // {
    RBrace,      // }
    Dot,         // .
    Hash,        // #
    At,          // @
    Dollar,      // $
    Backquote,   // `   (preprocessor)
    Question,    // ?
    Quote,       // '   (cast)
    DoubleQuote, // "   (string)

    // ========================================================================
    // 预处理指令 (特殊 token)
    // ========================================================================
    PreprocessorDefine,             // `define
    PreprocessorUndef,              // `undef
    PreprocessorIfdef,              // `ifdef
    PreprocessorIfndef,             // `ifndef
    PreprocessorElsif,              // `elsif
    PreprocessorElse,               // `else
    PreprocessorEndif,              // `endif
    PreprocessorInclude,            // `include
    PreprocessorLine,               // `line
    PreprocessorBegin,              // `begin_keywords
    PreprocessorEnd,                // `end_keywords
    PreprocessorReset,              // `resetall
    PreprocessorTimescale,          // `timescale
    PreprocessorDefault,            // `default_nettype
    PreprocessorCelldefine,         // `celldefine
    PreprocessorEndcelldefine,      // `endcelldefine
    PreprocessorUnconnectedDrive,   // `unconnected_drive
    PreprocessorNounconnectedDrive, // `nounconnected_drive
    PreprocessorPragma,             // `pragma

    // 宏调用 (e.g., `WIDTH)
    MacroCall(SymbolId),

    // ========================================================================
    // 特殊 token
    // ========================================================================
    /// 文件结束
    Eof,
    /// 错误 token (无法识别的字符)
    Error,
}

// ============================================================================
// 字面量值类型
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IntegerValue {
    pub width: Option<u64>, // None 表示未指定位宽
    pub signed: bool,
    pub base: IntegerBase,
    pub digits: String, // 原始数字字符串，已去除下划线，? 保留
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IntegerBase {
    Binary,  // 'b
    Octal,   // 'o
    Decimal, // 'd (默认)
    Hex,     // 'h
    Unbased, // 无前缀
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeValue {
    pub value: f64,
    pub unit: TimeUnit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TimeUnit {
    Fs,   // femtosecond
    Ps,   // picosecond
    Ns,   // nanosecond
    Us,   // microsecond
    Ms,   // millisecond
    S,    // second
    Step, // simulation step
}

// ============================================================================
// Token — 带位置信息的 Token
// ============================================================================

#[derive(Debug, Clone)]
pub struct Token {
    pub kind: TokenKind,
    pub span: Span,
    pub leading_trivia: Vec<Trivia>,
    pub trailing_trivia: Vec<Trivia>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trivia {
    Whitespace,
    LineComment(Span),
    BlockComment(Span),
}

// ============================================================================
// Token 辅助方法
// ============================================================================

impl Token {
    pub fn new(kind: TokenKind, span: Span) -> Self {
        #[cfg(debug_assertions)]
        {
            let start = span.start;
            let end = span.end;
            debug_assert!(
                start < end || kind == TokenKind::Eof,
                "Token Span invalid: start({}) >= end({}), kind = {:?}",
                start,
                end,
                kind
            );
        }
        Token {
            kind,
            span,
            leading_trivia: Vec::new(),
            trailing_trivia: Vec::new(),
        }
    }

    pub fn with_leading(mut self, trivia: Vec<Trivia>) -> Self {
        self.leading_trivia = trivia;
        self
    }

    pub fn with_trailing(mut self, trivia: Vec<Trivia>) -> Self {
        self.trailing_trivia = trivia;
        self
    }

    pub fn is_keyword(&self) -> bool {
        use TokenKind::*;
        matches!(
            self.kind,
            KwModule
                | KwEndmodule
                | KwLogic
                | KwBit
                | KwReg
                | KwWire
                | KwIf
                | KwElse
                | KwCase
                | KwFor
                | KwWhile
                | KwAlways
                | KwClass
                | KwEndclass
                | KwInterface
                | KwEndinterface
                | KwProgram
                | KwEndprogram
                | KwPackage
                | KwEndpackage
                | KwFunction
                | KwEndfunction
                | KwTask
                | KwEndtask
                | KwStruct
                | KwUnion
                | KwEnum
                | KwTypedef
                | KwBegin
                | KwEnd
                | KwGenerate
                | KwEndgenerate
                | KwFork
                | KwJoin
                | KwJoinAny
                | KwJoinNone
                | KwAssert
                | KwAssume
                | KwCover
                | KwRestrict
                | KwConstraint
                | KwEndconstraint
                | KwRand
                | KwRandc
                | KwVirtual
                | KwExtends
                | KwImplements
                | KwSuper
                | KwImport
                | KwExport
                | KwDpi
                | KwSpecify
                | KwEndspecify
                | KwTime
                | KwInteger
                | KwReal
                | KwShortreal
                | KwByte
                | KwShortint
                | KwInt
                | KwLongint
                | KwString
                | KwChandle
                | KwVoid
                | KwEvent
                | KwMailbox
                | KwSemaphore
                | KwUnique
                | KwPriority
                | KwWildcard
                | KwPacked
                | KwUnsigned
                | KwSigned
                | KwVar
                | KwConst
                | KwAlwaysComb
                | KwAlwaysLatch
                | KwAlwaysFf
                | KwFinal
                | KwRepeat
                | KwForever
                | KwForeach
                | KwBreak
                | KwContinue
                | KwReturn
                | KwNew
                | KwThis
                | KwStatic
                | KwLocal
                | KwProtected
                | KwSoft
                | KwSolve
                | KwBefore
                | KwInside
                | KwDist
                | KwOr
                | KwRandomize
                | KwPostRandomize
                | KwPreRandomize
                | KwOn
                | KwInput
                | KwOutput
                | KwInout
                | KwRef
                | KwPort
                | KwModport
                | KwAutomatic
                | KwPure
                | KwExtern
                | KwAssertProperty
                | KwAssumeProperty
                | KwCoverProperty
                | KwExpectProperty
                | KwSequence
                | KwEndsequence
                | KwProperty
                | KwEndproperty
                | KwCovergroup
                | KwEndgroup
                | KwCoverpoint
                | KwBins
                | KwCross
                | KwWith
                | KwSample
                | KwClocktime
                | KwClocking
                | KwEndclocking
                | KwDefault
                | KwEndclocktime
                | KwTimeUnit
                | KwTimePrecision
                | KwAlias
                | KwLets
                | KwLet
                | KwMatches
                | KwFirstMatch
                | KwNettype
                | KwShow
                | KwTable
                | KwUdp
                | KwDistribution
                | KwSet
                | KwTypeOption
                | KwC
                | KwCpp
                | KwSystemC
                | KwVpi
                | KwTf
                | KwContext
                | KwCell
                | KwConfig
                | KwEndconfig
                | KwPrimitive
                | KwEndprimitive
                | KwPulldown
                | KwPullup
                | KwDefparam
        )
    }

    pub fn is_type_keyword(&self) -> bool {
        use TokenKind::*;
        matches!(
            self.kind,
            KwBit
                | KwLogic
                | KwReg
                | KwWire
                | KwInt
                | KwByte
                | KwShortint
                | KwLongint
                | KwInteger
                | KwTime
                | KwReal
                | KwShortreal
                | KwString
                | KwVoid
                | KwChandle
                | KwEvent
                | KwMailbox
                | KwSemaphore
                | KwStruct
                | KwUnion
                | KwEnum
                | KwGenvar
        )
    }

    pub fn is_operator(&self) -> bool {
        use TokenKind::*;
        matches!(
            self.kind,
            OpPlus
                | OpMinus
                | OpStar
                | OpSlash
                | OpPercent
                | OpEq
                | OpNeq
                | OpLt
                | OpGt
                | OpLe
                | OpGe
                | OpLogicalAnd
                | OpLogicalOr
                | OpLogicalNot
                | OpBitAnd
                | OpBitOr
                | OpBitXor
                | OpBitNot
                | OpLshift
                | OpRshift
                | OpArithLshift
                | OpArithRshift
                | OpAssign
                | OpPlusAssign
                | OpMinusAssign
                | OpStarAssign
                | OpSlashAssign
                | OpPercentAssign
                | OpAndAssign
                | OpOrAssign
                | OpXorAssign
                | OpIncrement
                | OpDecrement
                | OpDot
                | OpArrow
                | OpColonColon
                | OpWildcardEq
                | OpWildcardNeq
                | OpCaseEq
                | OpCaseNeq
                | OpImpl
                | OpEquiv
                | OpBitNand
                | OpBitNor
                | OpBitXnor
                | OpPower
                | OpConcatenate
                | OpReplicate
                | OpCast
                | OpStreamLsh
                | OpStreamRsh
                | OpConditional
        )
    }
}

impl TimeUnit {
    pub fn from_str(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "fs" => Some(TimeUnit::Fs),
            "ps" => Some(TimeUnit::Ps),
            "ns" => Some(TimeUnit::Ns),
            "us" => Some(TimeUnit::Us),
            "ms" => Some(TimeUnit::Ms),
            "s" => Some(TimeUnit::S),
            "step" => Some(TimeUnit::Step),
            _ => None,
        }
    }
}
