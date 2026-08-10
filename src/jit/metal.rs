//! Apple Metal GPU 加速
//!
//! 使用 Metal Shading Language (MSL) 在 GPU 上执行批量 FourStateValue 运算。
//!
//! ## 适用场景
//!
//! Metal GPU 加速仅在以下场景有价值：
//! - 非常宽的信号（> 4096 bit），即 > 64 个 FourStateValue 的向量
//! - 大量独立信号对之间的并行批量运算
//!
//! 对于当前 u64 宽度（单 FourStateValue）的逐条指令执行，
//! GPU dispatch 开销（> 0.01ms）远大于单次位运算（< 1ns），
//! 使用 GPU 反而减慢速度。
//!
//! ## 状态：Stub
//!
//! 当前为 stub 实现。未来完整实现需要：
//! 1. 引入 `metal` crate 或使用 `objc` FFI 调用 Metal API
//! 2. 编写 MSL 计算 kernel（存储在 src/jit/metal_kernels.metal）
//! 3. 实现 MTLDevice → MTLComputePipelineState 的初始化
//! 4. 实现 MTLBuffer 的创建和数据传输
//! 5. 实现 MTLCommandBuffer 的提交和同步
//!
//! ## 参考架构
//!
//! ```ignore
//! struct MetalAccelerator {
//!     device: metal::Device,
//!     pipeline_and: metal::ComputePipelineState,
//!     pipeline_or: metal::ComputePipelineState,
//!     pipeline_xor: metal::ComputePipelineState,
//!     pipeline_not: metal::ComputePipelineState,
//!     queue: metal::CommandQueue,
//! }
//!
//! impl MetalAccelerator {
//!     fn batch_bit_and(
//!         &self,
//!         dst: &mut [FourStateValue],
//!         a: &[FourStateValue],
//!         b: &[FourStateValue],
//!     ) -> Result<(), MetalError> {
//!         // 1. 创建 MTLBuffer (shared memory)
//!         // 2. 写入 a, b
//!         // 3. dispatch threadgroups
//!         // 4. 等待完成
//!         // 5. 从 dst buffer 读回
//!     }
//! }
//! ```

/// Metal 加速器 stub
pub struct MetalAccelerator {
    _private: (),
}

/// Metal 错误
#[derive(Debug)]
pub enum MetalError {
    NotSupported,
    DeviceNotFound,
    PipelineCreationFailed(String),
    BufferAllocationFailed,
    CommandExecutionFailed(String),
}

impl std::fmt::Display for MetalError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MetalError::NotSupported => write!(
                f,
                "Metal GPU 加速当前为 stub，未实现。\
                 当前平台的四态值运算已通过 u64 位并行优化，\
                 Metal 加速仅在 > 4096 bit 的极宽信号场景有收益。"
            ),
            MetalError::DeviceNotFound => write!(f, "未找到 Metal 设备"),
            MetalError::PipelineCreationFailed(s) => {
                write!(f, "Metal pipeline 创建失败: {}", s)
            }
            MetalError::BufferAllocationFailed => {
                write!(f, "Metal 缓冲区分配失败")
            }
            MetalError::CommandExecutionFailed(s) => {
                write!(f, "Metal 命令执行失败: {}", s)
            }
        }
    }
}

impl MetalAccelerator {
    /// 初始化 Metal 加速器
    #[allow(clippy::new_without_default)]
    pub fn new() -> Result<Self, MetalError> {
        Err(MetalError::NotSupported)
    }

    /// 检查当前平台是否支持 Metal
    pub fn is_available() -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_metal_stub() {
        let result = MetalAccelerator::new();
        assert!(result.is_err());
    }

    #[test]
    fn test_metal_not_available() {
        assert!(!MetalAccelerator::is_available());
    }
}
