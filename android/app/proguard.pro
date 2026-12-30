# called from Rust by name
-keep class com.typhoonplay.resinote.Core { *; }
-keep interface com.typhoonplay.resinote.Host { *; }
-keepclassmembers class * implements com.typhoonplay.resinote.Host { *; }
