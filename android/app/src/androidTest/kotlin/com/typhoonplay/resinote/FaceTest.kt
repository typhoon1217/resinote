package com.typhoonplay.resinote

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.RectF
import androidx.test.platform.app.InstrumentationRegistry
import androidx.compose.ui.graphics.Color
import java.io.File
import java.util.Locale
import org.json.JSONArray
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

fun role(uid: String): JSONObject = JSONObject().put("uid", uid).put("region", "os_asia").put("nickname", uid).put("level", 60)

fun sample(full: Boolean = false): JSONObject {
    val t = now()
    fun at(hours: Double) = if (full) t - 60 else t + (hours * 3600).toLong()
    fun watch(on: Boolean = true) = JSONObject().put("on", on)
    val notes = JSONObject().put("at", t - 240)
        .put("resin", if (full) 200 else 142).put("resin_max", 200).put("resin_full_at", at(7.73))
        .put("realm", if (full) 2400 else 1890).put("realm_max", 2400).put("realm_full_at", at(17.0))
        .put("tasks", 4).put("tasks_max", 4).put("tasks_claimed", !full).put("bosses_left", 2).put("bosses_max", 3)
        .put("expeditions_max", 5).put("expeditions", JSONArray(listOf(t - 5, t - 5, at(2.0), at(3.0), at(5.0))))
        .put("transformer_at", at(73.0))
    val config = JSONObject().put("resin_at", 180)
    for (key in listOf("resin", "realm", "expeditions", "transformer")) config.put(key, watch())
    return JSONObject().put("config", config).put(
        "state",
        JSONObject().put("login", "good").put("uid", "1").put("roles", JSONArray().put(role("1")))
            .put("accounts", JSONObject().put("1", JSONObject().put("notes", notes))),
    )
}

/** Leaves widget-sheet.png and widget_preview.png in the app's files to look at. */
class FaceTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext
    private val face = Face(context)
    private val before = Locale.getDefault()

    @After fun end() = Locale.setDefault(before)

    private fun draw(w: Float, h: Float, look: Look, scale: Float): Bitmap {
        val picture = Bitmap.createBitmap((w * scale).toInt(), (h * scale).toInt(), Bitmap.Config.ARGB_8888)
        face.draw(picture, w, h, look)
        return picture
    }

    private fun save(picture: Bitmap, name: String) {
        File(context.filesDir, name).outputStream().use { picture.compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    @Test fun nothingCollidesInAnySize() {
        val bad = mutableListOf<String>()
        var count = 0
        for (language in listOf(Locale.KOREAN, Locale.ENGLISH)) {
            Locale.setDefault(language)
            val out = JSONObject().put("config", JSONObject()).put("state", JSONObject().put("login", "missing"))
            val few = sample().apply { for (key in listOf("resin", "realm", "expeditions")) getJSONObject("config").getJSONObject(key).put("on", false) }
            val looks = listOf("usual" to look(sample()), "full" to look(sample(true)), "few" to look(few), "out" to look(out)) +
                PARTS.drop(1).map { "$it first" to look(sample(), parts = listOf(it) + (PARTS - it)) }
            for ((name, look) in looks) for (w in 40..420 step 19) for (h in 40..420 step 19) {
                count++
                draw(w.toFloat(), h.toFloat(), look, .5f).recycle()
                val words = face.words.map { RectF(it).apply { inset(.6f, .6f) } }
                val where = "$language $name ${w}x$h"
                if (face.cut.isNotEmpty()) bad += "$where: cut ${face.cut}"
                if (words.isEmpty()) bad += "$where: empty"
                if (words.any { it.left < 0 || it.top < 0 || it.right > w || it.bottom > h }) bad += "$where: outside"
                for (i in words.indices) for (j in 0 until i) if (RectF.intersects(words[i], words[j])) bad += "$where: collision"
            }
        }
        assertEquals("of $count: ${bad.take(20)}", 0, bad.size)
    }

    @Test fun values() {
        Locale.setDefault(Locale.ENGLISH)
        val look = look(sample())
        assertEquals(listOf("142", "1890", "2/5", "3d", "4/4", "2/3"), look.items.map { it.brief })
        assertTrue(look(sample(true)).items.take(5).all { it.ready })
    }

    @Test fun showsTheChosenAccountWithItsOwnSettings() {
        Locale.setDefault(Locale.ENGLISH)
        val all = sample()
        val (config, state) = all.getJSONObject("config") to all.getJSONObject("state")
        val other = JSONObject(state.getJSONObject("accounts").getJSONObject("1").toString())
        other.getJSONObject("notes").put("realm", 7)
        state.getJSONObject("accounts").put("2", other)
        state.getJSONArray("roles").put(role("2"))
        val own = JSONObject(config.toString()).apply { getJSONObject("resin").put("on", false) }
        config.put("accounts", JSONObject().put("2", own))
        assertEquals("142", look(all).items.first().brief)
        config.put("uid", "2")
        assertEquals("7", look(all).items.first().brief)
    }

    @Test fun showsWhatTheWidgetIsToShow() {
        Locale.setDefault(Locale.ENGLISH)
        val all = sample()
        all.getJSONObject("config").getJSONObject("realm").put("on", false)
        fun keys(parts: List<String>?) = look(all, parts = parts).items.map { it.key }
        assertEquals(PARTS - "realm", keys(null))
        // its own choice and order, also of what the settings have switched off
        assertEquals(listOf("bosses", "realm", "resin"), keys(listOf("bosses", "realm", "resin")))
        val looks = Looks(context)
        try {
            assertEquals(null, looks.parts(-7))
            looks.parts(-7, listOf("tasks", "resin"))
            looks.style(-7, Style.DAY)
            assertEquals(listOf("tasks", "resin") to Style.DAY, looks.parts(-7) to looks.style(-7))
        } finally {
            looks.forget(-7)
        }
        assertEquals(null to null, looks.parts(-7) to looks.style(-7))
    }

    @Test fun allColoursCanBeRead() {
        fun c(rgb: Long) = Color(0xFF000000 or rgb)
        val palettes = Style.entries.flatMap { listOf(palette(context, it, false), palette(context, it, true)) } + listOf(
            // a real Galaxy theme, a dark one, and one that is hard to read
            themed(c(0xCCDDFF), c(0xC2D2FF), c(0x252525), c(0x6072D7), c(0x3F54CC)),
            themed(c(0x200A30), c(0x301245), c(0xFFFFFF), c(0x8060A0), c(0xE03D9B)),
            themed(c(0x808080), c(0x8A8A8A), c(0x909090), c(0x808080), c(0x7777AA)),
        )
        for (p in palettes) for ((name, color) in listOf("bright" to p.bright, "soft" to p.soft, "blue" to p.blue, "jade" to p.jade, "gold" to p.gold, "red" to p.red, "violet" to p.violet)) {
            for (under in listOf(p.back, p.card)) assertTrue("$name of $p: ${contrast(color, under)}", contrast(color, under) >= 4.5f)
        }
        val theme = palettes[palettes.size - 3]
        assertTrue(!theme.dark && palettes[palettes.size - 2].dark)
        val firsts = Bitmap.createBitmap(1000, 1040, Bitmap.Config.ARGB_8888)
        PARTS.forEachIndexed { i, part ->
            val one = draw(240f, 165f, look(sample(), parts = listOf(part) + (PARTS - part)), 2f)
            Canvas(firsts).drawBitmap(one, 10f + i % 2 * 495, 10f + i / 2 * 345, null)
        }
        save(firsts, "firsts.png")
        val sheet = Bitmap.createBitmap(1000, 1440, Bitmap.Config.ARGB_8888)
        listOf(Day, Night, theme, palettes[palettes.size - 2]).forEachIndexed { i, p ->
            val one = Bitmap.createBitmap(960, 330, Bitmap.Config.ARGB_8888)
            Face(context, p).draw(one, 320f, 110f, look(sample(i % 2 == 1), colors = p))
            Canvas(sheet).drawBitmap(one, 20f, 20f + i * 350, null)
        }
        save(sheet, "palettes.png")
    }

    @Test fun pictures() {
        Locale.setDefault(Locale.KOREAN)
        val sizes = listOf(
            listOf(75 to 75, 155 to 75, 235 to 75, 315 to 75, 60 to 52), listOf(75 to 165, 155 to 165, 235 to 165, 315 to 165),
            listOf(75 to 255, 155 to 255, 235 to 255, 315 to 255), listOf(75 to 345, 155 to 345, 315 to 400), listOf(410 to 110),
        )
        val sheet = Bitmap.createBitmap(1700, 2060, Bitmap.Config.ARGB_8888).apply { eraseColor(0xFF7A8CA8.toInt()) }
        var y = 20f
        sizes.forEachIndexed { row, all ->
            var x = 20f
            all.forEachIndexed { i, (w, h) ->
                Canvas(sheet).drawBitmap(draw(w.toFloat(), h.toFloat(), look(sample((row + i) % 4 == 3)), 2f), x, y, null)
                x += w * 2 + 24
            }
            y += all.maxOf { it.second } * 2 + 24
        }
        save(sheet, "widget-sheet.png")
        save(draw(315f, 165f, look(sample()), 2.5f), "widget_preview.png")
    }
}
