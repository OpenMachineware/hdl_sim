# TODO

[![英文文档](https://img.shields.io/badge/English_Docs-Click_here-brightgreen?style=for-the-badge)](./TODO.md)


## ModelSim 兼容性

仿真语义以 ModelSim / QuestaSim 为参考目标，逐步对齐行为差异。

### 事件调度

- [ ] 完善 SystemVerilog 分层事件队列（active / inactive / NBA / observed / reactive / postponed）
- [ ] 对齐 `$strobe` 与 `$monitor` 的触发时机
- [ ] 支持 intra-assignment delay 的 NBA 区调度语义
- [ ] 验证 `#0` delay 的 inactive 区行为
- [ ] 对齐 fork-join 各分支在同一个 time slot 内的调度顺序

### 时序控制

- [ ] 完善 `wait` 语句的边沿敏感与电平敏感语义
- [ ] 支持 `wait_order` 的完整语义与超时检测
- [ ] 对齐 event control `@(posedge a or negedge b)` 的多边沿语义
- [ ] 完善 `repeat (n) @(event)` 的重复事件控制

### 系统任务与函数

- [ ] 实现对常用 `$display` / `$write` / `$strobe` / `$monitor` 的格式化支持
- [ ] 支持 `$time` / `$realtime` / `$stime` 时间查询
- [ ] 支持 `$random` / `$urandom` 随机数生成
- [ ] 支持 `$readmemb` / `$readmemh` 存储器初始化
- [ ] 支持 `$fopen` / `$fclose` / `$fdisplay` 等文件 I/O
- [ ] 支持 `$finish` / `$stop` 并传递退出码
- [ ] 支持 `$test$plusargs` / `$value$plusargs` 命令行参数传递

### 数据类型与运算

- [ ] 完善四态逻辑（0 / 1 / X / Z）在所有运算中的传播规则
- [ ] 对齐 X-optimism 与 X-pessimism 的默认策略
- [ ] 完善位选（part-select）与域选（bit-select）的越界行为
- [ ] 支持动态数组与队列的基本操作（暂不要求完整覆盖）
- [ ] 完善字符串类型的比较与拼接

### 进程控制

- [ ] 完善 `disable fork` 的语义（终止当前 fork 的所有子进程）
- [ ] 支持 `disable` 命名块的精确定位
- [ ] 完善 `fork-join_any` 与 `fork-join_none` 的实现
- [ ] 验证 `forever` 循环在仿真结束时的行为

### 层次化引用与配置

- [ ] 支持跨模块层次化引用（`top.sub.signal`）
- [ ] 支持 `generate` 块的完整语义（for / if / case generate）
- [ ] 完善 `defparam` 与参数覆盖

### VCD / 波形输出

- [x] 实现 VCD（Value Change Dump）文件输出（JIT 解释器 + C++ 代码生成）
- [x] 支持 `$dumpvars` / `$dumpfile`（JIT 解释器 + C++ 代码生成）
- [ ] 支持 `$dumpon` / `$dumpoff` 时间门控波形捕获
- [ ] 支持 FST 格式输出（压缩波形）

---

## 语言覆盖

### 可综合子集

- [ ] 完善 `casex` / `casez` 的完整语义
- [ ] 支持 `unique case` / `priority case` / `unique if` 的违规检查
- [ ] 支持 interface 与 modport 的基本用法
- [ ] 支持 package 与 import 的完整语义
- [ ] 支持 enum / struct / union 的综合映射
- [ ] 支持多维数组与数组端口

### 综合检查增强

- [ ] 在综合模式下检测非阻塞赋值在组合逻辑块中的使用
- [ ] 在综合模式下推断并检查完整 case 覆盖
- [ ] 在综合模式下检查多驱动与总线冲突

---

## 优化与性能

- [ ] 实现 MIR 层级的循环展开（loop unrolling）
- [ ] 实现函数内联（function inlining）Pass
- [ ] 实现 bit-level 优化（bit-slice 合并与拆分）
- [ ] 完善 GVN（全局值编号）的跨基本块传播
- [ ] 支持 LICM 的不变式提升到循环前置块
- [ ] 实现网表层级的 resource sharing

---

## 网表与后端

- [ ] 完善 RTLIL 输出的 cell 类型映射（`$dlatch`、`$dlatchsr` 等）
- [ ] 完善 FIRRTL 输出的类型系统对齐
- [ ] 支持 Verilog 网表回写（netlist → .v）
- [ ] 支持 BLIF 网表格式输出
- [ ] 完善 C++ 代码生成的时序控制结构（wait / event control）

---

## Debugger

HDLSim 拥有完整的源码级 IR 信息（span → AST → HIR → MIR），
天然适合构建高级源码级调试器。

- [ ] 设计 Debugger 架构：基于 MIR 的解释执行 + 断点注入
- [ ] 支持源码级断点（source-level breakpoint，按文件和行号）
- [ ] 支持单步执行（step over / step into / step out）
- [ ] 支持变量查看（`print` / `display` 当前作用域内信号与变量）
- [ ] 支持调用栈回溯（call stack trace，跨模块/函数/task）
- [ ] 支持条件断点（条件表达式由 JIT 解释器求值）
- [ ] 支持 watchpoint（信号值变化时触发暂停）
- [ ] 支持 time-based breakpoint（指定仿真时间暂停）
- [ ] 交互式终端界面（REPL），类似 GDB
- [ ] 支持 DAP（Debug Adapter Protocol），对接 VS Code / 编辑器
- [ ] 结合 `$stop` / `$finish` 自动进入 debugger

---

## 开发者体验

- [ ] 支持增量编译（文件级缓存）
- [ ] 完善诊断信息的 source location 引用（多文件场景）
- [ ] 支持 JSON 格式的诊断输出（供 IDE 集成）
- [ ] 完善文档中的各模块使用示例
- [ ] 添加更多集成测试用例（特别是 corner case）
- [ ] CI / CD 流水线配置（GitHub Actions）

---

## 平台支持

作者本人只用 macOS (Apple Silicon)，Linux / Windows 相关条目留待社区贡献。

- [ ] macOS ARM64 (Apple Silicon) 的 NEON 兼容性验证与性能调优
- [ ] Linux x86_64 编译与测试
- [ ] Linux ARM64 SIMD (NEON) 路径验证
- [ ] Windows (MSVC) 编译与测试
- [ ] 提供 macOS 预编译二进制发布（Homebrew / 独立 dmg）
