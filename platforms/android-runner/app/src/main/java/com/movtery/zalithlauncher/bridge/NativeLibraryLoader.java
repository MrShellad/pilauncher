/*
 * OreLauncher Android Native Runtime Library Loader
 *
 * License: GNU GPL v3.0-only
 * Attribution: Adapted from ZalithLauncher 2
 * (https://github.com/ZalithLauncher/ZalithLauncher2, GNU GPL v3.0).
 */
package com.movtery.zalithlauncher.bridge;

import androidx.annotation.Keep;

@Keep
public final class NativeLibraryLoader {
    private static volatile boolean driverHelperLoaded = false;
    private static volatile boolean byteHookLoaded = false;
    private static volatile boolean exitHookLoaded = false;
    private static volatile boolean pojavLoaded = false;
    private static volatile boolean pojavAwtLoaded = false;

    private NativeLibraryLoader() {}

    public static boolean isPojavLoaded() {
        return pojavLoaded;
    }

    public static boolean isExitHookLoaded() {
        return exitHookLoaded;
    }

    public static boolean isPojavAwtLoaded() {
        return pojavAwtLoaded;
    }

    public static synchronized void loadDriverHelperLib() {
        if (driverHelperLoaded) return;
        System.loadLibrary("driver_helper");
        driverHelperLoaded = true;
    }

    public static synchronized void loadPojavLib() {
        if (pojavLoaded) return;
        loadDriverHelperLib();
        System.loadLibrary("pojavexec");
        pojavLoaded = true;
    }

    public static synchronized void loadExitHookLib() {
        if (exitHookLoaded) return;
        loadPojavLib();
        if (!byteHookLoaded) {
            System.loadLibrary("bytehook");
            byteHookLoaded = true;
        }
        System.loadLibrary("exithook");
        exitHookLoaded = true;
    }

    public static synchronized void loadPojavAWTLib() {
        if (pojavAwtLoaded) return;
        System.loadLibrary("pojavexec_awt");
        pojavAwtLoaded = true;
    }
}
