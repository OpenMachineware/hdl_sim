// src/mir/cpp_gen.rs

//! MIR → C++ 代码生成
//!
//! 将 MIR 模块转换为可编译的 C++ 代码，利用 4 态运算函数库。

use crate::mir::MIRModule;
use crate::mir::inst::*;
use std::fmt::Write;

/// C++ 代码生成器
pub struct CPPGenerator {
    output: String,
    indent_level: usize,
}

impl CPPGenerator {
    pub fn new() -> Self {
        CPPGenerator { output: String::new(), indent_level: 0 }
    }

    /// 从 MIR 模块生成完整的 C++ 代码
    pub fn generate(&mut self, module: &MIRModule) -> &str {
        self.output.clear();

        // 头文件
        self.emitln("#include <cstdint>");
        self.emitln("#include <cstring>");
        self.emitln("");

        // 4 态值结构体
        self.emit_four_state_defs();

        // 每个函数
        for func in &module.functions {
            self.emit_function_header(func);
            self.emitln("{");
            self.indent_level += 1;

            // 局部变量声明
            self.emitln(format!("// Value slots ({} total)", func.value_count));
            for i in 0..func.value_count {
                self.emitln(format!("FSV v{};", i));
            }
            self.emitln("");

            // 信号变量声明
            self.emitln("// Signal variables");
            for &sym in &func.signals {
                self.emitln(format!("FSV sig{};", sym.0));
            }
            self.emitln("");

            // 基本块标签 + 指令
            for (bi, block) in func.blocks.iter().enumerate() {
                // 函数入口块不加空标签
                if bi > 0 || func.entry != block.id {
                    self.indent_level -= 1;
                    self.emitln(format!("b{}:", bi));
                    self.indent_level += 1;
                }

                for inst in &block.insts {
                    self.emit_inst(inst);
                }
            }

            self.indent_level -= 1;
            self.emitln("}");
            self.emitln("");
        }

        &self.output
    }

    // ========================================================================
    // 4 态值定义
    // ========================================================================

    fn emit_four_state_defs(&mut self) {
        self.emitln("// ================================================================");
        self.emitln(
            "// 4-state value (0/1/X/Z) — mirrors hdl_sim base::FourStateValue",
        );
        self.emitln("// ================================================================");
        self.emitln("struct FSV {");
        self.emitln("    uint64_t value;   // 0/1 bits");
        self.emitln(
            "    uint64_t xz_mask; // X=1, Z=1 (bit: value=0=Z, value=1=X)",
        );
        self.emitln("");
        self.emitln("    static FSV make(uint64_t v) { return {v, 0}; }");
        self.emitln("    static FSV x() { return {0, ~0ULL}; }");
        self.emitln("    static FSV z() { return {0, ~0ULL}; }");
        self.emitln(
            "    static FSV from_bool(bool b) { return {b ? 1ULL : 0ULL, 0}; }",
        );
        self.emitln("");

        // 算术
        self.emitln("    FSV add(FSV r) const {");
        self.emitln("        if (xz_mask || r.xz_mask) return x();");
        self.emitln("        return {value + r.value, 0};");
        self.emitln("    }");
        self.emitln("    FSV sub(FSV r) const {");
        self.emitln("        if (xz_mask || r.xz_mask) return x();");
        self.emitln("        return {value - r.value, 0};");
        self.emitln("    }");
        self.emitln("    FSV mul(FSV r) const {");
        self.emitln("        if (xz_mask || r.xz_mask) return x();");
        self.emitln("        return {value * r.value, 0};");
        self.emitln("    }");
        self.emitln("    FSV div(FSV r) const;");
        self.emitln("    FSV mod(FSV r) const;");
        self.emitln("");

        // 位运算
        self.emitln("    FSV bit_and(FSV r) const {");
        self.emitln("        return {value & r.value, xz_mask | r.xz_mask};");
        self.emitln("    }");
        self.emitln("    FSV bit_or(FSV r) const {");
        self.emitln("        return {value | r.value, xz_mask | r.xz_mask};");
        self.emitln("    }");
        self.emitln("    FSV bit_xor(FSV r) const {");
        self.emitln("        return {value ^ r.value, xz_mask | r.xz_mask};");
        self.emitln("    }");
        self.emitln("    FSV bit_not() const { return {~value, xz_mask}; }");
        self.emitln("");

        // 移位
        self.emitln("    FSV lshift(FSV r) const {");
        self.emitln("        if (xz_mask || r.xz_mask) return x();");
        self.emitln("        return {value << r.value, 0};");
        self.emitln("    }");
        self.emitln("    FSV rshift(FSV r) const {");
        self.emitln("        if (xz_mask || r.xz_mask) return x();");
        self.emitln("        return {value >> r.value, 0};");
        self.emitln("    }");
        self.emitln("");

        // 比较
        self.emitln("    FSV eq(FSV r) const { return from_bool(value==r.value && xz_mask==0 && r.xz_mask==0); }");
        self.emitln("    FSV neq(FSV r) const { return from_bool(value!=r.value || xz_mask!=0 || r.xz_mask!=0); }");
        self.emitln("    FSV lt(FSV r) const;");
        self.emitln("    FSV gt(FSV r) const;");
        self.emitln("    FSV le(FSV r) const;");
        self.emitln("    FSV ge(FSV r) const;");
        self.emitln("");
        self.emitln("    // Slice");
        self.emitln("    FSV slice(uint64_t hi, uint64_t lo) const {");
        self.emitln("        uint64_t w = hi - lo + 1;");
        self.emitln(
            "        uint64_t mask = (w >= 64) ? ~0ULL : ((1ULL << w) - 1);",
        );
        self.emitln(
            "        return {(value >> lo) & mask, (xz_mask >> lo) & mask};",
        );
        self.emitln("    }");
        self.emitln("};");
        self.emitln("");
    }

    // ========================================================================
    // 函数声明
    // ========================================================================

    fn emit_function_header(&mut self, func: &MIRFunction) {
        let name = format!("func_{}", func.name.0);
        self.emitln(format!(
            "void {}(FSV *restrict sig_table) {}",
            name,
            if func.blocks.is_empty() { "" } else { "" }
        ));
    }

    // ========================================================================
    // 指令输出
    // ========================================================================

    fn emit_inst(&mut self, inst: &MIRInst) {
        match inst {
            MIRInst::Const { dest, value, .. } => {
                self.emitln(format!(
                    "v{} = FSV{{{}, {}}}; // const",
                    dest.0, value.value, value.xz_mask
                ));
            }
            MIRInst::Copy { dest, src } => {
                self.emitln(format!("v{} = v{}; // copy", dest.0, src.0));
            }
            MIRInst::BinaryOp { dest, op, lhs, rhs, .. } => {
                let op_str = match op {
                    MIRBinaryOp::Add => "add",
                    MIRBinaryOp::Sub => "sub",
                    MIRBinaryOp::Mul => "mul",
                    MIRBinaryOp::Div => "div",
                    MIRBinaryOp::Mod => "mod",
                    MIRBinaryOp::BitAnd => "bit_and",
                    MIRBinaryOp::BitOr => "bit_or",
                    MIRBinaryOp::BitXor => "bit_xor",
                    MIRBinaryOp::LShift => "lshift",
                    MIRBinaryOp::RShift => "rshift",
                    MIRBinaryOp::ArithLShift => "lshift",
                    MIRBinaryOp::ArithRShift => "rshift",
                    MIRBinaryOp::Eq => "eq",
                    MIRBinaryOp::Neq => "neq",
                    MIRBinaryOp::Lt => "lt",
                    MIRBinaryOp::Gt => "gt",
                    MIRBinaryOp::Le => "le",
                    MIRBinaryOp::Ge => "ge",
                    MIRBinaryOp::LogicalAnd => "bit_and", // simplified
                    MIRBinaryOp::LogicalOr => "bit_or",   // simplified
                    _ => "add",
                };
                self.emitln(format!(
                    "v{} = v{}.{}(v{}); // binop {:?}",
                    dest.0, lhs.0, op_str, rhs.0, op
                ));
            }
            MIRInst::UnaryOp { dest, op, src, .. } => {
                let op_str = match op {
                    MIRUnaryOp::BitNot => "bit_not",
                    MIRUnaryOp::Neg => "neg",
                    _ => "bit_not",
                };
                self.emitln(format!(
                    "v{} = v{}.{}(); // unary {:?}",
                    dest.0, src.0, op_str, op
                ));
            }
            MIRInst::Conditional {
                dest, cond, true_val, false_val, ..
            } => {
                self.emitln(format!(
                    "v{} = v{}.value ? v{} : v{}; // cond",
                    dest.0, cond.0, true_val.0, false_val.0
                ));
            }
            MIRInst::Slice { dest, src, hi, lo, .. } => {
                self.emitln(format!(
                    "v{} = v{}.slice(v{}.value, v{}.value); // slice",
                    dest.0, src.0, hi.0, lo.0
                ));
            }
            MIRInst::Concatenate { dest, operands, .. } => {
                let mut parts = String::new();
                for (i, op) in operands.iter().enumerate() {
                    if i > 0 {
                        parts.push_str(", ");
                    }
                    write!(parts, "v{}", op.0).unwrap();
                }
                self.emitln(format!(
                    "v{} = concat({{ {} }}); // concat",
                    dest.0, parts
                ));
            }
            MIRInst::Replicate { dest, count, operand, .. } => {
                self.emitln(format!(
                    "v{} = replicate(v{}.value, v{}); // replicate",
                    dest.0, count.0, operand.0
                ));
            }
            MIRInst::Cast { dest, src, .. } => {
                self.emitln(format!("v{} = v{}; // cast", dest.0, src.0));
            }
            MIRInst::Load { dest, symbol, .. } => {
                self.emitln(format!(
                    "v{} = sig_table[{}]; // load sym{}",
                    dest.0, symbol.0, symbol.0
                ));
            }
            MIRInst::Store { dest, symbol } => {
                self.emitln(format!(
                    "sig_table[{}] = v{}; // store sym{}",
                    symbol.0, dest.0, symbol.0
                ));
            }
            MIRInst::Call { dest, name, args, .. } => {
                let arg_str: Vec<_> =
                    args.iter().map(|a| format!("v{}", a.0)).collect();
                self.emitln(format!(
                    "v{} = func_{}({}); // call",
                    dest.0,
                    name.0,
                    arg_str.join(",")
                ));
            }
            MIRInst::SystemCall { dest, name, args, .. } => {
                let arg_str: Vec<_> =
                    args.iter().map(|a| format!("v{}", a.0)).collect();
                self.emitln(format!(
                    "v{} = sys_{}({}); // syscall",
                    dest.0,
                    name.0,
                    arg_str.join(",")
                ));
            }
            MIRInst::Phi { dest, sources, .. } => {
                // C++ 中 Phi 不可直接表达，用注释 + if-else
                self.emitln(format!("// phi v{} = ...", dest.0));
                for &(block, val) in sources {
                    self.emitln(format!("//   from b{}: v{}", block.0, val.0));
                }
            }
            // 控制流
            MIRInst::Jump { target } => {
                self.emitln(format!("goto b{};", target.0));
            }
            MIRInst::Branch { cond, true_block, false_block } => {
                self.emitln(format!(
                    "if (v{}.value) goto b{}; else goto b{};",
                    cond.0, true_block.0, false_block.0
                ));
            }
            MIRInst::Switch { expr, cases, default } => {
                self.emitln(format!("// switch v{}", expr.0));
                for &(val, target) in cases {
                    self.emitln(format!(
                        "if (v{} == v{}) goto b{};",
                        expr.0, val.0, target.0
                    ));
                }
                if let Some(def) = default {
                    self.emitln(format!("goto b{};", def.0));
                }
            }
            MIRInst::Return => {
                self.emitln("return;");
            }
            MIRInst::Block => {
                self.emitln("while(1) { // block");
                self.emitln("}");
            }
            MIRInst::Fork { .. } | MIRInst::Join { .. } => {
                self.emitln("// Fork/Join not supported in C++ backend");
            }
            MIRInst::EventControl { event, target } => {
                self.emitln(format!(
                    "// wait event v{}; goto b{};",
                    event.0, target.0
                ));
            }
            MIRInst::Delay { delay, target } => {
                self.emitln(format!(
                    "// delay v{}; goto b{};",
                    delay.0, target.0
                ));
            }
            MIRInst::Wait { cond, target } => {
                self.emitln(format!(
                    "// wait v{}; goto b{};",
                    cond.0, target.0
                ));
            }
        }
    }

    // ========================================================================
    // 输出辅助
    // ========================================================================

    fn emitln(&mut self, s: impl AsRef<str>) {
        let s = s.as_ref();
        if s.is_empty() {
            self.output.push('\n');
            return;
        }
        for _ in 0..self.indent_level {
            self.output.push_str("    ");
        }
        self.output.push_str(s);
        self.output.push('\n');
    }
}

impl Default for CPPGenerator {
    fn default() -> Self {
        Self::new()
    }
}
