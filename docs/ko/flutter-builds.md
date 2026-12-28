[English](../en/flutter-builds.md) | [简体中文](../zh-CN/flutter-builds.md) | 한국어

# Flutter 모바일 빌드 근거

[dui 0fe27945f](https://github.com/de-novo/dui/tree/0fe27945f940c353290b38ff82fcdfd32a3bd306), [Flutter 3.50.4](https://github.com/de-novo/dui/blob/0fe27945f940c353290b38ff82fcdfd32a3bd306/docs/en/flutter-audit.md), Dart 3.14.4의 소스 분석이다. 프레임워크 `fd84ba6db81a704a5cc59ea539c3ecc244c930b3`가 지정한 [엔진](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/bin/internal/engine.version)은 `9cd60c2018612c4602571f959abc20236181c996`이다. 아래 엔진 링크는 프레임워크 체크아웃 기준이다. 특히 로컬 엔진은 실제 바이너리와 캐시를 독립적으로 확인한다. 빌드, 의존성 설치, 아카이브 내보내기와 앱 실행은 하지 않았다.

프로젝트 소스 범위, 중간 커널, 배포용 바이너리, 활성 엘리먼트와 그림은 식별자가 다르다. 빌드 기록과 선택한 프레임으로 연결한다. 패키지만으로 실행 시 위젯 트리, 생성자 인자, 선택한 분기, 스타일 우선값과 배치를 확정할 수 없다. [호스트 관측](flutter-host.md)과 [시나리오](flutter-host-scenarios.md)를 본다.

## 고정할 입력

| 단계 | 기록 | 결과가 바뀌는 이유 |
| --- | --- | --- |
| 프로젝트 | 판본과 로컬 변경 해시, 패키지 루트, 진입점, `pubspec.yaml`, 잠금 파일, 재지정, SDK 제약과 해석된 패키지 구성 | [분리된 UI 패키지](flutter-packages.md)와 로컬 경로를 포함해 실제 라이브러리와 생성자를 확인한다. |
| 구성 | 대상 OS, 아키텍처, 최소 OS, 빌드 모드, 변형 또는 스킴, SDK와 도구 판본, 비공개 값을 뺀 정의 식별자, 컴파일러 옵션, [변형 판정](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/common.dart#L313) | 조건부 가져오기, 환경 상수, 화면 선택, 플랫폼 분기와 [리소스](https://docs.flutter.dev/deployment/flavors)가 다를 수 있다. |
| 생성 입력 | 앱 생성 Dart 출력 해시, [현지화](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/localizations.dart#L16), [플러그인 등록](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/dart_plugin_registrant.dart), [네이티브 빌드와 링크 훅](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/native_assets.dart#L34) | 생성 심벌·델리게이트·링크 라이브러리 누락과 등록 순서가 진입을 막거나 분기를 바꿀 수 있다. 훅은 실행 코드다. |
| 컴파일 | [커널 스냅샷](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/common.dart#L172), 대상, 패키지 구성, 소스 의존성, 최적화, [위젯 생성 추적](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/common.dart#L287), 난독화와 심벌 | 공통 커널 타깃은 `app.dill`을 쓰고 릴리스에서 생성 추적을 뺀다. 실제 빌드에 따라 도달성, 미사용 코드 제거와 심벌 식별이 달라진다. |
| 패키징 | 빌드 ID, 아카이브 해시, 실제 파일 목록, 기기 분할 또는 프레임워크 슬라이스, 엔진과 앱 해시, 번들 식별자와 지연 모듈 | 중간 디렉터리, 배포물과 설치 집합이 다를 수 있다. 없는 근거는 누락으로 두고 비밀값과 서명 자료를 공개하지 않는다. |

## 모드와 실행

일반 모바일 [빌드 모드](https://docs.flutter.dev/testing/build-modes)를 기준으로 한다. [고정 판본의 에뮬레이터 검사](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_info.dart#L601)는 디버그만 허용한다. 대표성 있는 모바일 성능은 실제 기기가 필요하다. DUI 기본 경로에서 에뮬레이터와 시뮬레이터를 시작하지 않는다. 아래는 공식 근거에서 예상한 산출물이다. 개별 앱·기기 결과는 미확인이다.

| 모드 | 실행 | 근거 한계 |
| --- | --- | --- |
| 디버그 | 모바일 JIT, 개발 서비스, 단언과 [핫 리로드](https://docs.flutter.dev/tools/hot-reload) | 디버그 전용 분기와 계측을 남긴다. 리로드, 재시작과 처음 실행을 구분한다. |
| 프로파일 | 모바일 AOT와 일부 추적·성능 분석 기능 | 실제 대상에서 잰다. 위젯 테스트 프로세스는 이 성능 측정을 제공하지 못한다. |
| 릴리스 | 최적화한 모바일 AOT, 일반 디버그 단언과 개발 서비스 없음 | 동일한 원본 실행 전까지 릴리스 동작은 미확인이다. 최적화된 심벌과 리소스 목록으로 위젯 수를 판정하지 않는다. |

## 빌드가 남기는 것

| 대상 | 공식 경로 | 읽을 내용과 확인 사항 |
| --- | --- | --- |
| Android 디버그 | [리소스 작업](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/android.dart#L51) · [로더](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/engine/loader/FlutterApplicationInfo.java#L9) | `flutter_assets`에서 `app.dill`을 복사한 `kernel_blob.bin`, `vm_snapshot_data`, `isolate_snapshot_data`와 리소스를 확인한다. 실제 APK 항목, Android 매니페스트와 엔진 로딩은 따로 확인한다. |
| Android 프로파일과 릴리스 | [AOT 작업](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/android.dart#L173) · [Gradle 중간 배치](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/gradle/src/main/kotlin/tasks/CopyFlutterJniLibsTask.kt#L58) | ABI별 `app.so`가 `libapp.so`가 된다. `libflutter.so`, 앱 라이브러리, 네이티브 의존성과 지연 로드 단위를 나눈다. 선택한 ABI의 기본 및 전달된 분할을 확인한다. |
| Android APK와 AAB | [APK 이름](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/android/gradle.dart#L1276) · [번들 탐색](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/android/gradle.dart#L1297) | 실제 변형과 모드로 `build/app/outputs/flutter-apk`와 `build/app/outputs/bundle`을 확인한다. AAB는 기기에 맞는 APK 전달이 필요하다. 번들만으로 실행한 분할을 알 수 없다. |
| iOS 디버그 | [프레임워크 스텁](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/ios.dart#L207) · [리소스 복사](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/ios.dart#L659) | `App.framework/App`과 `App.framework/flutter_assets`를 본다. 디버그는 스텁과 커널, VM 및 아이솔레이트 데이터를 담을 수 있다. 프레임워크 이름만으로 AOT 여부를 확정하지 않는다. |
| iOS 프로파일과 릴리스 | [AOT 조립](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/ios.dart#L133) · [Xcode 포함](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/bin/xcode_backend.dart#L336) · [엔진](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterDartProject.mm#L127) | 앱 AOT, 엔진 `Flutter.framework`, 리소스, 플러그인 라이브러리, 심벌과 아키텍처를 나눈다. 포함 여부와 실제 선택한 프레임워크를 본다. 시뮬레이터 슬라이스는 기기 슬라이스의 증거가 아니다. |
| iOS 앱, 아카이브와 IPA | [아카이브 경로](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/ios/application_package.dart#L146) · [내보내기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/commands/build_ios.dart#L527) | `.app`, `build/ios/archive/*.xcarchive`와 `build/ios/ipa/*.ipa`를 구분한다. 서명을 끄는 등 아카이브 성공 후에도 내보내기가 없을 수 있다. 실제 제품과 번들 ID를 확인한다. |
| 내장 모듈 | [AAR](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/commands/build_aar.dart) · [iOS 프레임워크](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/commands/build_ios_framework.dart) | 내장 Flutter 표면마다 네이티브 호스트 앱, 엔진 수명, 초기 경로, 메시지 전달자와 뷰 식별자를 기록한다. 모듈 산출물에는 소유 네이티브 계층이 없다. |

[Android 지침](https://docs.flutter.dev/deployment/android)의 예시 `app.aab`와 [도구 예시](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/android/gradle.dart#L1337) `app-release.aab`를 구분한다. 기록된 빌드 결과와 실제 변형을 기준으로 찾는다. [iOS 지침](https://docs.flutter.dev/deployment/ios)은 내보내기 위치를 설명한다. 아카이브와 내보낸 제품은 따로 검증한다.

## 리소스·글꼴과 리로드 경계

- 네이티브 앱에서 [리소스 조립](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L648), `AssetManifest.bin`, `FontManifest.json`, 고지, 패키지 리소스 키, 변형, 변환된 파일과 실제 바이트를 본다. [AssetManifest](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/asset_manifest.dart#L24)로 논리 리소스와 변형을 조회한다. [이전 JSON 파일](https://docs.flutter.dev/release/breaking-changes/asset-manifest-dot-json)만 없는 것은 예상된 동작이다. 실제 맥락에서 선택된 번들과 결과 이미지 키를 다시 확인한다.
- [글꼴 부분 추출](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/icon_tree_shaker.dart#L29), 글꼴 해시, 패밀리와 패키지, 대체 글꼴, 축, 글리프 범위와 [글자 메트릭](flutter-text.md)을 기록한다. 매니페스트의 패밀리 이름만으로 글리프에 사용한 글꼴을 확정할 수 없다. 비동기 로딩, 이미지 디코드 크기, 로딩 실패와 [리소스 해석](https://docs.flutter.dev/ui/assets/assets-and-images)을 확인한다.
- [지연 구성요소](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/deferred_components.dart)와 [설치된 코드 리소스](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/native_assets.dart#L302)를 따로 기록한다. 등록, 로드한 구현과 실제 응답은 별도 근거다. 선택 코드가 없으면 오류나 로딩 분기가 선택될 수 있다.

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| B01 | 같은 진입점, 다른 변형 또는 환경 상수 | 선택된 코드, 경로, 현지화와 리소스를 본다. 오래된 중간 산출물과 재사용한 소스 매핑은 거부한다. <a id="case-b01"></a> |
| B02 | 같은 판본의 디버그 커널, 프로파일과 릴리스 | 생성 코드, 단언 동작, 생성 위치, 실제 링크된 플러그인과 리소스를 본다. 연결 근거 없이 디버그 전용 위치를 옮기지 않는다. <a id="case-b02"></a> |
| B03 | 밀도 변형은 1×, 2×, 4×만 둔다. 1.25, 2, 3, 3.01과 5를 본다. | [선택 규칙](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_resolution.dart#L348)은 각각 2×, 2×, 2×, 4×와 4×를 예상한다. 키와 선택 배율, 디코드 크기와 그린 논리 크기를 나눈다. <a id="case-b03"></a> |
| B04 | 전체·부분 아이콘 글꼴, 글꼴 누락, 늦은 로드와 혼합 문자 | 글리프 가용성, 대체, 줄바꿈과 재배치를 본다. 글꼴 이름 일치만으로 부족하다. <a id="case-b04"></a> |
| B05 | 지연 화면 전달 전, 성공 후와 실패 후 | 선택한 구성요소, 로더 상태, 오류와 재시도를 본다. 활성 트리 밖 항목은 미관측으로 둔다. <a id="case-b05"></a> |
| B06 | 빌드 시 상수, 위젯 본문과 초기 상태를 각각 바꾼다. [리로드](https://docs.flutter.dev/tools/hot-reload), 재시작과 처음 실행을 비교한다. | 핫 리로드가 성공해도 기존 상태를 유지하고 `main`과 기존 `initState`를 다시 실행하지 않는다. 실제 수락된 변경, 유지한 키와 표시한 판본을 본다. 네이티브 변경 등 필요할 때는 다시 빌드한다. <a id="case-b06"></a> |
