package com.typhoonplay.resinote

import android.Manifest
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.graphics.Color
import android.os.Bundle
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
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
    private val ask = registerForActivityResult(RequestPermission()) {}

    /** The worker of this visit; it ends by itself when this is no longer the current one. */
    @Volatile private var visit: Any? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // light icons on the dark background, whatever the theme of the phone
        enableEdgeToEdge(SystemBarStyle.dark(Color.TRANSPARENT), SystemBarStyle.dark(Color.TRANSPARENT))
        setContent {
            LaunchedEffect(Unit) {
                while (true) {
                    all = withContext(Dispatchers.IO) { store.read() }
                    delay(1000)
                }
            }
            Theme { Screen(all, this) }
        }
    }

    override fun onStart() {
        super.onStart()
        val mine = Any()
        visit = mine
        thread { Core.work(store.dir, Phone(applicationContext) { visit === mine }, korean, false) }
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
