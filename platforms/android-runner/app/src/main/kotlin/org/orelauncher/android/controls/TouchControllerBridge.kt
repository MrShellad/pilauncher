/*
 * OreLauncher TouchController Proxy Protocol Bridge (Phase 5.1)
 *
 * License: GNU GPL v3.0-only (Copyright (c) OreLauncher Contributors)
 *
 * Attribution:
 * Implements the open TouchController Proxy local-socket multi-touch packet format
 * (https://github.com/TouchController/TouchController) so Minecraft instances with the
 * TouchController mod receive native Bedrock-style touch gestures automatically.
 */
package org.orelauncher.android.controls

import android.net.LocalSocket
import android.net.LocalSocketAddress
import android.util.Log
import android.view.MotionEvent
import java.io.DataOutputStream
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Streams raw Android multi-touch pointer events (`ADD_POINTER` / `REMOVE_POINTER` /
 * `CLEAR_POINTER`) to an active `TouchController` mod proxy socket when enabled.
 */
class TouchControllerBridge(
    private val socketName: String = DEFAULT_SOCKET_NAME,
) {
    private val executor = Executors.newSingleThreadExecutor()
    private val connected = AtomicBoolean(false)

    @Volatile
    private var socket: LocalSocket? = null

    @Volatile
    private var out: DataOutputStream? = null

    fun isActive(): Boolean = connected.get()

    fun tryConnectAsync() {
        executor.execute {
            runCatching {
                val sock = LocalSocket()
                sock.connect(LocalSocketAddress(socketName, LocalSocketAddress.Namespace.ABSTRACT))
                socket = sock
                out = DataOutputStream(sock.outputStream)
                connected.set(true)
                Log.i(TAG, "Connected to TouchController proxy socket '$socketName'")
            }.onFailure {
                connected.set(false)
            }
        }
    }

    fun dispatchTouchEvent(event: MotionEvent, surfaceWidth: Int, surfaceHeight: Int): Boolean {
        if (!connected.get() || surfaceWidth <= 0 || surfaceHeight <= 0) return false
        val w = surfaceWidth.toFloat()
        val h = surfaceHeight.toFloat()

        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> {
                val idx = event.actionIndex
                sendAddPointer(event.getPointerId(idx), event.getX(idx) / w, event.getY(idx) / h)
            }
            MotionEvent.ACTION_MOVE -> {
                for (i in 0 until event.pointerCount) {
                    sendAddPointer(event.getPointerId(i), event.getX(i) / w, event.getY(i) / h)
                }
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> {
                val idx = event.actionIndex
                sendRemovePointer(event.getPointerId(idx))
            }
            MotionEvent.ACTION_CANCEL -> sendClearPointers()
        }
        return true
    }

    fun close() {
        connected.set(false)
        runCatching { out?.close() }
        runCatching { socket?.close() }
        out = null
        socket = null
        executor.shutdownNow()
    }

    private fun sendAddPointer(pointerId: Int, normX: Float, normY: Float) {
        executor.execute {
            writePacket {
                it.writeInt(MSG_ADD_POINTER)
                it.writeInt(pointerId)
                it.writeFloat(normX.coerceIn(0f, 1f))
                it.writeFloat(normY.coerceIn(0f, 1f))
            }
        }
    }

    private fun sendRemovePointer(pointerId: Int) {
        executor.execute {
            writePacket {
                it.writeInt(MSG_REMOVE_POINTER)
                it.writeInt(pointerId)
            }
        }
    }

    private fun sendClearPointers() {
        executor.execute {
            writePacket {
                it.writeInt(MSG_CLEAR_POINTER)
            }
        }
    }

    private fun writePacket(block: (DataOutputStream) -> Unit) {
        val stream = out ?: return
        runCatching {
            block(stream)
            stream.flush()
        }.onFailure {
            connected.set(false)
            runCatching { socket?.close() }
            out = null
            socket = null
        }
    }

    companion object {
        private const val TAG = "OreTouchController"
        const val DEFAULT_SOCKET_NAME = "OreLauncherTouchController"
        private const val MSG_ADD_POINTER = 1
        private const val MSG_REMOVE_POINTER = 2
        private const val MSG_CLEAR_POINTER = 3
    }
}
