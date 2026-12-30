package com.typhoonplay.resinote

import android.appwidget.AppWidgetManager
import android.content.ComponentName
import android.content.Intent
import android.graphics.Bitmap
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlin.concurrent.thread
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject

/** The settings of one widget: opened by the launcher, or from the app. Each change shows at once. */
class WidgetActivity : ComponentActivity() {
    private val looks by lazy { Looks(this) }
    private var id = AppWidgetManager.INVALID_APPWIDGET_ID
    private var all by mutableStateOf<JSONObject?>(null)
    var style by mutableStateOf<Style?>(null)
        private set
    var parts by mutableStateOf<List<String>?>(null)
        private set

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        id = intent.getIntExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, id)
        // anyone may open this, but only for a widget of ours
        val mine = AppWidgetManager.getInstance(this)?.getAppWidgetInfo(id)?.provider == ComponentName(this, Widget::class.java)
        if (!mine) return finish()
        setResult(RESULT_OK, Intent().putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, id))
        style = looks.style(id)
        parts = looks.parts(id)
        setContent {
            LaunchedEffect(Unit) { all = withContext(Dispatchers.IO) { Store(this@WidgetActivity).read() } }
            Theme(looks.app) { WidgetScreen(this) }
        }
    }

    /** As chosen, or as the settings have it. */
    fun shownParts(): List<String> = parts ?: all?.let { shownBySettings(it) } ?: PARTS

    fun parts(value: List<String>) {
        parts = value
        looks.parts(id, value)
        redraw()
    }

    fun style(value: Style?) {
        style = value
        looks.style(id, value)
        redraw()
    }

    fun preview(w: Int, h: Int): Bitmap {
        val colors = palette(this, style ?: looks.app)
        val scale = resources.displayMetrics.density
        val picture = Bitmap.createBitmap((w * scale).toInt(), (h * scale).toInt(), Bitmap.Config.ARGB_8888)
        Face(this, colors).draw(picture, w.toFloat(), h.toFloat(), look(all, colors = colors, parts = parts))
        return picture
    }

    private fun redraw() {
        thread { Widget.update(applicationContext) }
    }
}
