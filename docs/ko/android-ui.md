[English](../en/android-ui.md) | [简体中文](../zh-CN/android-ui.md) | 한국어

# Android 화면 분석

[인벤토리](platform-inventory.md) · [빌드 산출물과 호스트](android-host.md) · [선택적 Android 렌더러](render-android.md) · [모델 입력](android-inputs.md) · [컨트롤](android-controls.md) · [Views SDK](android-sdk.md) · [View 시나리오](android-views.md) · [Compose SDK](android-compose-sdk.md) · [Compose 시나리오](android-compose.md) · [Material과 AndroidX](android-libraries.md) · [실제 프로젝트 대조](android-projects.md) · [시연 후보](android-demos.md)

[v0.0.5](https://github.com/de-novo/dui/issues/2243)는 픽셀을 비교하기 전에 액티비티 인스턴스, 창과 표시 중인 UI의 소유자를 식별한다. 하나의 액티비티가 View 계층과 여러 Compose 루트를 함께 포함할 수 있다. 매니페스트 경로만으로 표시 화면을 확정할 수 없다. 기준은 [`68fb2fd417b090eecbd9cf563bd56323a6cc83d4`](https://github.com/de-novo/dui/commit/68fb2fd417b090eecbd9cf563bd56323a6cc83d4), 검토일은 2026-12-29이다. [dui 출처 해시](../evidence/android/entry/dui.tsv). 빌드와 에뮬레이터·기기 실행은 하지 않았다.

## CLI가 선택하는 경로

실행 대상을 따로 지정하지 않은 `dui map PROJECT`를 추적한다. 루트, 프로필과 선택된 어댑터를 기록하고 다음 분기를 순서대로 확인한다.

| 단계 | 코드 경로 | 검증 경계 |
| --- | --- | --- |
| 1 · [`target`](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/crates/dui/src/native_map.rs#L26-L74) | [첫 프레임워크 분기](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/crates/dui/src/screen_map.rs#L24-L105) 후 `host`, `path`, `surface` 중 문자열이 있으면 네이티브 선택기를 건너뛴다. 그렇지 않으면 `appRoot`의 일치하는 JavaScript 패키지, `pubspec.yaml`, Swift 프로젝트 순으로 우선하며 다음은 프로젝트의 `sourcePreviews`다. | 다른 스택의 Android 하위 폴더는 별도 탐색 경로에 속할 수 있다. 반환된 아카이브를 확인한다. |
| 2 · [`classify_map_surface`](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/crates/dui-core/src/surface.rs#L104-L151) | 앞선 경로에서 반환하지 않으면 명시한 `host`가 우선한다. `surface`에서 `android`나 `android-mobile`을 선택할 수 있다. 자동 감지는 Next, 정적 HTML과 Vite 또는 `package.json`을 Android 매니페스트보다 먼저 본다. [모바일 너비](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/crates/dui/src/surface.rs#L61-L146)를 생략하면 `[390]`이다. | 선택된 Android 모듈을 확인한다. 선언 너비로 기기 뷰포트, 밀도나 실제 여백을 단정할 수 없다. |
| 3 · [`AndroidManifest.xml`](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/crates/dui/src/android.rs#L37-L74) | 루트, `src/main`과 허용된 직계 하위 디렉터리의 `src/main`을 검사한다. 경로를 정렬하고 숨김, 빌드, 테스트 및 심볼릭 링크 하위 디렉터리를 건너뛴다. 정적으로 이름을 확인할 수 있는 액티비티를 [읽는다](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/crates/dui-core/src/android.rs#L193-L275). 비활성 또는 동적 선언은 제한 사유가 남을 수 있다. | 별칭, 중첩 모듈, 제품 버전, 자리표시자, 라이브러리, 분할 모듈과 해당 [병합 매니페스트](https://developer.android.com/build/manage-manifests)를 따로 확인한다. |
| 4 · [`android-manifest`](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/crates/dui/src/android.rs#L246-L407) | [수집기](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/crates/dui/src/android.rs#L113-L190)는 설정이나 [Gradle](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/crates/dui-core/src/android.rs#L374-L392)의 패키지 정보를 대체값으로 사용한다. Gradle 스캔은 따옴표로 묶인 `applicationId`를 `namespace`보다 우선한다. 컴포넌트, 클래스 이름, 원래 이름을 묶어 중복을 제거한다. 지정 경로, 런처, 추가 액티비티, [출처와 제한](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/crates/dui/src/android.rs#L410-L453)을 확인한다. | [계획 테스트](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/crates/dui/src/android.rs#L866-L924)는 `/MainActivity`와 `/SettingsActivity`, 계획 2개, 캡처 0개와 검증 0개를 예상한다. [캐시 목록](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/crates/dui/src/android.rs#L519-L570)은 파일 500개에서 멈춘다. 이 경계 밖 편집도 새 실행과 비교한다. |

## 스위치 두 개와 서로 다른 입력

[Kotlin 미리보기 예제](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/fixtures/source-preview/Settings.kt#L1-L17)와 [Android 앱 예제](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/fixtures/android-compose/src/main/java/sh/dui/fixture/SettingsActivity.kt#L26-L55)는 모두 Notifications와 Reminders를 표시한다. 서로 바꿔 사용하면 첫 화면부터 달라진다.

| 사례 | 초기값과 첫 탭 예상 | 근거 한계 |
| --- | --- | --- |
| `AC01` · [`sourcePreviews`](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/crates/dui/src/native_map/previews.rs#L110-L163) | [Kotlin 2](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/source-preview.mts#L62-L95)로 진입점과 로컬 프리미티브를 컴파일한다. [불리언 슬롯](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/adapters/source-preview/kotlin/Runtime.kt#L14-L47)은 `false / true`로 시작한다. 첫 스위치를 누르면 `true / true`와 상태 문구 변경을 예상한다. | [도우미](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/source-preview.mts#L155-L197)는 상태 32개와 프레임당 스위치 16개를 상한으로 두며 관측 호출 제한은 10초다. [준비 완료](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/scripts/check-source-preview-map.mts#L28-L71) 상태에서도 캡처는 0개일 수 있다. Android 컴포지션, 배치와 기기 입력은 미검증이다. |
| `AC02` · [`SettingsActivity`](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/fixtures/android-compose/src/main/AndroidManifest.xml) | [`/settings`](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/fixtures/android-compose/dui.json#L1-L7)로 액티비티를 지정한다. 각 행의 `remember` 상태는 `false / false`로 시작한다. 첫 행을 누르면 `true / false`를 예상한다. 레이블과 설명, 안전 영역 여백과 행의 16 dp 패딩을 확인한다. | 같은 상태 문구가 선언되어 있지 않다. 재생성은 따로 확인한다. [앱 빌드](https://github.com/de-novo/dui/blob/68fb2fd417b090eecbd9cf563bd56323a6cc83d4/fixtures/android-compose/build.gradle.kts)는 2026.11.01 BOM을 고정했다. 상호작용 판정에는 실제 프레임과 의미 정보가 필요하다. |

`AC02`는 스위치 자체를 누른다. 행을 누르는 동작은 별도 반례로 비교한다. 가져온 이미지, 화면 캡처, UI Automator 노드, 모델 속성과 독립 검증한 뷰어 출력을 각각 구분한다.
