//! Host physical memory inspection via `sysinfo` (Windows / Linux / macOS / Android).
//!
//! References Modrinth App's lightweight `RefreshKind::nothing().with_memory(...)` probe
//! pattern (`packages/app-lib/src/api/jre.rs`, GNU GPL v3.0-only), extended to read both
//! `total_memory()` and `available_memory()` so OreLauncher reserves capacity based on
//! actual physical RAM and current occupancy.

use ore_domain::HostMemoryBudget;
use sysinfo::{MemoryRefreshKind, RefreshKind, System};

/// Queries the host OS for actual installed physical RAM and currently available RAM,
/// returning a safe [`HostMemoryBudget`] that reserves headroom for the OS and live apps.
#[must_use]
pub fn detect_host_memory_budget() -> HostMemoryBudget {
    let sys = System::new_with_specifics(
        RefreshKind::nothing().with_memory(MemoryRefreshKind::nothing().with_ram()),
    );
    let total_bytes = sys.total_memory();
    let available_bytes = sys.available_memory();
    HostMemoryBudget::from_bytes(total_bytes, available_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_real_host_memory_with_sane_reserved_headroom() {
        let budget = detect_host_memory_budget();
        assert!(budget.total_mb >= 1024);
        assert!(budget.reserved_mb > 0);
        assert!(budget.max_allocatable_mb >= budget.min_allocatable_mb);
        assert!(budget.max_allocatable_mb <= budget.total_mb);
        assert_eq!(
            (budget.max_allocatable_mb - budget.min_allocatable_mb) % budget.step_mb,
            0
        );
    }
}
