package com.typhoonplay.resinote

import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** On a device or emulator, with network: gradle :app:connectedDebugAndroidTest. Logs out. */
class StoreTest {
    private val context = InstrumentationRegistry.getInstrumentation().targetContext
    private val store = Store(context)
    private val pasted = "ltoken_v2=v2_secret; ltuid_v2=1; ltmid_v2=x; cookie_token_v2=v2_other; account_id_v2=1; account_mid_v2=x"

    @After fun end() = store.login(null)

    @Test fun keepsTheLoginEncryptedAndWorksWithIt() {
        assertNull(Core.login("nothing", false))
        val login = Core.login(pasted, true)!!
        store.login(login)
        assertEquals(login, store.login())
        assertFalse(String(File(store.dir, "login").readBytes(), Charsets.ISO_8859_1).contains("secret"))

        // HoYoLAB does not know this login, and the user is told once
        val told = mutableListOf<String>()
        val host = object : Host {
            override fun cookies() = store.login()
            override fun notify(title: String, body: String) { told += title }
            override fun go() = true
        }
        repeat(2) { Core.work(store.dir, host, false, true) }
        assertEquals("expired", store.read()!!.getJSONObject("state").getString("login"))
        assertEquals(listOf("Log in to HoYoLAB again"), told)
        assertTrue(store.read()!!.getJSONObject("state").getJSONArray("offers").length() > 0)

        store.login(null)
        assertFalse(store.hasLogin())
    }
}
