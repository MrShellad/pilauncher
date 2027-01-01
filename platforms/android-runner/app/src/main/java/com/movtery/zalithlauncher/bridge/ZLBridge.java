/*
 * OreLauncher Android Pojav/Zalith2 Core JNI Bridge
 *
 * License: GNU GPL v3.0-only
 * Attribution: Adapted from PojavLauncher (GNU GPL v3.0) & ZalithLauncher 2
 * (https://github.com/ZalithLauncher/ZalithLauncher2, GNU GPL v3.0).
 * Package/class name is required by libpojavexec.so / libexithook.so / libpojavexec_awt.so JNI exports.
 */
package com.movtery.zalithlauncher.bridge;

import android.content.Context;
import androidx.annotation.Keep;

@Keep
public final class ZLBridge {
    public static final int EVENT_TYPE_CHAR = 1000;
    public static final int EVENT_TYPE_CURSOR_POS = 1003;
    public static final int EVENT_TYPE_KEY = 1005;
    public static final int EVENT_TYPE_MOUSE_BUTTON = 1006;

    private ZLBridge() {}

    @Keep public static native void initializeGameExitHook();
    @Keep public static native void setupExitMethod(Context context);

    @Keep public static native void setLdLibraryPath(String ldLibraryPath);
    @Keep public static native boolean dlopen(String libPath);

    @Keep public static native void setupBridgeWindow(Object surface);
    @Keep public static native void releaseBridgeWindow();
    @Keep public static native void moveWindow(int xOffset, int yOffset);
    @Keep public static native int renderAWTScreenFrame(int[] outArray);

    @Keep public static native void sendInputData(int type, int i1, int i2, int i3, int i4);
    @Keep public static native void clipboardReceived(String data, String mimeTypeSub);

    @Keep public static native int chdir(String path);

    @Keep public static native long getJavaVMPointer();
    @Keep public static native String jObjectToString(Object object);

    static {
        NativeLibraryLoader.loadPojavLib();
        try {
            NativeLibraryLoader.loadExitHookLib();
        } catch (Throwable ignored) {
            // Optional exit hook; JreLauncher records any load failure for diagnostics.
        }
        try {
            NativeLibraryLoader.loadPojavAWTLib();
        } catch (Throwable ignored) {
            // Optional AWT bridge; not required for headless/LWJGL3 Minecraft rendering.
        }
    }
}
