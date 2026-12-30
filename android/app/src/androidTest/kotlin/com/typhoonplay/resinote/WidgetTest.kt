package com.typhoonplay.resinote

import android.appwidget.AppWidgetHost
import android.appwidget.AppWidgetHostView
import android.appwidget.AppWidgetManager
import android.content.ComponentName
import android.graphics.Bitmap
import android.graphics.Canvas
import android.os.Bundle
import android.util.SizeF
import android.view.View
import android.widget.ImageView
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Assume.assumeTrue
import org.junit.Test

/** The widget in a real host. First: adb shell appwidget grantbind --package com.typhoonplay.resinote --user 0 */
class WidgetTest {
    private val tools = InstrumentationRegistry.getInstrumentation()
    private val context = tools.targetContext
    private val manager = AppWidgetManager.getInstance(context)

    @Test fun showsResizesAndRefreshes() {
        val store = Store(context)
        val file = File(store.dir, "state.json")
        val before = if (file.exists()) file.readBytes() else null
        file.writeText(sample().getJSONObject("state").toString())
        val host = AppWidgetHost(context, 7)
        val id = host.allocateAppWidgetId()
        try {
            assumeTrue(manager.bindAppWidgetIdIfAllowed(id, ComponentName(context, Widget::class.java)))
            lateinit var view: AppWidgetHostView
            tools.runOnMainSync {
                host.startListening()
                view = host.createView(context, id, manager.getAppWidgetInfo(id))
            }
            for ((w, h) in listOf(315 to 165, 75 to 75, 235 to 345)) {
                val options = Bundle().apply {
                    putParcelableArrayList(AppWidgetManager.OPTION_APPWIDGET_SIZES, arrayListOf(SizeF(w.toFloat(), h.toFloat()), SizeF(h.toFloat(), w.toFloat())))
                }
                manager.updateAppWidgetOptions(id, options)
                Thread.sleep(2000)
                val density = context.resources.displayMetrics.density
                val (wide, high) = (w * density).toInt() to (h * density).toInt()
                tools.runOnMainSync {
                    view.measure(View.MeasureSpec.makeMeasureSpec(wide, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(high, View.MeasureSpec.EXACTLY))
                    view.layout(0, 0, wide, high)
                    val picture = Bitmap.createBitmap(wide, high, Bitmap.Config.ARGB_8888)
                    view.draw(Canvas(picture))
                    File(context.filesDir, "widget-$w.png").outputStream().use { picture.compress(Bitmap.CompressFormat.PNG, 100, it) }
                    val shown = view.findViewById<ImageView>(R.id.picture)
                    assertTrue(shown.contentDescription.contains("142 / 200"))
                    assertEquals(wide.toFloat(), shown.drawable.intrinsicWidth.toFloat(), 3f)
                    assertEquals(w > 100, view.findViewById<View>(R.id.refresh).visibility == View.VISIBLE)
                }
            }
            fun asked() = store.read()!!.getJSONObject("config").getLong("refresh")
            val was = asked()
            tools.runOnMainSync { view.findViewById<View>(R.id.refresh).performClick() }
            Thread.sleep(2000)
            assertEquals(was + 1, asked())
        } finally {
            host.deleteAppWidgetId(id)
            tools.runOnMainSync { host.stopListening() }
            if (before != null) file.writeBytes(before) else file.delete()
        }
    }
}
