//! End-to-end headless NSH verification suite for the OreLauncher OreUI shell.
//!
//! Organized into domain-focused submodules under `tests/ui_shell/` so all tests
//! share one compiled integration binary and a single cached TSX bundle while
//! keeping every module concise and independently runnable.

mod accounts_drawer;
mod create_instance;
mod downloads_focus;
mod harness;
mod home_layout;
mod i18n_en_smoke;
mod input_navigation;
mod instance_detail;
mod instances_list;
mod logs_console;
mod mods_management;
mod onboarding_flow;
mod packs_management;
mod screenshots_management;
mod settings_page;
mod task_drawer;
