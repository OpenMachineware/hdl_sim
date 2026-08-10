//! MIR → C++ 代码生成器
//!
//! 将 MIR 模块转换为 C++ 代码，用于大规模仿真。
//! 生成代码特点：
//! 1. 使用 SIMD 指令加速（通过编译器自动向量化）
//! 2. 支持多线程执行
//! 3. 4态值使用 (value, xz_mask) 对表示
//! 4. 事件驱动调度

use crate::mir::{MIRFunction, MIRInst, MIRModule};
use crate::vhir::{BinaryOpKind, ConstValue, UnaryOpKind};

pub struct CPPGenerator {
    /// 生成的文件名前缀
    #[allow(dead_code)]
    prefix: String,
    /// 是否启用 SIMD 指令
    simd: bool,
    /// 是否生成多线程代码
    parallel: bool,
}

impl CPPGenerator {
    pub fn new(prefix: &str) -> Self {
        CPPGenerator { prefix: prefix.to_string(), simd: true, parallel: true }
    }

    pub fn with_simd(mut self, enabled: bool) -> Self {
        self.simd = enabled;
        self
    }

    pub fn with_parallel(mut self, enabled: bool) -> Self {
        self.parallel = enabled;
        self
    }

    // ========================================================================
    // 主入口
    // ========================================================================

    pub fn generate(&self, module: &MIRModule) -> String {
        let mut code = String::new();

        // 头部
        code.push_str(&self.generate_header(module));

        // 类型定义
        code.push_str(&self.generate_types());

        // 每个函数生成 C++ 函数
        for func in &module.functions {
            code.push_str(&self.generate_function(func));
        }

        // 主循环
        code.push_str(&self.generate_main_loop(module));

        code
    }

    // ========================================================================
    // 头部
    // ========================================================================

    fn generate_header(&self, module: &MIRModule) -> String {
        let mut code = String::new();
        code.push_str(&format!(
            "// Generated from MIR module: {}\n",
            module.name.0
        ));
        code.push_str("// 4-state value encoding: (value, xz_mask)\n");
        code.push_str("//   value: 0/1 bits\n");
        code.push_str("//   xz_mask: 1 if bit is X or Z\n\n");
        code.push_str("#include <cstdint>\n");
        code.push_str("#include <vector>\n");
        code.push_str("#include <queue>\n");
        code.push_str("#include <thread>\n");
        code.push_str("#include <mutex>\n");
        code.push_str("#include <condition_variable>\n");
        code.push_str("#include <functional>\n");
        code.push_str("#include <unordered_map>\n\n");

        if self.simd {
            code.push_str("#include <immintrin.h>\n\n");
        }

        if self.parallel {
            code.push_str("#include <atomic>\n");
            code.push_str("#include <future>\n\n");
        }

        code
    }

    // ========================================================================
    // 类型定义
    // ========================================================================

    fn generate_types(&self) -> String {
        let mut code = String::new();

        // 4态值类型
        code.push_str("struct FourStateValue {\n");
        code.push_str("    uint64_t value;\n");
        code.push_str("    uint64_t xz_mask;\n");
        code.push_str("\n");
        code.push_str("    FourStateValue(uint64_t v = 0, uint64_t x = 0)\n");
        code.push_str("        : value(v), xz_mask(x) {}\n");
        code.push_str("\n");
        code.push_str("    static FourStateValue zero() { return {0, 0}; }\n");
        code.push_str("    static FourStateValue one() { return {1, 0}; }\n");
        code.push_str("    static FourStateValue x() { return {0, 1}; }\n");
        code.push_str("    static FourStateValue z() { return {1, 1}; }\n");
        code.push_str("\n");
        code.push_str("    bool is_defined() const { return xz_mask == 0; }\n");
        code.push_str(
            "    bool to_bool() const { return xz_mask == 0 && value != 0; }\n",
        );
        code.push_str(
            "    uint64_t to_u64() const { return value & ~xz_mask; }\n",
        );
        code.push_str("};\n\n");

        // 事件结构
        code.push_str("struct Event {\n");
        code.push_str("    uint64_t time;\n");
        code.push_str("    uint32_t signal_id;\n");
        code.push_str("    FourStateValue value;\n");
        code.push_str(
            "    enum Kind { NORMAL, POSEDGE, NEGEDGE, EDGE } kind;\n",
        );
        code.push_str("};\n\n");

        // 信号表
        code.push_str("struct SignalTable {\n");
        code.push_str("    std::vector<FourStateValue> signals;\n");
        code.push_str(
            "    std::unordered_map<uint32_t, size_t> signal_index;\n",
        );
        code.push_str("};\n\n");

        // 事件队列
        code.push_str("struct EventQueue {\n");
        code.push_str("    std::queue<Event> events;\n");
        code.push_str("    std::mutex mtx;\n");
        code.push_str("    std::condition_variable cv;\n");
        code.push_str("    std::atomic<bool> done{false};\n");
        code.push_str("};\n\n");

        code
    }

    // ========================================================================
    // 函数生成
    // ========================================================================

    fn generate_function(&self, func: &MIRFunction) -> String {
        let mut code = String::new();

        // 函数签名
        let func_name = format!("func_{}", func.name.0);
        code.push_str(&format!(
            "void {}(SignalTable& signals, EventQueue& events",
            func_name
        ));

        // 参数
        code.push_str(") {\n");

        // 值栈
        code.push_str("    FourStateValue stack[256];\n");
        code.push_str("    size_t pc = 0;\n");
        code.push_str("    bool waiting = false;\n\n");

        // 生成基本块
        for block in &func.blocks {
            code.push_str(&format!("    block_{}:\n", block.id.0));
            for inst in &block.insts {
                code.push_str(&format!(
                    "    {}",
                    self.generate_instruction(inst)
                ));
            }
        }

        code.push_str("}\n\n");
        code
    }

    // ========================================================================
    // 指令生成
    // ========================================================================

    fn generate_instruction(&self, inst: &MIRInst) -> String {
        match inst {
            MIRInst::Const { dest, value, .. } => {
                let v = match value {
                    ConstValue::Int(i) => format!("FourStateValue({}, 0)", i),
                    ConstValue::X => "FourStateValue::x()".to_string(),
                    ConstValue::Z => "FourStateValue::z()".to_string(),
                    ConstValue::Undefined => "FourStateValue::x()".to_string(),
                    ConstValue::Real(f) => {
                        format!("FourStateValue({}, 0)", f.to_bits())
                    }
                    ConstValue::String(s) => {
                        format!("FourStateValue({}, 0)", s.0)
                    }
                    ConstValue::Time(t) => {
                        format!("FourStateValue({}, 0)", t.to_bits())
                    }
                };
                format!("stack[{}] = {};\n", dest.0, v)
            }

            MIRInst::Load { dest, symbol } => {
                format!("stack[{}] = signals.signals[{}];\n", dest.0, symbol.0)
            }

            MIRInst::Store { symbol, src } => {
                format!("signals.signals[{}] = stack[{}];\n", symbol.0, src.0)
            }

            MIRInst::Binary { dest, op, lhs, rhs, .. } => {
                let op_str = self.binary_op_to_cpp(*op);
                format!(
                    "stack[{}] = stack[{}] {} stack[{}];\n",
                    dest.0, lhs.0, op_str, rhs.0
                )
            }

            MIRInst::Unary { dest, op, operand, .. } => {
                let op_str = self.unary_op_to_cpp(*op);
                format!(
                    "stack[{}] = {}(stack[{}]);\n",
                    dest.0, op_str, operand.0
                )
            }

            MIRInst::Select { dest, cond, true_val, false_val, .. } => {
                format!(
                    "stack[{}] = stack[{}].to_bool() ? stack[{}] : stack[{}];\n",
                    dest.0, cond.0, true_val.0, false_val.0
                )
            }

            MIRInst::Branch { cond, true_target, false_target } => {
                format!(
                    "if (stack[{}].to_bool()) goto block_{}; else goto block_{};\n",
                    cond.0, true_target.0, false_target.0
                )
            }

            MIRInst::Jump { target } => {
                format!("goto block_{};\n", target.0)
            }

            MIRInst::Call { func, args, ret } => {
                let args_str = args
                    .iter()
                    .map(|a| format!("stack[{}]", a.0))
                    .collect::<Vec<_>>()
                    .join(", ");
                if let Some(ret_val) = ret {
                    format!(
                        "stack[{}] = func_{}({});\n",
                        ret_val.0, func.0, args_str
                    )
                } else {
                    format!("func_{}({});\n", func.0, args_str)
                }
            }

            MIRInst::Return { value } => {
                if let Some(v) = value {
                    format!("return stack[{}];\n", v.0)
                } else {
                    "return;\n".to_string()
                }
            }

            MIRInst::Delay { amount } => {
                format!(
                    "events.events.push({{events.time + stack[{}].to_u64(), 0, FourStateValue::zero(), Event::NORMAL}});\n",
                    amount.0
                )
            }

            #[allow(unused_variables)]
            MIRInst::EventWait { event } => {
                format!(
                    "while (!events.events.empty() && events.events.front().time <= events.time) {{ events.time = events.events.front().time; events.events.pop(); }}\n"
                )
            }

            MIRInst::WaitFork => "// wait fork\n".to_string(),

            MIRInst::WaitOrder { events } => {
                let mut code = String::new();
                for (i, e) in events.iter().enumerate() {
                    code.push_str(&format!("if (events.events[{}].signal_id != stack[{}].to_u64()) {{ waiting = true; break; }}\n", i, e.0));
                }
                code
            }

            MIRInst::Fork { branches, join } => {
                let mut code = String::new();
                for (i, branch) in branches.iter().enumerate() {
                    if self.parallel {
                        code.push_str(&format!("auto future_{} = std::async(std::launch::async, [&](){{ goto block_{}; }});\n", i, branch.0));
                    } else {
                        code.push_str(&format!("goto block_{};\n", branch.0));
                    }
                }
                code.push_str(&format!("goto block_{};\n", join.0));
                code
            }

            MIRInst::Join { next } => {
                if self.parallel {
                    format!("// wait for all futures\ngoto block_{};\n", next.0)
                } else {
                    format!("goto block_{};\n", next.0)
                }
            }

            MIRInst::Phi { dest, operands, .. } => {
                let mut code = String::new();
                for (block, value) in operands {
                    code.push_str(&format!(
                        "if (pc == {}) {{ stack[{}] = stack[{}]; }}\n",
                        block.0, dest.0, value.0
                    ));
                }
                code
            }

            MIRInst::Assert { cond, label, then_block, else_block } => {
                let mut code = String::new();
                code.push_str(&format!(
                    "if (!stack[{}].to_bool()) {{\n",
                    cond.0
                ));
                if let Some(label) = label {
                    code.push_str(&format!(
                        "    // assert failed: {}\n",
                        label.0
                    ));
                }
                if let Some(then_block) = then_block {
                    code.push_str(&format!(
                        "    goto block_{};\n",
                        then_block.0
                    ));
                }
                if let Some(else_block) = else_block {
                    code.push_str(&format!(
                        "}} else {{ goto block_{};\n",
                        else_block.0
                    ));
                }
                code.push_str("}\n");
                code
            }

            MIRInst::Label { block } => {
                format!("block_{}: // label\n", block.0)
            }

            MIRInst::Nop => ";\n".to_string(),

            MIRInst::Debug { msg, values } => {
                let mut code = format!("// DEBUG: {}\n", msg);
                for v in values {
                    code.push_str(&format!("    std::cout << \"value_{} = \" << stack[{}].to_u64() << std::endl;\n", v.0, v.0));
                }
                code
            }
        }
    }

    // ========================================================================
    // 操作符转换
    // ========================================================================

    #[allow(unreachable_patterns)]
    fn binary_op_to_cpp(&self, op: BinaryOpKind) -> &'static str {
        use BinaryOpKind::*;
        match op {
            Add => "+",
            Sub => "-",
            Mul => "*",
            Div => "/",
            Mod => "%",
            BitAnd => "&",
            BitOr => "|",
            BitXor => "^",
            LShift => "<<",
            RShift => ">>",
            Eq => "==",
            Neq => "!=",
            Lt => "<",
            Gt => ">",
            Le => "<=",
            Ge => ">=",
            LogicalAnd => "&&",
            LogicalOr => "||",
            Power => "pow",
            ArithLShift => "<<",
            ArithRShift => ">>",
            WildcardEq => "==",
            WildcardNeq => "!=",
            CaseEq => "==",
            CaseNeq => "!=",
            #[allow(unused_variables)]
            #[allow(non_snake_case)]
            WildcardCaseEq => "==",
            #[allow(unused_variables)]
            #[allow(non_snake_case)]
            WildcardCaseNeq => "!=",
            Inside => "inside",
            Dist => "dist",
            Matches => "matches",
            Implication => "=>",
            Equivalence => "<=>",
            BitXnor => "~^",
        }
    }

    #[allow(unreachable_patterns)]
    fn unary_op_to_cpp(&self, op: UnaryOpKind) -> &'static str {
        use UnaryOpKind::*;
        match op {
            LogicalNot => "!",
            BitNot => "~",
            Plus => "+",
            Minus => "-",
            BitAnd => "reduce_and",
            BitNand => "reduce_nand",
            BitOr => "reduce_or",
            BitNor => "reduce_nor",
            BitXor => "reduce_xor",
            BitXnor => "reduce_xnor",
            #[allow(unused_variables)]
            #[allow(non_snake_case)]
            ReductionAnd => "reduce_and",
            #[allow(unused_variables)]
            #[allow(non_snake_case)]
            ReductionOr => "reduce_or",
            #[allow(unused_variables)]
            #[allow(non_snake_case)]
            ReductionXor => "reduce_xor",
        }
    }

    // ========================================================================
    // 主循环
    // ========================================================================

    fn generate_main_loop(&self, module: &MIRModule) -> String {
        let mut code = String::new();

        code.push_str("int main() {\n");
        code.push_str("    SignalTable signals;\n");
        code.push_str("    EventQueue events;\n");
        code.push_str("    uint64_t time = 0;\n\n");

        code.push_str("    while (!events.done) {\n");
        code.push_str("        // 执行所有函数\n");

        for func in &module.functions {
            let func_name = format!("func_{}", func.name.0);
            code.push_str(&format!(
                "        {}(signals, events);\n",
                func_name
            ));
        }

        code.push_str("\n");
        code.push_str("        // 处理事件\n");
        code.push_str("        if (!events.events.empty()) {\n");
        code.push_str("            time = events.events.front().time;\n");
        code.push_str("            events.time = time;\n");
        code.push_str("            events.events.pop();\n");
        code.push_str("        }\n");
        code.push_str("    }\n");
        code.push_str("    return 0;\n");
        code.push_str("}\n");

        code
    }
}
