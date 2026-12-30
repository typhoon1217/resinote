package com.typhoonplay.resinote

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.RectF
import androidx.test.platform.app.InstrumentationRegistry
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
            val looks = listOf("usual" to look(sample()), "full" to look(sample(true)), "few" to look(few), "out" to look(out))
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
