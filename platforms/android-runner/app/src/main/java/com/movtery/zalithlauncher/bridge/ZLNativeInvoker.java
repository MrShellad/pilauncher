/*
 * OreLauncher Android Native Exit & Clipboard Invoker
 *
 * License: GNU GPL v3.0-only
 * Attribution: JNI callback signatures adapted from ZalithLauncher 2
 * (https://github.com/ZalithLauncher/ZalithLauncher2, GNU GPL v3.0),
 * routed cleanly to OreLauncher's GameActivity lifecycle & Android clipboard.
 */
package com.movtery.zalithlauncher.bridge;

import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.os.Handler;
import android.os.Looper;
import androidx.annotation.Keep;

@Keep
public final class ZLNativeInvoker {
    public interface ExitHandler {
        void onJvmExit(int exitCode, boolean isSignal);
    }

    private static volatile Context sAppContext;
    private static volatile ExitHandler sExitHandler;
    private static final Handler MAIN = new Handler(Looper.getMainLooper());

    private ZLNativeInvoker() {}

    public static void bindHost(Context appContext, ExitHandler exitHandler) {
        sAppContext = appContext.getApplicationContext();
        sExitHandler = exitHandler;
    }

    @Keep
    public static void openLink(String link) {
        Context ctx = sAppContext;
        if (ctx == null || link == null || link.isEmpty()) return;
        MAIN.post(() -> {
            try {
                Intent intent = new Intent(Intent.ACTION_VIEW, Uri.parse(link));
                intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                ctx.startActivity(intent);
            } catch (Exception ignored) {
                // Ignore unresolvable in-game URLs.
            }
        });
    }

    @Keep
    public static void querySystemClipboard() {
        Context ctx = sAppContext;
        if (ctx == null) {
            ZLBridge.clipboardReceived(null, null);
            return;
        }
        MAIN.post(() -> {
            ClipboardManager cm = (ClipboardManager) ctx.getSystemService(Context.CLIPBOARD_SERVICE);
            ClipData clip = cm != null ? cm.getPrimaryClip() : null;
            if (clip == null || clip.getItemCount() == 0) {
                ZLBridge.clipboardReceived(null, null);
                return;
            }
            CharSequence text = clip.getItemAt(0).getText();
            ZLBridge.clipboardReceived(text != null ? text.toString() : null, "plain");
        });
    }

    @Keep
    public static void putClipboardData(String data, String mimeType) {
        Context ctx = sAppContext;
        if (ctx == null || data == null) return;
        MAIN.post(() -> {
            ClipboardManager cm = (ClipboardManager) ctx.getSystemService(Context.CLIPBOARD_SERVICE);
            if (cm == null) return;
            ClipData clip = "text/html".equals(mimeType)
                    ? ClipData.newHtmlText("OreLauncher", data, data)
                    : ClipData.newPlainText("OreLauncher", data);
            cm.setPrimaryClip(clip);
        });
    }

    @Keep
    public static void jvmExit(int exitCode, boolean isSignal) {
        ExitHandler handler = sExitHandler;
        sExitHandler = null;
        if (handler != null) {
            handler.onJvmExit(exitCode, isSignal);
        }
    }
}
