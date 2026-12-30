<img src="packaging/resinote.svg" width="96" alt="">

# resinote

[![☕ 請我喝杯咖啡](https://img.shields.io/badge/請我喝杯咖啡-ffdd00?logo=buymeacoffee&logoColor=black)](docs/SUPPORT.md)

[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [简体中文](README.zh-CN.md) · **繁體中文**

非官方原神助手：查看樹脂，並自動兌換新的兌換碼。支援 Linux、Windows、macOS、Android 和 iOS。

## 功能

- 查看原粹樹脂、洞天寶錢、探索派遣、參量質變儀、每日委託和週常首領
- 尋找新的兌換碼並自動兌換
- 樹脂達到設定值或其他項目就緒時發出通知
- 可選的 HoYoLAB 自動簽到；多個遊戲帳號可分別設定
- 支援繁體中文、簡體中文、英文、韓文和日文（跟隨系統語言）

## 登入資訊

沒有伺服器。登入資訊只儲存在你的裝置上（金鑰圈、鑰匙圈或 Android Keystore），且只傳送給 HoYoverse。

## 安裝

安裝檔在[發行頁面](https://github.com/typhoon1217/resinote/releases)，未在任何應用程式商店上架。

| 系統 | 檔案 | 說明 |
| --- | --- | --- |
| Linux | `.deb`, `.tar.gz` | Debian 12、Ubuntu 24.04 以上 |
| Windows | `-setup.exe`, `.zip` | 未簽署，SmartScreen 會顯示警告 |
| macOS | `.dmg` | macOS 12 以上。請移到「應用程式」檔案夾。首次打開需在系統設定 → 隱私權與安全性中按**強制打開** |
| Android | `.apk` | Android 8 以上 |
| iOS | `.ipa` | iOS 16 以上。未簽署，請用 AltStore 或 Sideloadly 以自己的 Apple ID 安裝。免費 Apple ID 每 7 天需重新簽署 |

## 注意事項

- 僅支援國際服，不支援中國伺服器。
- 在電腦上，請在開啟的瀏覽器視窗中登入，然後關閉該視窗。在 macOS 上請按 ⌘Q 結束該瀏覽器。
- 手機應用程式內無法使用 Google 登入。請使用電腦版的**複製登入資訊**，或設定 HoYoverse 密碼。
- 應用程式關閉後，Android 最快每 15 分鐘檢查一次；iOS 由系統決定，可能間隔數小時。
- HoYoLAB 的介面並未公開，隨時可能變更。使用此類工具的風險由使用者自行承擔。

## 開發

[建置方法與架構（韓文）](docs/DEVELOPMENT.md)

與 HoYoverse 無關。原神和 HoYoLAB 是其各自所有者的商標。
