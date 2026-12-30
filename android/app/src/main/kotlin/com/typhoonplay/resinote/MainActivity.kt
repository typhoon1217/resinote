package com.typhoonplay.resinote

import android.Manifest
import android.appwidget.AppWidgetManager
import android.content.ClipData
import android.content.ClipboardManager
import android.content.ComponentName
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts.RequestPermission
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlin.concurrent.thread
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import org.json.JSONObject

/** Shows state.json and writes config.json; the Rust worker does the rest while this is visible. */
class MainActivity : ComponentActivity() {
    private val store by lazy { Store(this) }
    private var all by mutableStateOf<JSONObject?>(null)
    var style by mutableStateOf(Style.SYSTEM)
        private set
    var widgets by mutableStateOf<List<Int>>(emptyList())
        private set
    private val ask = registerForActivityResult(RequestPermission()) {}

    /** The worker of this visit; it ends by itself when this is no longer the current one. */
    @Volatile private var visit: Any? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        style = Looks(this).app
        setContent {
            LaunchedEffect(Unit) {
                while (true) {
                    all = withContext(Dispatchers.IO) { store.read() }
                    widgets = Widget.ids(this@MainActivity).toList()
                    delay(1000)
                }
            }
            Theme(style) { Screen(all, this) }
        }
    }

    override fun onStart() {
        super.onStart()
        val mine = Any()
        visit = mine
        thread { Core.work(store.dir, Phone(applicationContext) { visit === mine }, locale, false) }
        if (Build.VERSION.SDK_INT >= 33 && store.hasLogin()) ask.launch(Manifest.permission.POST_NOTIFICATIONS)
    }

    override fun onStop() {
        visit = null
        thread { Widget.update(applicationContext) }
        super.onStop()
    }

    fun change(edit: JSONObject.() -> Unit) {
        store.change(edit)
        all = store.read()
    }

    fun change(uid: String?, edit: JSONObject.() -> Unit) {
        store.change(uid, edit)
        all = store.read()
    }

    fun style(value: Style) {
        style = value
        Looks(this).app = value
        thread { Widget.update(applicationContext) }
    }

    fun widget(id: Int) =
        startActivity(Intent(this, WidgetActivity::class.java).putExtra(AppWidgetManager.EXTRA_APPWIDGET_ID, id))

    val canAddWidget get() = AppWidgetManager.getInstance(this)?.isRequestPinAppWidgetSupported == true

    /** The launcher asks the user where to put it. */
    fun addWidget() {
        AppWidgetManager.getInstance(this)?.requestPinAppWidget(ComponentName(this, Widget::class.java), null, null)
    }

    fun logIn() = startActivity(Intent(this, LoginActivity::class.java))

    fun logOut() = store.login(null)

    fun paste() {
        val clip = getSystemService(ClipboardManager::class.java).primaryClip
        val text = clip?.takeIf { it.itemCount > 0 }?.getItemAt(0)?.coerceToText(this)?.toString().orEmpty()
        val found = Core.login(text, false)
        if (found != null) store.login(found)
        else say(tr("There is no HoYoLAB login in the clipboard.", "클립보드에 HoYoLAB 로그인 정보가 없습니다."))
    }

    fun copy(code: String) {
        getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("code", code))
        // newer versions of Android say so themselves
        if (Build.VERSION.SDK_INT < 33) say(tr("Copied", "복사했습니다"))
    }

    fun open(url: String) {
        try {
            startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(url)))
        } catch (_: android.content.ActivityNotFoundException) {
            say(url)
        }
    }

    private fun say(text: String) = Toast.makeText(this, text, Toast.LENGTH_LONG).show()
}
