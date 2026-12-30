# resinote 개발 문서

원신 레진 · 선계 주화 · 탐사 파견 · 매개변수 물질 변환기를 보여 주고, 새 리딤코드를 자동으로 신청하는
비공식 앱 (Linux, Windows, macOS, Android, iOS). 서버 없이 앱이 HoYoverse에 직접 요청한다.

```
crates/core/      화면 없는 본체: HoYoLAB API, 코드 수집, 자동 신청, 알림 판단 (Android에서도 쓸 부분)
crates/desktop/   gpui 창, 키링, 알림, 자동 시작 (Linux, Windows, macOS)
crates/android/   Kotlin이 부르는 JNI 다리
docs/             이 문서와 후원 페이지. 사용자용 설명은 README.*.md (5개 언어, 함께 고친다)
android/          Android 앱 (Kotlin, Jetpack Compose)
crates/ios/       Swift가 부르는 C 다리
ios/              iOS 앱 (SwiftUI)
ci/               패키지를 만드는 스크립트. .github/workflows/build.yml 과 .gitlab-ci.yml 이 부른다
packaging/        아이콘, 실행 항목, Windows 설치 프로그램
```

    tools/install.sh                               # 설치/업데이트 (--remove 로 제거)
    cargo run -p resinote                          # 창
    cargo test -p resinote-core                    # 테스트
    cargo test -p resinote-core -- --ignored       # 실제 서버에 묻는 테스트 (로그인 불필요)
    RESINOTE_DIR=/tmp/x cargo run -p resinote      # 실제 로그인과 설정을 건드리지 않고 시험
    RESINOTE_TIP_URL=https://... cargo build --release   # 후원 버튼 넣기

## 동작

- 코드: 정한 주기마다(기본 30분) 원신 위키(Fandom)의 활성 코드 표와 hoyo-codes.seria.moe를 합친다.
  표에 묶여 있는 코드는 계정당 하나만 쓸 수 있어 하나가 성공하면 멈춘다.
- 신청: 코드 사이 6초. 만료·소진·사용함은 다시 시도하지 않고, 그 밖은 나중에 다시 시도한다.
  로그인 만료처럼 모든 코드에 걸리는 오류면 멈추고, 남은 코드는 그대로 둔다.
- 메모: 레진·주화·파견·변환기는 각각 켜고 끄고 주기를 정한다. HoYoLAB이 넷을 한 번에 주므로 켜진 것 중
  가장 짧은 주기로 한 번 요청한다. 끈 항목은 화면과 알림에서 빠진다. 보안 문자나 요청 과다 응답을 받으면 한 시간 쉰다.
- 계정별 설정: 한 로그인에 원신 계정이 여럿이면 모두 함께 처리한다. 코드 신청·확인 항목·주기·알림은 계정마다 따로 정하고,
  따로 정하지 않은 계정은 `config.json` 맨 위의 공통 값을 쓴다. 출석과 백그라운드 실행은 공통이다.
- 창과 `--background`는 잠금 파일로 한쪽만 일한다. 창은 `state.json`을 보여 줄 뿐이다.
- 로그인: 설치된 Chrome 계열 브라우저를 빈 임시 프로필로 띄우고, 사용자가 로그인하고 창을 닫으면
  hoyolab.com 쿠키만 가져온 뒤 프로필을 지운다. 구글이 원격 제어 중인 브라우저의 로그인을 막아서 창은 평범하게 띄운다. 평소 쓰는 브라우저 프로필은 읽지 않는다.
- 로그인 쿠키는 OS 키링에만 둔다. `config.json`과 `state.json`에는 없다.

## 언어

영어와 한국어는 코드에 `tr("English", "한국어")`로 나란히 쓰고, 일본어·중국어 간체·번체는 `crates/core/src/words.json`에
영어 문구를 키로 둔다. 모든 플랫폼이 이 표를 함께 쓴다. 숫자가 들어가는 문구는 `{}`로 쓰고 바꿔 넣는다.
빠진 번역은 `ci/words.py`가 찾는다 (CI에서도 돈다).

## 알아둘 점

- HoYoLAB API는 비공개라 예고 없이 바뀔 수 있다. 규격은 genshin.py(MIT)를 따랐다.
- 글로벌 서버 전용이다. 중국 서버는 웹 신청이 없다.
- 글꼴 Pretendard(OFL)를 앱에 넣었다: `crates/desktop/fonts/LICENSE.txt`.

## 배포 (GitHub Actions, GitLab CI)

GitHub에서는 그대로 돌고, GitLab에서는 Docker 실행기를 쓰는 리눅스 러너가 있으면 된다. Windows용도 리눅스에서 크로스 컴파일한다.

| 작업 | 결과 (`dist/`) |
| --- | --- |
| linux | `.deb`, `.tar.gz` (glibc 2.36 이상: Debian 12, Ubuntu 24.04 …) |
| windows | `-setup.exe` (관리자 권한 불필요), `.zip` |
| android | `.apk` (Android 8 이상, arm64·arm·x86_64) |
| macos | `.dmg` (macOS 12 이상, Apple·Intel 겸용). GitHub에서만 |
| ios | 서명 없는 `.ipa` (iOS 16 이상). GitHub에서만 |

- 기본 브랜치에 푸시하거나 MR을 열면 작업 아티팩트로 남는다 (30일).
- `Cargo.toml` 버전과 같은 `v0.1.0` 태그를 푸시하면 릴리스가 생기고 파일이 첨부된다.
- APK 서명: `tools/android-key.sh` 로 키를 만들고 안내대로 GitHub 시크릿(또는 GitLab CI/CD 변수)에 넣는다. 없으면 매번 다른 임시 키로
  서명해 이름에 `-testkey` 가 붙고, 설치는 되지만 업데이트는 안 된다. **키를 잃으면 기존 사용자는 업데이트할 수 없다.**
- Windows 파일은 서명하지 않아 SmartScreen 경고가 뜬다. 없애려면 코드 서명 인증서가 필요하다.
- Windows 셰이더는 Microsoft `fxc.exe`를 Wine으로 돌려 만든다 (`ci/shaders.sh`). gpui 버전을 올리면 셰이더 이름이
  gpui_renderer_d3d11의 build.rs와 맞는지 본다.
- 빌드는 Windows SDK와 Android SDK의 라이선스에 동의하는 것으로 간주한다.

로컬에서 CI와 똑같이 돌리기:

    podman run --rm -v $PWD:/src -w /src rust:1-bookworm ci/linux.sh
    podman run --rm -v $PWD:/src -w /src rust:1-trixie ci/windows.sh    # 또는 ci/android.sh

## Android

- 앱이 떠 있는 동안은 계속, 닫혀 있으면 WorkManager가 15분마다(Android의 최소 간격) 한 번씩 확인한다.
- 홈 화면 위젯은 `Face.kt`가 런처가 준 크기에 맞춰 직접 그린다. 40dp부터 420dp까지 글자가 겹치거나 잘리지 않는지
  `FaceTest`가, 실제 위젯으로 붙었을 때의 동작은 `WidgetTest`가 확인한다 (기기나 에뮬레이터 필요, CI에서는 돌지 않음).
- 위젯마다 표시할 항목, 순서, 색을 정한다 (`WidgetActivity`: 위젯을 길게 눌러 설정, 또는 앱 설정). 정하지 않으면 앱 설정에서 켠 항목이 나온다.
- 색은 자동(다크 모드), 라이트, 다크, 휴대폰 테마 중에서 고른다. 갤럭시 테마에는 공개 API가 없어 테마가 바꾸는 시스템 색
  (`tw_screen_background_color_*` 등)을 이름으로 읽는다. One UI는 이 색을 삼성 앱에만 주므로 삼성 설정 앱의 리소스를 열어 읽는다. 읽지 못하면 배경화면 색(Material You), 그것도 없으면 기본 색을 쓴다 (`Palette.kt`).
- 로그인 정보는 Android Keystore 키로 암호화해 앱 폴더에 둔다. 백업에서 제외한다.
- 구글은 앱 안 웹 화면에서의 로그인을 막는다. 구글 계정이면 PC 앱 설정의 "로그인 복사"로 옮기거나 호요버스 비밀번호를 만든다.

## macOS, iOS

스토어에 올리지 않고 Apple 개발자 서명도 없다. 받은 사람이 직접 허용하거나 서명해서 쓴다.
Mac 러너는 비공개 저장소에서 사용 시간이 10배로 계산되어, 태그를 푸시하거나 손으로 돌릴 때만 만든다:

    gh workflow run build --ref <브랜치> -f packages=apple      # 실행 화면도 look-* 아티팩트로 남는다
    ci/macos.sh                                                # Mac에서 직접 (Xcode, Rust 필요). iOS는 ci/ios.sh

- **macOS 설치**: `.dmg`를 열어 resinote를 응용 프로그램 폴더로 옮기고 연다. 처음에는 막히므로
  시스템 설정 → 개인정보 보호 및 보안 → "그래도 열기"를 누른다. 업데이트하면 키체인 접근을 다시 물을 수 있다.
- **macOS 로그인**: 창을 닫아도 브라우저가 끝나지 않으므로 로그인한 뒤 ⌘Q로 종료해야 한다.
- **iOS 설치**: AltStore나 Sideloadly로 자기 Apple ID로 서명해 설치한다. 무료 Apple ID는 7일마다 다시 서명해야 한다.
- **iOS 백그라운드**: 언제 깨울지 iOS가 정한다. 몇 시간씩 걸릴 수 있고, 앱을 밀어서 종료하면 깨우지 않는다. 위젯은 아직 없다.
- **iOS 로그인**: Android처럼 앱 안에서 구글 로그인은 안 된다. PC 앱의 "로그인 복사"를 쓴다.
