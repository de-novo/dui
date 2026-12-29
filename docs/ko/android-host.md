[English](../en/android-host.md) | [简体中文](../zh-CN/android-host.md) | 한국어

# Android 빌드 산출물과 호스트 근거

[화면 탐색](android-ui.md) · [렌더러](render-android.md) · [SDK와 라이브러리 해시](../evidence/android/entry/archives.tsv) · [#1495](https://github.com/de-novo/dui/issues/1495) · [Material 호스트 인벤토리](android-view-host.md) · [Compose 호스트 입력](android-compose-host.md) · [Compose 프레임 근거](android-compose-observations.md)

**제한된 호스트에서 Android 앱을 실행하는 경로는 미검증이다.** [`68fb2fd417b090eecbd9cf563bd56323a6cc83d4`](https://github.com/de-novo/dui/commit/68fb2fd417b090eecbd9cf563bd56323a6cc83d4)에서 한 프로젝트의 빌드 변형 하나를 골라 진입점부터 바뀐 첫 프레임까지 확인한다. 기본 경로는 에뮬레이터를 실행하지 않는다. 이 검토에서는 Android 빌드나 런타임 도구를 실행하지 않았다.

## 빌드와 화면 연결

2026-12-29 · [고정 아카이브](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/platforms/reference/pins.json) 17개를 재검사했다. SDK와 소스의 `source.properties`는 API 37.2, 확장 24, 리비전 2와 1을 기록한다. [Compose](https://developer.android.com/jetpack/androidx/releases/compose) Android 모듈 14개는 1.13.1, [Material 3](https://developer.android.com/jetpack/androidx/releases/compose-material3)는 1.5.0이다. 같은 판본의 소스 JAR 15개 해시도 `supplement`로 별도 기록했다. 저장소 고정값과 이번 소스 해시는 출처가 다르다. 이 자료는 대조용이다. 실제 프로젝트의 컴파일러, [AGP와 Gradle](https://developer.android.com/build/releases/gradle-plugin), JDK, 컴파일·최소·대상 SDK, 결정된 모듈 그래프와 잠금 파일을 독립적으로 기록한다.

| 단계 | 입력과 산출물 | 중단 기준 |
| --- | --- | --- |
| [Gradle](https://developer.android.com/build/build-variants) | [프로젝트 태스크](https://developer.android.com/build/building-cmdline), 모듈, 플레이버 차원, 빌드 유형, 소스 세트, 앱 ID, 병합된 런처, 별칭, 딥 링크와 테마를 기록한다. 저장 판본과 생성된 입력도 대조한다. | 디버그 매니페스트가 기본값을 덮어쓸 수 있다. 실패하거나 부분적으로 끝난 빌드로 최신 저장 상태를 검증할 수 없다. |
| [AAPT2](https://developer.android.com/tools/aapt2) · [Views](https://developer.android.com/guide/topics/ui/declaring-layout) | 컴파일한 리소스를 링크부터 패키지의 XML, 테이블 ID, 선택된 스타일, 드로어블과 문자열까지 추적한다. [한정자](https://developer.android.com/guide/topics/resources/providing-resources), 밀도, 로캘, 방향, 야간 모드, 창 크기와 글꼴 배율을 기록한다. 뷰 생성, 부모의 레이아웃 매개변수와 실행 중 설정을 추적한다. | 참조 미해결, 기본 리소스 누락 또는 알 수 없는 오버레이가 있으면 최종값을 보류한다. 코드에서 추가한 자식은 XML에 없을 수 있다. |
| [AAR](https://developer.android.com/studio/projects/android-library) · Compose | 라이브러리 매니페스트, `classes.jar`와 포함된 리소스·네이티브 입력을 확인한다. 프로젝트의 공식 Kotlin 컴파일러와 Compose 플러그인을 기록한다. `setContent`를 실제 컴포지션, 매개변수, 저장 상태, 테마와 수정자 순서에 연결한다. | 라이브러리 선언과 생성된 JVM 메서드만으로 활성 분기를 식별할 수 없다. 축소 도구의 변경은 소스 매핑을 보존하고 재구성은 따로 관측한다. |
| [APK](https://developer.android.com/studio/debug/apk-analyzer) · [AAB](https://developer.android.com/guide/app-bundle/app-bundle-format) | 빌드 결과 해시를 남기고 매니페스트, DEX, 리소스, 자산과 네이티브 라이브러리를 대조한다. 번들은 해당 기기의 [APK 세트](https://developer.android.com/tools/bundletool)와 실제 설치된 기본·기능·설정 분할을 사용한다. | AAB만으로 설치된 콘텐츠를 확정할 수 없다. 프레임 판정 전 포커스를 받은 액티비티, 활성 창, 태스크, 디스플레이와 리소스 설정을 확인한다. |

## 에뮬레이터 없이 확인할 수 있는 범위

| 경로 | 확인할 수 있는 것 | 부족한 근거 |
| --- | --- | --- |
| [Layout Editor](https://developer.android.com/studio/views/layout-editor) · [XML helper](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/platforms/android.mjs#L212-L296) | 선택한 레이아웃과 설정을 미리 본다. 저장소 도우미는 요소 순서, 바이트 범위와 선언값을 별도로 읽고 [리소스 입력](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/platforms/android-app.mjs)도 받을 수 있다. | 뷰 생성 오류, 사용자 지정 그리기, 동적 추가, 서비스 결과와 최종 이벤트 전달은 별도로 관측한다. |
| [Compose Preview](https://developer.android.com/develop/ui/compose/tooling/previews) | 선택한 매개변수와 설정을 확인한다. 미리보기 데이터, 검사 모드, 로컬 효과와 상호작용 상태를 미리보기 입력으로 기록한다. | 네트워크와 파일에 접근할 수 없고 일부 `Context` API가 제한된다. 필요한 의존성이 없으면 `ViewModel`을 만들지 못할 수 있다. |
| [Compose Preview Screenshot Testing](https://developer.android.com/studio/preview/compose-screenshot-testing) | 선택적 호스트 이미지 비교다. 문서의 Gradle 전용 최소 버전은 AGP 8.5.0과 Kotlin 1.9.20이다. IDE 전체 통합은 AGP 9.0과 Kotlin 2.2.10이다. 두 경로 모두 JDK 17과 플러그인 0.0.1-alpha16 이상을 명시한다. 선택 전에 프로젝트를 다시 확인한다. | 실험 설정과 기준 이미지는 일반 매핑과 분리한다. 호스트 이미지가 같아도 입력, 실제 글꼴, 접근성과 기기 렌더링은 미검증이다. |
| [Robolectric](https://developer.android.com/training/testing/local-tests/robolectric) | 프로젝트에 있는 테스트로 JVM에서 리소스와 로컬 생명주기 분기를 검사할 수 있다. 해당 SDK 설정과 대체 동작을 기록한다. | 공식 렌더러 및 실행 앱의 근거와 구분한다. 네이티브, 창 또는 서비스 동작 누락은 미해결로 둔다. |

## 기존 호스트 측정값

[사례](../evidence/android/entry/cases.tsv)는 `pack`과 `key`를 함께 사용한다. 묶음 6개에 1,279행이 있고 이름만 세면 1,041종이다. [호스트 집계](../evidence/android/entry/hosts.tsv)에 있는 길이 입력 파일 147개와 그리기 그룹 7개는 사례 합계에서 제외했다. 프레임 열은 저장된 수치다. `frame1x`는 필드 존재 여부, `scenes`는 저장된 테마, `sourceLabelSha256Prefix`는 출처 레이블 해시의 앞 16자리다. 레이블이 같아도 매개변수가 다를 수 있다.

| 묶음과 개수 | 기록된 호스트 | 첫 비교 |
| --- | --- | --- |
| `android-layouts` 35 · `android` 179 · `android-material` 319 · `android-material2` 224 | [Layoutlib 17.1.1](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/platforms/android-host/setup.sh#L9-L35), 도구 32.5.3. [세션](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/platforms/android-host/src/dui/host/Studio.java#L61-L81) API 37, [휴대폰](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/platforms/android-host/src/dui/host/Folder.java#L12-L37) 411 × 891 dp, `en-US`, 창 장식 제외, [1×와 2×](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/platforms/android-host/src/dui/host/Host.java#L124-L141)에서 밝은 테마와 어두운 테마. 저장된 Android 17 빌드는 SDK 37.2를 기록한다. Material 묶음에는 Material Components 1.14.0이 명시돼 있다. | `AV01` · [선택 명시](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/platforms/android-host/app/res/layout/switch_tint.xml#L1-L6)와 [생략](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/platforms/android-host/app/res/layout/switch_tint_off.xml#L1-L5) 모두 47 × 27로 기록됐다. 실제 선택 상태, 손잡이, 트랙, 비활성 색조, 터치 영역과 읽어 주는 값을 비교한다. 빈 색상 배열은 색조 근거가 되지 않는다. |
| `compose-styles` 48 | [Android Compose 호스트](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/platforms/compose-android-host/src/main/kotlin/ComposePage.kt#L17-L65)는 생명주기와 저장 상태 소유자를 별도로 구성하고 [Kotlin 2.5.0과 JDK 21](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/platforms/compose-android-host/build.gradle.kts)을 사용한다. [클래스 경로](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/platforms/android-host/compose.txt#L10-L23)는 Compose 1.14.0-alpha01이다. 프로젝트의 안정판 런타임에서 다시 확인한다. | `AC03` · [텍스트 동작](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/platforms/compose-android-host/src/main/kotlin/StyleCases.kt#L156-L162)은 `Static` 67 × 20, `Animated` 68 × 20으로 기록됐다. 글꼴, 텍스트, 행 높이, 배율과 방향을 고정한다. 너비 차이를 판정하기 전 글리프 진행 너비와 기준선을 확인한다. |
| `compose` 474 | [데스크톱](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/platforms/compose-host/src/main/kotlin/Host.kt#L150-L187) `ImageComposeScene`과 [Compose Multiplatform 1.13.0](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/platforms/compose-host/build.gradle.kts)을 사용했다. 밝은 테마 474개, 어두운 테마 418개다. | 어두운 테마 기록이 없는 56개는 미해결로 둔다. Android 텍스트, 창 플래그, 입력과 시스템 화면은 독립적으로 비교한다. |

## 기준 캡처와 오판 방지

Android [계획 분기](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/crates/dui/src/android.rs#L742-L818)는 ADB 없이 완료될 수 있다. 준비한 기기 또는 에뮬레이터에서 명시적으로 캡처할 때만 [ADB 렌더러](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/crates/dui/src/android.rs#L623-L703)를 사용한다. 설치 판본과 전경 패키지를 확인한다. 딥 링크가 액티비티보다 우선하고 선택적으로 키 이벤트가 뒤따르며 기본 대기는 200 ms다. 너비는 요청값이다. `resizeDevice`가 참이면 화면 크기가 바뀐다. 전후의 실제 크기와 재정의 크기, 밀도, 여백과 키보드를 기록한다. 사용 중인 개인 기기는 이 시험에 쓰지 않는다.

PNG 서명이 맞아도 계층 덤프가 실패할 수 있다. 실패 시 빈 XML을 대신 사용해도 캡처 결과는 `ready`와 `settled`를 반환할 수 있다. 각 판정에 비어 있지 않고 상태가 일치하는 근거를 요구한다. [노드 판독기](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/crates/dui-core/src/android.rs#L629-L686)는 빈 텍스트 대신 `content-desc`를 쓰고 양수가 아닌 크기를 걸러내며 ID에 등장 횟수를 붙일 수 있다. 그려진 문자열과 접근성 설명, 재사용된 항목과 형제 순서 변화를 구분한다.

독립 검증은 앱 자체의 [생명주기](https://developer.android.com/guide/components/activities/activity-lifecycle) 기록, [Espresso](https://developer.android.com/training/testing/espresso) View 단언 또는 [Compose 테스트](https://developer.android.com/develop/ui/compose/testing) 의미 정보, [UI Automator](https://developer.android.com/training/testing/ui-automator)와 같은 시점의 캡처를 수집한다. 출처를 공유하는 검사는 표시한다. 텍스트, 대상, 기하, 그리기 순서와 상태 변화를 버전 모델 및 양쪽 GPUI 출력과 대조한다. [설정 변경](https://developer.android.com/guide/topics/resources/runtime-changes)과 저장 판본은 새 실행과 다시 비교한다.

<a id="column"></a>

## Android 렌더러 분모 대조

이전 [렌더러 보고서](render-android.md)는 [열 비교](../evidence/android/entry/column.tsv)와 [달라진 199행](../evidence/android/entry/column-diff.tsv)을 함께 본다. 셀 이름은 해당 판본에서 읽었다. 탐색, 실제 Android 기능이나 GPUI 지원을 측정한 값이 아니다.

| 판본 | 전체 | 스타일 | 지원 | 근거 부족 | 미구현 | 플랫폼 제약 |
| --- | --- | --- | --- | --- | --- | --- |
| [`00f120a41`](https://github.com/de-novo/dui/commit/00f120a41a40012edf0f9816ca8f140113efd0fa) | 1,453 | 1,428 | 217 | 1,236 | 0 | 0 |
| [`68fb2fd41`](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/rules/render/android.json) | 1,648 | 1,623 | 217 | 1,329 | 98 | 4 |

이전 키 1,453개의 상태는 그대로다. 지원 217개는 스타일 211개, `when` 5개, `node.layer` 1개다. 역할 9개와 동작 10개는 계속 미지원이다. 새 스타일 195개 중 97개는 근거 부족, 98개는 미구현이다. `baseline` 4개의 사유가 `platform-lacks`로 바뀌었다.

[기대값](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/adapters/render-android/fixtures/expectations.json)과 연결된 예제 컴포넌트 ID는 이전 1,453개 키와 정확히 일치한다. [검사기](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/adapters/render-android/tools/check.py#L103-L126)는 여전히 파생 키 1,453개를 기대하며 [파생 집합](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/adapters/render-android/tools/cells.py#L114-L126)과 열도 따로 대조한다. 재실행을 근거로 삼기 전에 생성, 검사기, 예제와 증빙 범위를 맞춘다. 검사기 실행이나 판정 수정은 하지 않았다.
