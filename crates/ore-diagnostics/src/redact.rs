//! Pure-function text scrubber guaranteeing secrets never appear in logs or diagnostic dumps
//! (re-exported from `ore-domain`).

pub use ore_domain::redact_sensitive_text;
