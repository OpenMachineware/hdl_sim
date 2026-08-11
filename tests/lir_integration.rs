// HDLSim - An HDL PreSynth Simulator
//
// Copyright (c) 2026 Jia Liu and HDLSim contributors.
//
// This project is dual-licensed under the GNU General Public License
// version 3 (GPL-3.0) and the HDLSim Commercial License Agreement.
// See the LICENSE and COMMERCIAL-LICENSE files for details.

extern crate hdlsim;

#[path = "lir/const_fold_test.rs"]
mod const_fold_test;
#[path = "lir/cse_test.rs"]
mod cse_test;
#[path = "lir/dead_cell_test.rs"]
mod dead_cell_test;
#[path = "lir/identity_elim_test.rs"]
mod identity_elim_test;
#[path = "lir/logic_merge_test.rs"]
mod logic_merge_test;
#[path = "lir/pipeline_test.rs"]
mod pipeline_test;
