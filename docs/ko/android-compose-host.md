[English](../en/android-compose-host.md) | [简体中文](../zh-CN/android-compose-host.md) | 한국어

# Compose UI · Android 호스트에서 확인할 수 있는 화면

[Android 호스트](android-host.md) · [Material Views](android-view-host.md) · [Compose](android-compose.md) · [SDK](android-compose-sdk.md) · [#1495](https://github.com/de-novo/dui/issues/1495) · [Compose 프레임 근거](android-compose-observations.md)

`AC03`은 기록한 컨트롤과 서체를 확인한다. `AC02`는 먼저 앱 빌드를 찾는다. [호스트](https://github.com/de-novo/dui/blob/26c6fe60389fa7884a05565451ca4b009087b67b/scripts/platforms/compose-android-host/src/main/kotlin/ComposePage.kt#L20-L65)는 자체 콘텐츠를 만들고 수명 주기 소유자가 없으면 빈 저장 상태를 복원하고 재개된 수명 주기를 제공한다. [라이브러리 58개](https://github.com/de-novo/dui/blob/26c6fe60389fa7884a05565451ca4b009087b67b/scripts/platforms/android-host/compose.txt#L1-L58)에는 [설정 화면](https://github.com/de-novo/dui/blob/26c6fe60389fa7884a05565451ca4b009087b67b/fixtures/android-compose/src/main/java/sh/dui/fixture/SettingsActivity.kt#L26-L55)에서 쓰는 `activity-compose`와 `material3-android`가 모두 없다. 이 목록을 재현해도 해당 액티비티의 상태와 픽셀은 확정할 수 없다.

2026-12-29 · [dui `26c6fe60389fa7884a05565451ca4b009087b67b`](https://github.com/de-novo/dui/commit/26c6fe60389fa7884a05565451ca4b009087b67b) · [`dui.tsv`](../evidence/android/compose-host/dui.tsv) · [`archives.tsv`](../evidence/android/compose-host/archives.tsv) · [`setup.tsv`](../evidence/android/compose-host/setup.tsv) · [`platform.tsv`](../evidence/android/compose-host/platform.tsv)

기존 소스, 아카이브와 클래스 파일을 정적으로 대조했다. 앱, 호스트, 컴파일러, 에뮬레이터, 시뮬레이터는 실행하지 않았다. 아래의 조건부 실패는 검증 대상이다. 실행 시 도달 여부, 변환, 그리기와 독립 대조는 **미검증**이다.

## 상호작용을 판단하기 전에 첫 스크롤 확인하기

[`build-refs.tsv`](../evidence/android/compose-host/build-refs.tsv) · [`reads.tsv`](../evidence/android/compose-host/reads.tsv) · [`sources.tsv`](../evidence/android/compose-host/sources.tsv) · [`dispatcher.tsv`](../evidence/android/compose-host/dispatcher.tsv)

[호스트 클래스](https://github.com/de-novo/dui/blob/26c6fe60389fa7884a05565451ca4b009087b67b/scripts/platforms/android-host/material-src/android/os/Build.java#L7-L29)에 `SDK_INT`는 있으나 SDK 부 버전을 구분하는 [`SDK_INT_FULL`](https://developer.android.com/reference/android/os/Build.VERSION#SDK_INT_FULL)이 없다. Layoutlib에는 다른 바이너리 이름인 `android.os._Original_Build$VERSION` 아래에 이 필드가 있다. 라이브러리 상수 풀의 `Build` 및 `Build.VERSION` 필드 참조 310개 중 308개가 제공된 선언과 일치한다. 나머지 2개는 `getstatic` 명령 3곳으로 이어진다. [Android 37.2 소스](../evidence/android/entry/archives.tsv)의 `src/android/os/Build.java` 456, 1294–1300, 1515–1534행에서 경계값을 확인한다.

| 경로와 소스 행 | 전체 버전을 읽는 조건 | 남길 증거 |
| --- | --- | --- |
| `AndroidComposeView` · 3761 | 스크롤 변경 중 주 API ≥ 36이면 읽는다. 다음 비교 기준은 36.1이다. | 호출 전후 오프셋, 가시 키, 접근성 알림, 뷰 트리 관찰자. |
| `AndroidComposeView` · 2942 | 터치 모드 밖에서 회전 입력으로 초점을 옮길 때 스크롤 축이 0이 아니고 주 API ≥ 37이면 읽는다. 37.1과 대조한다. | 축 값이 0인 경우와 터치 모드를 따로 비교한다. 초점 대상, 임계값과 이벤트 소비를 기록한다. |
| `BuildCompat.isAtLeastB_1` · 338 | 주 API ≥ 36에서 호출되면 36.1을 검사한다. | 먼저 실제 호출자를 찾는다. 이 참조만으로 화면 변화를 판단할 수 없다. |

두 플랫폼 아카이브 모두 37.2를 기록한다. 제공된 클래스가 선택되고 JVM이 이 누락 필드를 해석하면 [필드 해석](https://docs.oracle.com/javase/specs/jvms/se21/html/jvms-5.html#jvms-5.4.3.2) 단계에서 `NoSuchFieldError`가 발생한다. 클래스 출처, 실제 버전, 최초 실패 명령, 마지막 성공 프레임을 기록한다. 첫 그리기 성공과 스크롤 완료를 구분한다.

## 픽셀 비교 전 입력 대조

[`compiler.tsv`](../evidence/android/compose-host/compiler.tsv) · [`fixture.tsv`](../evidence/android/compose-host/fixture.tsv) · [`differences.tsv`](../evidence/android/compose-host/differences.tsv) · [`duplicates.tsv`](../evidence/android/compose-host/duplicates.tsv) · [`symbols.tsv`](../evidence/android/compose-host/symbols.tsv) · [`resource-refs.tsv`](../evidence/android/compose-host/resource-refs.tsv)

라이브러리 58개와 네이티브 대안 양쪽을 포함한 설정 파일 13개가 모두 해시와 일치했다. 한 호스트에서는 선택한 네이티브 자료만 센다. 표 참조는 첫 데이터 행을 2로 센다. 아카이브 목록과 원문은 1행부터 센다.

| 경계 | 정적 결과와 남은 확인 |
| --- | --- |
| [Layoutlib](https://github.com/de-novo/dui/blob/26c6fe60389fa7884a05565451ca4b009087b67b/scripts/platforms/android-host/setup.sh#L8-L38) · [Studio](https://github.com/de-novo/dui/blob/26c6fe60389fa7884a05565451ca4b009087b67b/scripts/platforms/android-host/src/dui/host/Studio.java#L33-L53) | 17.1.1과 도구 32.5.3이다. 네이티브 대상을 일치시킨다. 설정 기본값은 `mac-arm`이며 Studio는 Mac 이외 호스트에서 `linux`를 고른다. 각각 파일 272개 중 공통 경로 268개의 바이트가 같고 글꼴 208개가 포함된다. 각자 고유한 4개 경로는 네이티브 라이브러리와 그 라이선스다. 입력 일치만으로 래스터화 결과를 확정할 수 없다. |
| [Libraries](https://github.com/de-novo/dui/blob/26c6fe60389fa7884a05565451ca4b009087b67b/scripts/platforms/android-host/libraries.mjs#L79-L100) · [AAR](https://developer.android.com/studio/projects/android-library) | AAR 44개와 JAR 14개에 일반 클래스 항목 10427개가 있고 7571개가 공개다. 모듈 서술자와 다중 릴리스 메타데이터는 제외한다. 직접 JAR 14개와 각 AAR의 주 클래스 아카이브를 사용한다. 린트 아카이브 15개, 검사기 아카이브와 `graphics-path`의 네이티브 파일 4개는 별도로 기록한다. 존재만으로 로드를 입증할 수 없다. |
| [Classpath](https://github.com/de-novo/dui/blob/26c6fe60389fa7884a05565451ca4b009087b67b/scripts/platforms/android-controls.mjs#L74-L129) | 생성 클래스 추가 전에 라이브러리와 선택된 설정 JAR 9개를 대조한다. 서로 다른 클래스 경로 43435개 중 58개가 두 번 등장한다. 애너테이션 클래스 57개는 바이트가 일치한다. `ListenableFuture`는 공개 서명이 같으나 바이트가 다르다. 충돌 판단 전에 실제 로드된 클래스를 확인한다. |
| [Kotlin](https://github.com/de-novo/dui/blob/26c6fe60389fa7884a05565451ca4b009087b67b/scripts/platforms/compose-android-host/build.gradle.kts#L4-L24) · [Gradle](https://docs.gradle.org/current/userguide/dependency_locking.html) | 프로젝트는 Kotlin과 Compose 플러그인 2.5.0, JDK 21을 선택한다. 잠긴 좌표 20개 중 3개가 라이브러리 목록에도 있다. 표준 라이브러리 2.5.0 / 2.2.20, 코루틴 1.8.0 / 1.9.0, 애너테이션 13.0 / 23.0.0을 구성별로 비교한다. 시작 경로에서 설정용 표준 라이브러리 2.2.10은 걸러진다. 실제 컴파일 경로와 프로세스 경로를 나눠 확인한다. |
| [Fixture](../evidence/android/trials/modules.tsv) · [SDK](../evidence/android/compose/modules.tsv) | 호스트의 Compose 1.14.0-alpha01 아카이브 14개 중 10개가 기존 SDK 해시와 일치한다. 픽스처 참조 19개와 공통 모듈 13개를 대조한다. 픽스처 공개 멤버 키 34363개와 호스트 35102개 중 33935개가 일치한다. 호스트 전용 1167개와 픽스처 전용 428개는 바이너리 소유자, 멤버 종류, 이름과 서술자로 확인한다. 합성 키도 포함한다. 불일치는 서술자 변경일 수 있다. 나머지 픽스처 참조 6개는 목록에 모듈이 없다. |
| `R.txt` | 기호 427개는 유형과 이름 쌍 264개에 해당한다. 배열 19개와 인덱스 120개도 보존한다. 상수 풀 참조 289개는 모두 소유자, 필드와 서술자가 일치했다. 모듈 간 참조 5개는 소비한 인셋, 수명 주기와 저장 상태에 해당한다. 원래 화면에서 적용된 리소스 ID, 소유자와 선택된 구성을 검증한다. |

## 먼저 확인할 관측값

[호스트 기록](https://github.com/de-novo/dui/blob/26c6fe60389fa7884a05565451ca4b009087b67b/scripts/platforms/android-host/src/dui/host/Host.java#L59-L111)은 제공된 트리를 기하 및 부분 정보와 연결한다. [하드웨어 표시](https://github.com/de-novo/dui/blob/26c6fe60389fa7884a05565451ca4b009087b67b/scripts/platforms/android-host/src/dui/host/Studio.java#L85-L92)는 호스트가 설정한다. 실제 그리기 결과를 따로 남긴다. [미리보기](https://developer.android.com/develop/ui/compose/tooling/previews)와 [스크린샷 테스트](https://developer.android.com/develop/ui/compose/tooling/screenshot-testing)는 에뮬레이터 없이 격리된 컨트롤을 확인하는 수단이다. 독립 [앱 테스트](https://developer.android.com/develop/ui/compose/testing)는 기본 경로 밖에서 기기나 명시적으로 선택한 에뮬레이터를 사용한다.

| 사례 | 관측 및 비교 |
| --- | --- |
| CH01 | 새 페이지마다 같은 텍스트 컨트롤을 두 번 확인하고 루트를 재사용한다. 수명 주기 소유자와 `dispatcher.tsv`의 두 필드를 추적한다. 두 번째 효과가 없으면 시계와 콜백을 확인한 뒤 이전 텍스트가 남는 원인을 판단한다. |
| CH02 | 글꼴 파일을 고정한다. 화면 밀도와 글자 배율을 분리하고 테마를 바꾼다. 줄 수, 글리프 이동 폭, 배율이 적용된 경계와 전경색을 비교한다. 앱의 대체 글꼴로도 확인한다. |
| CH03 | 스크롤 가능한 실제 화면에서 정지, 처음 소비한 스크롤과 취소된 제스처를 비교한다. 위 조건부 읽기와 경계, 다음 가능한 동작을 기록한다. 호스트에 해당 사례가 없으면 미확인으로 둔다. |
| CH04 | `AC02`에서 스위치를 따로 또는 함께 비교한다. 화면 재생성 후 반복한다. 앱 초기 상태와 복원 상태를 새 호스트 및 소유자 재사용 결과와 비교한다. 앱 기록, 모델 사실, GPUI 그리기와 네이티브 기준을 별도로 남긴다. |
