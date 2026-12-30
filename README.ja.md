<img src="packaging/resinote.svg" width="96" alt="">

# resinote

[![☕ コーヒーをおごる](https://img.shields.io/badge/コーヒーをおごる-ffdd00?logo=buymeacoffee&logoColor=black)](docs/SUPPORT.md)

[English](README.md) · [한국어](README.ko.md) · **日本語** · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md)

原神の樹脂を表示し、新しい交換コードを自動で申請する非公式アプリ。Linux、Windows、macOS、Android、iOS対応。

## 機能

- 天然樹脂、洞天宝銭、探索派遣、参量物質変化器、デイリー依頼、週ボスの確認
- 新しい交換コードを見つけて自動で申請
- 樹脂が指定した量に達したときや、ほかの項目の準備ができたときに通知
- HoYoLABの自動ログインボーナス（任意）、複数のゲームアカウントを個別に設定
- 日本語、英語、韓国語、中国語（簡体字・繁体字）に対応（システムの言語に従います）

## ログイン情報

サーバーはありません。ログイン情報は端末内（キーリング、キーチェーン、Android Keystore）にのみ保存し、HoYoverseにのみ送信します。

## インストール

ファイルは[リリースページ](https://github.com/typhoon1217/resinote/releases)にあります。アプリストアでは配布していません。

| システム | ファイル | 備考 |
| --- | --- | --- |
| Linux | `.deb`, `.tar.gz` | Debian 12、Ubuntu 24.04以降 |
| Windows | `-setup.exe`, `.zip` | 署名がないためSmartScreenの警告が出ます |
| macOS | `.dmg` | macOS 12以降。「アプリケーション」フォルダに移動してください。初回はシステム設定 → プライバシーとセキュリティの**このまま開く**で許可が必要です |
| Android | `.apk` | Android 8以降 |
| iOS | `.ipa` | iOS 16以降。署名がないため、AltStoreやSideloadlyを使い自分のApple IDでインストールします。無料のApple IDでは7日ごとに再署名が必要です |

## 注意点

- グローバルサーバー専用です。中国サーバーには対応していません。
- パソコンでは、開いたブラウザでログインしてからそのウィンドウを閉じてください。macOSでは⌘Qでブラウザを終了してください。
- スマホアプリ内ではGoogleログインが使えません。PCアプリの**ログイン情報をコピー**を使うか、HoYoverseのパスワードを設定してください。
- アプリを閉じている間、Androidは最短15分ごとに確認します。iOSではシステムが決めるため、数時間空くこともあります。
- HoYoLABのAPIは非公開で、予告なく変わることがあります。このようなツールの利用は自己責任でお願いします。

## 開発

[ビルド方法と構成（韓国語）](docs/DEVELOPMENT.md)

HoYoverseとは関係ありません。原神およびHoYoLABは各権利者の商標です。
