/*
 * OreLauncher Android Native Logger JNI Bridge
 *
 * License: GNU GPL v3.0-only
 * Attribution: Adapted from PojavLauncher (GNU GPL v3.0) & ZalithLauncher 2
 * (https://github.com/ZalithLauncher/ZalithLauncher2, GNU GPL v3.0).
 * Package/class name is required by libpojavexec.so stdio_is.c JNI hooks.
 */
package com.movtery.zalithlauncher.bridge;

import androidx.annotation.Keep;

@Keep
public final class LoggerBridge {
    private LoggerBridge() {}

    @Keep
    public static native void start(String filePath);

    @Keep
    public static native void append(String log);

    @Keep
    public static native void setListener(EventLogListener listener);

    @Keep
    public interface EventLogListener {
        @Keep
        void onEventLogged(String text);
    }

    static {
        NativeLibraryLoader.loadPojavLib();
    }
}
