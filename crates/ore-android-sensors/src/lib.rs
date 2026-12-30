//! Isolated Android NDK motion-sensor adapter (`ASensorManager` / `ALooper`).
//!
//! All platform `#[cfg]` and `unsafe` FFI calls are strictly confined inside [`platform`].
//! On Windows, Linux, and macOS this crate compiles as a zero-`unsafe`, zero-thread no-op stub
//! so higher layers (`ore-input`, `ore-nsh-bridge`) stay 100% `unsafe_code = "forbid"`.

mod platform;

/// Normalized raw hardware motion reading drained from the Android sensor queue.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RawMotionReading {
    /// Unit quaternion `(x, y, z, w)` from `ASENSOR_TYPE_GAME_ROTATION_VECTOR` or `ROTATION_VECTOR`.
    RotationQuaternion {
        /// Quaternion X component.
        x: f32,
        /// Quaternion Y component.
        y: f32,
        /// Quaternion Z component.
        z: f32,
        /// Quaternion W component.
        w: f32,
    },
    /// Accumulated angular displacement `(dx, dy, dz)` in radians over `dt_secs` from `GYROSCOPE`.
    GyroDelta {
        /// Accumulated rotation around portrait X axis (radians).
        dx: f32,
        /// Accumulated rotation around portrait Y axis (radians).
        dy: f32,
        /// Accumulated rotation around portrait Z axis (radians).
        dz: f32,
        /// Total integration time covered by this delta (seconds).
        dt_secs: f32,
    },
    /// Gravity / acceleration vector `(ax, ay, az)` in m/s² from `ACCELEROMETER`.
    Accelerometer {
        /// Acceleration along portrait X axis (m/s²).
        ax: f32,
        /// Acceleration along portrait Y axis (m/s²).
        ay: f32,
        /// Acceleration along portrait Z axis (m/s²).
        az: f32,
    },
}

/// Thread-safe handle to Android's native motion sensor queue.
///
/// The hardware sensor is **never** enabled until [`Self::set_active`] is called with `true`,
/// and is immediately disabled and torn down when deactivated or dropped.
pub struct AndroidMotionSensor {
    inner: platform::PlatformMotionSensor,
}

impl Default for AndroidMotionSensor {
    fn default() -> Self {
        Self::new()
    }
}

impl AndroidMotionSensor {
    /// Creates an inactive motion sensor handle (spawns zero threads and touches no sensors).
    pub fn new() -> Self {
        Self {
            inner: platform::PlatformMotionSensor::new(),
        }
    }

    /// Returns `true` when this host platform can provide hardware motion readings.
    pub fn is_supported(&self) -> bool {
        self.inner.is_supported()
    }

    /// Enables or disables hardware motion-sensor polling.
    ///
    /// Disabling tears down the Android `ASensorEventQueue` immediately to preserve battery.
    pub fn set_active(&self, active: bool) {
        self.inner.set_active(active);
    }

    /// Drains the latest available hardware reading, if any arrived since the previous poll.
    pub fn drain_reading(&self) -> Option<RawMotionReading> {
        self.inner.drain_reading()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn non_android_sensor_is_clean_noop() {
        let sensor = AndroidMotionSensor::new();
        sensor.set_active(true);
        #[cfg(not(target_os = "android"))]
        {
            assert!(!sensor.is_supported());
            assert!(sensor.drain_reading().is_none());
        }
        sensor.set_active(false);
    }
}
