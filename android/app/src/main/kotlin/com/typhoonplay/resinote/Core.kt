package com.typhoonplay.resinote

/** What the Rust side asks for while it works; called on its thread, and found by these names. */
interface Host {
    fun cookies(): String?
    fun notify(title: String, body: String)
    fun go(): Boolean
}

/** crates/android */
object Core {
    init {
        System.loadLibrary("resinote")
    }

    @JvmStatic external fun work(dir: String, host: Host, locale: String, once: Boolean)
    @JvmStatic external fun login(text: String, all: Boolean): String?
    @JvmStatic external fun read(dir: String): String?
    @JvmStatic external fun words(locale: String): String?
    @JvmStatic external fun write(dir: String, config: String): Boolean
}
