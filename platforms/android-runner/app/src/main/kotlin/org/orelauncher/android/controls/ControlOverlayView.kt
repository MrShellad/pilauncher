/*
 * OreLauncher Android MCPE-Style Virtual Touch Controls Overlay
 *
 * License: GNU GPL v3.0-only (Copyright (c) OreLauncher Contributors)
 */
package org.orelauncher.android.controls

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Rect
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.util.TypedValue
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.WindowInsets
import android.widget.FrameLayout
import android.widget.TextView
import com.movtery.zalithlauncher.game.sdl.SdlBridge
import org.libsdl.app.SDLActivity
import java.io.File
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.min
import kotlin.math.roundToInt

/**
 * Dual-mode MCPE-style virtual touch control overlay hosted above `GameActivity`'s `TextureView`:
 *
 * - **Menu mode (`!isGameplayActive()`)**:
 *   - Proven hover-then-click Direct Touch (no PC mouse arrow by default): finger down moves cursor
 *     immediately; tap release fires a 35ms held left-click; dragging > 14dp holds left mouse for
 *     sliders, scrollbars, and inventory item splitting.
 *   - Minimal top-left bar (`ESC/Back`, `Keyboard`, `Mouse` toggle, `触控` manual gameplay HUD toggle, `⚙`).
 *
 * - **Gameplay mode (`isGameplayActive()`)**:
 *   - Clean MCPE rounded-square translucent HUD (matching modern Bedrock/Starling ergonomics):
 *     - Top-center: `视角(F5)` · `聊天(T+IME)` · `暂停(ESC)` · `⚙操控` · `F3`
 *     - Bottom-left: MCPE rounded-square Joystick (or Classic D-Pad)
 *     - Bottom-right: Jump · Use(crosshair) · Attack(sword) · Sprint(`>>`) · Sneak · Inventory(`...`)
 *     - Bottom-center: Transparent 1–9 Hotbar touch strip
 *   - Look-while-interacting when holding Attack/Use.
 *   - Automatic 300ms grab-state reconciliation (`CallbackBridge.isGrabbing` + SDL relative mouse).
 */
@SuppressLint("ViewConstructor")
class ControlOverlayView(
    context: Context,
    private val sink: ControlSink,
    initialLayout: ControlLayout,
    private val layoutFile: File? = null,
    private val onRequestChatIme: () -> Unit,
    private val onTouchActivity: () -> Unit = {},
) : FrameLayout(context) {

    private var layout: ControlLayout = initialLayout
    private val safeInsets = Rect()

    private var hiddenForGamepad = false
    private var virtualMouseEnabled = false
    private var showHudInMenu = false
    private var lastObservedGrabbed = false
    private var sneaking = false
    private var sprintingToggle = false

    // Menu joystick analog cursor driver (active only when `!isGameGrabbed() && showHudInMenu`)
    private var menuJoyNormX = 0f
    private var menuJoyNormY = 0f
    private var menuCursorLoopRunning = false

    // Subtle tap-ring feedback for direct menu touch + optional diagnostics counter
    private var tapRingX = -1f
    private var tapRingY = -1f
    private var tapRingUntilMs = 0L
    private var diagTapCount = 0
    private lateinit var diagBadgeView: TextView

    // Bottom-most full-screen touch/camera receiver (Child #0) so Android's ViewGroup
    // motion-event splitting cleanly dispatches simultaneous multi-touch pointers to
    // Joystick/D-Pad + Camera Look + Action Buttons independently.
    private lateinit var touchSurfaceView: View

    // Menu-mode views (clean MCBE touch bar: ESC, Keyboard, Control Hub — no default mouse bar)
    private val menuViews = mutableListOf<View>()
    private lateinit var menuEscBtn: McpeIconButtonView
    private lateinit var menuImeBtn: McpeIconButtonView
    private lateinit var menuHubBtn: McpeIconButtonView
    private lateinit var menuRightClickBtn: McpeIconButtonView

    // Gameplay-mode views
    private val gameplayViews = mutableListOf<View>()
    private lateinit var gameCameraBtn: McpeIconButtonView
    private lateinit var gameChatBtn: McpeIconButtonView
    private lateinit var gamePauseBtn: McpeIconButtonView
    private lateinit var gameHubBtn: McpeIconButtonView
    private lateinit var gameF3Btn: McpeIconButtonView
    private lateinit var gameBackToMenuTouchBtn: McpeIconButtonView

    private lateinit var joystickView: McpeJoystickView
    private lateinit var dpadView: McpeDpadView
    private lateinit var attackBtn: McpeIconButtonView
    private lateinit var useBtn: McpeIconButtonView
    private lateinit var jumpBtn: McpeIconButtonView
    private lateinit var sneakBtn: McpeIconButtonView
    private lateinit var sprintBtn: McpeIconButtonView
    private lateinit var invBtn: McpeIconButtonView
    private lateinit var hotbarStrip: HotbarTouchStripView

    private val customButtons = mutableListOf<Pair<VirtualControlButton, TextView>>()
    private val toggledCustomIds = mutableSetOf<String>()

    private var hubSheet: ControlHubSheet? = null
    private var editorOverlay: ControlLayoutEditorOverlay? = null

    // Background touch tracking (on touchSurfaceView, independent from joystick/buttons)
    private var lookPointerId = MotionEvent.INVALID_POINTER_ID
    private var lastLookX = 0f
    private var lastLookY = 0f
    private var downLookX = 0f
    private var downLookY = 0f
    private var downTimestampMs = 0L
    private var directMenuDragHeld = false
    private var directMenuScrolling = false
    private var directMenuLongPressFired = false
    private var menuScrollAccumY = 0f
    private var tapHoldMiningActive = false

    // Look-while-interacting per action button (isolated by pointerId so multi-touch never cross-talks)
    private var attackPointerId = MotionEvent.INVALID_POINTER_ID
    private var attackLookLastX = 0f
    private var attackLookLastY = 0f
    private var usePointerId = MotionEvent.INVALID_POINTER_ID
    private var useLookLastX = 0f
    private var useLookLastY = 0f

    // Optional virtual mouse cursor (only drawn when `!isGameplayActive() && virtualMouseEnabled`)
    private var cursorViewX = -1f
    private var cursorViewY = -1f

    private val cursorFillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.WHITE
        style = Paint.Style.FILL
    }
    private val cursorStrokePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.rgb(18, 19, 22)
        style = Paint.Style.STROKE
        strokeWidth = 3f
        strokeJoin = Paint.Join.ROUND
    }
    private val tapRingPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.argb(200, 255, 255, 255)
        style = Paint.Style.STROKE
        strokeWidth = 4f
    }
    private val cursorPath = Path()

    private val clearTapRingRunnable = Runnable {
        tapRingUntilMs = 0L
        invalidate()
    }

    private val menuCursorTick = object : Runnable {
        override fun run() {
            if (!isAttachedToWindow || isGameGrabbed() || (abs(menuJoyNormX) < 0.08f && abs(menuJoyNormY) < 0.08f)) {
                menuCursorLoopRunning = false
                return
            }
            val vw = width.coerceAtLeast(1).toFloat()
            val vh = height.coerceAtLeast(1).toFloat()
            if (cursorViewX < 0f || cursorViewY < 0f) {
                cursorViewX = vw * 0.5f
                cursorViewY = vh * 0.5f
            }
            val speedPx = dp(10).toFloat()
            cursorViewX = (cursorViewX + menuJoyNormX * speedPx).coerceIn(0f, vw)
            cursorViewY = (cursorViewY + menuJoyNormY * speedPx).coerceIn(0f, vh)
            dispatchCursorFromViewCoords(cursorViewX, cursorViewY)
            invalidate()
            postOnAnimation(this)
        }
    }

    private val menuLongPressRunnable = Runnable {
        if (lookPointerId != MotionEvent.INVALID_POINTER_ID
            && !isGameGrabbed()
            && !virtualMouseEnabled
            && !directMenuDragHeld
            && !directMenuScrolling
        ) {
            directMenuLongPressFired = true
            dispatchMenuClickAtViewCoords(GlfwCodes.MOUSE_BUTTON_RIGHT, downLookX, downLookY)
            showTapRing(downLookX, downLookY)
        }
    }

    private val tapHoldMineRunnable = Runnable {
        if (lookPointerId != MotionEvent.INVALID_POINTER_ID
            && isGameGrabbed()
            && layout.preset == TouchControlPreset.JOYSTICK_TAP
            && !tapHoldMiningActive
        ) {
            tapHoldMiningActive = true
            sink.sendMouseButton(GlfwCodes.MOUSE_BUTTON_LEFT, true)
        }
    }

    // Periodic grab-state reconciliation so MCPE HUD never gets stuck out of sync with SDL3/GLFW.
    private val grabSyncRunnable = object : Runnable {
        override fun run() {
            if (!isAttachedToWindow) return
            val grabbed = isGameGrabbed()
            if (grabbed != lastObservedGrabbed) {
                onGrabStateChanged()
            } else if (layout.showInputDiagnostics) {
                updateDiagnosticsText()
            }
            postDelayed(this, 300L)
        }
    }

    init {
        isClickable = false
        isFocusable = false
        isMotionEventSplittingEnabled = true
        setWillNotDraw(false)
        buildControls()
        applyLayoutState()
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow()
        removeCallbacks(grabSyncRunnable)
        postDelayed(grabSyncRunnable, 300L)
    }

    override fun onDetachedFromWindow() {
        removeCallbacks(grabSyncRunnable)
        removeCallbacks(tapHoldMineRunnable)
        removeCallbacks(menuLongPressRunnable)
        removeCallbacks(clearTapRingRunnable)
        menuCursorLoopRunning = false
        super.onDetachedFromWindow()
    }

    /** True ONLY when Minecraft itself has grabbed the cursor (3D gameplay look mode). */
    private fun isGameGrabbed(): Boolean {
        if (sink.isCursorGrabbed()) return true
        return runCatching { SDLActivity.isRelativeMouseEnabled() }.getOrDefault(false)
    }

    /** True when virtual joystick & action buttons should be rendered on screen. */
    private fun shouldShowHudControls(): Boolean = isGameGrabbed() || showHudInMenu

    fun onGrabStateChanged() {
        val grabbed = isGameGrabbed()
        lastObservedGrabbed = grabbed
        removeCallbacks(menuLongPressRunnable)
        if (grabbed) {
            showHudInMenu = false
            menuCursorLoopRunning = false
            menuJoyNormX = 0f
            menuJoyNormY = 0f
            directMenuScrolling = false
            directMenuLongPressFired = false
            if (directMenuDragHeld) {
                directMenuDragHeld = false
                sink.sendMouseButton(GlfwCodes.MOUSE_BUTTON_LEFT, false)
            }
            virtualMouseEnabled = false
        } else {
            cancelTapHoldMining()
            updateMovementKeys(false, false, false, false, false)
            setSneakState(false)
            setSprintToggleState(false)
            if (cursorViewX < 0f && width > 0 && height > 0) {
                cursorViewX = width * 0.5f
                cursorViewY = height * 0.5f
            }
        }
        updateVisibilityForCurrentMode()
        updateDiagnosticsText()
        requestLayout()
        invalidate()
    }

    fun setAutoHiddenForGamepad(hidden: Boolean) {
        if (hiddenForGamepad == hidden) return
        hiddenForGamepad = hidden
        updateVisibilityForCurrentMode()
        invalidate()
    }

    private fun openControlHub() {
        if (hubSheet != null || editorOverlay != null) return
        updateMovementKeys(false, false, false, false, false)
        cancelTapHoldMining()
        val sheet = ControlHubSheet(
            context = context,
            initialLayout = layout,
            initialVirtualMouse = virtualMouseEnabled,
            initialPreviewHudInMenu = showHudInMenu,
            onLayoutChanged = { updated ->
                layout = updated
                layoutFile?.let { file -> runCatching { ControlLayoutCodec.save(file, updated) } }
                applyLayoutState()
            },
            onVirtualMouseChanged = { enabled ->
                virtualMouseEnabled = enabled
                if (enabled && cursorViewX < 0f && width > 0 && height > 0) {
                    cursorViewX = width * 0.5f
                    cursorViewY = height * 0.5f
                    dispatchCursorFromViewCoords(cursorViewX, cursorViewY)
                }
                updateVisibilityForCurrentMode()
                invalidate()
            },
            onPreviewHudInMenuChanged = { preview ->
                showHudInMenu = preview
                if (!preview) {
                    menuCursorLoopRunning = false
                    menuJoyNormX = 0f
                    menuJoyNormY = 0f
                }
                onGrabStateChanged()
            },
            onOpenLayoutEditor = {
                hubSheet?.let { removeView(it) }
                hubSheet = null
                openLayoutEditor()
            },
            onDismiss = {
                hubSheet?.let { removeView(it) }
                hubSheet = null
            },
        )
        hubSheet = sheet
        addView(sheet, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT))
    }

    private fun openLayoutEditor() {
        if (editorOverlay != null) return
        updateMovementKeys(false, false, false, false, false)
        cancelTapHoldMining()
        val editor = ControlLayoutEditorOverlay(
            context = context,
            initialLayout = layout,
            safeInsets = Rect(safeInsets),
            onSave = { updated ->
                layout = updated
                layoutFile?.let { file -> runCatching { ControlLayoutCodec.save(file, updated) } }
                editorOverlay?.let { removeView(it) }
                editorOverlay = null
                rebuildCustomButtons()
                applyLayoutState()
            },
            onCancel = {
                editorOverlay?.let { removeView(it) }
                editorOverlay = null
                updateVisibilityForCurrentMode()
            },
        )
        editorOverlay = editor
        updateVisibilityForCurrentMode()
        addView(editor, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT))
    }

    private fun rebuildCustomButtons() {
        for ((_, view) in customButtons) {
            removeView(view)
        }
        customButtons.clear()
        toggledCustomIds.clear()
        for (spec in layout.buttons) {
            val btn = TextView(context).apply {
                text = spec.label
                gravity = Gravity.CENTER
                setTextColor(Color.WHITE)
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f)
                background = makeCustomButtonDrawable(active = false)
                setOnTouchListener { v, ev ->
                    onTouchActivity()
                    handleCustomButtonTouch(spec, v as TextView, ev)
                    true
                }
            }
            customButtons.add(spec to btn)
            addView(btn, LayoutParams(dp(spec.widthDp), dp(spec.heightDp)))
        }
    }

    private fun applyLayoutState() {
        alpha = layout.opacity.coerceIn(0.25f, 1.0f)
        joystickView.autoSprint = layout.autoSprintOnFullForward
        updateVisibilityForCurrentMode()
        updateDiagnosticsText()
        requestLayout()
        invalidate()
    }

    private fun updateVisibilityForCurrentMode() {
        diagBadgeView.visibility =
            if (layout.showInputDiagnostics && editorOverlay == null) View.VISIBLE else View.GONE
        if (hiddenForGamepad || editorOverlay != null) {
            menuViews.forEach { it.visibility = View.GONE }
            gameplayViews.forEach { it.visibility = View.GONE }
            customButtons.forEach { (_, v) -> v.visibility = View.GONE }
            return
        }

        val showHud = shouldShowHudControls()
        val grabbed = isGameGrabbed()
        if (!showHud) {
            gameplayViews.forEach { it.visibility = View.GONE }
            customButtons.forEach { (_, v) -> v.visibility = View.GONE }
            menuEscBtn.visibility = View.VISIBLE
            menuImeBtn.visibility = View.VISIBLE
            menuHubBtn.visibility = View.VISIBLE
            menuRightClickBtn.visibility = if (virtualMouseEnabled) View.VISIBLE else View.GONE
        } else {
            menuViews.forEach { it.visibility = View.GONE }
            gameCameraBtn.visibility = View.VISIBLE
            gameChatBtn.visibility = View.VISIBLE
            gamePauseBtn.visibility = View.VISIBLE
            gameHubBtn.visibility = View.VISIBLE
            gameF3Btn.visibility = View.VISIBLE
            gameBackToMenuTouchBtn.visibility = if (!grabbed && showHudInMenu) View.VISIBLE else View.GONE

            val isDpad = layout.preset == TouchControlPreset.CLASSIC_DPAD
            val isTap = layout.preset == TouchControlPreset.JOYSTICK_TAP

            joystickView.visibility = if (isDpad) View.GONE else View.VISIBLE
            dpadView.visibility = if (isDpad) View.VISIBLE else View.GONE

            jumpBtn.visibility = View.VISIBLE
            invBtn.visibility = View.VISIBLE
            sprintBtn.visibility = View.VISIBLE
            sneakBtn.visibility = if (isDpad) View.GONE else View.VISIBLE
            attackBtn.visibility = if (isTap) View.GONE else View.VISIBLE
            useBtn.visibility = if (isTap) View.GONE else View.VISIBLE
            hotbarStrip.visibility = if (layout.showHotbarTouchStrip) View.VISIBLE else View.GONE
            customButtons.forEach { (_, v) -> v.visibility = View.VISIBLE }
        }
    }

    override fun onApplyWindowInsets(insets: WindowInsets): WindowInsets {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            insets.displayCutout?.let { cutout ->
                safeInsets.set(
                    cutout.safeInsetLeft,
                    cutout.safeInsetTop,
                    cutout.safeInsetRight,
                    cutout.safeInsetBottom,
                )
            }
        }
        requestLayout()
        return super.onApplyWindowInsets(insets)
    }

    override fun onLayout(changed: Boolean, left: Int, top: Int, right: Int, bottom: Int) {
        super.onLayout(changed, left, top, right, bottom)
        val wTotal = (right - left).coerceAtLeast(1)
        val hTotal = (bottom - top).coerceAtLeast(1)
        if (cursorViewX < 0f || cursorViewY < 0f) {
            cursorViewX = wTotal * 0.5f
            cursorViewY = hTotal * 0.5f
        }

        val s = layout.controlScale.coerceIn(0.70f, 1.40f)
        val uLeft = safeInsets.left + dp(10)
        val uTop = safeInsets.top + dp(8)
        val uRight = (wTotal - safeInsets.right - dp(10)).coerceAtLeast(uLeft + 1)
        val uBottom = (hTotal - safeInsets.bottom - dp(10)).coerceAtLeast(uTop + 1)
        val usableW = (uRight - uLeft).coerceAtLeast(1)
        val usableH = (uBottom - uTop).coerceAtLeast(1)

        // 0. Full-screen bottom-most multi-touch camera/menu surface
        touchSurfaceView.layout(0, 0, wTotal, hTotal)

        // 1. Menu-mode ultra-clean MCBE top-left bar (ESC, Keyboard, Settings — no mouse clutter)
        val topBtnSize = dp(36)
        val topGap = dp(6)
        val pillW = dp(52)
        var mx = uLeft
        for (btn in listOf(menuEscBtn, menuImeBtn, menuHubBtn)) {
            btn.layout(mx, uTop, mx + topBtnSize, uTop + topBtnSize)
            mx += topBtnSize + topGap
        }

        val rcW = dp(56)
        val rcH = dp(42)
        menuRightClickBtn.layout(
            uRight - rcW - dp(8),
            uBottom - rcH - dp(24),
            uRight - dp(8),
            uBottom - dp(24),
        )

        // 2. Gameplay-mode top-center 5-icon bar (Starling/MCPE style) + optional left exit-override chip
        val gameTopButtons = listOf(gameCameraBtn, gameChatBtn, gamePauseBtn, gameHubBtn, gameF3Btn)
        val barTotalW = gameTopButtons.size * topBtnSize + (gameTopButtons.size - 1) * topGap
        var gx = ((uLeft + uRight) - barTotalW) / 2
        for (btn in gameTopButtons) {
            btn.layout(gx, uTop, gx + topBtnSize, uTop + topBtnSize)
            gx += topBtnSize + topGap
        }
        gameBackToMenuTouchBtn.layout(uLeft, uTop, uLeft + pillW, uTop + topBtnSize)

        fun layoutBuiltin(view: View, id: String, baseW: Int, baseH: Int, defLeft: Int, defTop: Int) {
            val placement = layout.widgetPlacements[id]
            val localScale = placement?.scale?.coerceIn(0.60f, 1.60f) ?: 1.0f
            val bw = (baseW * localScale).toInt().coerceAtLeast(dp(34))
            val bh = (baseH * localScale).toInt().coerceAtLeast(dp(32))
            val l = if (placement != null) {
                uLeft + (usableW * placement.xFraction).toInt()
            } else {
                defLeft
            }.coerceIn(uLeft, (uRight - bw).coerceAtLeast(uLeft))
            val t = if (placement != null) {
                uTop + (usableH * placement.yFraction).toInt()
            } else {
                defTop
            }.coerceIn(uTop, (uBottom - bh).coerceAtLeast(uTop))
            view.layout(l, t, l + bw, t + bh)
        }

        // 3. Bottom-left MCPE Joystick / Classic D-Pad
        val joySize = dp((138 * s).toInt())
        val leftPadX = uLeft + dp(18)
        val leftPadY = (uBottom - dp(16) - joySize).coerceAtLeast(uTop + topBtnSize + dp(8))
        layoutBuiltin(joystickView, BuiltinWidgetIds.JOYSTICK, joySize, joySize, leftPadX, leftPadY)

        val dpadSize = dp((150 * s).toInt())
        val dpadY = (uBottom - dp(12) - dpadSize).coerceAtLeast(uTop + topBtnSize + dp(8))
        layoutBuiltin(dpadView, BuiltinWidgetIds.DPAD, dpadSize, dpadSize, leftPadX, dpadY)

        // 4. Bottom-right Starling/MCPE rounded-square action cluster
        val primarySize = dp((58 * s).toInt())
        val secondarySize = dp((46 * s).toInt())
        val invSize = dp((40 * s).toInt())
        val gap = dp((12 * s).toInt())

        val jumpRight = uRight - dp(18)
        val jumpBottom = uBottom - dp(18)
        layoutBuiltin(jumpBtn, BuiltinWidgetIds.JUMP, primarySize, primarySize, jumpRight - primarySize, jumpBottom - primarySize)

        val useRight = jumpRight
        val useBottom = jumpBottom - primarySize - gap - dp(10)
        layoutBuiltin(useBtn, BuiltinWidgetIds.USE, primarySize, primarySize, useRight - primarySize, useBottom - primarySize)

        val atkRight = useRight - primarySize - gap - dp(16)
        val atkBottom = useBottom + dp(26)
        layoutBuiltin(attackBtn, BuiltinWidgetIds.ATTACK, primarySize, primarySize, atkRight - primarySize, atkBottom - primarySize)

        val sneakRight = jumpRight - primarySize - gap - dp(14)
        val sneakBottom = jumpBottom + dp(2)
        layoutBuiltin(sneakBtn, BuiltinWidgetIds.SNEAK, secondarySize, secondarySize, sneakRight - secondarySize, sneakBottom - secondarySize)

        val sprintRight = atkRight - primarySize - gap
        val sprintBottom = atkBottom + dp(24)
        layoutBuiltin(sprintBtn, BuiltinWidgetIds.SPRINT, secondarySize, secondarySize, sprintRight - secondarySize, sprintBottom - secondarySize)

        val invRight = sprintRight - dp(2)
        val invBottom = uBottom - dp(4)
        layoutBuiltin(invBtn, BuiltinWidgetIds.INVENTORY, invSize, invSize, invRight - invSize, invBottom - invSize)

        // 5. Bottom-center 1–9 Hotbar Touch Strip
        val hotbarW = min((usableW * 0.44f).toInt(), dp(360))
        val hotbarH = dp(42)
        val hotbarLeft = ((uLeft + uRight) - hotbarW) / 2
        val hotbarBottom = uBottom - dp(2)
        layoutBuiltin(hotbarStrip, BuiltinWidgetIds.HOTBAR, hotbarW, hotbarH, hotbarLeft, hotbarBottom - hotbarH)

        // 6. Optional custom buttons
        for ((spec, view) in customButtons) {
            val bw = dp((spec.widthDp * s).toInt())
            val bh = dp((spec.heightDp * s).toInt())
            val bx = uLeft + (usableW * spec.xFraction).toInt().coerceIn(0, (usableW - bw).coerceAtLeast(0))
            val by = uTop + (usableH * spec.yFraction).toInt().coerceIn(0, (usableH - bh).coerceAtLeast(0))
            view.layout(bx, by, bx + bw, by + bh)
        }

        // 7. Optional top-right diagnostics pill & full-screen overlays
        val diagW = min(dp(290), usableW)
        val diagH = dp(24)
        diagBadgeView.layout(uRight - diagW, uTop, uRight, uTop + diagH)
        hubSheet?.layout(0, 0, wTotal, hTotal)
        editorOverlay?.layout(0, 0, wTotal, hTotal)
    }

    override fun dispatchDraw(canvas: Canvas) {
        super.dispatchDraw(canvas)
        val grabbed = isGameGrabbed()
        if (!hiddenForGamepad && !grabbed && (virtualMouseEnabled || showHudInMenu) && cursorViewX >= 0f && cursorViewY >= 0f) {
            drawVirtualCursor(canvas, cursorViewX, cursorViewY)
        }
        if (!grabbed && tapRingX >= 0f && tapRingY >= 0f && System.currentTimeMillis() < tapRingUntilMs) {
            canvas.drawCircle(tapRingX, tapRingY, dp(14).toFloat(), tapRingPaint)
        }
    }

    private fun drawVirtualCursor(canvas: Canvas, x: Float, y: Float) {
        val s = dp(18).toFloat()
        cursorPath.reset()
        cursorPath.moveTo(x, y)
        cursorPath.lineTo(x, y + s)
        cursorPath.lineTo(x + s * 0.30f, y + s * 0.72f)
        cursorPath.lineTo(x + s * 0.52f, y + s * 1.12f)
        cursorPath.lineTo(x + s * 0.68f, y + s * 1.04f)
        cursorPath.lineTo(x + s * 0.46f, y + s * 0.65f)
        cursorPath.lineTo(x + s * 0.80f, y + s * 0.62f)
        cursorPath.close()
        canvas.drawPath(cursorPath, cursorFillPaint)
        canvas.drawPath(cursorPath, cursorStrokePaint)
    }

    private fun toGameCoords(vx: Float, vy: Float): Pair<Float, Float> {
        val vw = width.coerceAtLeast(1).toFloat()
        val vh = height.coerceAtLeast(1).toFloat()
        val gx = (vx / vw) * sink.windowWidth().toFloat()
        val gy = (vy / vh) * sink.windowHeight().toFloat()
        return gx to gy
    }

    private fun dispatchCursorFromViewCoords(vx: Float, vy: Float) {
        val (gx, gy) = toGameCoords(vx, vy)
        sink.sendCursorPos(gx, gy)
        if (layout.showInputDiagnostics) updateDiagnosticsText()
    }

    private fun dispatchMenuClickAtViewCoords(button: Int, vx: Float, vy: Float) {
        val (gx, gy) = toGameCoords(vx, vy)
        diagTapCount++
        sink.sendMouseClickAt(button, gx, gy)
        if (layout.showInputDiagnostics) updateDiagnosticsText()
    }

    private fun showTapRing(vx: Float, vy: Float) {
        tapRingX = vx
        tapRingY = vy
        tapRingUntilMs = System.currentTimeMillis() + 260L
        removeCallbacks(clearTapRingRunnable)
        postDelayed(clearTapRingRunnable, 270L)
        invalidate()
    }

    private fun updateDiagnosticsText() {
        if (!::diagBadgeView.isInitialized || !layout.showInputDiagnostics) return
        val sdlOn = runCatching { SdlBridge.getSdlEnabled() }.getOrDefault(false)
        val grab = isGameGrabbed()
        diagBadgeView.text =
            "SDL=${if (sdlOn) "ON" else "OFF"} | Grab=${if (grab) 1 else 0} | " +
                "${sink.windowWidth()}x${sink.windowHeight()} | " +
                "Cur=${sink.cursorX().roundToInt()},${sink.cursorY().roundToInt()} | Tap#$diagTapCount"
    }

    private fun sendLookDeltaFromViewDelta(dx: Float, dy: Float) {
        val scaleX = sink.windowWidth().toFloat() / width.coerceAtLeast(1).toFloat()
        val scaleY = sink.windowHeight().toFloat() / height.coerceAtLeast(1).toFloat()
        val sens = layout.lookSensitivity.coerceIn(0.4f, 2.5f) * 1.15f
        sink.sendCursorDelta(dx * scaleX * sens, dy * scaleY * sens)
    }

    private fun sendHeldClick(button: Int) {
        sink.sendMouseButton(button, true)
        postDelayed({ sink.sendMouseButton(button, false) }, 45L)
    }

    private fun sendHeldKey(glfwKey: Int) {
        sink.sendKey(glfwKey, pressed = true)
        postDelayed({ sink.sendKey(glfwKey, pressed = false) }, 35L)
    }

    private fun cancelTapHoldMining() {
        removeCallbacks(tapHoldMineRunnable)
        if (tapHoldMiningActive) {
            tapHoldMiningActive = false
            sink.sendMouseButton(GlfwCodes.MOUSE_BUTTON_LEFT, false)
        }
    }

    private fun handleBackgroundTouch(event: MotionEvent): Boolean {
        if (hiddenForGamepad && event.actionMasked == MotionEvent.ACTION_DOWN) {
            onTouchActivity()
            setAutoHiddenForGamepad(false)
        }
        // Input semantics depend STRICTLY on real game cursor grab, never on menu HUD preview toggle!
        return if (!isGameGrabbed()) handleMenuTouch(event) else handleGameplayTouch(event)
    }

    private fun handleMenuTouch(event: MotionEvent): Boolean {
        if (!virtualMouseEnabled) {
            // Native MCBE-style Direct Touch for Main Menu / World List / Options / Inventory:
            // - Tap: instant cursor positioning + subtle ring -> reliable cross-frame left click.
            // - Vertical swipe (>16dp): emits mouse wheel scroll so lists scroll natively with 1 finger.
            // - Horizontal drag (>14dp): holds left mouse for FOV/Volume sliders & inventory drag.
            // - Stationary long-press (380ms): triggers right-click (half-stack/single-item placement).
            when (event.actionMasked) {
                MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> {
                    if (lookPointerId == MotionEvent.INVALID_POINTER_ID) {
                        val idx = event.actionIndex
                        lookPointerId = event.getPointerId(idx)
                        val x = event.getX(idx)
                        val y = event.getY(idx)
                        downLookX = x
                        downLookY = y
                        lastLookX = x
                        lastLookY = y
                        downTimestampMs = event.eventTime
                        directMenuDragHeld = false
                        directMenuScrolling = false
                        directMenuLongPressFired = false
                        menuScrollAccumY = 0f
                        cursorViewX = x
                        cursorViewY = y
                        dispatchCursorFromViewCoords(x, y)
                        showTapRing(x, y)
                        removeCallbacks(menuLongPressRunnable)
                        postDelayed(menuLongPressRunnable, 380L)
                    }
                    return true
                }
                MotionEvent.ACTION_MOVE -> {
                    val idx = event.findPointerIndex(lookPointerId)
                    if (idx >= 0) {
                        val x = event.getX(idx)
                        val y = event.getY(idx)
                        val dxTotal = x - downLookX
                        val dyTotal = y - downLookY
                        val stepY = y - lastLookY
                        lastLookX = x
                        lastLookY = y
                        if (!directMenuDragHeld && !directMenuScrolling && !directMenuLongPressFired) {
                            if (abs(dyTotal) > dp(16) && abs(dyTotal) > abs(dxTotal) * 1.15f) {
                                removeCallbacks(menuLongPressRunnable)
                                directMenuScrolling = true
                                dispatchCursorFromViewCoords(downLookX, downLookY)
                            } else if (hypot(dxTotal, dyTotal) > dp(14)) {
                                removeCallbacks(menuLongPressRunnable)
                                dispatchCursorFromViewCoords(downLookX, downLookY)
                                directMenuDragHeld = true
                                sink.sendMouseButton(GlfwCodes.MOUSE_BUTTON_LEFT, true)
                            }
                        }
                        if (directMenuScrolling) {
                            menuScrollAccumY += stepY
                            val scrollStepPx = dp(22).toFloat().coerceAtLeast(1f)
                            val notches = (menuScrollAccumY / scrollStepPx).toInt()
                            if (notches != 0) {
                                menuScrollAccumY -= notches * scrollStepPx
                                sink.sendScroll(0.0, notches.toDouble())
                            }
                        } else if (directMenuDragHeld) {
                            cursorViewX = x
                            cursorViewY = y
                            dispatchCursorFromViewCoords(x, y)
                        }
                    }
                    return true
                }
                MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP, MotionEvent.ACTION_CANCEL -> {
                    val idx = event.actionIndex
                    val isCancel = event.actionMasked == MotionEvent.ACTION_CANCEL
                    if (isCancel || event.getPointerId(idx) == lookPointerId) {
                        removeCallbacks(menuLongPressRunnable)
                        val trackedIdx = event.findPointerIndex(lookPointerId)
                        val upX = if (trackedIdx >= 0) event.getX(trackedIdx) else cursorViewX
                        val upY = if (trackedIdx >= 0) event.getY(trackedIdx) else cursorViewY
                        lookPointerId = MotionEvent.INVALID_POINTER_ID
                        cursorViewX = upX
                        cursorViewY = upY
                        if (directMenuDragHeld) {
                            dispatchCursorFromViewCoords(upX, upY)
                            directMenuDragHeld = false
                            sink.sendMouseButton(GlfwCodes.MOUSE_BUTTON_LEFT, false)
                        } else if (!directMenuScrolling && !directMenuLongPressFired && !isCancel) {
                            dispatchMenuClickAtViewCoords(GlfwCodes.MOUSE_BUTTON_LEFT, upX, upY)
                        }
                        directMenuScrolling = false
                        directMenuLongPressFired = false
                    }
                    return true
                }
            }
            return true
        }

        // Optional Virtual Mouse (touchpad relative movement + tap to left-click)
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> {
                val idx = event.actionIndex
                if (lookPointerId == MotionEvent.INVALID_POINTER_ID) {
                    lookPointerId = event.getPointerId(idx)
                    lastLookX = event.getX(idx)
                    lastLookY = event.getY(idx)
                    downLookX = lastLookX
                    downLookY = lastLookY
                    downTimestampMs = event.eventTime
                }
                return true
            }
            MotionEvent.ACTION_MOVE -> {
                val idx = event.findPointerIndex(lookPointerId)
                if (idx >= 0) {
                    val x = event.getX(idx)
                    val y = event.getY(idx)
                    val dx = x - lastLookX
                    val dy = y - lastLookY
                    lastLookX = x
                    lastLookY = y
                    cursorViewX = (cursorViewX + dx * 1.15f).coerceIn(0f, width.coerceAtLeast(1).toFloat())
                    cursorViewY = (cursorViewY + dy * 1.15f).coerceIn(0f, height.coerceAtLeast(1).toFloat())
                    dispatchCursorFromViewCoords(cursorViewX, cursorViewY)
                    invalidate()
                }
                return true
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP, MotionEvent.ACTION_CANCEL -> {
                val isCancel = event.actionMasked == MotionEvent.ACTION_CANCEL
                val idx = event.actionIndex
                if (isCancel || event.getPointerId(idx) == lookPointerId) {
                    if (!isCancel) {
                        val moved = hypot(event.getX(idx) - downLookX, event.getY(idx) - downLookY)
                        val duration = event.eventTime - downTimestampMs
                        if (moved < dp(16) && duration < 350L) {
                            dispatchMenuClickAtViewCoords(GlfwCodes.MOUSE_BUTTON_LEFT, cursorViewX, cursorViewY)
                        }
                    }
                    lookPointerId = MotionEvent.INVALID_POINTER_ID
                }
                return true
            }
        }
        return true
    }

    private fun handleGameplayTouch(event: MotionEvent): Boolean {
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> {
                val idx = event.actionIndex
                if (lookPointerId == MotionEvent.INVALID_POINTER_ID) {
                    lookPointerId = event.getPointerId(idx)
                    lastLookX = event.getX(idx)
                    lastLookY = event.getY(idx)
                    downLookX = lastLookX
                    downLookY = lastLookY
                    downTimestampMs = event.eventTime
                    tapHoldMiningActive = false
                    if (layout.preset == TouchControlPreset.JOYSTICK_TAP) {
                        removeCallbacks(tapHoldMineRunnable)
                        postDelayed(tapHoldMineRunnable, 220L)
                    }
                }
                return true
            }
            MotionEvent.ACTION_MOVE -> {
                val idx = event.findPointerIndex(lookPointerId)
                if (idx >= 0) {
                    val x = event.getX(idx)
                    val y = event.getY(idx)
                    val dx = x - lastLookX
                    val dy = y - lastLookY
                    lastLookX = x
                    lastLookY = y
                    if (!tapHoldMiningActive && hypot(x - downLookX, y - downLookY) > dp(14)) {
                        removeCallbacks(tapHoldMineRunnable)
                    }
                    sendLookDeltaFromViewDelta(dx, dy)
                }
                return true
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP, MotionEvent.ACTION_CANCEL -> {
                val isCancel = event.actionMasked == MotionEvent.ACTION_CANCEL
                val idx = event.actionIndex
                if (isCancel || event.getPointerId(idx) == lookPointerId) {
                    removeCallbacks(tapHoldMineRunnable)
                    if (tapHoldMiningActive) {
                        tapHoldMiningActive = false
                        sink.sendMouseButton(GlfwCodes.MOUSE_BUTTON_LEFT, false)
                    } else if (!isCancel) {
                        val moved = hypot(event.getX(idx) - downLookX, event.getY(idx) - downLookY)
                        val duration = event.eventTime - downTimestampMs
                        if (moved < dp(14) && duration < 240L) {
                            sendHeldClick(GlfwCodes.MOUSE_BUTTON_RIGHT)
                        }
                    }
                    lookPointerId = MotionEvent.INVALID_POINTER_ID
                }
                return true
            }
        }
        return true
    }

    @SuppressLint("ClickableViewAccessibility")
    private fun buildControls() {
        // ---- Child #0: Dedicated full-screen background touch/camera surface for true multi-touch ----
        touchSurfaceView = View(context).apply {
            isClickable = true
            isFocusable = false
            setOnTouchListener { _, ev -> handleBackgroundTouch(ev) }
        }
        addView(touchSurfaceView, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT))

        // ---- Menu-mode ultra-clean MCBE floating buttons (ESC, Keyboard, Control Hub) ----
        menuEscBtn = McpeIconButtonView(context, ControlIconKind.PAUSE) { v, ev ->
            handleMomentaryKey(v, ev, GlfwCodes.KEY_ESCAPE)
        }
        menuImeBtn = McpeIconButtonView(context, ControlIconKind.KEYBOARD) { v, ev ->
            handleSimpleTap(v, ev) { onRequestChatIme() }
        }
        menuHubBtn = McpeIconButtonView(context, ControlIconKind.SETTINGS) { v, ev ->
            handleSimpleTap(v, ev) { openControlHub() }
        }
        menuRightClickBtn = McpeIconButtonView(context, ControlIconKind.RIGHT_CLICK, labelText = "右键") { v, ev ->
            handleMouseButtonHold(v, ev, GlfwCodes.MOUSE_BUTTON_RIGHT, allowLookWhileHeld = false)
        }
        menuViews.addAll(listOf(menuEscBtn, menuImeBtn, menuHubBtn, menuRightClickBtn))
        menuViews.forEach { addView(it, LayoutParams(dp(40), dp(36))) }

        // ---- Gameplay-mode top-center MCPE utility strip ----
        gameCameraBtn = McpeIconButtonView(context, ControlIconKind.CAMERA) { v, ev ->
            handleMomentaryKey(v, ev, GlfwCodes.KEY_F5)
        }
        gameChatBtn = McpeIconButtonView(context, ControlIconKind.CHAT) { v, ev ->
            handleSimpleTap(v, ev) {
                sendHeldKey(GlfwCodes.KEY_T)
                onRequestChatIme()
            }
        }
        gamePauseBtn = McpeIconButtonView(context, ControlIconKind.PAUSE) { v, ev ->
            handleMomentaryKey(v, ev, GlfwCodes.KEY_ESCAPE)
        }
        gameHubBtn = McpeIconButtonView(context, ControlIconKind.SETTINGS) { v, ev ->
            handleSimpleTap(v, ev) { openControlHub() }
        }
        gameF3Btn = McpeIconButtonView(context, ControlIconKind.DEBUG_F3, labelText = "F3") { v, ev ->
            handleMomentaryKey(v, ev, GlfwCodes.KEY_F3)
        }
        gameBackToMenuTouchBtn = McpeIconButtonView(context, ControlIconKind.GAMEPAD_MODE, labelText = "收起") { v, ev ->
            handleSimpleTap(v, ev) {
                showHudInMenu = false
                menuCursorLoopRunning = false
                menuJoyNormX = 0f
                menuJoyNormY = 0f
                onGrabStateChanged()
            }
        }

        // ---- Left movement / menu-cursor joystick ----
        joystickView = McpeJoystickView(
            context = context,
            autoSprint = layout.autoSprintOnFullForward,
            onDirectionChanged = { w, a, s, d, sprint ->
                if (isGameGrabbed()) {
                    updateMovementKeys(w, a, s, d, sprint || sprintingToggle)
                } else {
                    updateMovementKeys(false, false, false, false, false)
                }
            },
            onAnalogChanged = { nx, ny ->
                menuJoyNormX = nx
                menuJoyNormY = ny
                if (!isGameGrabbed() && !menuCursorLoopRunning && (abs(nx) >= 0.08f || abs(ny) >= 0.08f)) {
                    menuCursorLoopRunning = true
                    postOnAnimation(menuCursorTick)
                }
            },
        )
        dpadView = McpeDpadView(
            context = context,
            onDirectionChanged = { w, a, s, d ->
                if (isGameGrabbed()) {
                    updateMovementKeys(w, a, s, d, sprint = sprintingToggle && w)
                } else {
                    val nx = (if (d) 1f else 0f) - (if (a) 1f else 0f)
                    val ny = (if (s) 1f else 0f) - (if (w) 1f else 0f)
                    menuJoyNormX = nx
                    menuJoyNormY = ny
                    if (!menuCursorLoopRunning && (nx != 0f || ny != 0f)) {
                        menuCursorLoopRunning = true
                        postOnAnimation(menuCursorTick)
                    }
                }
            },
            onSneakToggle = { setSneakState(!sneaking) },
        )

        // ---- Right MCPE rounded-square action buttons ----
        attackBtn = McpeIconButtonView(context, ControlIconKind.ATTACK) { v, ev ->
            if (!isGameGrabbed()) {
                handleSimpleTap(v, ev) {
                    dispatchMenuClickAtViewCoords(GlfwCodes.MOUSE_BUTTON_LEFT, cursorViewX, cursorViewY)
                }
            } else {
                handleMouseButtonHold(v, ev, GlfwCodes.MOUSE_BUTTON_LEFT, allowLookWhileHeld = true, isAttack = true)
            }
        }
        useBtn = McpeIconButtonView(context, ControlIconKind.USE) { v, ev ->
            if (!isGameGrabbed()) {
                handleSimpleTap(v, ev) {
                    dispatchMenuClickAtViewCoords(GlfwCodes.MOUSE_BUTTON_RIGHT, cursorViewX, cursorViewY)
                }
            } else {
                handleMouseButtonHold(v, ev, GlfwCodes.MOUSE_BUTTON_RIGHT, allowLookWhileHeld = true, isAttack = false)
            }
        }
        jumpBtn = McpeIconButtonView(context, ControlIconKind.JUMP) { v, ev ->
            handleMomentaryKey(v, ev, GlfwCodes.KEY_SPACE)
        }
        sneakBtn = McpeIconButtonView(context, ControlIconKind.SNEAK) { v, ev ->
            handleSimpleTap(v, ev) { setSneakState(!sneaking) }
        }
        sprintBtn = McpeIconButtonView(context, ControlIconKind.SPRINT) { v, ev ->
            handleSimpleTap(v, ev) { setSprintToggleState(!sprintingToggle) }
        }
        invBtn = McpeIconButtonView(context, ControlIconKind.INVENTORY) { v, ev ->
            handleMomentaryKey(v, ev, GlfwCodes.KEY_E)
        }
        hotbarStrip = HotbarTouchStripView(context) { slotIndex ->
            sendHeldKey(GlfwCodes.KEY_1 + slotIndex)
        }

        gameplayViews.addAll(
            listOf(
                gameCameraBtn,
                gameChatBtn,
                gamePauseBtn,
                gameHubBtn,
                gameF3Btn,
                gameBackToMenuTouchBtn,
                joystickView,
                dpadView,
                attackBtn,
                useBtn,
                jumpBtn,
                sneakBtn,
                sprintBtn,
                invBtn,
                hotbarStrip,
            ),
        )
        gameplayViews.forEach { addView(it, LayoutParams(dp(48), dp(48))) }

        diagBadgeView = TextView(context).apply {
            setTextColor(Color.rgb(218, 255, 196))
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 9.5f)
            gravity = Gravity.CENTER_VERTICAL or Gravity.END
            setPadding(dp(6), dp(2), dp(6), dp(2))
            setBackgroundColor(Color.argb(175, 16, 18, 22))
            isClickable = false
            isFocusable = false
        }
        addView(diagBadgeView, LayoutParams(dp(260), dp(24)))
        rebuildCustomButtons()
    }

    private fun handleSimpleTap(v: McpeIconButtonView, ev: MotionEvent, onTap: () -> Unit) {
        onTouchActivity()
        when (ev.actionMasked) {
            MotionEvent.ACTION_DOWN -> v.isPressedState = true
            MotionEvent.ACTION_UP -> {
                v.isPressedState = false
                onTap()
            }
            MotionEvent.ACTION_CANCEL -> v.isPressedState = false
        }
    }

    private fun handleMomentaryKey(v: McpeIconButtonView, ev: MotionEvent, glfwKey: Int) {
        onTouchActivity()
        when (ev.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                v.isPressedState = true
                sink.sendKey(glfwKey, pressed = true)
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                v.isPressedState = false
                sink.sendKey(glfwKey, pressed = false)
            }
        }
    }

    private fun handleMouseButtonHold(
        v: McpeIconButtonView,
        ev: MotionEvent,
        mouseButton: Int,
        allowLookWhileHeld: Boolean,
        isAttack: Boolean = true,
    ) {
        onTouchActivity()
        when (ev.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> {
                val idx = ev.actionIndex
                val pid = ev.getPointerId(idx)
                val sx = ev.getX(idx) + v.left
                val sy = ev.getY(idx) + v.top
                if (isAttack) {
                    if (attackPointerId == MotionEvent.INVALID_POINTER_ID) {
                        attackPointerId = pid
                        attackLookLastX = sx
                        attackLookLastY = sy
                        v.isPressedState = true
                        sink.sendMouseButton(mouseButton, true)
                    }
                } else {
                    if (usePointerId == MotionEvent.INVALID_POINTER_ID) {
                        usePointerId = pid
                        useLookLastX = sx
                        useLookLastY = sy
                        v.isPressedState = true
                        sink.sendMouseButton(mouseButton, true)
                    }
                }
            }
            MotionEvent.ACTION_MOVE -> {
                if (allowLookWhileHeld && layout.lookWhileInteracting && isGameGrabbed()) {
                    val targetId = if (isAttack) attackPointerId else usePointerId
                    val idx = ev.findPointerIndex(targetId)
                    if (idx >= 0) {
                        val sx = ev.getX(idx) + v.left
                        val sy = ev.getY(idx) + v.top
                        val dx: Float
                        val dy: Float
                        if (isAttack) {
                            dx = sx - attackLookLastX
                            dy = sy - attackLookLastY
                            attackLookLastX = sx
                            attackLookLastY = sy
                        } else {
                            dx = sx - useLookLastX
                            dy = sy - useLookLastY
                            useLookLastX = sx
                            useLookLastY = sy
                        }
                        sendLookDeltaFromViewDelta(dx, dy)
                    }
                }
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP, MotionEvent.ACTION_CANCEL -> {
                val isCancel = ev.actionMasked == MotionEvent.ACTION_CANCEL
                val idx = ev.actionIndex
                val pid = ev.getPointerId(idx)
                if (isAttack) {
                    if (isCancel || pid == attackPointerId) {
                        attackPointerId = MotionEvent.INVALID_POINTER_ID
                        v.isPressedState = false
                        sink.sendMouseButton(mouseButton, false)
                    }
                } else {
                    if (isCancel || pid == usePointerId) {
                        usePointerId = MotionEvent.INVALID_POINTER_ID
                        v.isPressedState = false
                        sink.sendMouseButton(mouseButton, false)
                    }
                }
            }
        }
    }

    private fun handleCustomButtonTouch(spec: VirtualControlButton, view: TextView, ev: MotionEvent) {
        when (ev.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                if (spec.toggleable) {
                    val active = if (toggledCustomIds.contains(spec.id)) {
                        toggledCustomIds.remove(spec.id)
                        false
                    } else {
                        toggledCustomIds.add(spec.id)
                        true
                    }
                    view.background = makeCustomButtonDrawable(active = active)
                    spec.glfwKey?.let { sink.sendKey(it, pressed = active) }
                    spec.mouseButton?.let { sink.sendMouseButton(it, pressed = active) }
                } else {
                    view.background = makeCustomButtonDrawable(active = true)
                    spec.glfwKey?.let { sink.sendKey(it, pressed = true) }
                    spec.mouseButton?.let { sink.sendMouseButton(it, pressed = true) }
                }
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                if (!spec.toggleable) {
                    view.background = makeCustomButtonDrawable(active = false)
                    spec.glfwKey?.let { sink.sendKey(it, pressed = false) }
                    spec.mouseButton?.let { sink.sendMouseButton(it, pressed = false) }
                }
            }
        }
    }

    private fun setSneakState(active: Boolean) {
        if (sneaking == active) return
        sneaking = active
        sneakBtn.isActivatedState = active
        dpadView.sneakActive = active
        sink.sendKey(GlfwCodes.KEY_LEFT_SHIFT, pressed = active)
    }

    private fun setSprintToggleState(active: Boolean) {
        if (sprintingToggle == active) return
        sprintingToggle = active
        sprintBtn.isActivatedState = active
        if (active != keySprint) {
            keySprint = active
            sink.sendKey(GlfwCodes.KEY_LEFT_CONTROL, pressed = active)
        }
    }

    private var keyW = false
    private var keyA = false
    private var keyS = false
    private var keyD = false
    private var keySprint = false

    private fun updateMovementKeys(w: Boolean, a: Boolean, s: Boolean, d: Boolean, sprint: Boolean) {
        if (w != keyW) {
            keyW = w
            sink.sendKey(GlfwCodes.KEY_W, pressed = w)
        }
        if (a != keyA) {
            keyA = a
            sink.sendKey(GlfwCodes.KEY_A, pressed = a)
        }
        if (s != keyS) {
            keyS = s
            sink.sendKey(GlfwCodes.KEY_S, pressed = s)
        }
        if (d != keyD) {
            keyD = d
            sink.sendKey(GlfwCodes.KEY_D, pressed = d)
        }
        val effectiveSprint = sprint || (sprintingToggle && w)
        if (effectiveSprint != keySprint) {
            keySprint = effectiveSprint
            sink.sendKey(GlfwCodes.KEY_LEFT_CONTROL, pressed = effectiveSprint)
        }
    }

    private fun makeCustomButtonDrawable(active: Boolean): GradientDrawable = GradientDrawable().apply {
        shape = GradientDrawable.RECTANGLE
        cornerRadius = dp(6).toFloat()
        setColor(if (active) Color.argb(215, 76, 168, 52) else Color.argb(162, 166, 170, 178))
        setStroke(dp(2), if (active) Color.WHITE else Color.rgb(42, 44, 50))
    }

    private fun dp(value: Int): Int =
        TypedValue.applyDimension(
            TypedValue.COMPLEX_UNIT_DIP,
            value.toFloat(),
            resources.displayMetrics,
        ).toInt()
}
