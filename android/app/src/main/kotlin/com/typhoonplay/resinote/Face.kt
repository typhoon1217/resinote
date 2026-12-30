package com.typhoonplay.resinote

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.PointF
import android.graphics.RectF
import android.graphics.Shader
import android.os.Build
import android.text.TextPaint
import android.text.TextUtils
import androidx.compose.ui.graphics.toArgb
import org.json.JSONObject

/** One value: `value` where there is room, `brief` where there is little. */
class Item(
    /** One of `PARTS` */
    val key: String,
    val label: String,
    val short: String,
    val value: String,
    val brief: String,
    val hint: String,
    val color: Int,
    val part: Float,
    val ready: Boolean = false,
    /** Separate pieces of the bar, and how many of them are gold and how many coloured */
    val pieces: Triple<Int, Int, Int>? = null,
) {
    /** Only the time, if there is one, where the hint is too long */
    val time = Regex("\\d+:\\d+").find(hint)?.value ?: short

    /** 1890 as 1.8k, for the smallest ring */
    val least = brief.toIntOrNull()?.takeIf { it >= 1000 }?.let { "${it / 1000}.${it / 100 % 10}k" } ?: brief
}

/** What a widget shows: values, the first one large, or else a message. */
class Look(val items: List<Item>, val note: String, val message: String = "", val more: String = "") {
    val said get() = if (items.isEmpty()) "$message $more" else items.joinToString { "${it.label} ${it.value} ${it.hint}" }
}

/** Those that are switched on in the settings of the account shown. */
fun shownBySettings(all: JSONObject): List<String> {
    val c = prefs(all.getJSONObject("config"), shown(all)?.getString("uid"))
    return PARTS.filter { c.optJSONObject(it)?.getBoolean("on") ?: true }
}

/** `parts`: what this widget shows and in which order, also what the settings have switched off; null: as they have it. */
fun look(all: JSONObject?, busy: Boolean = false, colors: Palette = Night, parts: List<String>? = null): Look {
    fun say(message: String, more: String) = Look(emptyList(), "", message, more)
    val state = all?.getJSONObject("state")
    if (state == null || state.getString("login") == "missing") {
        return say(tr("Log in", "로그인 필요"), tr("Tap to connect HoYoLAB", "눌러서 HoYoLAB을 연결하세요"))
    }
    if (state.getString("login") == "expired") {
        return say(tr("Log in again", "다시 로그인"), tr("The login has expired", "로그인이 만료되었습니다"))
    }
    val uid = shown(all)?.getString("uid")
    val account = account(state, uid)
    val n = account?.optJSONObject("notes")
        ?: return say(if (busy) tr("Reading…", "읽는 중…") else tr("No data yet", "아직 정보 없음"), state.text("notes_problem") ?: account?.text("notes_problem") ?: tr("Tap to open", "눌러서 여세요"))
    val c = prefs(all.getJSONObject("config"), uid)
    val wanted = parts ?: shownBySettings(all)
    fun on(key: String) = key in wanted
    val t = now()
    val (gold, violet) = colors.gold.toArgb() to colors.violet.toArgb()
    val (blue, jade) = colors.blue.toArgb() to colors.jade.toArgb()
    val items = buildList {
        if (on("resin")) {
            val (most, at, resin) = Triple(n.getInt("resin_max"), n.getLong("resin_full_at"), resin(n))
            val ready = resin >= minOf(c.getInt("resin_at"), most)
            add(
                Item(
                    "resin",
                    tr("Original Resin", "오리지널 레진"), tr("Resin", "레진"), "$resin / $most", "$resin",
                    if (resin >= most) tr("Full", "가득 참") else clock(at) + tr(" full", " 가득 참"),
                    if (ready) gold else blue, resin.toFloat() / maxOf(most, 1), ready,
                ),
            )
        }
        if (on("realm")) {
            val (most, at) = n.getInt("realm_max") to n.getLong("realm_full_at")
            val full = most > 0 && t >= at
            val coins = if (full) most else n.getInt("realm")
            add(
                Item(
                    "realm",
                    tr("Realm Currency", "선계 주화"), tr("Realm", "주화"), "$coins / $most", "$coins",
                    if (full) tr("Full", "가득 참") else clock(at) + tr(" full", " 가득 참"),
                    if (full) gold else jade, coins.toFloat() / maxOf(most, 1), full,
                ),
            )
        }
        if (on("expeditions")) {
            val times = n.getJSONArray("expeditions").let { a -> (0 until a.length()).map(a::getLong) }
            val done = times.count { it <= t }
            val last = times.filter { it > t }.maxOrNull()
            val most = maxOf(n.getInt("expeditions_max"), times.size)
            add(
                Item(
                    "expeditions",
                    tr("Expeditions", "탐사 파견"), tr("Exped.", "파견"), "$done / ${times.size} " + tr("back", "완료"), "$done/${times.size}",
                    if (last != null) clock(last) + tr(" all back", " 모두 완료") else if (times.isEmpty()) tr("Nobody is out", "파견 없음") else tr("All are back", "수령하세요"),
                    if (last == null) gold else violet, 0f, last == null, Triple(most, done, times.size - done),
                ),
            )
        }
        if (on("transformer") && !n.isNull("transformer_at")) {
            val at = n.getLong("transformer_at")
            val ready = at <= t
            val (days, hours) = (at - t) / 86400 to (at - t + 3599) / 3600
            add(
                Item(
                    "transformer",
                    tr("Transformer", "물질 변환기"), tr("Transf.", "변환기"), if (ready) tr("Ready", "사용 가능") else until(at),
                    if (ready) tr("Now", "가능") else if (days > 0) "$days" + tr("d", "일") else "$hours" + tr("h", "시간"),
                    if (ready) tr("Can be used now", "지금 쓸 수 있습니다") else clock(at),
                    if (ready) gold else violet, if (ready) 1f else 1 - (at - t) / (7 * 86400f), ready,
                ),
            )
        }
        if (on("tasks")) {
            val (done, most) = n.getInt("tasks") to n.getInt("tasks_max")
            val claimed = n.getBoolean("tasks_claimed")
            val reward = !claimed && done >= most
            add(
                Item(
                    "tasks",
                    tr("Commissions", "일일 의뢰"), tr("Daily", "의뢰"), "$done / $most", "$done/$most",
                    if (claimed) tr("Reward claimed", "보상 받음") else if (reward) tr("Get the reward", "보상을 받으세요") else tr("Not finished", "의뢰가 남음"),
                    if (reward) gold else jade, done.toFloat() / maxOf(most, 1), reward,
                ),
            )
        }
        if (on("bosses")) {
            val (left, bosses) = n.getInt("bosses_left") to n.getInt("bosses_max")
            add(
                Item(
                    "bosses",
                    tr("Weekly Bosses", "주간 보스"), tr("Boss", "보스"), "$left / $bosses", "$left/$bosses",
                    tr("half price left", "반값 남음"), blue, left.toFloat() / maxOf(bosses, 1),
                ),
            )
        }
    }.sortedBy { wanted.indexOf(it.key) }
    if (items.isEmpty()) return say(tr("Nothing to show", "표시할 항목 없음"), tr("Choose in the widget's settings", "위젯 설정에서 고르세요"))
    return Look(items, if (busy) tr("Updating…", "갱신 중…") else clock(n.getLong("at")) + tr(" read", " 갱신"))
}

/** Draws a `Look` into any size; everything here is in dp. */
class Face(context: Context, private val colors: Palette = Night) {
    private val regular = context.resources.getFont(R.font.pretendard_regular)
    private val bold = context.resources.getFont(R.font.pretendard_semibold)
    private val corner = if (Build.VERSION.SDK_INT < 31) 22f else context.resources.run {
        getDimension(android.R.dimen.system_app_widget_background_radius) / displayMetrics.density
    }
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val stroke = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeCap = Paint.Cap.ROUND }
    private val pen = TextPaint(Paint.ANTI_ALIAS_FLAG or Paint.SUBPIXEL_TEXT_FLAG)
    private var canvas = Canvas()

    /** Where the last drawing has text; the test looks whether any of it collides */
    val words = mutableListOf<RectF>()

    /** The strong words that did not fit even so */
    val cut = mutableListOf<String>()

    private val white = colors.bright.toArgb()
    private val soft = colors.soft.toArgb()
    private val line = colors.line.toArgb()

    /** `less` is said instead where `text` would become too small */
    private class Words(val text: String, val size: Float, val color: Int, val strong: Boolean = false, val less: String = text)

    /** Returns the middle of the refresh button, if there is room for one. */
    fun draw(picture: Bitmap, w: Float, h: Float, look: Look): PointF? {
        words.clear()
        cut.clear()
        canvas = Canvas(picture)
        canvas.scale(picture.width / w, picture.height / h)
        val round = minOf(corner, minOf(w, h) / 2)
        val whole = RectF(0f, 0f, w, h)
        fill.shader = LinearGradient(0f, 0f, w * .4f, h, colors.top.toArgb(), colors.back.toArgb(), Shader.TileMode.CLAMP)
        canvas.drawRoundRect(whole, round, round, fill)
        fill.shader = null
        stroke.color = colors.bright.copy(alpha = .12f).toArgb()
        stroke.strokeWidth = 1f
        canvas.drawRoundRect(RectF(.5f, .5f, w - .5f, h - .5f), round, round, stroke)

        val pad = (minOf(w, h) * .11f).coerceIn(5f, 16f)
        val r = RectF(pad, pad, w - pad, h - pad)
        val main = look.items.firstOrNull()
        val rest = look.items.drop(1)
        val gap = 8f
        if (main == null) {
            lines(r, listOf(Words(look.message, 16f, white, true, look.message.substringBefore(' ')), Words(look.more, 12f, soft)), true)
            return null
        }
        val (rw, rh) = r.width() to r.height()
        when {
            rest.isEmpty() || (rw < 112 && rh < 112) -> return hero(r, main, look.note)
            // a strip
            rh < 84 -> {
                val side = if (rw < 175) rw else (rw * .42f).coerceIn(112f, 190f)
                val count = minOf(rest.size, ((rw - side) / (52 + gap)).toInt())
                if (count == 0) return hero(r, main, look.note)
                val left = RectF(r.left, r.top, r.left + side, r.bottom)
                split(RectF(left.right + gap, r.top, r.right, r.bottom), count, 1, gap).forEachIndexed { i, at -> mini(at, rest[i]) }
                return hero(left, main, look.note)
            }
            // a column
            rw < 124 -> {
                val top = minOf(rw + 18, rh * .55f).coerceAtLeast(minOf(rw, 60f))
                val count = minOf(rest.size, ((rh - top) / (42 + gap)).toInt())
                if (count == 0) return hero(r, main, look.note)
                val high = minOf((rh - top) / count, 72 + gap) * count
                split(RectF(r.left, r.bottom - high + gap, r.right, r.bottom), 1, count, gap).forEachIndexed { i, at -> tile(at, rest[i]) }
                return hero(RectF(r.left, r.top, r.right, r.bottom - high), main, look.note)
            }
            rw > rh * 1.5f -> {
                val side = (rw * .4f).coerceIn(100f, 230f)
                grid(RectF(r.left + side + gap, r.top, r.right, r.bottom), rest, gap)
                return hero(RectF(r.left, r.top, r.left + side, r.bottom), main, look.note)
            }
            else -> {
                val columns = columns(rw, rest.size, gap)
                val rows = (rest.size + columns - 1) / columns
                val least = (rh * .34f).coerceIn(56f, 120f)
                val high = minOf(rh - least - gap, rows * 96f)
                grid(RectF(r.left, r.bottom - high, r.right, r.bottom), rest, gap)
                return hero(RectF(r.left, r.top, r.right, r.bottom - high - gap), main, look.note)
            }
        }
    }

    private fun columns(wide: Float, count: Int, gap: Float) = ((wide + gap) / (112 + gap)).toInt().coerceIn(1, minOf(3, count))

    private fun split(r: RectF, columns: Int, rows: Int, gap: Float): List<RectF> {
        val (w, h) = (r.width() + gap) / columns to (r.height() + gap) / rows
        return (0 until rows).flatMap { y ->
            (0 until columns).map { x -> RectF(r.left + x * w, r.top + y * h, r.left + (x + 1) * w - gap, r.top + (y + 1) * h - gap) }
        }
    }

    /** As many as have room; the last row is stretched to the full width. */
    private fun grid(r: RectF, items: List<Item>, gap: Float) {
        val columns = columns(r.width(), items.size, gap)
        val rows = minOf((items.size + columns - 1) / columns, ((r.height() + gap) / (36 + gap)).toInt().coerceAtLeast(1))
        val shown = items.take(columns * rows)
        shown.chunked(columns).zip(split(r, 1, rows, gap)).forEach { (few, row) ->
            split(row, few.size, 1, gap).zip(few).forEach { (at, item) -> tile(at, item) }
        }
    }

    // ---- pieces ----

    private fun hero(r: RectF, item: Item, note: String): PointF? {
        val (w, h) = r.width() to r.height()
        if (w < h * 1.45f) {
            // the ring, and below it what is left over
            val below = h - w
            val d = if (below >= 16) w else minOf(w, h)
            val foot = if (below >= 16) minOf(below, if (below >= 34) 34f else 17f) else 0f
            val top = r.top + (h - d - foot) / 2
            ring(RectF(r.centerX() - d / 2, top, r.centerX() + d / 2, top + d), item, foot == 0f)
            // a circle leaves the corners free
            val button = if (d >= 100) PointF(r.left + 7, top + 7) else null
            if (button != null) refresh(button)
            if (foot > 0) {
                lines(RectF(r.left, top + d + 2, r.right, top + d + foot), listOf(Words(item.hint, 12f, white, true, item.time), Words(note, 10.5f, soft)), true)
            }
            return button
        }
        val d = minOf(h, w * .46f, 150f)
        ring(RectF(r.left, r.centerY() - d / 2, r.left + d, r.centerY() + d / 2), item, false)
        val text = RectF(r.left + d + minOf(12f, d * .16f), r.top, r.right, r.bottom)
        val button = if (text.width() >= 84 && h >= 56) PointF(r.right - 8, r.top + 8) else null
        if (button != null) {
            refresh(button)
            text.right -= 20
        }
        val big = (h * .17f).coerceIn(13f, 20f)
        lines(text, listOf(Words(item.hint, big, if (item.ready) item.color else white, true, item.time), Words(item.label, 12f, soft, less = item.short), Words(note, 11f, soft)), false)
        return button
    }

    private fun ring(r: RectF, item: Item, hint: Boolean) {
        val d = r.width()
        val thick = (d * .085f).coerceAtLeast(3f)
        val arc = RectF(r).apply { inset(thick / 2, thick / 2) }
        stroke.strokeWidth = thick
        stroke.color = line
        val (count, done, out) = item.pieces ?: Triple(0, 0, 0)
        // room for the round ends of two pieces, and a little more
        val gap = Math.toDegrees(1.6 * thick / (arc.width() / 2)).toFloat()
        if (count > 1 && gap < 300f / count) {
            repeat(count) {
                stroke.color = piece(it, done, out)
                canvas.drawArc(arc, -90f + it * 360f / count + gap / 2, 360f / count - gap, false, stroke)
            }
        } else {
            canvas.drawArc(arc, 0f, 360f, false, stroke)
            stroke.color = item.color
            val part = if (count > 0) done.toFloat() / count else item.part
            if (part > 0) canvas.drawArc(arc, -90f, 360 * part.coerceIn(0f, 1f), false, stroke)
        }
        // the square that fits into the circle, a little wider than high
        val inside = RectF(r).apply { inset(thick + d * .09f, thick + d * .14f) }
        val below = buildList {
            if (d >= 64) add(Words(if (d >= 100 && '/' in item.value && '/' !in item.brief) "/ " + item.value.substringAfter('/').trim() else item.short, d * .115f, soft))
            if (hint && d >= 104) add(Words(item.hint, d * .095f, soft))
        }
        lines(inside, listOf(Words(item.brief, d * .3f, if (item.ready) item.color else white, true, item.least)) + below, true)
    }

    private fun card(r: RectF, item: Item) {
        val round = minOf(12f, r.height() / 3)
        fill.color = (if (item.ready) colors.gold.copy(alpha = .12f) else colors.bright.copy(alpha = .07f)).toArgb()
        canvas.drawRoundRect(r, round, round, fill)
    }

    private fun mini(r: RectF, item: Item) {
        card(r, item)
        val inside = RectF(r).apply { inset(6f, if (height() < 52) 4f else 6f) }
        bar(RectF(inside.left + 2, inside.bottom - 3, inside.right - 2, inside.bottom), item)
        inside.bottom -= 5
        lines(inside, listOf(Words(item.brief, if (r.height() < 52) 13f else 15f, if (item.ready) item.color else white, true), Words(item.short, if (r.height() < 52) 9.5f else 10.5f, soft)), true)
    }

    private fun tile(r: RectF, item: Item) {
        if (r.width() < 92) return mini(r, item)
        card(r, item)
        val inside = RectF(r).apply { inset(10f, if (height() < 50) 6f else 9f) }
        bar(RectF(inside.left, inside.bottom - 4, inside.right, inside.bottom), item)
        inside.bottom -= 7
        val color = if (item.ready) item.color else white
        if (inside.height() >= 32) {
            val large = (inside.height() * .32f).coerceIn(14f, 19f)
            val value = Words(item.value, large, color, true, item.brief)
            // the first ones are the last to be left out, so the label comes second and is drawn first
            lines(inside, listOf(value, Words(item.label, 11.5f, soft, less = item.short), Words(item.hint, 11f, soft)), false, second = true)
        } else {
            val half = inside.width() * .46f
            lines(RectF(inside.left, inside.top, inside.left + half - 3, inside.bottom), listOf(Words(item.label, 12f, soft, less = item.short)), false)
            lines(RectF(inside.left + half + 3, inside.top, inside.right, inside.bottom), listOf(Words(item.value, 14f, color, true, item.brief)), false, right = true)
        }
    }

    private fun bar(r: RectF, item: Item) {
        val round = r.height() / 2
        fun piece(from: Float, to: Float, color: Int) {
            fill.color = color
            canvas.drawRoundRect(RectF(from, r.top, to, r.bottom), round, round, fill)
        }
        val pieces = item.pieces
        if (pieces == null) {
            piece(r.left, r.right, line)
            if (item.part > 0) piece(r.left, r.left + maxOf(r.width() * item.part.coerceAtMost(1f), r.height()), item.color)
            return
        }
        val (count, done, out) = pieces
        val each = (r.width() + 3) / maxOf(count, 1)
        repeat(count) {
            val color = piece(it, done, out)
            piece(r.left + it * each, r.left + (it + 1) * each - 3, color)
        }
    }

    private fun piece(i: Int, done: Int, out: Int) =
        if (i < done) colors.gold.toArgb() else if (i < done + out) colors.violet.toArgb() else line

    private fun refresh(at: PointF) {
        stroke.color = soft
        stroke.strokeWidth = 1.6f
        canvas.drawArc(RectF(at.x - 5.5f, at.y - 5.5f, at.x + 5.5f, at.y + 5.5f), -40f, 290f, false, stroke)
        val (x, y) = at.x + 4.4f to at.y - 3.6f
        canvas.drawLine(x, y, x + .4f, y - 4f, stroke)
        canvas.drawLine(x, y, x - 3.8f, y + .1f, stroke)
    }

    /**
     * Lines in the middle of `r`, each made smaller until it is narrow enough. Those that have no room
     * are left out from the end; `second` draws the second one above the first.
     */
    private fun lines(r: RectF, wanted: List<Words>, middle: Boolean, second: Boolean = false, right: Boolean = false) {
        val space = 1.24f
        var few = wanted.filter { it.text.isNotEmpty() }
        while (few.size > 1 && few.sumOf { (it.size * space).toDouble() } > r.height()) few = few.dropLast(1)
        if (second && few.size > 1) few = listOf(few[1], few[0]) + few.drop(2)
        val sized = few.map { long ->
            val most = minOf(long.size, r.height() / space)
            use(long, most)
            val word = if (pen.measureText(long.text) * maxOf(.72f, minOf(7f / pen.textSize, 1f)) <= r.width()) long else Words(long.less, long.size, long.color, long.strong)
            word to fit(word, r.width(), most)
        }
        var y = r.centerY() - sized.sumOf { (it.second * space).toDouble() }.toFloat() / 2
        for ((word, size) in sized) {
            use(word, size)
            val text = if (pen.measureText(word.text) <= r.width() + 1) word.text
            else TextUtils.ellipsize(word.text, pen, r.width(), TextUtils.TruncateAt.END).toString()
            if (word.strong && text != word.text) cut += word.text
            val wide = pen.measureText(text)
            val x = if (middle) r.centerX() - wide / 2 else if (right) r.right - wide else r.left
            val metrics = pen.fontMetrics
            val high = size * space
            canvas.drawText(text, x, y + high / 2 - (metrics.ascent + metrics.descent) / 2, pen)
            words += RectF(x, y, x + wide, y + high)
            y += high
        }
    }

    private fun use(word: Words, size: Float) {
        pen.typeface = if (word.strong) bold else regular
        pen.color = word.color
        pen.textSize = size
    }

    private fun fit(word: Words, wide: Float, most: Float): Float {
        use(word, most)
        val least = minOf(most, 7f)
        var size = most
        // letters do not shrink quite evenly, so one step is not always enough
        while (size > least && pen.measureText(word.text) > wide) {
            size = maxOf(minOf(size * wide / pen.measureText(word.text), size * .98f), least)
            pen.textSize = size
        }
        return size
    }
}
