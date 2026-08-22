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

//! SystemVerilog Token definitions (complete standard)

use crate::base::{Span, StringId, SymbolId};

// ============================================================================
// TokenKind — all token types
// ============================================================================

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    // ========================================================================
    // Identifiers and literals
    // ========================================================================
    /// Ordinary identifier (e.g., `my_signal`)
    Identifier(SymbolId),
    /// Escaped identifier (e.g., `\my signal `)
    EscapedIdentifier(SymbolId),
    /// System task/function name (e.g., `$display`, `$time`)
    SystemName(SymbolId),

    /// Integer literal (e.g., `42`, `'h1A`, `8'b1010_1010`)
    IntegerLiteral(IntegerValue),
    /// Real literal (e.g., `3.14`, `1.2e-5`)
    RealLiteral(f64),
    /// String literal (e.g., `"hello"`)
    StringLiteral(StringId),
    /// Unclosed string (error)
    UnclosedString(StringId),
    /// Time literal (e.g., `10ns`, `1.2us`)
    TimeLiteral(TimeValue),

    /// Whitespace (usually skipped)
    Whitespace,
    /// Comment
    Comment(StringId),

    // ========================================================================
    // Keywords (all 100+)
    // ========================================================================

    // ----- Module/design keywords -----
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

    // ----- Data type keywords -----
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

    // ----- Structured keywords -----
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

    // ----- Procedural block keywords -----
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

    // ----- OOP keywords -----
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

    // ----- Module/port keywords -----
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

    // ----- Function/task keywords -----
    KwFunction,
    KwEndfunction,
    KwTask,
    KwEndtask,
    KwAutomatic,
    KwPure,
    KwExtern,

    // ----- Assertion keywords -----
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

    // ----- Coverage keywords -----
    KwCovergroup,
    KwEndgroup,
    KwCoverpoint,
    KwBins,
    KwIllegalBins,
    KwIgnoreBins,
    KwCross,
    KwWith,
    KwSample,

    // ----- Other keywords -----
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

    // ----- External/DPI keywords -----
    KwDpi,
    KwC,
    KwCpp,
    KwSystemC,
    KwVpi,
    KwTf,
    KwContext,

    // ========================================================================
    // Operators (all)
    // ========================================================================

    // ----- Assignment operators -----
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

    // ----- Relational operators -----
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
    OpWildcardCaseEq,  // ==?=   (SV-specific)
    OpWildcardCaseNeq, // !=?=   (SV-specific)

    // ----- Logical operators -----
    OpLogicalAnd, // &&
    OpLogicalOr,  // ||
    OpLogicalNot, // !
    OpImpl,       // ->    (implication)
    OpEquiv,      // <->   (equivalence)

    // ----- Bitwise operators -----
    OpBitAnd,  // &
    OpBitOr,   // |
    OpBitXor,  // ^
    OpBitXnor, // ^~ or ~^
    OpBitNot,  // ~
    OpBitNand, // ~&
    OpBitNor,  // ~|

    // ----- Shift operators -----
    OpLshift,      // <<
    OpRshift,      // >>
    OpArithLshift, // <<<
    OpArithRshift, // >>>

    // ----- Arithmetic operators -----
    OpPlus,    // +
    OpMinus,   // -
    OpStar,    // *
    OpSlash,   // /
    OpPercent, // %
    OpPower,   // **

    // ----- Other operators -----
    OpConcatenate, // {}
    OpReplicate,   // { }
    OpCast,        // '
    OpStreamLsh,   // <<  (streaming)
    OpStreamRsh,   // >>  (streaming)
    OpConditional, // ?:
    OpDelay,       // ##

    // ----- Increment operators -----
    OpIncrement,  // ++
    OpDecrement,  // --
    OpPlusPlus,   // ++
    OpMinusMinus, // --

    // ----- Member operators -----
    OpDot,        // .
    OpArrow,      // ->   (for class pointers)
    OpColonColon, // ::   (scope resolution)

    // ========================================================================
    // Separators / punctuation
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
    // Preprocessor directives (special tokens)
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

    // Macro call (e.g., `WIDTH)
    MacroCall(SymbolId),

    // ========================================================================
    // Special tokens
    // ========================================================================
    /// End of file
    Eof,
    /// Error token (unrecognized character)
    Error,
}

// ============================================================================
// Literal value types
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct IntegerValue {
    pub width: Option<u64>, // None means no explicit width
    pub signed: bool,
    pub base: IntegerBase,
    pub digits: String, // raw digit string, underscores removed, ? kept
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IntegerBase {
    Binary,  // 'b
    Octal,   // 'o
    Decimal, // 'd (default)
    Hex,     // 'h
    Unbased, // no prefix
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
// Token — a token with position information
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
// Token helper methods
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
