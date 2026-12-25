// GENERATED

@file:Suppress("unused")

package trueline

import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.Easing
import androidx.compose.animation.core.FiniteAnimationSpec
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.ReadOnlyComposable
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithCache
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.BlurEffect
import androidx.compose.ui.graphics.ClipOp
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathOperation
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.TileMode
import androidx.compose.ui.graphics.addOutline
import androidx.compose.ui.graphics.colorspace.ColorSpaces
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.graphics.layer.drawLayer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.max
import kotlin.math.roundToInt

/**
 * The tokens of the theme around the current composable: `Trueline.color.action.primary.bg`.
 * Material components follow the same tokens.
 */
object Trueline {
    val settings: TruelineSettings
        @Composable @ReadOnlyComposable get() = LocalTruelineSettings.current

    // NAMES
}

/** Fonts for the app to bring, for example `TruelineFonts(sans = FontFamily(Font(R.font.inter)))`. */
@Immutable
class TruelineFonts(
// FONTS
) {
    companion object {
        val Default = TruelineFonts()
    }
}

/** What the person or the app has chosen. */
@Immutable
data class TruelineSettings(
    val dark: Boolean = false,
    val moreContrast: Boolean = false,
    val compact: Boolean = false,
    val reducedMotion: Boolean = false,
    val fonts: TruelineFonts = TruelineFonts.Default,
)

val LocalTruelineSettings = staticCompositionLocalOf { TruelineSettings() }
// LOCALS

/**
 * Compose only knows whether the system is dark. For the others, pass what the platform says:
 * on Android 14, `UiModeManager.getContrast()` above 0 means more contrast.
 */
@Composable
fun TruelineTheme(
    darkTheme: Boolean = isSystemInDarkTheme(),
    moreContrast: Boolean = false,
    compact: Boolean = false,
    reducedMotion: Boolean = false,
    fonts: TruelineFonts = TruelineFonts.Default,
    content: @Composable () -> Unit,
) {
    val settings = TruelineSettings(darkTheme, moreContrast, compact, reducedMotion, fonts)
    CompositionLocalProvider(
        LocalTruelineSettings provides settings,
        // PROVIDED
    ) {
        MaterialTheme(truelineColorScheme(), truelineShapes(), truelineTypography(), content)
    }
}

/** Material's colour roles, filled with tokens. */
@Composable
@ReadOnlyComposable
fun truelineColorScheme(): ColorScheme = (if (Trueline.settings.dark) darkColorScheme() else lightColorScheme()).copy(
    // COLORS
)

@Composable
@ReadOnlyComposable
fun truelineTypography(): Typography = Typography().copy(
    // TEXTS
)

@Composable
@ReadOnlyComposable
fun truelineShapes(): Shapes = Shapes().copy(
    // SHAPES
)

@Immutable
data class TruelineTransition(val duration: Int, val delay: Int, val easing: Easing) {
    /** For `animateColorAsState` and others. With reduced motion the change is immediate. */
    fun <T> spec(): FiniteAnimationSpec<T> = if (duration == 0) snap(delay) else tween(duration, delay, easing)
}

@Immutable
data class TruelineBorder(val width: Dp, val color: Color, val dash: List<Dp>)

@Immutable
data class TruelineShadowLayer(
    val color: Color,
    val x: Dp,
    val y: Dp,
    val blur: Dp,
    val spread: Dp,
    val inset: Boolean = false,
)

@Immutable
class TruelineShadow(vararg val layers: TruelineShadowLayer)

/** Put it before `background`, with the same shape. Android shows the blur from version 12. */
fun Modifier.truelineShadow(shadow: TruelineShadow, shape: Shape): Modifier = drawWithCache {
    val edge = Path().apply { addOutline(shape.createOutline(size, layoutDirection, this@drawWithCache)) }
    val drawn = shadow.layers.map { layer ->
        val blur = layer.blur.toPx()
        val spread = layer.spread.toPx() * if (layer.inset) -1 else 1
        val inner = Size(max(0f, size.width + 2 * spread), max(0f, size.height + 2 * spread))
        // Room for the blur, and for the frame around an inset shadow.
        val room = 2 * blur + abs(layer.x.toPx()) + abs(layer.y.toPx())
        val whole = Size(inner.width + 2 * room, inner.height + 2 * room)
        val form = Path().apply { addOutline(shape.createOutline(inner, layoutDirection, this@drawWithCache)) }
        val picture = obtainGraphicsLayer()
        picture.record(size = IntSize(ceil(whole.width).toInt(), ceil(whole.height).toInt())) {
            if (layer.inset) {
                val hole = Path().apply { addPath(form, Offset(room, room)) }
                val frame = Path().apply { addRect(Rect(0f, 0f, whole.width, whole.height)) }
                drawPath(Path.combine(PathOperation.Difference, frame, hole), layer.color)
            } else {
                translate(room, room) { drawPath(form, layer.color) }
            }
        }
        // CSS blur is twice the standard deviation, and Compose adds half a pixel to its own radius.
        val radius = (blur / 2 - 0.5f) / 0.57735f
        picture.renderEffect = if (radius > 0) BlurEffect(radius, radius, TileMode.Decal) else null
        picture.topLeft = IntOffset((layer.x.toPx() - spread - room).roundToInt(), (layer.y.toPx() - spread - room).roundToInt())
        layer.inset to picture
    }
    onDrawWithContent {
        clipPath(edge, ClipOp.Difference) { drawn.forEach { (inset, picture) -> if (!inset) drawLayer(picture) } }
        drawContent()
        clipPath(edge) { drawn.forEach { (inset, picture) -> if (inset) drawLayer(picture) } }
    }
}

private fun textStyle(family: FontFamily, size: TextUnit, weight: FontWeight, lineHeight: TextUnit, letterSpacing: TextUnit) = TextStyle(
    fontFamily = family,
    fontSize = size,
    fontWeight = weight,
    lineHeight = lineHeight,
    letterSpacing = letterSpacing,
    lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.None),
)

/** Display P3, for colours that sRGB cannot show. */
private fun p3(red: Float, green: Float, blue: Float, alpha: Float) = Color(red, green, blue, alpha, ColorSpaces.DisplayP3)

// TYPES
