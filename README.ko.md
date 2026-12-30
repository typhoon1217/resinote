<img src="packaging/resinote.svg" width="96" alt="">

# resinote

[![☕ 커피 한 잔 후원](https://img.shields.io/badge/커피%20한%20잔%20후원-ffdd00?logo=buymeacoffee&logoColor=black)](docs/SUPPORT.md)

[English](README.md) · **한국어** · [日本語](README.ja.md) · [简体中文](README.zh-CN.md) · [繁體中文](README.zh-TW.md)

원신 레진을 보여 주고 새 리딤코드를 자동으로 신청하는 비공식 앱. Linux, Windows, macOS, Android, iOS.

## 기능

- 오리지널 레진, 선계 주화, 탐사 파견, 매개변수 물질 변환기, 일일 의뢰, 주간 보스 확인
- 새 리딤코드를 찾아 자동으로 신청
- 레진이 정한 양에 도달하거나 다른 항목이 준비되면 알림
- HoYoLAB 자동 출석(선택), 여러 게임 계정을 각각 따로 설정
- 한국어, 영어, 일본어, 중국어 간체·번체 지원 (시스템 언어를 따름)

## 로그인 정보

서버가 없습니다. 로그인 정보는 내 기기(키링, 키체인, Android Keystore)에만 저장하고 호요버스에만 전송합니다.

## 설치

설치 파일은 [릴리스 페이지](https://github.com/typhoon1217/resinote/releases)에 있습니다. 앱 스토어에는 없습니다.

| 시스템 | 파일 | 참고 |
| --- | --- | --- |
| Linux | `.deb`, `.tar.gz` | Debian 12, Ubuntu 24.04 이상 |
| Windows | `-setup.exe`, `.zip` | 서명이 없어 SmartScreen 경고가 뜹니다 |
| macOS | `.dmg` | macOS 12 이상. 응용 프로그램 폴더로 옮기세요. 처음에는 시스템 설정 → 개인정보 보호 및 보안에서 **그래도 열기**로 허용해야 합니다 |
| Android | `.apk` | Android 8 이상 |
| iOS | `.ipa` | iOS 16 이상. 서명이 없어 AltStore나 Sideloadly로 본인 Apple ID로 설치합니다. 무료 Apple ID는 7일마다 다시 서명해야 합니다 |

## 알아둘 점

- 글로벌 서버 전용입니다. 중국 서버는 지원하지 않습니다.
- PC에서는 새로 열린 브라우저 창에서 로그인한 뒤 그 창을 닫으세요. macOS에서는 ⌘Q로 브라우저를 종료하세요.
- 휴대폰 앱 안에서는 구글 로그인이 안 됩니다. PC 앱의 **로그인 복사**를 쓰거나 호요버스 비밀번호를 설정하세요.
- 앱을 닫아 두면 Android는 빨라야 15분마다 확인합니다. iOS는 시스템이 정하며 몇 시간씩 걸릴 수 있습니다.
- HoYoLAB API는 비공개라 예고 없이 바뀔 수 있습니다. 이런 도구를 쓰는 책임은 사용자에게 있습니다.

## 개발

[빌드 방법과 구조](docs/DEVELOPMENT.md)

HoYoverse와 관련이 없습니다. 원신과 HoYoLAB은 각 소유자의 상표입니다.
