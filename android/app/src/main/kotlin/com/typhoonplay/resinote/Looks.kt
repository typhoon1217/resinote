package com.typhoonplay.resinote

import android.content.Context
import androidx.core.content.edit

/** All a widget can show, in the usual order. */
val PARTS = listOf("resin", "realm", "expeditions", "transformer", "tasks", "bosses")

fun partName(part: String) = when (part) {
    "resin" -> tr("Original Resin", "오리지널 레진")
    "realm" -> tr("Realm Currency", "선계 주화")
    "expeditions" -> tr("Expeditions", "탐사 파견")
    "transformer" -> tr("Parametric Transformer", "매개변수 물질 변환기")
    "tasks" -> tr("Daily Commissions", "일일 의뢰")
    else -> tr("Weekly Bosses", "주간 보스")
}

/** How the app and each widget look. Of no concern to the Rust worker, so not in config.json. */
class Looks(context: Context) {
    private val kept = context.getSharedPreferences("looks", Context.MODE_PRIVATE)

    private fun style(key: String) = kept.getString(key, null)?.let { name -> Style.entries.find { it.name == name } }

    var app: Style
        get() = style("app") ?: Style.SYSTEM
        set(value) = kept.edit { putString("app", value.name) }

    /** null: as the app */
    fun style(widget: Int): Style? = style("style-$widget")

    fun style(widget: Int, value: Style?) = kept.edit { putString("style-$widget", value?.name) }

    /** What to show, the large one first; null: what is switched on in the settings */
    fun parts(widget: Int): List<String>? =
        kept.getString("parts-$widget", null)?.split(',')?.filter { it in PARTS }?.ifEmpty { null }

    fun parts(widget: Int, value: List<String>) = kept.edit { putString("parts-$widget", value.joinToString(",")) }

    fun forget(widget: Int) = kept.edit { remove("style-$widget").remove("parts-$widget") }
}
