/**
 * Normalizes any synchronous or asynchronous native bridge error into a
 * human-readable message string suitable for UI notices and banners.
 */
export function normalizeBridgeError(err: unknown): string {
  if (err instanceof Error && err.message.trim().length > 0) {
    return err.message;
  }
  const text = String(err ?? "").trim();
  return text.length > 0 ? text : "Unknown native bridge error";
}

/**
 * Executes a synchronous native bridge call and returns `fallback` when the
 * host bridge throws (for example, in headless test or ephemeral environments).
 */
export function callBridgeSafe<T>(fn: () => T, fallback: T): T {
  try {
    return fn();
  } catch {
    return fallback;
  }
}
