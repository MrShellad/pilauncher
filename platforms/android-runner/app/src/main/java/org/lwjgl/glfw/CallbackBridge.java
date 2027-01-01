/*
 * OreLauncher Android LWJGL3 GLFW + SDL3 CallbackBridge
 *
 * License: GNU GPL v3.0-only
 * Attribution: Native method signatures, SDL3 launcher notification integration, and dual-path
 * GLFW/SDL3 input bridge contract adapted from PojavLauncher (GNU GPL v3.0) & ZalithLauncher 2
 * (https://github.com/ZalithLauncher/ZalithLauncher2, GNU GPL v3.0).
 * Implemented cleanly for OreLauncher's `:game` process (`GameActivity` + `ControlOverlayView`).
 */
package org.lwjgl.glfw;

import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.os.Handler;
import android.os.Looper;
import android.view.Choreographer;
import android.view.KeyEvent;
import android.view.MotionEvent;

import androidx.annotation.Keep;
import androidx.annotation.Nullable;

import com.movtery.zalithlauncher.bridge.LoggerBridge;
import com.movtery.zalithlauncher.bridge.NativeLibraryLoader;
import com.movtery.zalithlauncher.bridge.ZLNativeInvoker;
import com.movtery.zalithlauncher.game.sdl.SdlBridge;

import org.libsdl.app.SDLActivity;
import org.libsdl.app.SDLSurface;

import java.io.PrintWriter;
import java.io.StringWriter;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.FloatBuffer;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.function.Consumer;

import dalvik.annotation.optimization.CriticalNative;

@Keep
public final class CallbackBridge {
    public static final int CLIPBOARD_COPY = 2000;
    public static final int CLIPBOARD_PASTE = 2001;
    public static final int CLIPBOARD_OPEN = 2002;

    public static final int NOTIF_TYPE_SDL = 0;
    public static final int ACTION_INIT_LAUNCHER_INTEGRATION = 0;
    public static final int ACTION_SEND_TEXTBOX_RECT = 1;
    public static final int SDL = NOTIF_TYPE_SDL;
    public static final int INIT = ACTION_INIT_LAUNCHER_INTEGRATION;

    private static final int GLFW_MOUSE_BUTTON_LEFT = 0;
    private static final int GLFW_MOUSE_BUTTON_RIGHT = 1;
    private static final int GLFW_MOUSE_BUTTON_MIDDLE = 2;
    private static final int GLFW_MOUSE_BUTTON_4 = 3;
    private static final int GLFW_MOUSE_BUTTON_5 = 4;
    private static final int GLFW_MOD_CONTROL = 0x0002;

    public static volatile int windowWidth = 1280;
    public static volatile int windowHeight = 720;
    public static volatile int physicalWidth = 1280;
    public static volatile int physicalHeight = 720;
    public static volatile float mouseX = 0f;
    public static volatile float mouseY = 0f;
    public static volatile float deltaX = 0f;
    public static volatile float deltaY = 0f;

    public static volatile boolean isGrabbing = false;
    public static volatile boolean sGamepadDirectInput = false;

    public static final ByteBuffer sGamepadButtonBuffer;
    public static final FloatBuffer sGamepadAxisBuffer;

    private static final Handler MAIN = new Handler(Looper.getMainLooper());
    private static volatile Context sAppContext;
    private static volatile Consumer<Boolean> sGrabListener;
    private static volatile Runnable sGraphicOutputListener;
    private static volatile int sCurrentMods = 0;
    private static volatile int sMouseButtonState = 0;

    static {
        NativeLibraryLoader.loadPojavLib();
        ByteBuffer btnBuf = nativeCreateGamepadButtonBuffer();
        sGamepadButtonBuffer = btnBuf != null ? btnBuf : ByteBuffer.allocateDirect(15);
        ByteBuffer axisBuf = nativeCreateGamepadAxisBuffer();
        sGamepadAxisBuffer = (axisBuf != null ? axisBuf : ByteBuffer.allocateDirect(24))
                .order(ByteOrder.nativeOrder())
                .asFloatBuffer();
    }

    private CallbackBridge() {}

    public static void bindHost(
            Context appContext,
            @Nullable Consumer<Boolean> grabListener,
            @Nullable Runnable graphicOutputListener
    ) {
        sAppContext = appContext.getApplicationContext();
        sGrabListener = grabListener;
        sGraphicOutputListener = graphicOutputListener;
    }

    public static void clearSdlBridgeState() {
        sGamepadDirectInput = false;
        sMouseButtonState = 0;
        deltaX = 0f;
        deltaY = 0f;
    }

    public static void sendUpdateWindowSize(int w, int h) {
        if (w <= 0 || h <= 0) return;
        windowWidth = w;
        windowHeight = h;
        nativeSendScreenSize(w, h);
    }

    public static synchronized void sendCursorPos(float x, float y) {
        mouseX = x;
        mouseY = y;
        deltaX = 0f;
        deltaY = 0f;
        nativeSendCursorPos(x, y);
        if (SdlBridge.getSdlEnabled()) {
            SDLActivity.onNativeMouse(0, MotionEvent.ACTION_MOVE, x, y, false);
        }
    }

    /**
     * Dispatches a cross-frame menu click at absolute game coordinates:
     * moves the cursor immediately so Minecraft registers hover, waits 1 frame (~16ms) before
     * pressing the mouse button, and releases after ~50ms via Choreographer so DOWN and UP never
     * collapse inside a single 20–30 FPS poll tick.
     */
    public static void putMouseClickWithCoords(int button, float x, float y) {
        sendCursorPos(x, y);
        postFrameCallbackDelayed(t1 -> {
            sendCursorPos(x, y);
            sendMouseButton(button, true);
            postFrameCallbackDelayed(t2 -> sendMouseButton(button, false), 50L);
        }, 16L);
    }

    private static void postFrameCallbackDelayed(Choreographer.FrameCallback callback, long delayMillis) {
        MAIN.post(() -> Choreographer.getInstance().postFrameCallbackDelayed(callback, delayMillis));
    }

    public static synchronized void sendCursorDelta(float dx, float dy) {
        deltaX = dx;
        deltaY = dy;
        mouseX += dx;
        mouseY += dy;
        nativeSendCursorPos(mouseX, mouseY);
        if (SdlBridge.getSdlEnabled()) {
            SDLActivity.onNativeMouse(0, MotionEvent.ACTION_MOVE, dx, dy, true);
        }
    }

    public static void sendKeyPress(int keyCode, int scancode, int modifiers, boolean status) {
        nativeSendKey(keyCode, scancode, status ? 1 : 0, modifiers);
        if (!SdlBridge.getSdlEnabled()) return;
        int androidKey = mapGlfwToAndroidKeycode(keyCode);
        if (androidKey == KeyEvent.KEYCODE_UNKNOWN) return;
        try {
            if (status) {
                SDLActivity.onNativeKeyDown(androidKey);
            } else {
                SDLActivity.onNativeKeyUp(androidKey);
            }
        } catch (Throwable ignored) {
        }
    }

    public static void sendKeyPress(int keyCode, int modifiers, boolean status) {
        sendKeyPress(keyCode, 0, modifiers, status);
    }

    public static void sendKeyPress(int keyCode) {
        sendKeyPress(keyCode, 0, 0, true);
        sendKeyPress(keyCode, 0, 0, false);
    }

    public static void sendChar(char keychar, int modifiers) {
        if (modifiers != 0) {
            nativeSendCharMods(keychar, modifiers);
        } else {
            nativeSendChar(keychar);
        }
        if (SdlBridge.getSdlEnabled()
                && !Character.isISOControl(keychar)
                && (modifiers & GLFW_MOD_CONTROL) == 0
                && SDLActivity.isSDLTextInputActive()) {
            SDLActivity.onNativeTextInput(String.valueOf(keychar));
        }
    }

    public static void sendMouseButton(int button, boolean status) {
        nativeSendMouseButton(button, status ? 1 : 0, sCurrentMods);
        if (!SdlBridge.getSdlEnabled()) return;
        int sdlBtn;
        switch (button) {
            case GLFW_MOUSE_BUTTON_LEFT:
                sdlBtn = MotionEvent.BUTTON_PRIMARY;
                break;
            case GLFW_MOUSE_BUTTON_RIGHT:
                sdlBtn = MotionEvent.BUTTON_SECONDARY;
                break;
            case GLFW_MOUSE_BUTTON_MIDDLE:
                sdlBtn = MotionEvent.BUTTON_TERTIARY;
                break;
            case GLFW_MOUSE_BUTTON_5:
                sdlBtn = MotionEvent.BUTTON_BACK;
                break;
            case GLFW_MOUSE_BUTTON_4:
                sdlBtn = MotionEvent.BUTTON_FORWARD;
                break;
            default:
                return;
        }
        if (status) {
            sMouseButtonState |= sdlBtn;
        } else {
            sMouseButtonState &= ~sdlBtn;
        }
        SDLActivity.onNativeMouse(
                sMouseButtonState,
                status ? MotionEvent.ACTION_DOWN : MotionEvent.ACTION_UP,
                mouseX,
                mouseY,
                false
        );
    }

    public static void sendScroll(double xoffset, double yoffset) {
        nativeSendScroll(xoffset, yoffset);
        if (SdlBridge.getSdlEnabled()) {
            SDLActivity.onNativeMouse(0, MotionEvent.ACTION_SCROLL, (float) xoffset, (float) yoffset, false);
        }
    }

    public static boolean isGrabbing() {
        return isGrabbing;
    }

    public static void resetInputState() {
        sCurrentMods = 0;
        nativeResetInputState();
        if (SdlBridge.getSdlEnabled() && sMouseButtonState != 0) {
            SDLActivity.onNativeMouse(0, MotionEvent.ACTION_UP, mouseX, mouseY, false);
        }
        sMouseButtonState = 0;
        deltaX = 0f;
        deltaY = 0f;
    }

    // ---- Callbacks invoked from native `libpojavexec.so` & LWJGL 3.4.1 (`org.lwjgl.sdl.SDLInit`) ----

    @Keep
    @SuppressWarnings("unused")
    public static boolean notifyLauncher(int type, int... action) {
        if (action == null || action.length == 0) {
            LoggerBridge.append("OreLauncher: SDL notification has no action");
            return false;
        }
        if (type == NOTIF_TYPE_SDL) {
            if (action[0] == ACTION_INIT_LAUNCHER_INTEGRATION) {
                if (!SdlBridge.markSdlInitialized()) {
                    return true;
                }
                try {
                    LoggerBridge.append("OreLauncher: loading SDL3");
                    System.loadLibrary("SDL3");
                    LoggerBridge.append("OreLauncher: loading SDL2");
                    System.loadLibrary("SDL2");
                    LoggerBridge.append("OreLauncher: setting up SDL JNI");
                    SdlBridge.setupJNI();
                    LoggerBridge.append("OreLauncher: binding SDL surface");
                    SdlBridge.setSdlEnabled(true);
                    SDLSurface surface = SDLActivity.getSDLSurface();
                    if (surface != null) {
                        surface.surfaceChanged();
                        if (windowWidth > 0 && windowHeight > 0) {
                            surface.nativeResize(windowWidth, windowHeight);
                        }
                    }
                    LoggerBridge.append("OreLauncher: SDL3 support enabled!");
                    return true;
                } catch (Throwable e) {
                    SdlBridge.setSdlEnabled(false);
                    SdlBridge.clearSdlInitialized();
                    StringWriter trace = new StringWriter();
                    e.printStackTrace(new PrintWriter(trace));
                    LoggerBridge.append("OreLauncher: SDL launcher integration failed:\n" + trace);
                }
            }
        }
        return false;
    }

    /**
     * Entrypoint invoked by LWJGL 3.4.1 `org.lwjgl.sdl.SDLInit` (implemented in Java to delegate
     * cleanly to {@link #notifyLauncher} without relying on an extra C symbol).
     */
    @Keep
    @SuppressWarnings("unused")
    public static boolean nativeNotifyLauncher(int type, int... action) {
        return notifyLauncher(type, action);
    }

    @Keep
    @SuppressWarnings("unused")
    public static void onGrabStateChanged(boolean grabbing) {
        isGrabbing = grabbing;
        deltaX = 0f;
        deltaY = 0f;
        Consumer<Boolean> listener = sGrabListener;
        if (listener != null) {
            MAIN.post(() -> listener.accept(grabbing));
        }
    }

    @Keep
    @SuppressWarnings("unused")
    public static void onCursorPosChanged(double x, double y) {
        mouseX = (float) x;
        mouseY = (float) y;
    }

    @Keep
    @SuppressWarnings("unused")
    public static void onCursorShapeChanged(int shape) {
        // Optional cursor icon hint from GLFW; no-op on mobile overlay.
    }

    @Keep
    @SuppressWarnings("unused")
    public static void onGraphicOutput() {
        Runnable listener = sGraphicOutputListener;
        if (listener != null) {
            sGraphicOutputListener = null;
            MAIN.post(listener);
        }
    }

    @Keep
    @SuppressWarnings("unused")
    public static void onDirectInputEnable() {
        sGamepadDirectInput = true;
    }

    @Keep
    @Nullable
    @SuppressWarnings("unused")
    public static String accessAndroidClipboard(int type, @Nullable String copy) {
        Context ctx = sAppContext;
        if (ctx == null) return null;
        if (type == CLIPBOARD_OPEN) {
            ZLNativeInvoker.openLink(copy);
            return null;
        }
        if (type == CLIPBOARD_COPY) {
            MAIN.post(() -> {
                ClipboardManager cm = (ClipboardManager) ctx.getSystemService(Context.CLIPBOARD_SERVICE);
                if (cm != null && copy != null) {
                    cm.setPrimaryClip(ClipData.newPlainText("OreLauncher", copy));
                }
            });
            return null;
        }
        if (type == CLIPBOARD_PASTE) {
            final String[] result = new String[1];
            CountDownLatch latch = new CountDownLatch(1);
            MAIN.post(() -> {
                try {
                    ClipboardManager cm = (ClipboardManager) ctx.getSystemService(Context.CLIPBOARD_SERVICE);
                    ClipData clip = cm != null ? cm.getPrimaryClip() : null;
                    if (clip != null && clip.getItemCount() > 0) {
                        CharSequence text = clip.getItemAt(0).getText();
                        result[0] = text != null ? text.toString() : null;
                    }
                } finally {
                    latch.countDown();
                }
            });
            try {
                latch.await(1500, TimeUnit.MILLISECONDS);
            } catch (InterruptedException ignored) {
                Thread.currentThread().interrupt();
            }
            return result[0];
        }
        return null;
    }

    private static int mapGlfwToAndroidKeycode(int glfw) {
        if (glfw >= 65 && glfw <= 90) { // A-Z
            return KeyEvent.KEYCODE_A + (glfw - 65);
        }
        if (glfw >= 48 && glfw <= 57) { // 0-9
            return KeyEvent.KEYCODE_0 + (glfw - 48);
        }
        if (glfw >= 290 && glfw <= 301) { // F1-F12
            return KeyEvent.KEYCODE_F1 + (glfw - 290);
        }
        switch (glfw) {
            case 32: return KeyEvent.KEYCODE_SPACE;
            case 39: return KeyEvent.KEYCODE_APOSTROPHE;
            case 44: return KeyEvent.KEYCODE_COMMA;
            case 45: return KeyEvent.KEYCODE_MINUS;
            case 46: return KeyEvent.KEYCODE_PERIOD;
            case 47: return KeyEvent.KEYCODE_SLASH;
            case 59: return KeyEvent.KEYCODE_SEMICOLON;
            case 61: return KeyEvent.KEYCODE_EQUALS;
            case 91: return KeyEvent.KEYCODE_LEFT_BRACKET;
            case 92: return KeyEvent.KEYCODE_BACKSLASH;
            case 93: return KeyEvent.KEYCODE_RIGHT_BRACKET;
            case 96: return KeyEvent.KEYCODE_GRAVE;
            case 256: return KeyEvent.KEYCODE_ESCAPE;
            case 257: return KeyEvent.KEYCODE_ENTER;
            case 258: return KeyEvent.KEYCODE_TAB;
            case 259: return KeyEvent.KEYCODE_DEL;
            case 260: return KeyEvent.KEYCODE_INSERT;
            case 261: return KeyEvent.KEYCODE_FORWARD_DEL;
            case 262: return KeyEvent.KEYCODE_DPAD_RIGHT;
            case 263: return KeyEvent.KEYCODE_DPAD_LEFT;
            case 264: return KeyEvent.KEYCODE_DPAD_DOWN;
            case 265: return KeyEvent.KEYCODE_DPAD_UP;
            case 266: return KeyEvent.KEYCODE_PAGE_UP;
            case 267: return KeyEvent.KEYCODE_PAGE_DOWN;
            case 268: return KeyEvent.KEYCODE_MOVE_HOME;
            case 269: return KeyEvent.KEYCODE_MOVE_END;
            case 280: return KeyEvent.KEYCODE_CAPS_LOCK;
            case 340: return KeyEvent.KEYCODE_SHIFT_LEFT;
            case 341: return KeyEvent.KEYCODE_CTRL_LEFT;
            case 342: return KeyEvent.KEYCODE_ALT_LEFT;
            case 344: return KeyEvent.KEYCODE_SHIFT_RIGHT;
            case 345: return KeyEvent.KEYCODE_CTRL_RIGHT;
            case 346: return KeyEvent.KEYCODE_ALT_RIGHT;
            default: return KeyEvent.KEYCODE_UNKNOWN;
        }
    }

    // ---- Native JNI declarations implemented in `libpojavexec.so` ----

    @Keep @CriticalNative public static native void nativeSetUseInputStackQueue(boolean useInputStackQueue);
    @Keep @CriticalNative private static native boolean nativeSendChar(char codepoint);
    @Keep @CriticalNative private static native boolean nativeSendCharMods(char codepoint, int mods);
    @Keep @CriticalNative private static native void nativeSendKey(int key, int scancode, int action, int mods);
    @Keep @CriticalNative private static native void nativeSendCursorPos(float x, float y);
    @Keep public static native void nativeSyncCursorPos(double x, double y);
    @Keep @CriticalNative private static native void nativeSendMouseButton(int button, int action, int mods);
    @Keep @CriticalNative private static native void nativeResetInputState();
    @Keep @CriticalNative private static native void nativeSendScroll(double xoffset, double yoffset);
    @Keep @CriticalNative private static native void nativeSendScreenSize(int width, int height);
    @Keep public static native void nativeSetWindowAttrib(int attrib, int value);
    @Keep public static native void nativeSetGrabbing(boolean grab);
    @Keep public static native int getCurrentFps();
    @Keep public static native boolean nativeEnableGamepadDirectInput();
    @Keep public static native boolean nativeSetInputReady(boolean inputReady);
    @Keep private static native ByteBuffer nativeCreateGamepadButtonBuffer();
    @Keep private static native ByteBuffer nativeCreateGamepadAxisBuffer();
}
