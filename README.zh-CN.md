<img src="packaging/resinote.svg" width="96" alt="">

# resinote

[![☕ 请我喝杯咖啡](https://img.shields.io/badge/请我喝杯咖啡-ffdd00?logo=buymeacoffee&logoColor=black)](docs/SUPPORT.md)

[English](README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · **简体中文** · [繁體中文](README.zh-TW.md)

非官方原神助手：查看树脂，并自动兑换新的兑换码。支持 Linux、Windows、macOS、Android 和 iOS。

## 功能

- 查看原粹树脂、洞天宝钱、探索派遣、参量质变仪、每日委托和周常首领
- 查找新的兑换码并自动兑换
- 树脂达到设定值或其他项目就绪时发出通知
- 可选的 HoYoLAB 自动签到；多个游戏账号可分别设置
- 支持简体中文、繁体中文、英语、韩语和日语（跟随系统语言）

## 登录信息

没有服务器。登录信息只保存在你的设备上（密钥环、钥匙串或 Android Keystore），且只发送给 HoYoverse。

## 安装

安装文件在[发布页面](https://github.com/typhoon1217/resinote/releases)，未上架任何应用商店。

| 系统 | 文件 | 说明 |
| --- | --- | --- |
| Linux | `.deb`, `.tar.gz` | Debian 12、Ubuntu 24.04 或更高版本 |
| Windows | `-setup.exe`, `.zip` | 未签名，SmartScreen 会显示警告 |
| macOS | `.dmg` | macOS 12 或更高版本。请移到“应用程序”文件夹。首次打开需在系统设置 → 隐私与安全性中点击**仍要打开** |
| Android | `.apk` | Android 8 或更高版本 |
| iOS | `.ipa` | iOS 16 或更高版本。未签名，请用 AltStore 或 Sideloadly 以自己的 Apple ID 安装。免费 Apple ID 每 7 天需重新签名 |

## 须知

- 仅支持国际服，不支持国服。
- 在电脑上，请在打开的浏览器窗口中登录，然后关闭该窗口。在 macOS 上请按 ⌘Q 退出该浏览器。
- 手机应用内无法使用 Google 登录。请使用电脑版的**复制登录信息**，或设置 HoYoverse 密码。
- 应用关闭后，Android 最快每 15 分钟检查一次；iOS 由系统决定，可能间隔数小时。
- HoYoLAB 的接口并未公开，随时可能变化。使用此类工具的风险由用户自行承担。

## 开发

[构建方法与结构（韩语）](docs/DEVELOPMENT.md)

与 HoYoverse 无关。原神和 HoYoLAB 是其各自所有者的商标。
