//! Pure, IO-free gyroscope & tilt-to-parallax math filter for mobile landscape wallpapers.
//!
//! Converts raw Android `GAME_ROTATION_VECTOR` quaternions, `GYROSCOPE` angular deltas,
//! or `ACCELEROMETER` gravity vectors into smooth, self-centering normalized targets
//! `(x, y) ∈ [-1.0, 1.0]` suitable for OreLauncher's critically damped spring parallax driver.

use std::time::Instant;

use ore_android_sensors::RawMotionReading;

/// Tilt angle (radians, ~18 degrees) that maps to full `±1.0` parallax displacement.
const FULL_TILT_RAD: f32 = 0.314_159_27;
/// Small angular deadzone (radians, ~0.8 degrees) suppressing micro-tremors at rest.
const TILT_DEADZONE_RAD: f32 = 0.014;
/// Exponential moving-average time constant (seconds) for the self-centering resting posture.
const BASELINE_TAU_SECS: f32 = 3.5;
/// Exponential decay time constant (seconds) for pure angular-rate gyroscope fallback.
const GYRO_DECAY_TAU_SECS: f32 = 2.6;
/// Minimum gravity magnitude squared to consider an accelerometer vector valid.
const MIN_ACCEL_NORM_SQ: f32 = 1.0;

/// Normalized gyroscope parallax output ready for the UI spring driver.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GyroParallaxSample {
    /// Horizontal normalized tilt target in `-1.0..=1.0`.
    pub x: f32,
    /// Vertical normalized tilt target in `-1.0..=1.0`.
    pub y: f32,
}

impl GyroParallaxSample {
    /// Neutral centered parallax target `(0.0, 0.0)`.
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    /// Clamps coordinates into `[-1.0, 1.0]` and guards against non-finite values.
    pub fn clamped(x: f32, y: f32) -> Self {
        Self {
            x: if x.is_finite() {
                x.clamp(-1.0, 1.0)
            } else {
                0.0
            },
            y: if y.is_finite() {
                y.clamp(-1.0, 1.0)
            } else {
                0.0
            },
        }
    }
}

/// Stateful, self-centering landscape tilt-to-parallax filter.
///
/// The first orientation sample establishes the player's natural holding posture as `(0, 0)`.
/// Thereafter, the resting baseline gently drifts toward the current posture (`~3.5s` tau)
/// so tilting the phone produces crisp iOS-style perspective depth without requiring the user
/// to hold the phone at any fixed angle.
#[derive(Debug, Clone)]
pub struct GyroParallaxFilter {
    baseline_roll: Option<f32>,
    baseline_pitch: Option<f32>,
    gyro_angle_x: f32,
    gyro_angle_y: f32,
    last_sample: GyroParallaxSample,
    last_tick: Option<Instant>,
}

impl Default for GyroParallaxFilter {
    fn default() -> Self {
        Self::new()
    }
}

impl GyroParallaxFilter {
    /// Creates a freshly centered [`GyroParallaxFilter`].
    pub const fn new() -> Self {
        Self {
            baseline_roll: None,
            baseline_pitch: None,
            gyro_angle_x: 0.0,
            gyro_angle_y: 0.0,
            last_sample: GyroParallaxSample::ZERO,
            last_tick: None,
        }
    }

    /// Resets the baseline and integrated angles (called when toggling gyro parallax off/on).
    pub fn reset(&mut self) {
        self.baseline_roll = None;
        self.baseline_pitch = None;
        self.gyro_angle_x = 0.0;
        self.gyro_angle_y = 0.0;
        self.last_sample = GyroParallaxSample::ZERO;
        self.last_tick = None;
    }

    /// Returns the most recently computed normalized sample.
    pub const fn last_sample(&self) -> GyroParallaxSample {
        self.last_sample
    }

    /// Ingests a raw hardware reading using the wall-clock elapsed duration since the previous tick.
    pub fn ingest(&mut self, reading: RawMotionReading, now: Instant) -> GyroParallaxSample {
        let dt_secs = self
            .last_tick
            .map(|prev| now.saturating_duration_since(prev).as_secs_f32())
            .unwrap_or(0.033)
            .clamp(0.001, 0.25);
        self.last_tick = Some(now);
        self.ingest_with_dt(reading, dt_secs)
    }

    /// Deterministic ingestion with explicit elapsed seconds (`dt_secs`) for unit tests.
    pub fn ingest_with_dt(
        &mut self,
        reading: RawMotionReading,
        dt_secs: f32,
    ) -> GyroParallaxSample {
        let dt = dt_secs.clamp(0.001, 0.25);
        match reading {
            RawMotionReading::RotationQuaternion { x, y, z, w } => {
                if let Some((up_x, up_y, up_z)) = quaternion_to_device_up(x, y, z, w) {
                    self.ingest_up_vector(up_x, up_y, up_z, dt)
                } else {
                    self.last_sample
                }
            }
            RawMotionReading::Accelerometer { ax, ay, az } => {
                let norm_sq = ax * ax + ay * ay + az * az;
                if norm_sq >= MIN_ACCEL_NORM_SQ && norm_sq.is_finite() {
                    let inv = norm_sq.sqrt().recip();
                    self.ingest_up_vector(ax * inv, ay * inv, az * inv, dt)
                } else {
                    self.last_sample
                }
            }
            RawMotionReading::GyroDelta {
                dx,
                dy,
                dz: _,
                dt_secs: gyro_dt,
            } => {
                // In Android landscape (rotated 90° CCW from portrait), portrait X points up
                // and portrait Y points left:
                // - Rolling left/right rotates around portrait X (`dx`) -> horizontal parallax
                // - Pitching forward/back rotates around portrait Y (`dy`) -> vertical parallax
                let decay = (-gyro_dt.clamp(0.0, 0.25) / GYRO_DECAY_TAU_SECS).exp();
                self.gyro_angle_x = (self.gyro_angle_x + dx) * decay;
                self.gyro_angle_y = (self.gyro_angle_y - dy) * decay;
                let nx = map_angle_to_normalized(self.gyro_angle_x);
                let ny = map_angle_to_normalized(self.gyro_angle_y);
                self.last_sample = GyroParallaxSample::clamped(nx, ny);
                self.last_sample
            }
        }
    }

    fn ingest_up_vector(&mut self, up_x: f32, up_y: f32, up_z: f32, dt: f32) -> GyroParallaxSample {
        // OreLauncher locks mobile to `sensorLandscape`.
        // In standard landscape (+X up, -Y right, +Z out of screen):
        //   - Tilting left/right changes `up_y` relative to vertical plane (`roll`).
        //   - Tilting forward/back changes `up_z` relative to screen plane (`pitch`).
        // In reverse landscape (-X up, +Y right, +Z out of screen), flip horizontal sign
        // so parallax always shifts in the intuitive screen direction.
        let landscape_sign = if up_x < -0.25 { -1.0_f32 } else { 1.0_f32 };
        let roll_rad = (up_y * landscape_sign).atan2(up_x.abs().hypot(up_z).max(0.001));
        let pitch_rad = up_z.atan2(up_x.hypot(up_y).max(0.001));

        let (base_roll, base_pitch) = match (self.baseline_roll, self.baseline_pitch) {
            (Some(br), Some(bp)) => {
                let alpha = 1.0 - (-dt / BASELINE_TAU_SECS).exp();
                let next_r = br + (roll_rad - br) * alpha;
                let next_p = bp + (pitch_rad - bp) * alpha;
                self.baseline_roll = Some(next_r);
                self.baseline_pitch = Some(next_p);
                (next_r, next_p)
            }
            _ => {
                self.baseline_roll = Some(roll_rad);
                self.baseline_pitch = Some(pitch_rad);
                (roll_rad, pitch_rad)
            }
        };

        let delta_roll = roll_rad - base_roll;
        let delta_pitch = pitch_rad - base_pitch;
        let nx = map_angle_to_normalized(delta_roll);
        let ny = map_angle_to_normalized(delta_pitch);
        self.last_sample = GyroParallaxSample::clamped(nx, ny);
        self.last_sample
    }
}

/// Computes the world-Up `(0, 0, 1)` vector expressed in Android device coordinates from a
/// rotation-vector quaternion `(x, y, z, w)`.
fn quaternion_to_device_up(x: f32, y: f32, z: f32, w: f32) -> Option<(f32, f32, f32)> {
    let norm_sq = x * x + y * y + z * z + w * w;
    if !norm_sq.is_finite() || norm_sq < 1e-6 {
        return None;
    }
    let inv = norm_sq.sqrt().recip();
    let (qx, qy, qz, qw) = (x * inv, y * inv, z * inv, w * inv);
    let up_x = 2.0 * (qx * qz - qw * qy);
    let up_y = 2.0 * (qy * qz + qw * qx);
    let up_z = 1.0 - 2.0 * (qx * qx + qy * qy);
    Some((up_x, up_y, up_z))
}

fn map_angle_to_normalized(angle_rad: f32) -> f32 {
    let mag = angle_rad.abs();
    if mag <= TILT_DEADZONE_RAD {
        return 0.0;
    }
    let effective = (mag - TILT_DEADZONE_RAD) / (FULL_TILT_RAD - TILT_DEADZONE_RAD);
    (effective.min(1.0)) * angle_rad.signum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_reading_centers_to_zero_regardless_of_holding_angle() {
        let mut filter = GyroParallaxFilter::new();
        // Phone held at a comfortable 45-degree landscape tilt
        let sample = filter.ingest_with_dt(
            RawMotionReading::Accelerometer {
                ax: 6.9,
                ay: 0.0,
                az: 6.9,
            },
            0.033,
        );
        assert_eq!(sample, GyroParallaxSample::ZERO);
    }

    #[test]
    fn landscape_roll_and_pitch_produce_bounded_parallax_and_self_center() {
        let mut filter = GyroParallaxFilter::new();
        // Establish upright landscape baseline (+X = up)
        let _ = filter.ingest_with_dt(
            RawMotionReading::Accelerometer {
                ax: 9.81,
                ay: 0.0,
                az: 0.0,
            },
            0.033,
        );

        // Tilt ~18 degrees to the right and ~10 degrees backward
        let tilted = filter.ingest_with_dt(
            RawMotionReading::Accelerometer {
                ax: 9.15,
                ay: 3.05,
                az: 1.70,
            },
            0.033,
        );
        assert!(
            tilted.x > 0.75 && tilted.x <= 1.0,
            "expected strong +x, got {}",
            tilted.x
        );
        assert!(
            tilted.y > 0.35 && tilted.y <= 1.0,
            "expected moderate +y, got {}",
            tilted.y
        );

        // Holding the new angle steadily for ~20 seconds lets the resting baseline adapt back near 0
        let mut settled = tilted;
        for _ in 0..600 {
            settled = filter.ingest_with_dt(
                RawMotionReading::Accelerometer {
                    ax: 9.15,
                    ay: 3.05,
                    az: 1.70,
                },
                0.033,
            );
        }
        assert!(
            settled.x.abs() < 0.05,
            "expected x to self-center, got {}",
            settled.x
        );
        assert!(
            settled.y.abs() < 0.05,
            "expected y to self-center, got {}",
            settled.y
        );
    }

    #[test]
    fn rotation_quaternion_and_gyro_fallback_produce_valid_clamped_outputs() {
        let mut filter = GyroParallaxFilter::new();
        // Identity quaternion (phone flat face-up)
        let s0 = filter.ingest_with_dt(
            RawMotionReading::RotationQuaternion {
                x: 0.0,
                y: 0.0,
                z: 0.0,
                w: 1.0,
            },
            0.033,
        );
        assert_eq!(s0, GyroParallaxSample::ZERO);

        // Tilted quaternion (rotated ~15 deg around X)
        let half = 0.13_f32;
        let s1 = filter.ingest_with_dt(
            RawMotionReading::RotationQuaternion {
                x: half.sin(),
                y: 0.0,
                z: 0.0,
                w: half.cos(),
            },
            0.033,
        );
        assert!(s1.x.abs() > 0.5 && s1.x.abs() <= 1.0);

        // Gyro delta fallback integrates and decays smoothly
        filter.reset();
        let g1 = filter.ingest_with_dt(
            RawMotionReading::GyroDelta {
                dx: 0.20,
                dy: -0.15,
                dz: 0.0,
                dt_secs: 0.033,
            },
            0.033,
        );
        assert!(g1.x > 0.4 && g1.x <= 1.0);
        assert!(g1.y > 0.25 && g1.y <= 1.0);
    }
}
