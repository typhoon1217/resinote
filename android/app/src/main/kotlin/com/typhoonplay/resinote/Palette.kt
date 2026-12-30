package com.typhoonplay.resinote

import android.annotation.SuppressLint
import android.content.Context
import android.content.res.Configuration
import android.os.Build
import androidx.annotation.RequiresApi
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.luminance

/** The colours of the app and of a widget. */
data class Palette(
    val dark: Boolean,
    val back: Color,
    val card: Color,
    val line: Color,
    val soft: Color,
    val bright: Color,
    val blue: Color,
    val jade: Color,
    val gold: Color,
    val red: Color,
    val violet: Color,
    /** Where the widget is lightest, at its corner */
    val top: Color = card,
)

val Night = Palette(
    true, Color(0xFF11131A), Color(0xFF1A1D27), Color(0xFF282D3B), Color(0xFFA3AABD), Color(0xFFEEF0F6),
    Color(0xFF6CB2FF), Color(0xFF5FD0A2), Color(0xFFEEC06A), Color(0xFFF28585), Color(0xFFB79CF5), Color(0xFF232A3C),
)
val Day = Palette(
    false, Color(0xFFF1F3F9), Color(0xFFFFFFFF), Color(0xFFDCE1EB), Color(0xFF5A6276), Color(0xFF171A22),
    Color(0xFF1C64C4), Color(0xFF18794F), Color(0xFF8F5B00), Color(0xFFB93434), Color(0xFF6D49C9),
)

/** What the user can choose. PHONE: the Galaxy theme if one is applied, or else Android's colours from the wallpaper. */
enum class Style { SYSTEM, DAY, NIGHT, PHONE }

fun isNight(context: Context) =
    context.resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK == Configuration.UI_MODE_NIGHT_YES

fun palette(context: Context, style: Style, night: Boolean = isNight(context)): Palette = when (style) {
    Style.DAY -> Day
    Style.NIGHT -> Night
    Style.SYSTEM -> if (night) Night else Day
    Style.PHONE -> galaxy(context, night)
        ?: (if (Build.VERSION.SDK_INT >= 31) wallpaper(context, night) else null)
        ?: if (night) Night else Day
}

/** The contrast of WCAG: 1 for the same colour, 21 for black on white. */
fun contrast(a: Color, b: Color): Float {
    val (x, y) = a.luminance() to b.luminance()
    return (maxOf(x, y) + .05f) / (minOf(x, y) + .05f)
}

/** The colour itself, or as much darker or lighter as it takes to be read on both backgrounds. */
private fun Color.on(back: Color, card: Color, least: Float = 4.5f): Color {
    val end = if (contrast(Color.Black, back) > contrast(Color.White, back)) Color.Black else Color.White
    return (0..20).map { lerp(this, end, it / 20f) }.first { it == end || minOf(contrast(it, back), contrast(it, card)) >= least }
}

/** A whole palette from the few colours a theme has; what stands for a state keeps its hue. */
fun themed(back: Color, card: Color, text: Color, soft: Color, accent: Color): Palette {
    val base = if (contrast(Color.White, back) > contrast(Color.Black, back)) Night else Day
    val bright = text.on(back, card, 7f)
    return Palette(
        base.dark, back, card, lerp(card, bright, .16f), soft.on(back, card), bright, accent.on(back, card),
        base.jade.on(back, card), base.gold.on(back, card), base.red.on(back, card), base.violet.on(back, card),
    )
}

/** The colours a Galaxy theme replaces, as they are in the framework's resources of an app; null if one is missing. */
@SuppressLint("DiscouragedApi")
private fun framework(context: Context, night: Boolean): List<Color>? = runCatching {
    val resources = context.resources
    val end = if (night) "dark" else "light"
    listOf("tw_screen_background_color", "sem_round_and_bgcolor", "tw_primary_text_color", "tw_secondary_text_color", "sem_color_primary")
        .map { Color(resources.getColor(resources.getIdentifier("${it}_$end", "color", "android"), null)) }
}.getOrNull()

/**
 * A theme from Galaxy Themes replaces colours of the framework, but One UI gives them to its own apps only:
 * they are read from the resources of one of those, its Settings. There is no API for this, so any of it may
 * be missing on another version of One UI: null then, and where no theme is applied.
 */
private fun galaxy(context: Context, night: Boolean): Palette? {
    if (!Build.MANUFACTURER.equals("samsung", ignoreCase = true)) return null
    val settings = runCatching { context.createPackageContext("com.android.settings", 0) }.getOrNull() ?: return null
    val colors = framework(settings, night) ?: return null
    if (colors == framework(context, night)) return null
    val back = colors[0].compositeOver(if (night) Color.Black else Color.White)
    val (card, text, soft, accent) = colors.drop(1).map { it.compositeOver(back) }
    return themed(back, card, text, soft, accent)
}

@RequiresApi(31)
private fun wallpaper(context: Context, night: Boolean): Palette {
    fun color(id: Int) = Color(context.getColor(id))
    return if (night) {
        themed(
            color(android.R.color.system_neutral1_900), color(android.R.color.system_neutral1_800), color(android.R.color.system_neutral1_50),
            color(android.R.color.system_neutral2_300), color(android.R.color.system_accent1_200),
        )
    } else {
        themed(
            color(android.R.color.system_neutral1_50), color(android.R.color.system_neutral1_0), color(android.R.color.system_neutral1_900),
            color(android.R.color.system_neutral2_600), color(android.R.color.system_accent1_600),
        )
    }
}
