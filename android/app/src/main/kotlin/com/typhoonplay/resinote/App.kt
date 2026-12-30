package com.typhoonplay.resinote

import android.Manifest
import android.app.Application
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.os.Build
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import androidx.work.Constraints
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.NetworkType
import androidx.work.PeriodicWorkRequest
import androidx.work.WorkManager
import androidx.work.Worker
import androidx.work.WorkerParameters
import java.io.File
import java.security.KeyStore
import java.util.Locale
import java.util.concurrent.TimeUnit
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import kotlin.concurrent.thread
import org.json.JSONObject

val locale: String get() = Locale.getDefault().toLanguageTag()

/** The languages that are not in the code, by the English text; see crates/core/src/lang.rs. */
private object Words {
    @Volatile private var now: Pair<String, JSONObject>? = null

    fun of(locale: String): JSONObject =
        (now?.takeIf { it.first == locale } ?: (locale to JSONObject(Core.words(locale) ?: "{}")).also { now = it }).second
}

fun tr(en: String, ko: String): String {
    if (Locale.getDefault().language == "ko") return ko
    val words = Words.of(locale)
    return words.optString("$en#$ko").ifEmpty { words.optString(en) }.ifEmpty { en }
}

class App : Application() {
    override fun onCreate() {
        super.onCreate()
        val channel = NotificationChannel("news", tr("Resin and codes", "레진과 코드"), NotificationManager.IMPORTANCE_DEFAULT)
        getSystemService(NotificationManager::class.java).createNotificationChannel(channel)
        // Android allows no shorter interval
        val often = PeriodicWorkRequest.Builder(Pass::class.java, 15, TimeUnit.MINUTES)
            .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build())
            .build()
        WorkManager.getInstance(this).enqueueUniquePeriodicWork("pass", ExistingPeriodicWorkPolicy.KEEP, often)
    }

    /** Dark mode or another theme, if the app happens to run; if not, the widget follows when it is next drawn. */
    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        thread { Widget.update(this) }
    }
}

/** One round while the app is closed. */
class Pass(context: Context, parameters: WorkerParameters) : Worker(context, parameters) {
    override fun doWork(): Result {
        val store = Store(applicationContext)
        if (store.hasLogin()) Core.work(store.dir, Phone(applicationContext) { !isStopped }, locale, true)
        Widget.update(applicationContext)
        return Result.success()
    }
}

class Phone(private val context: Context, private val on: () -> Boolean) : Host {
    override fun cookies() = Store(context).login()

    override fun go() = on()

    override fun notify(title: String, body: String) {
        val allowed = Build.VERSION.SDK_INT < 33 ||
            context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
        if (!allowed) return
        val open = PendingIntent.getActivity(
            context, 0, Intent(context, MainActivity::class.java), PendingIntent.FLAG_IMMUTABLE,
        )
        val note = Notification.Builder(context, "news")
            .setSmallIcon(R.drawable.ic_note)
            .setContentTitle(title)
            .setContentText(body)
            .setStyle(Notification.BigTextStyle().bigText(body))
            .setContentIntent(open)
            .setAutoCancel(true)
            .build()
        context.getSystemService(NotificationManager::class.java).notify(title.hashCode(), note)
    }
}

/** The files, and the login encrypted with a key that never leaves the phone's keystore. */
class Store(context: Context) {
    val dir: String = context.filesDir.path
    private val file = File(dir, "login")

    fun hasLogin() = file.exists()

    fun login(): String? {
        if (!file.exists()) return null
        val bytes = file.readBytes()
        val cipher = Cipher.getInstance(KIND)
        cipher.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, bytes, 0, 12))
        return String(cipher.doFinal(bytes, 12, bytes.size - 12))
    }

    /** null logs out. Either way the worker is told to look. */
    fun login(text: String?) {
        if (text == null) {
            file.delete()
        } else {
            val cipher = Cipher.getInstance(KIND)
            cipher.init(Cipher.ENCRYPT_MODE, key())
            val part = File(dir, "login.part")
            part.writeBytes(cipher.iv + cipher.doFinal(text.toByteArray()))
            part.renameTo(file)
        }
        change { put("login", getLong("login") + 1) }
    }

    fun read(): JSONObject? = Core.read(dir)?.let(::JSONObject)

    fun change(edit: JSONObject.() -> Unit) {
        val config = read()?.getJSONObject("config") ?: return
        config.edit()
        Core.write(dir, config.toString())
    }

    /** Changes the settings of one account, which start as a copy of the common ones; Rust drops what does not belong there. */
    fun change(uid: String?, edit: JSONObject.() -> Unit) = change {
        if (uid == null) return@change edit()
        val accounts = getJSONObject("accounts")
        if (!accounts.has(uid)) accounts.put(uid, JSONObject(toString()).apply { remove("accounts") })
        accounts.getJSONObject(uid).edit()
    }

    private fun key(): SecretKey {
        val keys = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (keys.getKey("login", null) as? SecretKey)?.let { return it }
        val use = KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
        val spec = KeyGenParameterSpec.Builder("login", use)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .build()
        return KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore").apply { init(spec) }.generateKey()
    }

    private companion object {
        const val KIND = "AES/GCM/NoPadding"
    }
}
