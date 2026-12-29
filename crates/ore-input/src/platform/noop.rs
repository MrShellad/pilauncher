//! No-op fallback input backend for platforms without `gilrs` (Android / headless tests).

use std::sync::Arc;

use crate::config::InputConfig;
use crate::service::SharedInputState;

#[allow(dead_code)]
pub(crate) fn init_noop_backend(_state: Arc<SharedInputState>, _config: InputConfig) {}
