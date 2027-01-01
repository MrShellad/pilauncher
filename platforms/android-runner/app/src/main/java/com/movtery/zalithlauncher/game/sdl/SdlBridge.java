/*
 * OreLauncher Android SDL3 Bridge (JNI + Surface/Lifecycle Integration)
 *
 * License: GNU GPL v3.0-only
 * Attribution: JNI signatures and SDL3 surface/HID/controller initialization sequence adapted
 * from ZalithLauncher 2 (https://github.com/ZalithLauncher/ZalithLauncher2, GNU GPL v3.0).
 */
package com.movtery.zalithlauncher.game.sdl;

import android.app.Activity;
import android.content.Context;
import android.hardware.input.InputManager;
import android.util.Log;
import android.view.InputDevice;
import android.view.Surface;
import android.view.ViewGroup;

import androidx.annotation.Keep;
import androidx.annotation.MainThread;
import androidx.annotation.Nullable;

import org.libsdl.app.HIDDeviceManager;
import org.libsdl.app.SDL;
import org.libsdl.app.SDLActivity;
import org.libsdl.app.SDLControllerManager;
import org.libsdl.app.SDLSurface;
import org.lwjgl.glfw.CallbackBridge;

import java.lang.ref.WeakReference;

@Keep
public final class SdlBridge {
    private static final String TAG = "OreSdlBridge";

    private static volatile boolean sSdlEnabled = false;
    private static boolean sJniReady = false;
    private static boolean sSdlInitialized = false;
    private static volatile boolean sHidAcquired = false;
    private static volatile boolean sInputListenerRegistered = false;

    @Nullable
    private static WeakReference<Activity> sActivityRef;
    @Nullable
    private static WeakReference<ViewGroup> sLayoutRef;
    @Nullable
    private static Surface sCurrentSurface;

    private SdlBridge() {}

    public static synchronized boolean setupJNI() {
        if (sJniReady) {
            return true;
        }
        SDL.setupJNI();
        sJniReady = true;
        acquireHIDDeviceManager();
        boolean devicesSynced = SDLControllerManager.pollInputDevicesSafely("jni-setup");
        Log.i(TAG, "Input devices synced after SDL JNI setup: " + devicesSynced);
        return true;
    }

    private static void acquireHIDDeviceManager() {
        if (sHidAcquired) return;
        try {
            if (!SDLActivity.nativeIsHIDAPIEnabled()) return;
            Context context = SDL.getContext();
            if (context == null) return;
            sHidAcquired = true;
            HIDDeviceManager.acquire(context);
            Log.i(TAG, "HIDDeviceManager acquired");
        } catch (Throwable t) {
            Log.w(TAG, "HIDDeviceManager acquire failed", t);
        }
    }

    private static void registerInputDeviceListener(Context context) {
        if (sInputListenerRegistered) return;
        InputManager inputManager = context.getSystemService(InputManager.class);
        if (inputManager == null) return;
        sInputListenerRegistered = true;
        inputManager.registerInputDeviceListener(new InputManager.InputDeviceListener() {
            @Override
            public void onInputDeviceAdded(int deviceId) {
                syncInputDevices("added", deviceId);
            }

            @Override
            public void onInputDeviceRemoved(int deviceId) {
                syncInputDevices("removed", deviceId);
            }

            @Override
            public void onInputDeviceChanged(int deviceId) {
                syncInputDevices("changed", deviceId);
            }
        }, null);
    }

    private static boolean isGamepadDevice(InputDevice device) {
        int sources = device.getSources();
        return (sources & InputDevice.SOURCE_GAMEPAD) == InputDevice.SOURCE_GAMEPAD
                || (sources & InputDevice.SOURCE_JOYSTICK) == InputDevice.SOURCE_JOYSTICK;
    }

    private static void syncInputDevices(String action, int deviceId) {
        if (!sSdlEnabled) return;
        InputDevice device = InputDevice.getDevice(deviceId);
        if (device != null && !isGamepadDevice(device)) return;
        if ("removed".equals(action)) {
            SDLControllerManager.removeInputDeviceSafely(action, deviceId);
        } else {
            SDLControllerManager.pollInputDevicesSafely(action);
        }
    }

    public static synchronized boolean markSdlInitialized() {
        if (sSdlInitialized) return false;
        sSdlInitialized = true;
        return true;
    }

    public static synchronized void clearSdlInitialized() {
        sSdlInitialized = false;
    }

    public static boolean getSdlEnabled() {
        return sSdlEnabled;
    }

    public static void setSdlEnabled(boolean enabled) {
        sSdlEnabled = enabled;
    }

    public static boolean getSdlImeAutoShowEnabled() {
        return true;
    }

    public static void requestComposeFocus() {
        // No-op: OreLauncher hosts GameActivity with native Android View hierarchy.
    }

    @MainThread
    public static void prepareSurface(Activity activity, Surface surface, @Nullable ViewGroup layout) {
        sActivityRef = new WeakReference<>(activity);
        sLayoutRef = new WeakReference<>(layout);
        sCurrentSurface = surface;

        registerInputDeviceListener(activity);

        if (SDLActivity.getSDLSurface() == null) {
            SDL.initialize();
            SDL.setContext(activity);
            SDLActivity.externalInitialize(new SDLSurface(activity), layout, surface);
        } else {
            SDLSurface.setNativeSurface(surface);
        }
    }

    @MainThread
    public static void onSurfaceChanged(int width, int height) {
        if (!sSdlEnabled) return;
        SDLSurface sdlSurface = SDLActivity.getSDLSurface();
        if (sdlSurface != null && width > 0 && height > 0) {
            sdlSurface.surfaceChanged(null, 0, width, height);
            sdlSurface.nativeResize(width, height);
        }
    }

    @MainThread
    public static void unregisterSurface(@Nullable Surface surface) {
        if (surface != null && sCurrentSurface == surface) {
            sCurrentSurface = null;
            SDLSurface sdlSurface = SDLActivity.getSDLSurface();
            if (sdlSurface != null) {
                sdlSurface.surfaceDestroyed();
            }
        }
    }

    @MainThread
    public static synchronized void reset() {
        sCurrentSurface = null;
        sActivityRef = null;
        sLayoutRef = null;
        sJniReady = false;
        sSdlInitialized = false;
        sSdlEnabled = false;
        CallbackBridge.clearSdlBridgeState();
        SDLSurface.clearNativeSurface();
        SDL.initialize();
    }

    @Keep public static native void initializeControllerSubsystems();
    @Keep public static native boolean isSdlRenderActive();
    @Keep public static native boolean setNativeTextInputActive(boolean active);
    @Keep public static native boolean isNativeTextInputActive();
}
