//! Pure host physical memory budget calculation (zero IO).
//!
//! Computes safe JVM `-Xmx` / `-Xms` slider bounds from actual host physical RAM
//! and live system memory occupancy so Minecraft never starves the OS, GPU shared
//! memory, or background apps and triggers paging stutter.

use serde::{Deserialize, Serialize};

const BYTES_PER_MIB: u64 = 1024 * 1024;
const FALLBACK_TOTAL_MB: u32 = 8192;
const FALLBACK_AVAILABLE_MB: u32 = 4096;

/// Hard practical upper limit for Minecraft Java `-Xmx` (32 GiB).
///
/// Above 32 GiB the HotSpot JVM disables Compressed OOPs (`-XX:+UseCompressedOops`),
/// increasing heap footprint and GC pause latency without benefiting Minecraft.
pub const HARD_MAX_ALLOCATABLE_MB: u32 = 32_768;

/// Computed host physical memory snapshot and safe JVM allocation bounds (all in MiB).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HostMemoryBudget {
    /// Total installed physical RAM reported by the OS (MiB).
    pub total_mb: u32,
    /// Currently available physical RAM reported by the OS (MiB).
    pub available_mb: u32,
    /// Currently occupied physical RAM (`total_mb - available_mb`, MiB).
    pub used_mb: u32,
    /// Memory reserved for OS, GPU shared memory, OreLauncher, and live background occupancy (MiB).
    pub reserved_mb: u32,
    /// Minimum selectable `-Xmx` bound for UI sliders (MiB).
    pub min_allocatable_mb: u32,
    /// Safe maximum selectable `-Xmx` bound snapped cleanly to `step_mb` (MiB).
    pub max_allocatable_mb: u32,
    /// Recommended slider increment step (MiB) ensuring crisp ticks and exact reachability.
    pub step_mb: u32,
    /// Safe maximum selectable `-Xms` bound (MiB, snapped to 256 MiB and `<= 4096`).
    pub min_heap_ceiling_mb: u32,
    /// Suggested `-Xmx` allocation for vanilla / light modded play on this host (MiB).
    pub recommended_mb: u32,
}

impl HostMemoryBudget {
    /// Computes a [`HostMemoryBudget`] purely from raw OS physical memory readings in bytes.
    ///
    /// Reservation combines:
    /// 1. A capacity-based baseline reserve (OS kernel, desktop compositor, GPU, JVM off-heap);
    /// 2. An occupancy-aware reserve (`used_mb / 2 + headroom_mb`) so higher current system RAM
    ///    pressure reserves additional breathing room and avoids swap-induced stuttering;
    /// 3. A safe minimum floor so momentary RAM spikes never collapse the slider to unusable values.
    #[must_use]
    pub fn from_bytes(total_bytes: u64, available_bytes: u64) -> Self {
        let (total_mb, available_mb) = if total_bytes == 0 {
            (FALLBACK_TOTAL_MB, FALLBACK_AVAILABLE_MB)
        } else {
            let total = (total_bytes / BYTES_PER_MIB).clamp(1024, u64::from(u32::MAX)) as u32;
            let avail = (available_bytes / BYTES_PER_MIB).min(u64::from(total)) as u32;
            (total, avail)
        };

        let used_mb = total_mb.saturating_sub(available_mb);

        let baseline_reserve_mb = match total_mb {
            ..=4096 => 1536_u32.max(total_mb.saturating_mul(35) / 100),
            4097..=8192 => 2048_u32.max(total_mb.saturating_mul(25) / 100),
            8193..=16384 => 3072_u32.max(total_mb.saturating_mul(22) / 100),
            16385..=32768 => 4096_u32.max(total_mb.saturating_mul(20) / 100),
            _ => 6144_u32.max(total_mb.saturating_mul(15) / 100),
        };

        let headroom_mb = if total_mb < 8192 { 512 } else { 1024 };
        let occupancy_reserve_mb = (used_mb / 2).saturating_add(headroom_mb);

        let min_usable_floor = if total_mb >= 6144 {
            2048
        } else if total_mb >= 2048 {
            1024
        } else {
            512
        };

        let reserved_mb = baseline_reserve_mb
            .max(occupancy_reserve_mb)
            .min(total_mb.saturating_sub(min_usable_floor));

        let raw_max = total_mb
            .saturating_sub(reserved_mb)
            .clamp(min_usable_floor, HARD_MAX_ALLOCATABLE_MB);

        let (min_allocatable_mb, step_mb) = match raw_max {
            ..=2047 => (512, 256),
            2048..=4096 => (1024, 256),
            4097..=10240 => (1024, 512),
            10241..=25600 => (1024, 1024),
            _ => (2048, 2048),
        };

        let span = raw_max.saturating_sub(min_allocatable_mb);
        let steps = (span / step_mb).max(1);
        let max_allocatable_mb = min_allocatable_mb
            .saturating_add(steps.saturating_mul(step_mb))
            .min(HARD_MAX_ALLOCATABLE_MB)
            .max(min_allocatable_mb);

        let min_heap_raw = max_allocatable_mb.min(4096);
        let min_heap_ceiling_mb = ((min_heap_raw / 256) * 256).max(256);

        let base_recommended = if total_mb < 8192 {
            2048
        } else if total_mb < 24576 {
            4096
        } else {
            6144
        };
        let recommended_clamped = base_recommended.clamp(min_allocatable_mb, max_allocatable_mb);
        let rec_steps = recommended_clamped.saturating_sub(min_allocatable_mb) / step_mb;
        let recommended_mb = min_allocatable_mb
            .saturating_add(rec_steps.saturating_mul(step_mb))
            .clamp(min_allocatable_mb, max_allocatable_mb);

        Self {
            total_mb,
            available_mb,
            used_mb,
            reserved_mb,
            min_allocatable_mb,
            max_allocatable_mb,
            step_mb,
            min_heap_ceiling_mb,
            recommended_mb,
        }
    }

    /// Clamps a requested `-Xmx` value into `[min_allocatable_mb, max_allocatable_mb]`.
    #[must_use]
    pub fn clamp_max_mb(&self, requested_mb: u32) -> u32 {
        requested_mb.clamp(self.min_allocatable_mb, self.max_allocatable_mb)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1024 * 1024 * 1024;

    #[test]
    fn computes_safe_ceilings_across_common_ram_tiers() {
        // 4 GiB host, 1.5 GiB used
        let b4 = HostMemoryBudget::from_bytes(4 * GIB, 2560 * BYTES_PER_MIB);
        assert_eq!(b4.total_mb, 4096);
        assert_eq!(b4.reserved_mb, 1536);
        assert_eq!(b4.max_allocatable_mb, 2560);
        assert_eq!(b4.step_mb, 256);
        assert_eq!(b4.recommended_mb, 2048);

        // 8 GiB host, light load (3 GiB used)
        let b8_light = HostMemoryBudget::from_bytes(8 * GIB, 5 * GIB);
        assert_eq!(b8_light.total_mb, 8192);
        assert_eq!(b8_light.reserved_mb, 2560);
        assert_eq!(b8_light.max_allocatable_mb, 5632);
        assert_eq!(b8_light.step_mb, 512);
        assert_eq!(b8_light.recommended_mb, 4096);

        // 16 GiB host, normal load (4.5 GiB used)
        let b16 = HostMemoryBudget::from_bytes(16 * GIB, 11776 * BYTES_PER_MIB);
        assert_eq!(b16.total_mb, 16384);
        assert!(b16.reserved_mb >= 3584);
        assert_eq!(b16.max_allocatable_mb, 12288);
        assert_eq!(b16.step_mb, 1024);
        assert_eq!(b16.recommended_mb, 4096);

        // 32 GiB host, normal load (10 GiB used) -> raw_max=26215 -> 2 GB..=24 GB (step 2 GB)
        let b32 = HostMemoryBudget::from_bytes(32 * GIB, 22 * GIB);
        assert_eq!(b32.total_mb, 32768);
        assert!(b32.reserved_mb >= 6144);
        assert_eq!(b32.min_allocatable_mb, 2048);
        assert_eq!(b32.step_mb, 2048);
        assert_eq!(b32.max_allocatable_mb, 24576);
        assert_eq!(b32.recommended_mb, 6144);

        // 64 GiB host caps safely at JVM Compressed OOPs 32 GiB ceiling
        let b64 = HostMemoryBudget::from_bytes(64 * GIB, 48 * GIB);
        assert_eq!(b64.total_mb, 65536);
        assert_eq!(b64.min_allocatable_mb, 2048);
        assert_eq!(b64.max_allocatable_mb, HARD_MAX_ALLOCATABLE_MB);
        assert_eq!(b64.step_mb, 2048);
        assert!(
            (2..=24).contains(&((b64.max_allocatable_mb - b64.min_allocatable_mb) / b64.step_mb))
        );
    }

    #[test]
    fn high_live_occupancy_reserves_more_memory_to_prevent_stutter() {
        let light = HostMemoryBudget::from_bytes(16 * GIB, 12 * GIB); // 4 GiB used
        let heavy = HostMemoryBudget::from_bytes(16 * GIB, 5 * GIB); // 11 GiB used
        assert!(
            heavy.reserved_mb > light.reserved_mb,
            "Heavy live RAM usage must increase reserved margin: heavy={} vs light={}",
            heavy.reserved_mb,
            light.reserved_mb
        );
        assert!(
            heavy.max_allocatable_mb < light.max_allocatable_mb,
            "Heavy live RAM usage must lower safe allocation ceiling: heavy={} vs light={}",
            heavy.max_allocatable_mb,
            light.max_allocatable_mb
        );
    }

    #[test]
    fn extreme_spike_and_zero_bytes_stay_safe_and_aligned() {
        // 16 GiB with 15.5 GiB currently used still maintains a sane floor
        let spike = HostMemoryBudget::from_bytes(16 * GIB, 512 * BYTES_PER_MIB);
        assert!(spike.max_allocatable_mb >= 2048);
        assert_eq!(
            (spike.max_allocatable_mb - spike.min_allocatable_mb) % spike.step_mb,
            0
        );

        // Zero fallback stays valid and aligned
        let fallback = HostMemoryBudget::from_bytes(0, 0);
        assert_eq!(fallback.total_mb, FALLBACK_TOTAL_MB);
        assert!(fallback.max_allocatable_mb >= 4096);
        assert_eq!(
            (fallback.max_allocatable_mb - fallback.min_allocatable_mb) % fallback.step_mb,
            0
        );
    }
}
