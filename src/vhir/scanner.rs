// src/vhir/scanner.rs （新文件）

//! VHIR 层次结构扫描器
//!
//! 遍历 VHIRPool，提取模块层次结构、端口、信号、实例化关系

use crate::base::SymbolId;
use crate::vhir::node::{NodeId, VHIRKind};
use crate::vhir::pool::VHIRPool;
use rustc_hash::FxHashMap;

/// 模块层次结构
#[derive(Debug, Clone)]
pub struct ModuleHierarchy {
    /// 模块名 → 模块节点 ID
    pub module_map: FxHashMap<SymbolId, NodeId>,
    /// 模块节点 ID → 子模块实例列表 (实例名, 子模块名, 实例节点 ID)
    pub instances: FxHashMap<NodeId, Vec<InstanceInfo>>,
    /// 模块节点 ID → 端口列表
    pub ports: FxHashMap<NodeId, Vec<PortInfo>>,
    /// 模块节点 ID → 信号列表
    pub signals: FxHashMap<NodeId, Vec<SignalInfo>>,
    /// 模块节点 ID → 过程块列表
    pub processes: FxHashMap<NodeId, Vec<NodeId>>,
}

#[derive(Debug, Clone)]
pub struct InstanceInfo {
    pub instance_name: SymbolId,
    pub module_name: SymbolId,
    pub instance_node: NodeId,
}

#[derive(Debug, Clone)]
pub struct PortInfo {
    pub name: SymbolId,
    pub node: NodeId,
}

#[derive(Debug, Clone)]
pub struct SignalInfo {
    pub name: SymbolId,
    pub node: NodeId,
}

/// 层次结构扫描器
pub struct HierarchyScanner<'a> {
    pool: &'a VHIRPool,
}

impl<'a> HierarchyScanner<'a> {
    pub fn new(pool: &'a VHIRPool) -> Self {
        HierarchyScanner { pool }
    }

    /// 扫描整个 Pool，构建模块层次结构
    pub fn scan(&self) -> ModuleHierarchy {
        let mut hierarchy = ModuleHierarchy {
            module_map: FxHashMap::default(),
            instances: FxHashMap::default(),
            ports: FxHashMap::default(),
            signals: FxHashMap::default(),
            processes: FxHashMap::default(),
        };

        for (id, node) in self.pool.iter() {
            if let VHIRKind::Module { name, port_cnt, signal_cnt, .. } =
                &node.kind
            {
                // 记录模块
                hierarchy.module_map.insert(*name, id);

                // 提取端口
                let data_in = self.pool.data_in(id);
                let ports_end = *port_cnt as usize;
                let signals_start = ports_end;
                let signals_end = ports_end + *signal_cnt as usize;

                let port_nodes = &data_in[0..ports_end];
                let signal_nodes = &data_in[signals_start..signals_end];
                let logic_nodes = &data_in[signals_end..];

                // 记录端口
                let mut port_infos = Vec::new();
                for &port_id in port_nodes {
                    if let VHIRKind::Port { name, .. } = self.pool.kind(port_id)
                    {
                        port_infos
                            .push(PortInfo { name: *name, node: port_id });
                    }
                }
                hierarchy.ports.insert(id, port_infos);

                // 记录信号
                let mut signal_infos = Vec::new();
                for &sig_id in signal_nodes {
                    if let VHIRKind::Signal { name, .. } =
                        self.pool.kind(sig_id)
                    {
                        signal_infos
                            .push(SignalInfo { name: *name, node: sig_id });
                    }
                }
                hierarchy.signals.insert(id, signal_infos);

                // 扫描逻辑节点中的实例化和过程块
                let mut instance_infos = Vec::new();
                let mut process_nodes = Vec::new();

                for &logic_id in logic_nodes {
                    match self.pool.kind(logic_id) {
                        VHIRKind::Instance {
                            module_name,
                            instance_name,
                            ..
                        } => {
                            instance_infos.push(InstanceInfo {
                                instance_name: *instance_name,
                                module_name: *module_name,
                                instance_node: logic_id,
                            });
                        }
                        VHIRKind::Process { .. } => {
                            process_nodes.push(logic_id);
                        }
                        _ => {}
                    }
                }

                hierarchy.instances.insert(id, instance_infos);
                hierarchy.processes.insert(id, process_nodes);
            }
        }

        hierarchy
    }

    /// 按模块名查找节点
    pub fn find_module(
        &self,
        hierarchy: &ModuleHierarchy,
        name: SymbolId,
    ) -> Option<NodeId> {
        hierarchy.module_map.get(&name).copied()
    }

    /// 获取模块的所有子实例（递归）
    pub fn collect_all_instances(
        &self,
        hierarchy: &ModuleHierarchy,
        module_id: NodeId,
    ) -> Vec<InstanceInfo> {
        let mut result = Vec::new();
        if let Some(instances) = hierarchy.instances.get(&module_id) {
            result.extend(instances.clone());
            for inst in instances {
                if let Some(sub_module_id) =
                    hierarchy.module_map.get(&inst.module_name)
                {
                    result.extend(
                        self.collect_all_instances(hierarchy, *sub_module_id),
                    );
                }
            }
        }
        result
    }
}
