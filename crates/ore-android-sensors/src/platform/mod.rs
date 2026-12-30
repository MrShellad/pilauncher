//! Platform-isolated Android NDK sensor backend vs zero-`unsafe` desktop no-op.

#[cfg(target_os = "android")]
mod android;

use crate::RawMotionReading;

pub(crate) struct PlatformMotionSensor {
    #[cfg(target_os = "android")]
    inner: android::AndroidSensorBackend,
}

impl PlatformMotionSensor {
    pub(crate) fn new() -> Self {
        Self {
            #[cfg(target_os = "android")]
            inner: android::AndroidSensorBackend::new(),
        }
    }

    pub(crate) fn is_supported(&self) -> bool {
        #[cfg(target_os = "android")]
        {
            self.inner.is_supported()
        }
        #[cfg(not(target_os = "android"))]
        {
            false
        }
    }

    pub(crate) fn set_active(&self, active: bool) {
        #[cfg(target_os = "android")]
        {
            self.inner.set_active(active);
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = active;
        }
    }

    pub(crate) fn drain_reading(&self) -> Option<RawMotionReading> {
        #[cfg(target_os = "android")]
        {
            self.inner.drain_reading()
        }
        #[cfg(not(target_os = "android"))]
        {
            None
        }
    }
}
