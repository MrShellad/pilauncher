//! Android platform stub for Java runtime discovery (Android uses an isolated runtime bridge).

use std::collections::HashSet;
use std::path::PathBuf;

pub(crate) fn collect_candidates(_out: &mut HashSet<PathBuf>) {}
