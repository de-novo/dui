[English](../en/flutter-focus.md) | [简体中文](../zh-CN/flutter-focus.md) | 한국어

# Flutter 포커스와 순회

[상호작용](flutter-interaction.md) · [단축키](flutter-shortcuts.md) · [시나리오](flutter-interaction-scenarios.md) · [공식 포커스 가이드](https://docs.flutter.dev/ui/interactivity/focus)

## 상태와 시점

Flutter 3.50.4에서 포커스 노드, 연결, 위젯, 상위 범위, 포커스 자식 이력, 주 노드와 의미 포커스를 구분한다. 즉시, 예약한 포커스 갱신 후, 레이아웃 후에 각각 읽는다.

| 타입 | 값 |
| --- | --- |
| `widgets.UnfocusDisposition` | `scope`, `previouslyFocusedChild` |
| `widgets.KeyEventResult` | `handled`, `ignored`, `skipRemainingHandlers` |
| `widgets.FocusHighlightMode` | `touch`, `traditional` |
| `widgets.FocusHighlightStrategy` | `automatic`, `alwaysTouch`, `alwaysTraditional` |
| `widgets.TraversalDirection` | `up`, `right`, `down`, `left` |
| `widgets.TraversalEdgeBehavior` | `closedLoop`, `leaveFlutterView`, `parentScope`, `stop` |

| 출처 | 검증할 예측 |
| --- | --- |
| [`Focus`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_scope.dart#L567) | 외부 제공 노드도 위젯 설정을 받을 수 있다. 외부 노드 전용 생성자, [갱신](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_scope.dart#L655), [부모 변경](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L273), [분리](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L223), [내부 해제](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_scope.dart#L610)를 대조한다. 키가 있는 하위 트리를 옮길 때 정체성을 보존한다. |
| [`canRequestFocus`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L541) · [`skipTraversal`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L494) | 직접 요청에는 로컬 플래그와 조상 허용이 필요하다. 로컬 건너뛰기 또는 조상의 하위 순회 비활성화는 순회 후보에서 제외한다. 직접 요청은 여전히 가능할 수 있다. 포커스가 있을 때 요청을 끄면 이전 자식으로 돌아갈 수 있다. |
| [`requestFocus`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L1174) · [`autofocus`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L166) | 부모 없는 요청 가능 노드는 부모를 얻을 때까지 요청을 미룰 수 있다. 예약 대상, 키보드 토큰, 범위 소속과 기존 포커스 자식을 본다. [예약 마이크로태스크](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L1944)는 자동 포커스를 적용하고 [루트로 돌아갈 수 있으며](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L1973) 변경 경로에 알린다. |
| [`unfocus`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L921) | 기본 범위 해제는 자식 이력을 비울 수 있다. 이전 자식 방식은 현재 노드를 제거하고 앞선 유효 경로를 따른다. 네이티브 [Android와 iOS](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L1673)는 [관리자 중단 경로](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L1865)를 제외한다. 실제 뷰와 입력 연결 수명은 별도로 기록한다. |

## 순차·방향 이동

- [앱 기본 정책](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L1833)은 읽기 순서다. [최상단 띠](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L1690)는 사각형 교차를 본다. 같은 행 LTR·RTL, 중첩 방향, 높이가 영인 노드와 글자 배율 변경 후 기하를 대조한다. [위젯 순서](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L1440)는 하위 순서를 유지한다. [지정 순회](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L1963)는 보조 정렬 후 명시 순서를 미지정 노드 앞에 둔다. 동률, 숫자·문자 그룹과 순서 타입 혼합 시 디버그 단언을 본다.
- [범위 기본값](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L1365)은 순차 `closedLoop`, 방향 `stop`이다. [다음·이전](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L612)과 [방향 가장자리](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L1296)를 따로 본다. 뷰 이탈은 포커스를 해제하고 거짓을 반환한다. 루트가 아닌 부모의 유무에 따라 상위 위임을 시험한다. 방향 이동은 [후보 기하](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L811), [반전 이력](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L1122), 포커스 요청과 [가시화 스크롤](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L205)을 기록한다. [텍스트 필드](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L2520)가 방향 요청을 막을 수 있다.

## 메시지 도달 범위

[주 포커스](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L2238)가 있으면 단계마다 결과를 합친다. 그룹 안에서는 [처리됨](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L98), 건너뛰기, 무시 순으로 우선한다. 포커스 관리자가 [키 이벤트 관리자](flutter-key-events.md)에 불리언을 반환한다. 두 결과를 기록한다. 주 포커스가 없으면 초기 핸들러 전에 거짓을 반환한다.

| 단계 | `handled` | `ignored` | `skipRemainingHandlers` |
| --- | --- | --- | --- |
| [초기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L2246) | `true` | 주 노드 | [노드 순회에 진입](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L2265) |
| [노드](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L2275) | `true` | 다음 조상 이후 후기 핸들러 | [순회 종료, 후기 핸들러 가능](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L2291) |
| [후기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L2302) | `true` | `false` | `false` |

## 포커스·강조·접근성

모바일 [초기 강조 방식](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L2377)은 마우스 연결에 달렸다. [터치와 펜](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L2192), [Android 가상 키 판별](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L2206), 물리 키와 [강제 전략](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L2339)을 대조한다. [FocusableActionDetector](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart#L1278)에서 포커스, 호버 강조, 포커스 강조, [방향 요청 가능 여부](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart#L1377)와 [활성 액션·단축키](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart#L1408)를 구분한다. 의미 트리의 접근성 포커스를 입력 포커스와 독립적으로 읽는다.
