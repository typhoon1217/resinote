package com.typhoonplay.resinote

import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.LocalActivity
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.IntrinsicSize
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.LocalTextStyle
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.ZoneOffset
import java.time.format.DateTimeFormatter
import org.json.JSONArray
import org.json.JSONObject

private val Colors = staticCompositionLocalOf { Night }
val Back @Composable get() = Colors.current.back
val Card @Composable get() = Colors.current.card
val Line @Composable get() = Colors.current.line
val Soft @Composable get() = Colors.current.soft
val Bright @Composable get() = Colors.current.bright
val Blue @Composable get() = Colors.current.blue
val Jade @Composable get() = Colors.current.jade
val Gold @Composable get() = Colors.current.gold
val Red @Composable get() = Colors.current.red
val Violet @Composable get() = Colors.current.violet
private val Round = RoundedCornerShape(16.dp)
private val Pretendard = FontFamily(
    Font(R.font.pretendard_regular, FontWeight.Normal),
    Font(R.font.pretendard_semibold, FontWeight.SemiBold),
)

@Composable
fun Theme(style: Style, content: @Composable () -> Unit) {
    val context = LocalContext.current
    // read again when the phone changes its theme
    val now = LocalConfiguration.current
    val p = remember(style, now) { palette(context, style) }
    val activity = LocalActivity.current as? ComponentActivity
    LaunchedEffect(p.dark) {
        val bars = SystemBarStyle.auto(android.graphics.Color.TRANSPARENT, android.graphics.Color.TRANSPARENT) { p.dark }
        activity?.enableEdgeToEdge(bars, bars)
    }
    val colors = (if (p.dark) darkColorScheme() else lightColorScheme()).copy(
        primary = p.blue, onPrimary = p.back, background = p.back, surface = p.card, onSurface = p.bright, onBackground = p.bright,
        surfaceContainerHighest = p.line, outline = p.soft,
    )
    MaterialTheme(colors, typography = Typography()) {
        CompositionLocalProvider(
            Colors provides p,
            LocalTextStyle provides TextStyle(fontFamily = Pretendard, fontSize = 15.sp, lineHeight = 21.sp),
            LocalContentColor provides p.bright,
            content = content,
        )
    }
}

// ---- values ----

fun now() = System.currentTimeMillis() / 1000

fun until(at: Long): String {
    val minutes = maxOf(0, at - now() + 59) / 60
    val (d, h, m) = Triple(minutes / 1440, minutes / 60 % 24, minutes % 60)
    val (day, hour, min) = Triple(tr(" d", "일"), tr(" h", "시간"), tr(" min", "분"))
    return when {
        d > 0 -> if (h == 0L) "$d$day" else "$d$day $h$hour"
        h > 0 -> if (m == 0L) "$h$hour" else "$h$hour $m$min"
        else -> "$m$min"
    }
}

fun clock(at: Long): String {
    val time = Instant.ofEpochSecond(at).atZone(ZoneId.systemDefault())
    val hour = time.format(DateTimeFormatter.ofPattern("HH:mm"))
    return when (time.toLocalDate()) {
        LocalDate.now() -> hour
        LocalDate.now().plusDays(1) -> tr("tomorrow", "내일") + " " + hour
        else -> time.format(DateTimeFormatter.ofPattern("MM/dd HH:mm"))
    }
}

fun JSONObject.text(key: String): String? = if (isNull(key)) null else getString(key)

/** One every eight minutes, also since the last reading. */
fun resin(n: JSONObject): Int {
    val (read, most) = n.getInt("resin") to n.getInt("resin_max")
    if (read >= most) return read
    return (most - (maxOf(0, n.getLong("resin_full_at") - now()) + 479) / 480).toInt().coerceIn(read, most)
}

private fun JSONArray.objects() = (0 until length()).map(::getJSONObject)

/** The account the user chose, also before the worker has followed, or else the one the worker did. */
fun shown(all: JSONObject): JSONObject? {
    val (config, state) = all.getJSONObject("config") to all.getJSONObject("state")
    val roles = state.optJSONArray("roles")?.objects().orEmpty()
    return roles.find { it.getString("uid") == config.text("uid") } ?: roles.find { it.getString("uid") == state.text("uid") }
}

/** Its own settings, or the common ones. */
fun prefs(config: JSONObject, uid: String?): JSONObject = uid?.let { config.optJSONObject("accounts")?.optJSONObject(it) } ?: config

/** What the worker found out about it. */
fun account(state: JSONObject, uid: String?): JSONObject? = uid?.let { state.optJSONObject("accounts")?.optJSONObject(it) }

private fun JSONArray.strings() = (0 until length()).map(::getString)

private fun reward(text: String): String {
    val name = text.substringBeforeLast('*').trim().trim('"')
    val count = text.substringAfterLast('*', "")
    val said = when (name) {
        "Primogem" -> tr(name, "원석")
        "Mora" -> tr(name, "모라")
        "Hero's Wit" -> tr(name, "대영웅의 경험")
        "Adventurer's Experience" -> tr(name, "모험가의 경험")
        "Mystic Enhancement Ore" -> tr(name, "정제용 마법 광물")
        "Fine Enhancement Ore" -> tr(name, "정제용 좋은 광물")
        else -> name
    }
    return if (count.isEmpty()) said else "$said ×$count"
}

/** Mirrors `judge` in crates/desktop/src/view.rs */
private class Verdict(val group: Int, val label: String, val color: Color, val why: String = "")

@Composable
private fun judge(offer: JSONObject, tried: JSONObject?, region: String?): Verdict {
    val codes = offer.getJSONArray("codes").strings()
    val attempts = codes.map { tried?.optJSONObject(it) }
    fun of(outcome: String) = attempts.firstOrNull { it?.getString("outcome") == outcome }
    val servers = offer.getString("servers").split(Regex("[^A-Za-z]+")).filter(String::isNotEmpty)
    val mine = when (region) {
        "os_usa" -> "NA"
        "os_euro" -> "EU"
        "os_asia" -> "SEA"
        "os_cht" -> "SAR"
        else -> null
    }
    val last = offer.text("until")
    val later = of("later")
    return when {
        of("redeemed") != null -> Verdict(1, tr("Redeemed", "신청 완료"), Jade, clock(of("redeemed")!!.getLong("at")))
        of("already") != null -> Verdict(1, tr("Used before", "이미 사용함"), Soft)
        attempts.all { it?.getString("outcome") == "refused" } ->
            Verdict(2, tr("Not accepted", "신청 불가"), Red, attempts[0]!!.getString("message"))
        mine != null && servers.isNotEmpty() && servers.none { it == "G" || it == "A" || it == mine } ->
            Verdict(2, tr("Other server", "다른 서버용"), Soft, if (servers == listOf("CN")) tr("China only", "중국 서버 전용") else servers.joinToString())
        last != null && last < LocalDate.now(ZoneOffset.UTC).toString() -> Verdict(2, tr("Expired", "기간 만료"), Soft, last)
        later != null -> Verdict(0, tr("Trying again", "재시도 예정"), Gold, clock(later.getLong("next")) + " · " + later.getString("message"))
        else -> Verdict(0, tr("Waiting", "신청 대기"), Blue)
    }
}

// ---- pieces ----

@Composable
fun Small(text: String, modifier: Modifier = Modifier, color: Color = Soft, align: TextAlign? = null) =
    Text(text, modifier, color = color, fontSize = 13.sp, lineHeight = 18.sp, textAlign = align)

@Composable
private fun Strong(text: String, color: Color = Bright) = Text(text, color = color, fontWeight = FontWeight.SemiBold)

@Composable
private fun Modifier.card(edge: Color = Line) = clip(Round).background(Card).border(1.dp, edge, Round)

@Composable
private fun Bar(part: Float, color: Color, high: Int = 6) {
    val shape = RoundedCornerShape(50)
    Box(Modifier.fillMaxWidth().height(high.dp).clip(shape).background(Line)) {
        Box(Modifier.fillMaxWidth(part.coerceIn(0f, 1f)).fillMaxHeight().clip(shape).background(color))
    }
}

@Composable
private fun Warning(text: String) {
    Text(text, Modifier.fillMaxWidth().clip(Round).background(lerp(Card, Red, .14f)).padding(16.dp), color = Red)
}

@Composable
private fun Press(text: String, main: Boolean = false, act: () -> Unit) {
    Box(
        Modifier.clip(RoundedCornerShape(12.dp)).background(if (main) Blue else Line).clickable(onClick = act)
            .padding(horizontal = 16.dp, vertical = 12.dp),
    ) { Strong(text, if (main) Back else Bright) }
}

@Composable
private fun <T> Choice(now: T, all: List<Pair<T, String>>, pick: (T) -> Unit) {
    // several rows where there is no room for one
    FlowRow(Modifier.clip(RoundedCornerShape(12.dp)).background(Back).padding(3.dp)) {
        for ((value, label) in all) {
            val on = value == now
            Box(
                Modifier.clip(RoundedCornerShape(10.dp)).background(if (on) Line else Color.Transparent)
                    .clickable { pick(value) }.padding(horizontal = 14.dp, vertical = 9.dp),
            ) { Text(label, color = if (on) Bright else Soft, fontWeight = if (on) FontWeight.SemiBold else null, fontSize = 14.sp) }
        }
    }
}

@Composable
private fun Heading(text: String, note: String = "") {
    Row(Modifier.fillMaxWidth().padding(top = 10.dp), Arrangement.SpaceBetween, Alignment.CenterVertically) {
        Strong(text)
        Small(note)
    }
}

@Composable
private fun Toggle(title: String, hint: String, on: Boolean, below: @Composable (() -> Unit)? = null, set: (Boolean) -> Unit) {
    Column(Modifier.fillMaxWidth().padding(horizontal = 18.dp, vertical = 10.dp), Arrangement.spacedBy(8.dp)) {
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f).padding(end = 12.dp)) {
                Text(title)
                if (hint.isNotEmpty()) Small(hint)
            }
            Switch(on, set)
        }
        below?.invoke()
    }
}

// ---- pages ----

private const val REDEEM = "https://genshin.hoyoverse.com/gift"

@Composable
fun Screen(all: JSONObject?, app: MainActivity) {
    var tab by rememberSaveable { mutableIntStateOf(0) }
    Column(Modifier.fillMaxSize().background(Back).safeDrawingPadding(), horizontalAlignment = Alignment.CenterHorizontally) {
        Row(
            Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 10.dp),
            Arrangement.SpaceBetween, Alignment.CenterVertically,
        ) {
            Choice(tab, listOf(0 to tr("Now", "현황"), 1 to tr("Codes", "리딤코드"), 2 to tr("Settings", "설정"))) { tab = it }
            Text(
                "↻",
                Modifier.clip(RoundedCornerShape(12.dp))
                    .clickable { app.change { put("refresh", getLong("refresh") + 1) } }.padding(horizontal = 16.dp, vertical = 8.dp),
                color = Soft, fontSize = 22.sp,
            )
        }
        if (all == null) return@Column
        val (config, state) = all.getJSONObject("config") to all.getJSONObject("state")
        val roles = state.getJSONArray("roles").objects()
        val role = shown(all)
        val mine = prefs(config, role?.getString("uid"))
        // each page keeps its own place
        key(tab) {
            Column(
                Modifier.widthIn(max = 640.dp).fillMaxSize().verticalScroll(rememberScrollState())
                    .padding(horizontal = 16.dp).padding(bottom = 24.dp),
                Arrangement.spacedBy(12.dp),
            ) {
                if (roles.size > 1) Accounts(roles, role, app)
                when (tab) {
                    0 -> Now(mine, state, role, app) { tab = 1 }
                    1 -> Codes(mine, state, role, app)
                    else -> Settings(config, mine, state, roles, role?.getString("uid"), app)
                }
            }
        }
    }
}

@Composable
private fun Accounts(roles: List<JSONObject>, chosen: JSONObject?, app: MainActivity) {
    Row(Modifier.horizontalScroll(rememberScrollState()), Arrangement.spacedBy(8.dp)) {
        for (r in roles) {
            val on = r.getString("uid") == chosen?.getString("uid")
            val server = when (r.getString("region")) {
                "os_asia" -> tr("Asia", "아시아")
                "os_usa" -> tr("America", "아메리카")
                "os_euro" -> tr("Europe", "유럽")
                "os_cht" -> "TW/HK/MO"
                else -> ""
            }
            Column(
                Modifier.clip(Round).background(if (on) lerp(Card, Blue, .12f) else Card).border(1.dp, if (on) Blue else Line, Round)
                    .clickable { app.change { put("uid", r.getString("uid")) } }.padding(horizontal = 16.dp, vertical = 10.dp),
            ) {
                Strong(r.getString("nickname"))
                Small("$server · Lv.${r.getInt("level")}")
            }
        }
    }
}

@Composable
private fun Login(app: MainActivity) {
    Column(Modifier.fillMaxWidth().card().padding(20.dp), Arrangement.spacedBy(12.dp)) {
        Text(tr("Connect HoYoLAB", "HoYoLAB 연결"), fontSize = 19.sp, fontWeight = FontWeight.SemiBold)
        Text(
            tr(
                "Log in on HoYoLAB's page, or paste the login copied from the PC app.",
                "HoYoLAB 페이지에서 로그인하거나, PC 앱에서 복사한 로그인 정보를 붙여넣으세요.",
            ),
        )
        Small(
            tr(
                "The login is stored encrypted on this phone and sent to HoYoverse only.",
                "로그인 정보는 이 휴대폰에 암호화해 저장하고 호요버스에만 전송합니다.",
            ),
        )
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Press(tr("Log in", "로그인"), true, app::logIn)
            Press(tr("Paste", "붙여넣기"), act = app::paste)
        }
    }
}

@Composable
private fun RowScope.Tile(title: String, value: String, hint: String, ready: Boolean, foot: @Composable () -> Unit = {}) {
    Column(
        Modifier.weight(1f).fillMaxHeight().card(if (ready) lerp(Card, Gold, .4f) else Line).padding(16.dp),
        Arrangement.spacedBy(4.dp),
    ) {
        Small(title)
        Text(value, color = if (ready) Gold else Bright, fontSize = 20.sp, lineHeight = 26.sp, fontWeight = FontWeight.SemiBold)
        Small(hint)
        Box(Modifier.padding(top = 6.dp)) { foot() }
    }
}

@Composable
private fun ColumnScope.Now(c: JSONObject, s: JSONObject, role: JSONObject?, app: MainActivity, codes: () -> Unit) {
    val account = account(s, role?.getString("uid"))
    // of the login, or else of this account
    val problem = s.text("notes_problem") ?: account?.text("notes_problem")
    val login = s.getString("login")
    if (problem != null) Warning(problem)
    if (login != "good") Login(app)
    fun on(key: String) = c.getJSONObject(key).getBoolean("on")
    val n = account?.optJSONObject("notes")
    if (n != null) {
        val t = now()
        if (on("resin")) Resin(n, c.getInt("resin_at"))
        val tiles = buildList<@Composable RowScope.() -> Unit> {
            if (on("realm")) add {
                val most = n.getInt("realm_max")
                val at = n.getLong("realm_full_at")
                val full = most > 0 && t >= at
                val coins = if (full) most else n.getInt("realm")
                Tile(
                    tr("Realm Currency", "선계 주화"), "$coins / $most",
                    if (full) tr("Full", "가득 참 · 수령하세요") else until(at) + tr(" until full", " 후 가득 참"), full,
                ) { Bar(coins.toFloat() / maxOf(most, 1), if (full) Gold else Jade) }
            }
            if (on("expeditions")) add {
                val times = n.getJSONArray("expeditions").let { a -> (0 until a.length()).map(a::getLong) }
                val done = times.count { it <= t }
                val last = times.filter { it > t }.maxOrNull()
                Tile(
                    tr("Expeditions", "탐사 파견"), "$done / ${times.size} " + tr("back", "완료"),
                    when {
                        last != null -> until(last) + tr(" until all are back", " 후 모두 완료")
                        times.isEmpty() -> tr("Nobody is out", "보낸 캐릭터가 없습니다")
                        else -> tr("All are back", "모두 완료 · 수령하세요")
                    },
                    last == null,
                ) {
                    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                        repeat(maxOf(n.getInt("expeditions_max"), times.size)) {
                            val color = if (it < done) Gold else if (it < times.size) Violet else Line
                            Box(Modifier.weight(1f).height(6.dp).clip(RoundedCornerShape(50)).background(color))
                        }
                    }
                }
            }
            if (on("transformer")) add {
                val at = if (n.isNull("transformer_at")) null else n.getLong("transformer_at")
                val ready = at != null && at <= t
                Tile(
                    tr("Parametric Transformer", "매개변수 물질 변환기"),
                    if (at == null) tr("Not obtained", "없음") else if (ready) tr("Ready", "사용 가능") else until(at),
                    if (at == null) tr("This account has none", "이 계정에는 없습니다")
                    else if (ready) tr("Can be used now", "지금 쓸 수 있습니다") else clock(at) + tr(" ready", " 사용 가능"),
                    ready,
                ) { Bar(if (at == null) 0f else 1 - (at - t) / (7 * 86400f), if (ready) Gold else Violet) }
            }
            add {
                val (done, most) = n.getInt("tasks") to n.getInt("tasks_max")
                val claimed = n.getBoolean("tasks_claimed")
                Tile(
                    tr("Daily Commissions", "일일 의뢰"), "$done / $most",
                    if (claimed) tr("Reward claimed", "추가 보상까지 받음")
                    else if (done >= most) tr("Reward at Katheryne's", "캐서린에게 추가 보상을 받으세요")
                    else tr("Not finished today", "오늘 의뢰가 남았습니다"),
                    !claimed && done >= most,
                )
            }
            add {
                Tile(
                    tr("Weekly Bosses", "주간 보스"), "${n.getInt("bosses_left")} / ${n.getInt("bosses_max")}",
                    tr("half-price claims left", "반값 횟수 남음"), false,
                )
            }
        }
        for (pair in tiles.chunked(2)) {
            Row(Modifier.fillMaxWidth().height(IntrinsicSize.Min), Arrangement.spacedBy(12.dp)) { pair.forEach { it() } }
        }
        val minutes = (t - n.getLong("at")) / 60
        Small(if (minutes < 1) tr("Updated just now", "방금 갱신") else tr("Updated {} min ago", "{}분 전 갱신").replace("{}", "$minutes"))
    } else if (login == "good" && problem == null) {
        Small(tr("Reading from HoYoLAB…", "HoYoLAB에서 읽는 중…"), Modifier.fillMaxWidth().card().padding(20.dp))
    }
    val tried = role?.let { s.getJSONObject("attempts").optJSONObject(it.getString("uid")) }
    val waiting = s.getJSONArray("offers").objects().count { judge(it, tried, role?.getString("region")).group == 0 }
    Row(
        Modifier.fillMaxWidth().card().clickable(onClick = codes).padding(18.dp),
        Arrangement.SpaceBetween, Alignment.CenterVertically,
    ) {
        Strong(tr("Promo codes", "리딤코드"))
        Small(
            when {
                !on("codes") -> tr("Off", "자동 신청 꺼짐")
                waiting > 0 -> tr("{} waiting", "{}개 신청 대기").replace("{}", "$waiting")
                else -> tr("Nothing new", "새 코드 없음")
            } + "  ›",
        )
    }
}

@Composable
private fun Resin(n: JSONObject, wanted: Int) {
    val (most, at) = n.getInt("resin_max") to n.getLong("resin_full_at")
    val resin = resin(n)
    val gold = resin >= minOf(wanted, most)
    Column(Modifier.fillMaxWidth().card().padding(20.dp), Arrangement.spacedBy(12.dp)) {
        Small(tr("Original Resin", "오리지널 레진"))
        Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.Bottom) {
            Row(verticalAlignment = Alignment.Bottom) {
                Text("$resin", color = if (gold) Gold else Bright, fontSize = 46.sp, lineHeight = 48.sp, fontWeight = FontWeight.SemiBold)
                Text(" / $most", Modifier.padding(bottom = 5.dp), color = Soft, fontSize = 18.sp)
            }
            if (resin >= most) Strong(tr("Full", "가득 찼습니다"), Gold)
            else Column(horizontalAlignment = Alignment.End) {
                Strong(until(at))
                Small(clock(at) + tr(" full", " 가득 참"))
            }
        }
        Bar(resin.toFloat() / maxOf(most, 1), if (gold) Gold else Blue, 10)
    }
}

@Composable
private fun ColumnScope.Codes(c: JSONObject, s: JSONObject, role: JSONObject?, app: MainActivity) {
    (s.text("redeem_problem") ?: account(s, role?.getString("uid"))?.text("redeem_problem"))?.let { Warning(it) }
    s.text("offers_problem")?.let { Warning(tr("The code lists cannot be read: ", "코드 목록을 읽지 못했습니다: ") + it) }
    if (s.getString("login") != "good" || s.getString("redeem_login") != "good") Login(app)
    Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
        val at = s.getLong("offers_at")
        Small(
            when {
                !c.getJSONObject("codes").getBoolean("on") -> tr("Automatic redemption is off", "자동 신청이 꺼져 있습니다")
                at == 0L -> tr("Looking for codes…", "코드를 찾는 중…")
                else -> tr("Last looked ", "마지막 확인 ") + clock(at) + "\n" + tr("Tap a code to copy it", "코드를 누르면 복사됩니다")
            },
            Modifier.weight(1f),
        )
        Press(tr("Redeem page", "공식 교환 페이지")) { app.open(REDEEM) }
    }
    val tried = role?.let { s.getJSONObject("attempts").optJSONObject(it.getString("uid")) }
    val judged = s.getJSONArray("offers").objects().map { it to judge(it, tried, role?.getString("region")) }
    val titles = listOf(tr("To redeem", "신청할 코드"), tr("Done", "처리된 코드"), tr("Not usable", "쓸 수 없는 코드"))
    titles.forEachIndexed { group, title ->
        val of = judged.filter { it.second.group == group }
        if (of.isEmpty()) return@forEachIndexed
        Heading(title, "${of.size}")
        Column(Modifier.fillMaxWidth().card()) {
            of.forEachIndexed { i, (offer, v) ->
                if (i > 0) HorizontalDivider(color = Line)
                val codes = offer.getJSONArray("codes").strings()
                Column(
                    Modifier.fillMaxWidth().clickable { app.copy(codes[0]) }.padding(horizontal = 18.dp, vertical = 12.dp),
                    Arrangement.spacedBy(3.dp),
                ) {
                    Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween) {
                        Strong(codes[0] + if (codes.size > 1) "  +${codes.size - 1}" else "")
                        Text(v.label, color = v.color)
                    }
                    val rewards = offer.getString("rewards").split(';').filter(String::isNotBlank).map(::reward)
                    if (rewards.isNotEmpty()) Small(rewards.joinToString("  ·  "))
                    if (v.why.isNotEmpty()) Small(v.why, Modifier.fillMaxWidth(), align = TextAlign.End)
                }
            }
        }
    }
}

@Composable
private fun ColumnScope.Settings(
    all: JSONObject, c: JSONObject, s: JSONObject, roles: List<JSONObject>, uid: String?, app: MainActivity,
) {
    @Composable
    fun Watch(key: String, title: String, hint: String = "") {
        val watch = c.getJSONObject(key)
        val (on, every) = watch.getBoolean("on") to watch.getInt("every")
        val label = { m: Int -> if (m % 60 == 0) "${m / 60}" + tr(" h", "시간") else "$m" + tr(" min", "분") }
        val choice = @Composable {
            Choice(every, (listOf(10, 30, 60, 180) + every).distinct().sorted().map { it to label(it) }) { m ->
                app.change(uid) { getJSONObject(key).put("every", m) }
            }
        }
        Toggle(title, hint, on, if (on) choice else null) { app.change(uid) { getJSONObject(key).put("on", it) } }
    }
    Heading(tr("Automatic", "자동 실행"))
    Column(Modifier.fillMaxWidth().card()) {
        Watch("codes", tr("Redeem new codes", "새 리딤코드 자동 신청"), tr("Looks for codes and redeems them", "새 코드를 찾아 바로 신청합니다"))
    }
    Heading(tr("What to watch", "확인할 항목"))
    Column(Modifier.fillMaxWidth().card()) {
        Watch("resin", tr("Original Resin", "오리지널 레진"))
        HorizontalDivider(color = Line)
        Watch("realm", tr("Realm Currency", "선계 주화"))
        HorizontalDivider(color = Line)
        Watch("expeditions", tr("Expeditions", "탐사 파견"))
        HorizontalDivider(color = Line)
        Watch("transformer", tr("Parametric Transformer", "매개변수 물질 변환기"))
    }
    Small(
        tr(
            "Switched off means hidden and no notification. HoYoLAB sends these four together, so all are updated when one is due. While the app is closed, Android lets it look every 15 minutes at most, and later when saving power.",
            "끄면 현황과 알림에서 빠집니다. HoYoLAB이 네 항목을 한꺼번에 보내 주므로 하나를 확인할 때 함께 갱신됩니다. 앱을 닫아 두면 Android 제한으로 빨라야 15분마다 확인하고, 절전 중에는 더 늦어질 수 있습니다.",
        ),
    )
    Heading(tr("Notifications", "알림"))
    Column(Modifier.fillMaxWidth().card()) {
        val at = c.getInt("resin_at")
        val choice = @Composable {
            Small(tr("When resin reaches", "레진이 이만큼 차면"))
            Choice(at, (listOf(120, 160, 180, 200) + at).distinct().sorted().map { it to "$it" }) { app.change(uid) { put("resin_at", it) } }
        }
        val on = c.getBoolean("notify")
        Toggle(tr("Show notifications", "알림 받기"), "", on, if (on) choice else null) { app.change(uid) { put("notify", it) } }
    }
    Heading(tr("Look", "화면"))
    Column(Modifier.fillMaxWidth().card().padding(18.dp), Arrangement.spacedBy(8.dp)) { Styles(app.style, false) { app.style(it ?: Style.SYSTEM) } }
    Heading(tr("Home screen widgets", "홈 화면 위젯"))
    Column(Modifier.fillMaxWidth().card()) {
        val widgets = app.widgets
        widgets.forEachIndexed { i, id ->
            if (i > 0) HorizontalDivider(color = Line)
            Row(
                Modifier.fillMaxWidth().clickable { app.widget(id) }.padding(18.dp),
                Arrangement.SpaceBetween, Alignment.CenterVertically,
            ) {
                Text(tr("Widget", "위젯") + if (widgets.size > 1) " ${i + 1}" else "")
                Small(tr("What it shows, colours", "표시할 항목과 색") + "  ›")
            }
        }
        if (widgets.isEmpty()) {
            Row(Modifier.fillMaxWidth().padding(18.dp), Arrangement.spacedBy(12.dp), Alignment.CenterVertically) {
                Small(tr("None on the home screen yet", "아직 홈 화면에 위젯이 없습니다"), Modifier.weight(1f))
                if (app.canAddWidget) Press(tr("Add", "추가"), act = app::addWidget)
            }
        }
    }
    Heading(tr("HoYoLAB account", "HoYoLAB 계정"), if (roles.size > 1) tr("the same for all accounts", "모든 계정에 공통") else "")
    Column(Modifier.fillMaxWidth().card()) {
        val last = s.text("check_in_problem") ?: s.text("checked_in")?.let { tr("Last: ", "마지막 출석: ") + it } ?: tr("Once a day", "하루 한 번")
        Toggle(tr("Daily check-in", "HoYoLAB 자동 출석"), last, all.getBoolean("auto_check_in")) { app.change { put("auto_check_in", it) } }
    }
    if (s.getString("login") != "missing") {
        Row(Modifier.fillMaxWidth().card().padding(18.dp), Arrangement.SpaceBetween, Alignment.CenterVertically) {
            Small(roles.joinToString("\n") { it.getString("nickname") + " · UID " + it.getString("uid") })
            Press(tr("Log out", "로그아웃"), act = app::logOut)
        }
    }
    Small(tr("Unofficial fan-made tool, not affiliated with HoYoverse.", "비공식 팬 제작 도구이며 HoYoverse와 관련이 없습니다."))
}

@Composable
private fun Styles(now: Style?, widget: Boolean, pick: (Style?) -> Unit) {
    val all = listOf(
        Style.SYSTEM to tr("Automatic", "자동"), Style.DAY to tr("Light", "라이트"), Style.NIGHT to tr("Dark", "다크"),
        Style.PHONE to tr("Phone theme", "휴대폰 테마"),
    )
    Choice(now, (if (widget) listOf(null to tr("As the app", "앱과 같게")) else emptyList()) + all, pick)
    Small(
        when (now) {
            null -> tr("Follows the look of the app.", "앱의 화면 설정을 따릅니다.")
            Style.SYSTEM -> tr("Light or dark, as the phone is.", "휴대폰의 다크 모드를 따라 바뀝니다.")
            Style.PHONE -> tr(
                "The colours of the Galaxy theme, or else those from the wallpaper (Android 12 or later).",
                "적용한 갤럭시 테마의 색을 씁니다. 테마가 없으면 배경화면 색을 씁니다 (Android 12 이상).",
            )
            else -> tr("Always the same.", "항상 이 색을 씁니다.")
        },
    )
}

// ---- settings of a widget ----

@Composable
fun WidgetScreen(app: WidgetActivity) {
    val shown = app.shownParts()
    Column(Modifier.fillMaxSize().background(Back).safeDrawingPadding(), horizontalAlignment = Alignment.CenterHorizontally) {
        Column(
            Modifier.widthIn(max = 640.dp).fillMaxSize().verticalScroll(rememberScrollState()).padding(16.dp),
            Arrangement.spacedBy(12.dp),
        ) {
            Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
                Text(tr("Widget", "위젯 설정"), fontSize = 19.sp, fontWeight = FontWeight.SemiBold)
                Press(tr("Done", "완료"), true, app::finish)
            }
            val picture = app.preview(320, 160).asImageBitmap()
            Image(picture, tr("Preview", "미리보기"), Modifier.fillMaxWidth().padding(vertical = 8.dp).height(160.dp))
            Heading(tr("What to show", "표시할 항목"), tr("the first one is large", "맨 위 항목이 크게 나옵니다"))
            Column(Modifier.fillMaxWidth().card()) {
                (shown + (PARTS - shown.toSet())).forEachIndexed { i, part ->
                    if (i > 0) HorizontalDivider(color = Line)
                    val on = part in shown
                    Row(Modifier.fillMaxWidth().padding(horizontal = 18.dp, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text(partName(part), Modifier.weight(1f), color = if (on) Bright else Soft)
                        if (on && i > 0) {
                            val up = tr("Move up", "위로 옮기기") + ": " + partName(part)
                            Text(
                                "↑",
                                Modifier.clip(RoundedCornerShape(12.dp)).semantics { contentDescription = up }.clickable {
                                    app.parts(shown.toMutableList().apply { add(i - 1, removeAt(i)) })
                                }.padding(horizontal = 16.dp, vertical = 10.dp),
                                color = Blue, fontSize = 18.sp,
                            )
                        }
                        // the last one stays: an empty widget is of no use
                        Switch(on, { app.parts(if (it) shown + part else shown - part) }, enabled = !on || shown.size > 1)
                    }
                }
            }
            Small(tr("What does not fit is left out from the end, so make the widget larger to see more.", "위젯이 작으면 아래 항목부터 빠집니다. 더 보려면 위젯을 키우세요."))
            Heading(tr("Colours", "색"))
            Column(Modifier.fillMaxWidth().card().padding(18.dp), Arrangement.spacedBy(8.dp)) { Styles(app.style, true, app::style) }
        }
    }
}
