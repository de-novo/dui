[English](../en/mobile-comparison.md) | [简体中文](../zh-CN/mobile-comparison.md) | 한국어

# 모바일 UI · 첫 화면과 조작

[시각 로드맵](roadmap.md#visual-priority) · [화면 검증](#trials) · [모델 조회](mobile-model.md) · [결정 사항](#decisions) · [별도 시연 후보](mobile-demos.md)

**웹이 먼저다. 다음 모바일 대조는 Flutter Compass다.** 검색 폼에서 게스트가 없는 `PS03`을 고정한다. 게스트 한 명을 추가한다. `PS04`에서 같은 제출 버튼에 실제로 사용할 수 있는 동작이 생겼는지 확인한다. 처음 일치하지 않는 단계에서 멈춰 해당 단계를 고친 뒤, 깨끗한 시작부터 다시 대조하고 범위를 넓힌다. [배포는 보류한다](roadmap.md#release-gate).

2026-12-29 기준 `0540e6d5d7933bbe43bdd7ec27831f2c2687265d` · [dui 입력](../evidence/mobile/comparison/dui.tsv) · [프로젝트 입력](../evidence/mobile/comparison/projects.tsv). [대조 계획 11개](../evidence/mobile/comparison/cases.tsv)는 모두 `unverified`다. 모바일 앱을 빌드하거나 실행하지 않고 소스와 기존 기록을 대조했다. 아래 명령은 향후 검증 절차다.

구현은 [로드맵 순서](roadmap.md#visual-priority)를 따른다. 각 플랫폼에서 먼저 제품의 실제 경로로 한 화면과 다음 동작을 확인한다. 실패하면 아래 개별 컨트롤 사례로 원인을 좁힌다. 프로젝트를 지원 범위에 포함하기 전에 최신 안정 메이저 버전 조건을 확인한다. 이전 메이저 버전은 프로젝트 단위로 `unsupported`다.

## 명령이 선택한 경로 확인

1. 프로젝트 디렉터리와 `appRoot`를 모두 기록한다. 명시한 실행 대상 없이 [`dui map PROJECT`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/crates/dui/src/cli/map.rs#L16-L33)을 호출하면 [`capture_target`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/crates/dui/src/screen_map.rs#L24-L41)이 첫 프레임워크 경로를 확인하고 [`target`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/crates/dui/src/native_map.rs#L26-L74)을 검사한다. `host`, `path`, `surface` 중 문자열 값이 있으면 이 네이티브 선택을 건너뛴다. 그 외에는 일치하는 JS 패키지, `pubspec.yaml`, Swift, 선언한 미리보기 순서다. Android와 iOS 하위 프로젝트가 있는 Flutter 또는 RN 루트는 앞 경로에서 선택될 수 있다.

2. 이 분기가 성공하면 `--capture`를 줘도 이후 호스트 계획 전에 반환한다. `graph.json`과 `report.json`에서 `native-source`, [`screenDiscovery`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/crates/dui/src/native_map.rs#L222-L280), 제약과 빈 `cells`를 확인한다. 선언 수에는 프로젝트 프로필에서 추가한 [`sourcePreviews`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/crates/dui/src/native_map/previews.rs#L110-L164) 노드도 들어간다. 고유 경로와 구별한다. 미리보기는 대체 기본 요소를 실행할 수 있다. Flutter [`dart_tool`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/crates/dui/src/native_map.rs#L159-L216)은 고정된 오프라인 캐시를 먼저 시도하고 `--offline` 없이 재시도할 수 있다. Swift 매퍼는 인덱스 빌드를 요청할 수 있다. 준비 작업과 제한된 앱 실행은 구분한다.

3. 이후 표면 선택까지 왔다면 [`classify_map_surface`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/crates/dui-core/src/surface.rs#L104-L151)와 [Android 탐색](android-ui.md)을 따른다. 선택한 매니페스트, [`AndroidPlan`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/crates/dui/src/android.rs#L219-L290)과 설정한 경로를 따로 확인한다. 명시한 [`/settings`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/fixtures/android-compose/dui.json#L1-L7) 픽스처와 레이블이 비슷한 Kotlin 미리보기는 별개 근거다. [`ADB`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/crates/dui/src/android.rs#L640-L677) 캡처에는 설치된 대상과 명시적 선택이 필요하다. 기본 결과를 채우기 위해 기기, 시뮬레이터나 에뮬레이터를 실행하지 않는다.

## 빌드 식별과 호스트 한계

| 대상 | 대조 전 확인 | 시뮬레이터·에뮬레이터 없이 가능 |
| --- | --- | --- |
| [Flutter](flutter-builds.md) · `v0.0.2` | [Compass](flutter-compass.md)의 실제 진입점, 공급자, 패키지 그래프, 엔진, 글꼴, 자산을 고정한다. [`Compass`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/adapters/native-map/flutter/test/discover_test.dart#L239-L276) 테스트는 경로 7개를 예상한다. 내장 도구의 analyzer는 [`14.7.0`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/adapters/native-map/flutter/pubspec.yaml#L5-L10)이다. 별도 14.8.0 구문 조사와 미확정 앱 잠금 파일로 빌드를 입증할 수 없다. | [위젯 테스터](flutter-host.md)는 선택한 Dart 코드를 마운트하고 프레임을 진행하며 좌표를 검사할 수 있다. 테스트 코드와 루프백 소켓을 쓴다. 모바일 플러그인, APK 또는 IPA와 네이티브 기준을 따로 확인한다. |
| [React Native](react-native-builds.md) · `v0.0.3` | OS별 진입점, Metro 응답 또는 내장 JS, Hermes 바이트코드와 맵, Codegen과 실제 앱 바이너리를 고정한다. 패키지 `0.89.1`과 iOS 잠금 `0.89.0` 차이를 확인한다. 실험 단계 스택 항목 [`0.79.0`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/stacks.toml#L153-L165)는 또 다른 기준이다. | [Fantom](react-native-host.md)에서 일부 React·Fabric 테스트 상호작용을 볼 수 있다. Yoga는 주어진 입력의 박스 대조를 제공한다. 네이티브 텍스트, Switch 동작, 창 포커스, 원래 앱 전달 여부는 별도 검증한다. |
| [SwiftUI](ios-swiftui.md) · `v0.0.4` | macOS의 [`xcodebuild`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/crates/dui/src/native_map/swift.rs#L71-L135)은 시뮬레이터를 부팅하지 않고 범용 Simulator SDK 인덱스 빌드를 요청한다. 스킴, 앱 UUID, SDK, 활성 장면과 로드한 자산을 확인한다. SDK 26.5 스냅샷과 [27.3 기준](ios-host.md)을 구별한다. | 인덱스는 선언 위치를 찾는다. 호환 대상에서 `ImageRenderer`로 일부 그리기를 볼 수 있다. 내장 뷰 누락, 포커스와 실제 창 입력은 독립 검증한다. |
| [UIKit](ios-uikit.md) · `v0.0.4` | 번들, 스토리보드 또는 코드 진입점, 실제 장면, 창, 탐색 컨트롤러와 보이는 자식을 맞춘다. 화면 분류 전에 호스팅 경계를 검사한다. | [Catalyst](ios-host.md)는 호환되는 Mac 빌드의 좌표와 색을 보여 줄 수 있다. 분리된 창과 시뮬레이터 런타임 표본으로 활성 iPhone 세션을 입증할 수 없다. |
| [Views/XML](android-sdk.md) · `v0.0.5` | 빌드 변형, 병합 매니페스트, 활성 런처, 설치된 분할 APK, 리소스, 테마와 생성된 뷰 계층을 맞춘다. AAB나 AAR만으로 맨 앞 창을 식별할 수 없다. | [Layoutlib](android-host.md)은 선택한 리소스 구성을 그릴 수 있다. 연결 뒤 적용된 테마, 액티비티 변경, 입력과 시스템 표면을 독립 실행으로 확인한다. |
| [Compose](android-compose-sdk.md) · `v0.0.5` | 실제 Kotlin 플러그인, 확정된 Compose 라이브러리, 컴포지션 소유자, 인셋, 로컬 값, 저장 상태를 맞춘다. 미리보기, 안정·알파 버전을 분리한다. | [Preview Screenshot Testing](android-host.md)은 선택한 미리보기를 대조할 수 있다. 설치 앱의 생명주기, 시스템 인셋, 이벤트 수신자와 복원은 입증하지 못한다. |

### 의도한 루트에서 시작

`flutter/samples`에서 `dui map compass_app/app`을 시도한다. [선언 7개와 후보 쌍 최소 13개](flutter-compass.md)는 실제 전환과 구별한다. `react/react-native`에서는 [RNTester 탐색](react-native-screen.md#probe)을 사용한다. macOS에서 각 프로젝트에 맞는 스킴로 [`dui map ./ha-ios`와 `dui map ./wiki-ios`](ios-projects.md)를 확인한다. [Android](android-projects.md)에서는 시험 사본에서 프로필을 명시하기 전후의 `dui map ./calc`를 대조한다. 복합 루트에서 [`capture_target`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/crates/dui/src/screen_map.rs#L24-L89)이 먼저 반환하면 그 경로를 기록한다.

<a id="trials"></a>

## 화면별 첫 대조 절차

각 OS용 빌드에서 다음 절차를 별도로 진행한다. 아래는 확인할 예상 결과다. 바꾸려는 입력 외의 프로젝트, 데이터, 로케일, 창, 배율, 글꼴, 이벤트 순서와 판본을 고정한다.

| 사례 | 시작 → 조작 → 예상 관측 | 반례 또는 복구 |
| --- | --- | --- |
| [Flutter · `PS01–05`](flutter-evidence.md) | Android부터 시작하고 iOS는 따로 본다. 실제 인증 후 이동 경로과 `/search`를 확인한다. `390 × 844`에서 대륙과 날짜를 선택한다. 게스트가 없을 때와 한 명일 때를 대조한다. 제출 버튼 안쪽을 한 번 누른다. 저장이 한 번만 이뤄졌는지, 어느 화면으로 이동했는지 확인한다. | 비활성 제출을 시도해 이동이 없는지 확인한다. 저장 중 다시 누른다. 요청 경로와 실제 카드 표시를 구별한다. |
| [React Native · `RN104–107`](react-native-screen-cases.md#series) | [RNTester](react-native-screen.md)는 먼저 탐색을 입증한다. `SwitchExample/basic` 두 행을 A와 B로 둔다. A, B 순으로 눌러 `Off, On → On, On → On, Off`를 예상한다. iOS와 Android 수신자를 따로 확인한다. | A, B를 다시 눌러 돌아간다. 소유자가 값을 제어하는 예제와 비활성 예제를 따로 시험한다. 요청, 정정, 반영값, 읽어 주는 값을 대조한다. |
| [SwiftUI · `IR01`](ios-projects.md#ir01) | Home Assistant에서 iPhone 환영 → 서버 → 수동 입력으로 이동한다. `abcdef`를 `example`로 바꿔 제안 0 → 2개를 예상한다. `example.invalid` 입력 후 `https://`를 선택해 포커스와 결과 필드를 확인한다. | 이미 접두사가 있으면 제안이 사라진다. 연결하지 않고 닫는다. 이 진입점을 건너뛴 복원 경로를 제외한다. |
| [UIKit · `IR02`](ios-projects.md#ir02) | Wikipedia의 SwiftUI 설정 목록에서 UIKit 읽기 설정 표로 들어간다. 표 자동 열기 스위치를 누른 직후와 지연 저장 뒤, 화면에 다시 들어왔을 때 `b → !b`를 확인한다. | 바깥 탭, 빠른 재변경과 이웃 동작을 각각 시험한다. 스크롤해 벗어났다가 돌아와 재사용 셀과 저장값을 대조한다. |
| [Views · `AV01`](android-views.md) · [Compose · `AC02`](android-compose.md) | 먼저 컨트롤을 분리한다. 뷰의 `checked` 생략과 참을 대조한다. Compose에서는 `/settings`에서 알림과 리마인더를 차례로 눌러 `00 → 10 → 11`을 확인한다. | 실제 표시 영역을 잰다. `AC01`은 `01`로 시작하고 상태 문구가 더 있다. `AC02`에서 두 탭을 반복해 `00`으로 복구한다. |
| [Views/XML · `AR02`](android-projects.md#ar02) | 계산기에서 활성 런처 별칭을 확인한다. `2+3` 입력 후 회전해 등호를 두 번 누른다. `5`, `8` 순서를 예상한다. 식과 결과를 구분한다. | 회전 없는 경우 및 첫 등호 뒤 회전과 대조한다. 키를 다시 찾고 저장 피연산자를 확인한다. |
| [Compose · `AR02C`](android-projects.md#ar02c) | 같은 앱의 설정에서 병합된 기본값을 확인한다. 진동 레이블, 스위치 순서로 눌러 탭마다 한 번 바뀌는 `11 → 01 → 11`을 예상한다. | 다시 열어 저장값을 확인한다. 프로젝트가 조건에 맞을 때만 [`AR01`](android-projects.md#ar01)을 별도 폼과 목록 대조에 쓴다. |

**RN은 탭 이전 탐색부터 막힐 수 있다.** [보존한 파일 287개](../evidence/react-native/0.89.1/screen/discovery.tsv)에 [`discoverNavigation`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/adapters/native-map/discover-js.mjs#L1367-L1378) 텍스트 필터를 다시 적용해도 일치 0개다. [`discoverExpo`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/adapters/native-map/discover-js.mjs#L1935-L1955) 경로와 구별한다. `dui map packages/rn-tester`가 화면을 식별하지 못하면 한계를 남긴다. 딥 링크는 대조 경로일 뿐이다. 화면 ID를 지어내지 않는다.

## 변화 한 건에 남길 근거

1. **선언 → 관측.** 소스, 패키지 그래프, 빌드 해시, 경로, 활성 창, 실제 인스턴스, 상태 소유자, 입력 대상과 전후 프레임을 남긴다. 제안값, 콜백과 반영된 변화를 구분한다. 다음에 작동 가능한 대상도 남긴다. 빈 지도, 호스트 부재, 시간 초과, 미방문 분기는 `unverified`다.

2. **변환 → 배치 → 그리기.** 직렬화 뒤 [모델](mobile-model.md#switch)의 상태, 단위, 적용된 스타일과 리소스, 텍스트 구간, 접근성 역할·이름·값과 실행 가능한 동작을 확인한다. 공통 배치 경계, 입력 영역, 기준선, 쌓임 순서와 잘림을 대조한다. 그 모델만 쓴 데스크톱 GPUI와 Wasm GPUI를 독립적으로 확인한다. 확인된 그리기 불가는 `unrenderable (reason)`으로 남긴다.

3. **독립 대조 → 회귀.** 입력을 맞춰 별도로 관측한 원본 빌드와 대조한다. 외관만, 실제 글자 배율만, 둘 다 바꾼 뒤 복구한다. 시험 사본에서 지역화 레이블 하나를 저장하고 최신 갱신을 깨끗한 재실행과 대조한다. 이전 결과를 지연시키는 사례와 빌드 실패를 따로 시험한다. 이전 결과의 뒤늦은 교체, 근거 손실, 표시 없는 대체 결과를 거부한다. 첫 차이를 회귀 사례로 보존하고 공통 변경 시 이전 플랫폼 검사도 반복한다.

### 같은 경로의 두 프레임

네이티브 [`Screen`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/crates/dui-core/src/model/capture/screen.rs#L9-L62) ID는 경로와 선언에 의존하며 소스 행이 있으면 포함한다. 행이 이동하면 ID가 바뀔 수 있다. 여러 인스턴스가 선언 하나를 공유할 수 있다. [`State`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/crates/dui-core/src/model/capture/screen.rs#L94-L119) ID는 화면, 시나리오, 로케일과 입력에서 나온다. 두 ID 어느 하나만으로 창, 이벤트 순서나 프레임을 구별할 수 없다.

`dui map attach SOURCE_RUN recordings.json`에는 원래 로컬 [`sourceSnapshot`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/crates/dui/src/native_capture.rs#L38-L104)과 소스 전용 네이티브 그래프가 필요하다. 참조한 경로는 유일해야 한다. 한 번의 가져오기에서는 [`observedPath`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/crates/dui/src/native_capture.rs#L158-L201)나 이미지가 달라도 [`screenId, runtime, width`](https://github.com/de-novo/dui/blob/0540e6d5d7933bbe43bdd7ec27831f2c2687265d/crates/dui/src/native_capture.rs#L115-L145) 중복을 거부한다. 너비 390에서 `PS03`과 `PS04`는 외부 동작 기록으로 연결한 별도 프레임 근거를 보존한다. 실제 너비와 런타임을 유지한다. 가져온 셀은 `unverified`다.

같은 화면과 런타임에서 `/search`를 두 번 따로 가져오면 픽셀이 달라도 상태 ID가 같을 수 있다. 가져오기는 `scenario`에 런타임을 쓰고 로케일은 비워 둔다. 입력은 `observedPath`뿐이며 `planIndex`는 0이다. ID에는 너비, 이미지와 계획 인덱스가 들어가지 않는다. 대조 전에 각 프레임을 원래 이벤트에 연결한다.

<a id="decisions"></a>

## 구현 전 결정할 사항

- **어떤 호스트로 탐색 결과를 교체할 수 있는가?** [공식 호스트](https://github.com/de-novo/dui/issues/1495)의 격리, 시계·난수·데이터·통신 제어, 프로세스 트리 한도, 취소와 정리를 입증하기 전까지 출처가 표시된 결과를 유지한다. 먼저 Flutter 루프백 정책을 결정한다. 시험이 실패하면 이전 근거와 원인을 남긴다.

- **반복 상태를 무엇으로 구분하는가?** 저장 전후 같은 소유자와 창 두 개를 시험한다. 선언, 인스턴스, 동작 순서, 프레임을 독립적으로 보존한다. 실제 불일치가 나온 뒤 [버전 모델](source-model.md)에서 전달할 방법을 결정한다.

- **어떤 차이까지 허용하는가?** 입력 수신자, 반영값, 텍스트, 읽기 순서와 도달 가능성은 정확히 일치해야 한다. 판정 전 기기 근거의 좌표 단위, 허용 오차, 시점과 마스크를 정한다. 원래 차이를 보존한다. [Flutter 자격 판정](https://github.com/de-novo/dui/issues/2048)과 시연 선정은 분리한다.
