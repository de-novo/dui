[English](../en/flutter-lifecycle.md) | [简体中文](../zh-CN/flutter-lifecycle.md) | 한국어

# Flutter 앱 생명주기, 프레임 전달과 리로드

[상태 색인](flutter-state-index.md) · [상태 수명](flutter-identity.md) · [복원](flutter-restoration.md) · [시나리오](flutter-lifecycle-scenarios.md)

[고정 SDK](flutter-declarations.md)에서 앱 상태, 활성 경로, 창 포커스, 입력 포커스, 위젯 수명, 프레임 전달은 각각 다르다. 마지막 콜백 없이 프로세스가 사라질 수 있다. 플랫폼 메시지, 바인딩 전이, 리스너 이벤트, 실제 프레임을 독립 관측한다. 생명주기 메시지를 주입한 호스트는 주입 지점 이후 경로만 검증한다.

## 플랫폼 신호

| 출처 | 경계 |
| --- | --- |
| [Android 위임](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/android/FlutterActivityAndFragmentDelegate.java#L580) · [`LifecycleChannel`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/engine/systemchannels/LifecycleChannel.java#L69) | 전달이 활성화되면 액티비티 재개, 일시 중지, 정지, 분리가 각각 `resumed`, `inactive`, `paused`, `detached`를 보낼 수 있다. 재개된 액티비티에서도 [창 포커스](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/android/FlutterActivityAndFragmentDelegate.java#L1020)에 따라 `resumed`와 `inactive`가 바뀐다. 채널은 같은 출력을 반복하지 않는다. |
| [iOS 뷰](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterViewController.mm#L856) · [장면](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterViewController.mm#L1017) | 뷰 컨트롤러는 표시와 사라짐을 알릴 수 있고 장면 이벤트는 활성화, 활성 해제, 배경 전환, 전경 복귀, 연결 해제를 다룬다. 보이는 컨트롤러, 활성 장면, 엔진과 [예약된 메시지](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterViewController.mm#L1053)를 비교한다. 활성 해제만으로 백그라운드 전환을 확정할 수 없다. |
| [`FocusManager`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L1673) · [`WidgetsApp`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L1461) | 이 판본의 Android와 iOS 네이티브에서는 관리자의 자체 생명주기 대응이 꺼진다. 데스크톱 호스트와 다를 수 있다. 앱 관찰자는 생명주기 상태를 보관한다. 포커스 노드와 키보드는 별도 확인한다. |

## 바인딩과 관찰자 표

| D | R | I | H | P |
| --- | --- | --- | --- | --- |
| [`detached`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2389) | [`resumed`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2409) | [`inactive`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2440) | [`hidden`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2453) | [`paused`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_dispatcher.dart#L2463) |

[바인딩](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/binding.dart#L313)은 목표 상태를 받는다. 이전 바인딩 상태가 없으면(`∅`) 목표만 생성하고 같으면 아무것도 생성하지 않는다. 나머지는 열거형 순서 또는 역순을 따르며, 새 목표가 `D`이면 `P`까지 진행한 뒤 처음으로 돌아간다. 따라서 [디버그 전이 검사](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/binding.dart#L372)가 직접 전이를 허용해도 `D`에서 `P`로 가면 `R → I → H → P`가 생성된다. 검사만으로는 생성 순서를 알 수 없다.

같은 이전 상태로 이미 연결됐고 모든 훅을 제공한 [리스너](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app_lifecycle_listener.dart#L67)는 [각 전이](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app_lifecycle_listener.dart#L214)에서 표의 훅 이후 `onStateChange`를 호출한다. 늦게 연결하면 현재 상태를 읽고 과거 이벤트를 재생하지 않는다. 소스에서 대조한 30쌍 중 빈 경로가 5개, 길이 1이 13개, 길이 2가 6개, 길이 3이 4개, 길이 4가 2개로 총 45개 상태가 생성된다. 전이 방향에 따라 정적으로 교차 확인한 결과다.

| 이전 | 목표 | 생성 순서 | 훅 |
| --- | --- | --- | --- |
| ∅ | D | D | `onDetach` |
| ∅ | R | R | `onResume` |
| ∅ | I | I | `onInactive` |
| ∅ | H | H | `onHide` |
| ∅ | P | P | `onPause` |
| D | D | — | — |
| D | R | R | `onResume` |
| D | I | R → I | `onResume` → `onInactive` |
| D | H | R → I → H | `onResume` → `onInactive` → `onHide` |
| D | P | R → I → H → P | `onResume` → `onInactive` → `onHide` → `onPause` |
| R | D | I → H → P → D | `onInactive` → `onHide` → `onPause` → `onDetach` |
| R | R | — | — |
| R | I | I | `onInactive` |
| R | H | I → H | `onInactive` → `onHide` |
| R | P | I → H → P | `onInactive` → `onHide` → `onPause` |
| I | D | H → P → D | `onHide` → `onPause` → `onDetach` |
| I | R | R | `onResume` |
| I | I | — | — |
| I | H | H | `onHide` |
| I | P | H → P | `onHide` → `onPause` |
| H | D | P → D | `onPause` → `onDetach` |
| H | R | I → R | `onShow` → `onResume` |
| H | I | I | `onShow` |
| H | H | — | — |
| H | P | P | `onPause` |
| P | D | D | `onDetach` |
| P | R | H → I → R | `onRestart` → `onShow` → `onResume` |
| P | I | H → I | `onRestart` → `onShow` |
| P | H | H | `onRestart` |
| P | P | — | — |

이 처리기는 `R`과 `I`에서 [프레임 예약](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/scheduler/binding.dart#L416)을 활성화하고 `D`, `H`, `P`에서 비활성화한다. 조건 하나일 뿐이다. 동기 상태 변경 두 번 사이에 프레임이 생성됐다는 근거는 아니다. [관찰자](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L1344)는 별도로 알림을 받는다. [종료 요청](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app_lifecycle_listener.dart#L205)은 별개이며 [이벤트 누락](https://api.flutter.dev/flutter/dart-ui/AppLifecycleState.html)도 가능하다.

## 리로드와 재시작

| 작업 | 경계 |
| --- | --- |
| [`onRestart`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app_lifecycle_listener.dart#L252) | `P`에서 `H`로의 전이다. 새 아이솔레이트, 네이티브 바이너리 재빌드, 데이터 복원의 근거가 없다. |
| [핫 리로드](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/run_hot.dart#L955) · [`performReassemble`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/binding.dart#L1715) | 디버그 리로드 성공 시 기존 요소를 다시 빌드하며 상태를 유지할 수 있다. 기존 `main`, `initState`, 이미 초기화된 전역값은 다시 실행되지 않을 수 있다. 식별이 바뀌면 새 상태가 생길 수 있다. 리로드 거부와 [순서 한계](https://api.flutter.dev/flutter/widgets/State/reassemble.html)를 확인한다. |
| [`Image`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/image.dart#L1224) · [`PaginatedDataTable`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/paginated_data_table.dart#L371) | 해석된 상태 타입 215개 중 기본 구현 밖의 `reassemble`을 선택한 것은 2개다. 하나는 이미지를 다시 해석하고 다른 하나는 캐시를 갱신한다. 기본 구현을 쓰는 경우도 하위 트리 재조립, 빌드, 레이아웃, 페인팅이 일어날 수 있다. |
| [핫 재시작](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/run_hot.dart#L604) · [전체 재시작](https://docs.flutter.dev/tools/hot-reload) | 디버그 핫 재시작은 Dart 실행을 다시 시작하고 이전 메모리의 앱 상태를 잃는다. 완전 종료 후 시작하면 네이티브 코드 변경도 반영할 수 있다. 바이너리, 아이솔레이트, 프로세스, 복원 데이터, 영속 저장을 분리해 기록한다. 복원 시작과 깨끗한 시작을 함께 비교한다. |
