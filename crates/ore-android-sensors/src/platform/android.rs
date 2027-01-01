//! Android NDK `ASensorManager` + `ALooper` motion sensor worker.
//!
//! Selects the lowest-drift, permission-free motion sensor available on the device:
//! `GAME_ROTATION_VECTOR` (15) -> `ROTATION_VECTOR` (11) -> `GYROSCOPE` (4) -> `ACCELEROMETER` (1).

use std::os::raw::c_int;
use std::ptr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};

use parking_lot::Mutex;
use tracing::{debug, warn};

use crate::RawMotionReading;

const SENSOR_TYPE_ACCELEROMETER: c_int = 1;
const SENSOR_TYPE_GYROSCOPE: c_int = 4;
const SENSOR_TYPE_ROTATION_VECTOR: c_int = 11;
const SENSOR_TYPE_GAME_ROTATION_VECTOR: c_int = 15;

/// Target sensor event period (~30 Hz = 33,333 microseconds) balancing smoothness & battery.
const TARGET_PERIOD_USEC: i32 = 33_333;
/// Non-zero Looper identifier for our sensor event queue.
const LOOPER_SENSOR_IDENT: c_int = 1;
/// Looper poll timeout so shutdown requests are observed within ~50ms.
const LOOPER_POLL_TIMEOUT_MS: c_int = 50;

#[derive(Default)]
struct SensorBuffer {
    latest_orientation: Option<RawMotionReading>,
    gyro_accum: Option<(f32, f32, f32, f32)>,
}

struct SharedWorkerState {
    stop_flag: AtomicBool,
    supported: AtomicBool,
    buffer: Mutex<SensorBuffer>,
}

pub(crate) struct AndroidSensorBackend {
    shared: Arc<SharedWorkerState>,
    worker: Mutex<Option<JoinHandle<()>>>,
}

impl AndroidSensorBackend {
    pub(crate) fn new() -> Self {
        Self {
            shared: Arc::new(SharedWorkerState {
                stop_flag: AtomicBool::new(false),
                supported: AtomicBool::new(true),
                buffer: Mutex::new(SensorBuffer::default()),
            }),
            worker: Mutex::new(None),
        }
    }

    pub(crate) fn is_supported(&self) -> bool {
        self.shared.supported.load(Ordering::Relaxed)
    }

    pub(crate) fn set_active(&self, active: bool) {
        let mut guard = self.worker.lock();
        if active {
            if guard.is_some() {
                return;
            }
            self.shared.stop_flag.store(false, Ordering::Release);
            {
                let mut buf = self.shared.buffer.lock();
                buf.latest_orientation = None;
                buf.gyro_accum = None;
            }
            let shared = Arc::clone(&self.shared);
            match thread::Builder::new()
                .name("ore-android-gyro".to_owned())
                .spawn(move || run_sensor_loop(shared))
            {
                Ok(handle) => {
                    *guard = Some(handle);
                }
                Err(err) => {
                    warn!(error = %err, "Failed to spawn Android motion sensor thread");
                    self.shared.supported.store(false, Ordering::Relaxed);
                }
            }
        } else if let Some(handle) = guard.take() {
            self.shared.stop_flag.store(true, Ordering::Release);
            let _ = handle.join();
            let mut buf = self.shared.buffer.lock();
            buf.latest_orientation = None;
            buf.gyro_accum = None;
        }
    }

    pub(crate) fn drain_reading(&self) -> Option<RawMotionReading> {
        let mut buf = self.shared.buffer.lock();
        if let Some(orientation) = buf.latest_orientation.take() {
            buf.gyro_accum = None;
            return Some(orientation);
        }
        buf.gyro_accum
            .take()
            .map(|(dx, dy, dz, dt_secs)| RawMotionReading::GyroDelta {
                dx,
                dy,
                dz,
                dt_secs,
            })
    }
}

impl Drop for AndroidSensorBackend {
    fn drop(&mut self) {
        self.set_active(false);
    }
}

#[allow(unsafe_code)]
fn run_sensor_loop(shared: Arc<SharedWorkerState>) {
    // SAFETY: `ASensorManager_getInstance` returns a process-global singleton pointer managed
    // by Android's libandroid.so (or null if unavailable).
    let manager = unsafe { ndk_sys::ASensorManager_getInstance() };
    if manager.is_null() {
        warn!("ASensorManager_getInstance returned null; disabling gyro parallax");
        shared.supported.store(false, Ordering::Relaxed);
        return;
    }

    let candidates = [
        SENSOR_TYPE_GAME_ROTATION_VECTOR,
        SENSOR_TYPE_ROTATION_VECTOR,
        SENSOR_TYPE_GYROSCOPE,
        SENSOR_TYPE_ACCELEROMETER,
    ];
    let mut selected: Option<(c_int, *const ndk_sys::ASensor)> = None;
    for sensor_type in candidates {
        // SAFETY: `manager` is a valid non-null `ASensorManager` pointer.
        let sensor = unsafe { ndk_sys::ASensorManager_getDefaultSensor(manager, sensor_type) };
        if !sensor.is_null() {
            selected = Some((sensor_type, sensor));
            break;
        }
    }

    let Some((sensor_type, sensor)) = selected else {
        debug!("No Android rotation, gyroscope, or accelerometer sensor available");
        shared.supported.store(false, Ordering::Relaxed);
        return;
    };

    // SAFETY: Prepares an `ALooper` bound to this dedicated worker thread.
    let looper =
        unsafe { ndk_sys::ALooper_prepare(ndk_sys::ALOOPER_PREPARE_ALLOW_NON_CALLBACKS as c_int) };
    if looper.is_null() {
        warn!("ALooper_prepare returned null on sensor thread");
        shared.supported.store(false, Ordering::Relaxed);
        return;
    }

    // SAFETY: `manager` and `looper` are non-null and valid on this thread; null callback/data
    // is explicitly permitted when polling with `ALooper_pollOnce` + `ASensorEventQueue_getEvents`.
    let queue = unsafe {
        ndk_sys::ASensorManager_createEventQueue(
            manager,
            looper,
            LOOPER_SENSOR_IDENT,
            None,
            ptr::null_mut(),
        )
    };
    if queue.is_null() {
        warn!("ASensorManager_createEventQueue returned null");
        shared.supported.store(false, Ordering::Relaxed);
        return;
    }

    // SAFETY: `queue` and `sensor` are non-null pointers returned by `ASensorManager`.
    let enabled = unsafe { ndk_sys::ASensorEventQueue_enableSensor(queue, sensor) };
    if enabled < 0 {
        warn!(
            code = enabled,
            sensor_type, "ASensorEventQueue_enableSensor failed"
        );
        // SAFETY: `manager` and `queue` are valid and must be released before exiting.
        unsafe {
            ndk_sys::ASensorManager_destroyEventQueue(manager, queue);
        }
        shared.supported.store(false, Ordering::Relaxed);
        return;
    }

    // SAFETY: Best-effort event rate hint (~30 Hz) for battery efficiency.
    let _ = unsafe { ndk_sys::ASensorEventQueue_setEventRate(queue, sensor, TARGET_PERIOD_USEC) };
    shared.supported.store(true, Ordering::Relaxed);
    debug!(
        sensor_type,
        "Android motion sensor queue started for parallax wallpaper"
    );

    let mut events = [unsafe { std::mem::zeroed::<ndk_sys::ASensorEvent>() }; 8];
    let mut last_gyro_ts_ns: Option<i64> = None;

    while !shared.stop_flag.load(Ordering::Acquire) {
        // SAFETY: `ALooper_pollOnce` sleeps up to 50ms waiting for sensor events on this thread's looper.
        let ident = unsafe {
            ndk_sys::ALooper_pollOnce(
                LOOPER_POLL_TIMEOUT_MS,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
            )
        };
        if ident != LOOPER_SENSOR_IDENT {
            continue;
        }

        loop {
            // SAFETY: `queue` is valid and `events` points to 8 initialized `ASensorEvent` slots.
            let count = unsafe {
                ndk_sys::ASensorEventQueue_getEvents(queue, events.as_mut_ptr(), events.len())
            };
            if count <= 0 {
                break;
            }
            let n = (count as usize).min(events.len());
            let mut buf = shared.buffer.lock();
            for event in &events[..n] {
                // SAFETY: Reading `data: [f32; 16]` from the C union is valid for all four
                // selected float-vector sensor types (rotation vector, gyro, accelerometer).
                let data = unsafe { event.__bindgen_anon_1.__bindgen_anon_1.data };
                match event.type_ {
                    SENSOR_TYPE_GAME_ROTATION_VECTOR | SENSOR_TYPE_ROTATION_VECTOR => {
                        let x = data[0];
                        let y = data[1];
                        let z = data[2];
                        let w = if data[3].is_finite() && data[3] != 0.0 {
                            data[3]
                        } else {
                            let sq = (1.0 - x * x - y * y - z * z).max(0.0);
                            sq.sqrt()
                        };
                        if x.is_finite() && y.is_finite() && z.is_finite() && w.is_finite() {
                            buf.latest_orientation =
                                Some(RawMotionReading::RotationQuaternion { x, y, z, w });
                        }
                    }
                    SENSOR_TYPE_GYROSCOPE => {
                        let gx = data[0];
                        let gy = data[1];
                        let gz = data[2];
                        let dt_secs = last_gyro_ts_ns
                            .map(|prev| {
                                let delta_ns = event.timestamp.saturating_sub(prev);
                                ((delta_ns as f64) * 1e-9).clamp(0.0, 0.2) as f32
                            })
                            .unwrap_or(0.0);
                        last_gyro_ts_ns = Some(event.timestamp);
                        if dt_secs > 0.0 && gx.is_finite() && gy.is_finite() && gz.is_finite() {
                            let (ax, ay, az, at) = buf.gyro_accum.unwrap_or((0.0, 0.0, 0.0, 0.0));
                            buf.gyro_accum = Some((
                                ax + gx * dt_secs,
                                ay + gy * dt_secs,
                                az + gz * dt_secs,
                                at + dt_secs,
                            ));
                        }
                    }
                    SENSOR_TYPE_ACCELEROMETER => {
                        let ax = data[0];
                        let ay = data[1];
                        let az = data[2];
                        if ax.is_finite() && ay.is_finite() && az.is_finite() {
                            buf.latest_orientation =
                                Some(RawMotionReading::Accelerometer { ax, ay, az });
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    // SAFETY: Disable sensor and destroy queue before leaving the worker thread.
    unsafe {
        let _ = ndk_sys::ASensorEventQueue_disableSensor(queue, sensor);
        let _ = ndk_sys::ASensorManager_destroyEventQueue(manager, queue);
    }
    debug!(sensor_type, "Android motion sensor queue stopped");
}
