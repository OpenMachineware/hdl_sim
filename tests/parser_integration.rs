// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (c) 2026 Jia Liu

extern crate hdlsim;

#[path = "parser/common.rs"]
mod common;

#[path = "parser/basic_test.rs"]
mod basic_test;

#[path = "parser/test_always_variants.rs"]
mod always_variants_test;

#[path = "parser/test_clocking_extended.rs"]
mod clocking_extended_test;

#[path = "parser/test_generate_extended.rs"]
mod generate_extended_test;

#[path = "parser/test_interface_extended.rs"]
mod interface_extended_test;

#[path = "parser/test_nested_module.rs"]
mod nested_module_test;

#[path = "parser/test_typedef_extended.rs"]
mod typedef_extended_test;

#[path = "parser/test_virtual.rs"]
mod virtual_test;

#[path = "parser/test_assert.rs"]
mod assert_test;

#[path = "parser/test_dpi.rs"]
mod dpi_test;

#[path = "parser/test_bind.rs"]
mod bind_test;

#[path = "parser/test_delay.rs"]
mod delay_test;

#[path = "parser/test_constraint.rs"]
mod constraint_test;
