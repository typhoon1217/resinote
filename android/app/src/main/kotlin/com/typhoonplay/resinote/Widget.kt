package com.typhoonplay.resinote

import android.app.AlarmManager
import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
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

    companion object {
        private const val REDRAW = "com.typhoonplay.resinote.REDRAW"
        private const val REFRESH = "com.typhoonplay.resinote.REFRESH"

        /** Draws all widgets again, if there are any; not on the main thread. */
        fun update(context: Context, busy: Boolean = false) {
            val manager = AppWidgetManager.getInstance(context) ?: return
            val ids = manager.getAppWidgetIds(ComponentName(context, Widget::class.java))
            if (ids.isEmpty()) return
            val all = Store(context).read()
            val look = look(all, busy)
            val face = Face(context)
            for (id in ids) manager.updateAppWidget(id, views(context, face, look, manager.getAppWidgetOptions(id)))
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

        private fun views(context: Context, face: Face, look: Look, options: Bundle): RemoteViews {
            if (Build.VERSION.SDK_INT >= 31) {
                @Suppress("DEPRECATION")
                val sizes = options.getParcelableArrayList<SizeF>(AppWidgetManager.OPTION_APPWIDGET_SIZES)
                    ?.filter { it.width > 0 && it.height > 0 }?.distinct()?.take(16)
                if (!sizes.isNullOrEmpty()) {
                    return RemoteViews(sizes.associateWith { view(context, face, look, it.width, it.height, sizes.size) })
                }
            }
            fun size(key: String, other: Float) = options.getInt(key).toFloat().takeIf { it > 0 } ?: other
            val (low, high) = size(AppWidgetManager.OPTION_APPWIDGET_MIN_WIDTH, 250f) to size(AppWidgetManager.OPTION_APPWIDGET_MAX_WIDTH, 250f)
            val (flat, tall) = size(AppWidgetManager.OPTION_APPWIDGET_MIN_HEIGHT, 110f) to size(AppWidgetManager.OPTION_APPWIDGET_MAX_HEIGHT, 110f)
            return RemoteViews(view(context, face, look, high, flat, 2), view(context, face, look, low, tall, 2))
        }

        private fun view(context: Context, face: Face, look: Look, wide: Float, high: Float, count: Int): RemoteViews {
            val metrics = context.resources.displayMetrics
            // Android refuses a widget with more than one and a half screens of pictures
            val room = metrics.widthPixels.toFloat() * metrics.heightPixels / count
            val scale = minOf(metrics.density, sqrt(room / (wide * high)))
            val picture = Bitmap.createBitmap((wide * scale).toInt().coerceAtLeast(1), (high * scale).toInt().coerceAtLeast(1), Bitmap.Config.ARGB_8888)
            val button = face.draw(picture, wide, high, look)
            return RemoteViews(context.packageName, R.layout.widget).apply {
                setImageViewBitmap(R.id.picture, picture)
                setContentDescription(R.id.picture, look.said)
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
