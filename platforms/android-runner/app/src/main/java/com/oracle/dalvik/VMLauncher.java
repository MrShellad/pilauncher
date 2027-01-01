/*
 * OreLauncher Android OpenJDK VMLauncher JNI Bridge
 *
 * License: GNU GPL v3.0-only
 * Attribution: Adapted from PojavLauncher (GNU GPL v3.0) & ZalithLauncher 2
 * (https://github.com/ZalithLauncher/ZalithLauncher2, GNU GPL v3.0).
 * Package/class name is required by libpojavexec.so's JNI symbol
 * `Java_com_oracle_dalvik_VMLauncher_launchJVM`.
 */
package com.oracle.dalvik;

import androidx.annotation.Keep;

@Keep
public final class VMLauncher {
    private VMLauncher() {}

    @Keep
    public static native int launchJVM(String[] args);
}
