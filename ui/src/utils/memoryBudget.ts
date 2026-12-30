import { appBridge, type HostMemoryBudgetDto } from "../bridge";
import { t } from "../i18n";

export const FALLBACK_HOST_MEMORY_BUDGET: HostMemoryBudgetDto = {
  totalMb: 16384,
  availableMb: 10240,
  usedMb: 6144,
  reservedMb: 4096,
  minAllocatableMb: 1024,
  maxAllocatableMb: 12288,
  stepMb: 1024,
  minHeapCeilingMb: 4096,
  recommendedMb: 4096,
};

/**
 * Reads live host physical RAM and occupancy-aware safe JVM allocation bounds from Rust (`sysinfo`).
 * Falls back cleanly if invoked before the native bridge is ready.
 */
export function readHostMemoryBudget(): HostMemoryBudgetDto {
  try {
    const budget = appBridge.hostMemory();
    if (budget && budget.totalMb >= 1024 && budget.maxAllocatableMb >= budget.minAllocatableMb) {
      return budget;
    }
  } catch {
    // Fallback to safe defaults if host probe is unavailable.
  }
  return FALLBACK_HOST_MEMORY_BUDGET;
}

/** Formats a MiB figure concisely with non-breaking space (e.g. `512 MB`, `1.5 GB`, `12 GB`). */
export function formatMemoryGbCompact(mb: number): string {
  if (mb < 1024) {
    return `${Math.round(mb)}\u00A0MB`;
  }
  const gb = mb / 1024;
  const rounded = Math.round(gb * 10) / 10;
  return Number.isInteger(rounded)
    ? `${rounded}\u00A0GB`
    : `${rounded.toFixed(1)}\u00A0GB`;
}

/**
 * Builds up to 5 evenly-spaced, step-aligned tick labels spanning `[minMb, maxMb]`
 * so dynamic memory sliders always display clean, non-overlapping scale legends.
 */
export function buildMemorySliderTicks(
  minMb: number,
  maxMb: number,
  stepMb: number,
): string[] {
  const safeStep = Math.max(256, stepMb);
  const safeMax = Math.max(minMb + safeStep, maxMb);
  const totalSteps = Math.max(1, Math.round((safeMax - minMb) / safeStep));
  const fractions = totalSteps >= 4 ? [0, 0.25, 0.5, 0.75, 1] : [0, 0.5, 1];
  const labels: string[] = [];
  let prevVal = -1;
  for (const frac of fractions) {
    const snapped =
      frac === 1
        ? safeMax
        : minMb + Math.round(totalSteps * frac) * safeStep;
    const clamped = Math.min(safeMax, Math.max(minMb, snapped));
    if (clamped !== prevVal) {
      labels.push(formatMemoryGbCompact(clamped));
      prevVal = clamped;
    }
  }
  return labels;
}

/**
 * Formats a concise one-line caption explaining how the live `-Xmx` ceiling was derived
 * from actual host physical RAM and current memory occupancy.
 */
export function formatHostMemorySummary(budget: HostMemoryBudgetDto): string {
  return t("system.memory_budget_summary", {
    total: formatMemoryGbCompact(budget.totalMb),
    used: formatMemoryGbCompact(budget.usedMb),
    reserved: formatMemoryGbCompact(budget.reservedMb),
    max: formatMemoryGbCompact(budget.maxAllocatableMb),
  });
}
