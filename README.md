<img src="packaging/resinote.svg" width="96" alt="">

# resinote

[![☕ Buy me a coffee](https://img.shields.io/badge/Buy%20me%20a%20coffee-ffdd00?logo=buymeacoffee&logoColor=black)](docs/SUPPORT.md)

**English** · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md)

Unofficial Genshin Impact companion: shows your resin and redeems new promo codes for you. Linux, Windows, macOS, Android and iOS.

## What it does

- Original Resin, Realm Currency, expeditions, Parametric Transformer, daily commissions and weekly bosses
- Finds new promo codes and redeems them automatically
- Notifies you when resin reaches the amount you choose, and when the rest is ready
- Optional daily HoYoLAB check-in, and several game accounts with their own settings
- English, Korean, Japanese, Simplified and Traditional Chinese, following the system language

## Your login

There is no server. The login is kept on your device (keyring, keychain or Android Keystore) and is sent to HoYoverse only.

## Install

Packages are on the [releases page](https://github.com/typhoon1217/resinote/releases). They are not in any app store.

| System | File | Notes |
| --- | --- | --- |
| Linux | `.deb`, `.tar.gz` | Debian 12, Ubuntu 24.04 or later |
| Windows | `-setup.exe`, `.zip` | Not signed: SmartScreen shows a warning |
| macOS | `.dmg` | macOS 12 or later. Move it to Applications. The first time, allow it with **Open Anyway** in System Settings → Privacy & Security |
| Android | `.apk` | Android 8 or later |
| iOS | `.ipa` | iOS 16 or later. Not signed: install it with AltStore or Sideloadly and your own Apple ID. With a free Apple ID, sign it again every 7 days |

## Good to know

- Global servers only, not the Chinese one.
- On the desktop, log in in the browser window that opens and then close it. On macOS, quit that browser with ⌘Q.
- Google login does not work inside the phone apps. Use **Copy login** in the desktop app, or set a HoYoverse password.
- When closed, the Android app looks every 15 minutes at best. On iOS the system decides, often hours apart.
- HoYoLAB's interface is not public and can change at any time. Using such tools is at your own risk.

## Development

[Build instructions (in Korean)](docs/DEVELOPMENT.md)

Not affiliated with HoYoverse. Genshin Impact and HoYoLAB are trademarks of their owners.
