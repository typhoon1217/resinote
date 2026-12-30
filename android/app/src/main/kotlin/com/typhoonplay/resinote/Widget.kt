package com.typhoonplay.resinote

import android.app.AlarmManager
import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.PointF
import android.graphics.drawable.Icon
import android.os.Build
import android.os.Bundle
import android.util.SizeF
import android.widget.RemoteViews
import androidx.work.Constraints
import androidx.work.ExistingWorkPolicy
import androidx.work.NetworkType
import androidx.work.OneTimeWorkRequest
import androidx.work.WorkManager
import kotlin.concurrent.thread
import kotlin.math.sqrt
import org.json.JSONObject

/**
 * The home screen widget. `Face` draws it for exactly the size the launcher gives, so it needs no
 * layouts for certain sizes. Values follow the clock between two readings: see `later`.
 */
class Widget : AppWidgetProvider() {
    override fun onReceive(context: Context, intent: Intent) {
        when (intent.action) {
            REDRAW -> work { update(context) }
            REFRESH -> work {
                Store(context).change { put("refresh", getLong("refresh") + 1) }
                update(context, busy = true)
                val pass = OneTimeWorkRequest.Builder(Pass::class.java)
                    .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build())
                    .build()
                WorkManager.getInstance(context).enqueueUniqueWork("refresh", ExistingWorkPolicy.REPLACE, pass)
            }
            else -> super.onReceive(context, intent)
        }
    }

    override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) = work { update(context) }

    override fun onAppWidgetOptionsChanged(context: Context, manager: AppWidgetManager, id: Int, options: Bundle) =
        work { update(context) }

    override fun onDisabled(context: Context) = context.getSystemService(AlarmManager::class.java).cancel(send(context, REDRAW))

    private fun work(act: () -> Unit) {
        val pending = goAsync()
        thread {
            try {
                act()
            } finally {
                pending.finish()
            }
        }
    }

    override fun onDeleted(context: Context, ids: IntArray) = ids.forEach(Looks(context)::forget)

    /** What to draw and in which colours: one, or one for the day and one for the night. */
    private class Coat(val face: Face, val look: Look) {
        fun draw(w: Int, h: Int, wide: Float, high: Float): Pair<Bitmap, PointF?> {
            val picture = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
            return picture to face.draw(picture, wide, high, look)
        }
    }

    companion object {
        private const val REDRAW = "com.typhoonplay.resinote.REDRAW"
        private const val REFRESH = "com.typhoonplay.resinote.REFRESH"

        fun ids(context: Context): IntArray =
            AppWidgetManager.getInstance(context)?.getAppWidgetIds(ComponentName(context, Widget::class.java)) ?: IntArray(0)

        /** Draws all widgets again, if there are any; not on the main thread. */
        fun update(context: Context, busy: Boolean = false) {
            val manager = AppWidgetManager.getInstance(context) ?: return
            val ids = ids(context)
            if (ids.isEmpty()) return
            val all = Store(context).read()
            val looks = Looks(context)
            for (id in ids) {
                val (style, parts) = (looks.style(id) ?: looks.app) to looks.parts(id)
                // both by day and by night, so that dark mode needs no new drawing
                val both = Build.VERSION.SDK_INT >= 31 && (style == Style.SYSTEM || style == Style.PHONE)
                val nights = if (both) listOf(false, true) else listOf(isNight(context))
                val coats = nights.map { palette(context, style, it) }.distinct().map { Coat(Face(context, it), look(all, busy, it, parts)) }
                manager.updateAppWidget(id, views(context, coats, manager.getAppWidgetOptions(id)))
            }
            later(context, all)
        }

        /** When the next point of resin is there, but only once the screen is on: this wakes nothing. */
        private fun later(context: Context, all: JSONObject?) {
            val t = now()
            val full = all?.let { account(it.getJSONObject("state"), shown(it)?.getString("uid")) }?.optJSONObject("notes")?.getLong("resin_full_at") ?: 0
            val next = if (full > t) t + (full - t - 1) % 480 + 1 else t + 900
            context.getSystemService(AlarmManager::class.java).set(AlarmManager.RTC, next * 1000 + 500, send(context, REDRAW))
        }

        private fun send(context: Context, action: String): PendingIntent {
            val intent = Intent(context, Widget::class.java).setAction(action)
            return PendingIntent.getBroadcast(context, 0, intent, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        }

        private fun views(context: Context, coats: List<Coat>, options: Bundle): RemoteViews {
            if (Build.VERSION.SDK_INT >= 31) {
                @Suppress("DEPRECATION")
                val sizes = options.getParcelableArrayList<SizeF>(AppWidgetManager.OPTION_APPWIDGET_SIZES)
                    ?.filter { it.width > 0 && it.height > 0 }?.distinct()?.take(16)
                if (!sizes.isNullOrEmpty()) {
                    return RemoteViews(sizes.associateWith { view(context, coats, it.width, it.height, sizes.size) })
                }
            }
            fun size(key: String, other: Float) = options.getInt(key).toFloat().takeIf { it > 0 } ?: other
            val (low, high) = size(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH, 250f) to size(AppWidgetManager.OPTION_APPWIDGET_MAX_WIDTH, 250f)
            val (flat, tall) = size(AppWidgetManager.OPTION_APPWIDGET_MIN_HEIGHT, 110f) to size(AppWidgetManager.OPTION_APPWIDGET_MAX_HEIGHT, 110f)
            return RemoteViews(view(context, coats, high, flat, 2), view(context, coats, low, tall, 2))
        }

        private fun view(context: Context, coats: List<Coat>, wide: Float, high: Float, count: Int): RemoteViews {
            val metrics = context.resources.displayMetrics
            // Android refuses a widget with more than one and a half screens of pictures
            val room = metrics.widthPixels.toFloat() * metrics.heightPixels / (count * coats.size)
            val scale = minOf(metrics.density, sqrt(room / (wide * high)))
            val (w, h) = (wide * scale).toInt().coerceAtLeast(1) to (high * scale).toInt().coerceAtLeast(1)
            val drawn = coats.map { it.draw(w, h, wide, high) }
            val button = drawn[0].second
            return RemoteViews(context.packageName, R.layout.widget).apply {
                if (Build.VERSION.SDK_INT >= 31 && drawn.size > 1) {
                    setIcon(R.id.picture, "setImageIcon", Icon.createWithBitmap(drawn[0].first), Icon.createWithBitmap(drawn[1].first))
                } else {
                    setImageViewBitmap(R.id.picture, drawn[0].first)
                }
                setContentDescription(R.id.picture, coats[0].look.said)
                val open = Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                setOnClickPendingIntent(android.R.id.background, PendingIntent.getActivity(context, 0, open, PendingIntent.FLAG_IMMUTABLE))
                setViewVisibility(R.id.refresh, if (button == null) android.view.View.GONE else android.view.View.VISIBLE)
                if (button != null) {
                    fun px(dp: Float) = (maxOf(dp - 20, 0f) * metrics.density).toInt()
                    setViewPadding(R.id.place, px(button.x), px(button.y), 0, 0)
                    setContentDescription(R.id.refresh, tr("Refresh", "새로고침"))
                    setOnClickPendingIntent(R.id.refresh, send(context, REFRESH))
                }
            }
        }
    }
}
