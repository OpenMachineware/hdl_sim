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

//! HIR hierarchy scanner.
//!
//! Walks the HIRPool, extracting the module hierarchy, ports, signals, and
//! instantiation relationships.

use crate::base::SymbolId;
use crate::hir::node::{IRKind, NodeId};
use crate::hir::pool::PoolReader;
use rustc_hash::FxHashMap;

/// Module hierarchy.
#[derive(Debug, Clone)]
pub struct ModuleHierarchy {
    /// Module name → module node ID
    pub module_map: FxHashMap<SymbolId, NodeId>,
    /// Module node ID → list of submodule instances
    /// (instance name, submodule name, instance node ID)
    pub instances: FxHashMap<NodeId, Vec<InstanceInfo>>,
    /// Module node ID → port list
    pub ports: FxHashMap<NodeId, Vec<PortInfo>>,
    /// Module node ID → signal list
    pub signals: FxHashMap<NodeId, Vec<SignalInfo>>,
    /// Module node ID → process-block list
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

/// Hierarchy scanner.
pub struct HierarchyScanner<'a> {
    pool: &'a PoolReader,
}

impl<'a> HierarchyScanner<'a> {
    pub fn new(pool: &'a PoolReader) -> Self {
        HierarchyScanner { pool }
    }

    /// Scans the entire Pool, building the module hierarchy.
    pub fn scan(&self) -> ModuleHierarchy {
        let mut hierarchy = ModuleHierarchy {
            module_map: FxHashMap::default(),
            instances: FxHashMap::default(),
            ports: FxHashMap::default(),
            signals: FxHashMap::default(),
            processes: FxHashMap::default(),
        };

        for (id, node) in self.pool.iter() {
            if let IRKind::Module { name, port_cnt, signal_cnt, .. } =
                &node.kind
            {
                // Record the module
                hierarchy.module_map.insert(*name, id);

                // Extract ports
                let data_in = self.pool.data_in(id);
                let ports_end = *port_cnt as usize;
                let signals_start = ports_end;
                let signals_end = ports_end + *signal_cnt as usize;

                let port_nodes = &data_in[0..ports_end];
                let signal_nodes = &data_in[signals_start..signals_end];
                let logic_nodes = &data_in[signals_end..];

                // Record ports
                let mut port_infos = Vec::new();
                for &port_id in port_nodes {
                    if let IRKind::Port { name, .. } = self.pool.kind(port_id) {
                        port_infos
                            .push(PortInfo { name: *name, node: port_id });
                    }
                }
                hierarchy.ports.insert(id, port_infos);

                // Record signals
                let mut signal_infos = Vec::new();
                for &sig_id in signal_nodes {
                    if let IRKind::Signal { name, .. } = self.pool.kind(sig_id)
                    {
                        signal_infos
                            .push(SignalInfo { name: *name, node: sig_id });
                    }
                }
                hierarchy.signals.insert(id, signal_infos);

                // Scan the logic nodes for instantiations and process blocks
                let mut instance_infos = Vec::new();
                let mut process_nodes = Vec::new();

                for &logic_id in logic_nodes {
                    match self.pool.kind(logic_id) {
                        IRKind::Instance {
                            module_name, instance_name, ..
                        } => {
                            instance_infos.push(InstanceInfo {
                                instance_name: *instance_name,
                                module_name: *module_name,
                                instance_node: logic_id,
                            });
                        }
                        IRKind::Process { .. } => {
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

    /// Finds a node by module name
    pub fn find_module(
        &self,
        hierarchy: &ModuleHierarchy,
        name: SymbolId,
    ) -> Option<NodeId> {
        hierarchy.module_map.get(&name).copied()
    }

    /// Gets all sub-instances of a module (recursively)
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
