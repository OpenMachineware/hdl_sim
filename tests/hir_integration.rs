extern crate hdlsim;

#[path = "hir/cfg_basic.rs"]
mod cfg_basic;
#[path = "hir/cfg_edge.rs"]
mod cfg_edge;
#[path = "hir/cfg_loops.rs"]
mod cfg_loops;
#[path = "hir/opt_combine.rs"]
mod opt_combine;
#[path = "hir/opt_cond_const_prop.rs"]
mod opt_cond_const_prop;
#[path = "hir/opt_const_prop.rs"]
mod opt_const_prop;
#[path = "hir/opt_copy_prop.rs"]
mod opt_copy_prop;
#[path = "hir/opt_dce.rs"]
mod opt_dce;
#[path = "hir/opt_dead_assign.rs"]
mod opt_dead_assign;
#[path = "hir/opt_gvn.rs"]
mod opt_gvn;
#[path = "hir/opt_licm.rs"]
mod opt_licm;
#[path = "hir/opt_sccp.rs"]
mod opt_sccp;
#[path = "hir/opt_simplify.rs"]
mod opt_simplify;
#[path = "hir/ssa_tests.rs"]
mod ssa_tests;
