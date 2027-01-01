/*
 * OreLauncher Android CriticalNative Probe Stub
 *
 * License: GNU GPL v3.0-only
 * Attribution: Adapted from PojavLauncher (GNU GPL v3.0) & ZalithLauncher 2 (GNU GPL v3.0).
 */
package com.movtery.zalithlauncher.game.input;

import androidx.annotation.Keep;
import dalvik.annotation.optimization.CriticalNative;

@Keep
public final class CriticalNativeTest {
    private CriticalNativeTest() {}

    @Keep
    @CriticalNative
    public static native void testCriticalNative(int arg0, int arg1);

    @Keep
    public static void invokeTest() {
        testCriticalNative(0, 0);
    }
}
