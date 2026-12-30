package com.typhoonplay.resinote

import android.annotation.SuppressLint
import android.graphics.Color
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.view.ViewGroup
import android.webkit.CookieManager
import android.webkit.WebStorage
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.activity.ComponentActivity
import androidx.activity.addCallback
import androidx.activity.compose.setContent
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView

/** HoYoLAB's own page; ends as soon as the login cookies are there. */
class LoginActivity : ComponentActivity() {
    private val hand = Handler(Looper.getMainLooper())
    private lateinit var web: WebView

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        // light icons on the dark background, whatever the theme of the phone
        enableEdgeToEdge(SystemBarStyle.dark(Color.TRANSPARENT), SystemBarStyle.dark(Color.TRANSPARENT))
        web = WebView(this).apply {
            layoutParams = ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT)
            settings.javaScriptEnabled = true
            settings.domStorageEnabled = true
            webViewClient = WebViewClient()
            loadUrl(LOGIN + tr("en-us", "ko-kr"))
        }
        onBackPressedDispatcher.addCallback(this) { if (web.canGoBack()) web.goBack() else finish() }
        setContent {
            Theme {
                Column(Modifier.fillMaxSize().background(Back).safeDrawingPadding()) {
                    Small(
                        tr(
                            "Log in with e-mail and password. Google does not allow its login inside apps; for a Google account, set a HoYoverse password or paste the login from the PC app.",
                            "이메일과 비밀번호로 로그인하세요. Google은 앱 안에서의 로그인을 막습니다. Google 계정이면 호요버스 비밀번호를 설정하거나, PC 앱에서 로그인 정보를 복사해 붙여넣으세요.",
                        ),
                        Modifier.fillMaxWidth().background(Card).padding(16.dp),
                    )
                    AndroidView({ web }, Modifier.fillMaxSize())
                }
            }
        }
        hand.post(::look)
    }

    private fun look() {
        val found = CookieManager.getInstance().getCookie(SITE)?.let { Core.login(it, true) }
        if (found == null) {
            hand.postDelayed(::look, 1000)
            return
        }
        Store(this).login(found)
        finish()
    }

    override fun onDestroy() {
        hand.removeCallbacksAndMessages(null)
        web.destroy()
        // the login is kept in one place only
        CookieManager.getInstance().removeAllCookies(null)
        CookieManager.getInstance().flush()
        WebStorage.getInstance().deleteAllData()
        super.onDestroy()
    }

    private companion object {
        const val SITE = "https://www.hoyolab.com/"

        // The home page asks a phone to get the HoYoLAB app or pick a game first; this one opens the login right away.
        const val LOGIN = "https://act.hoyolab.com/app/community-game-records-sea/m.html?lang="
    }
}
