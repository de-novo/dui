[English](../en/flutter-input.md) | [简体中文](../zh-CN/flutter-input.md) | 한국어

# Flutter 입력과 접근성 상호작용 검사

[상호작용 추적](flutter-interaction.md)에서 모바일 포인터, 키보드와 포커스 판정을 [시나리오](flutter-interaction-scenarios.md)에 연결한다.

[모바일 편집](flutter-editing.md)은 컨트롤러, IME 연결, 폼, 선택과 실행 취소를 [편집 시나리오](flutter-edit-scenarios.md)로 추적한다.

각 사례에 [Flutter 3.50.4](flutter-audit.md)와 [시나리오 기록](flutter-scenarios.md)을 쓴다. 아래는 제안한 검사다. 최초 프레임, 입력 원본, 대상, 인식 승자나 의도, 콜백, 수락한 모델 변경, 다음 프레임과 [의미 정보](flutter-semantics.md)를 구분한다. 제공한 동작에 처리기가 없거나, 처리기가 변경을 거부하거나, 반영한 변화가 보이지 않을 수도 있다.

## 바꿔 볼 입력

제스처마다 장치, 뷰 ID, 시각, 포인터 ID, 버튼, 좌표와 좌표계를 남긴다. 키 식별자, 반복, 보조 키와 합성 이벤트도 기록한다. 텍스트 편집에서는 내용을 가리고 전후 범위·방향·선호 위치를 남긴다. 선택한 호스트와 소스에서 가능한 값만 바꾼다.

| 영역 | Σ | SDK 이름 |
| --- | --- | --- |
| `dart:ui.PointerDeviceKind` | 6 | `touch`, `mouse`, `stylus`, `invertedStylus`, `trackpad`, `unknown` |
| `dart:ui.PointerChange` | 10 | `cancel`, `add`, `remove`, `hover`, `down`, `move`, `up`, `panZoomStart`, `panZoomUpdate`, `panZoomEnd` |
| `dart:ui.PointerSignalKind` | 5 | `none`, `scroll`, `scrollInertiaCancel`, `scale`, `unknown` |
| `gestures.DragStartBehavior` | 2 | `down`, `start` |
| `rendering.HitTestBehavior` | 3 | `deferToChild`, `opaque`, `translucent` |
| `rendering.PlatformViewHitTestBehavior` | 3 | `opaque`, `translucent`, `transparent` |
| `dart:ui.SemanticsHitTestBehavior` | 3 | `defer`, `opaque`, `transparent` |
| `dart:ui.KeyEventDeviceType` | 5 | `keyboard`, `directionalPad`, `gamepad`, `joystick`, `hdmi` |
| `widgets.KeyEventResult` | 3 | `handled`, `ignored`, `skipRemainingHandlers` |
| `widgets.FocusHighlightMode` | 2 | `touch`, `traditional` |
| `widgets.FocusHighlightStrategy` | 3 | `automatic`, `alwaysTouch`, `alwaysTraditional` |
| `widgets.TraversalDirection` | 4 | `up`, `right`, `down`, `left` |
| `widgets.TraversalEdgeBehavior` | 4 | `closedLoop`, `leaveFlutterView`, `parentScope`, `stop` |
| `dart:ui.ViewFocusState` | 2 | `unfocused`, `focused` |
| `dart:ui.ViewFocusDirection` | 3 | `undefined`, `forward`, `backward` |
| `dart:ui.TextAffinity` | 2 | `upstream`, `downstream` |
| `services.TextInputAction` | 13 | `none`, `unspecified`, `done`, `go`, `search`, `send`, `next`, `previous`, `continueAction`, `join`, `route`, `emergencyCall`, `newline` |
| `services.TextCapitalization` | 4 | `words`, `sentences`, `characters`, `none` |
| `services.SelectionChangedCause` | 8 | `tap`, `doubleTap`, `longPress`, `forcePress`, `keyboard`, `toolbar`, `drag`, `stylusHandwriting` |
| `services.MaxLengthEnforcement` | 3 | `none`, `enforced`, `truncateAfterCompositionEnds` |
| `services.TextInputType` | 13 | `text`, `multiline`, `number`, `phone`, `datetime`, `emailAddress`, `url`, `visiblePassword`, `name`, `streetAddress`, `none`, `webSearch`, `twitter` |

[텍스트 입력 타입](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L96) 행에는 해당 타입 상수 13개를 표시했다. 숫자 생성자는 `signed`, `decimal`, `password`를 갖고 각각 기본 `false`다. 불리언 조합 8개를 실제 키보드 제공 여부와 대조한다. [하드웨어 이벤트](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/hardware_keyboard.dart#L411)는 [논리·물리 키 식별자](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/keyboard_key.g.dart)도 필요하다. SDK에는 해당 타입 상수로 논리 444개와 물리 269개가 있다. 미확인 키와 재매핑을 남긴다. 목록의 모든 값을 무작정 교차 조합하지 않는다.

## 초기 조건과 전달

- [`Listener`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7187)는 입력 12개 중 원시 콜백이 9개다. 입력 판정은 기본 `deferToChild`다. [`MouseRegion`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7329)은 `opaque = true`와 `MouseCursor.defer`로 시작한다. 커서와 마우스 영역 차폐는 포인터 입력 판정과 나누어 본다.
- [`GestureDetector`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L238)는 인자 66개 중 콜백 이름이 58개다. [입력 정책](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L1572)을 생략하면 자식이 없을 때 `translucent`, 있으면 `deferToChild`다. 끌기 시작은 `start`다. 의미 제외와 트랙패드 스크롤 확대는 기본 꺼짐이다. [인식기 검사](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/gesture_detector.dart#L309)는 이동과 확대의 동시 사용, 양축 끌기와 이동 또는 확대의 결합을 거부한다. 검사에 쓰이는 시작·갱신·끝 콜백을 정확히 대조한다.
- [`Focus`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_scope.dart#L126)는 기본 자동 포커스가 없고 의미 정보를 포함한다. [`FocusNode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L456)는 기본적으로 요청을 받고 탐색에 참여하며 자손에게도 둘을 허용한다. 범위의 기본은 순차 탐색 `closedLoop`, 방향 탐색 `stop`이다. 실제 조상 제한과 [정책 그룹](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_traversal.dart#L2099)을 대조한다.
- [`EditableText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L839)는 인자 77개 중 `controller`, `focusNode`, `style`, `cursorColor`와 `backgroundCursorColor`가 필수다. 편집 가능하며 가리지 않은 텍스트로 시작한다. [편집 값](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L1000)과 [삽입·삭제·교체·비텍스트 변경량](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_editing_delta.dart)을 분리한다.

## 입력 사례

| ID | 진입점 | 자극 | 비교 |
| --- | --- | --- | --- |
| A01 | [`GestureBinding`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/binding.dart#L407) | 안에서 누르고 대상을 옮긴 뒤 밖에서 놓는다. 취소로 반복한다. | 누를 때 선택한 경로, 이동 중 재사용과 해제·취소 시 제거를 기록한다. 이동한 대상의 새 포인터와 비교한다. <a id="case-a01"></a> |
| A02 | [`GestureArenaManager`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/arena.dart#L117) | 스크롤 안에 탭 대상을 중첩한다. 끌기 임계점 전후로 옮기고 대기를 끼운다. | 참가, 마감, 수락, 거절, 대기 중인 정리와 해제를 추적한다. 눌림만으로 탭은 확정되지 않는다. <a id="case-a02"></a> |
| A03 | [`PointerSignalResolver`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/pointer_signal_resolver.dart#L62) | 중첩 스크롤 경계에서 휠을 돌리고 트랙패드 이동·확대를 넣는다. | 처음 맞는 신호 처리기, 연속 제스처 소유자, 스크롤 변화 단위와 확대율을 나눈다. <a id="case-a03"></a> |
| A04 | [`TapRegion`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/tap_region.dart) | 같은 그룹의 필드와 외부 버튼을 두고 안·밖·소비·비활성 탭을 바꾼다. | 바깥 누름·놓기 콜백, 포커스와 하위 제스처를 비교한다. 바깥 입력 소비는 기본 꺼짐이다. <a id="case-a04"></a> |
| A05 | [`FocusNode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L1158) | 부착 전 요청하고 붙인 뒤 탐색한다. 탐색 제외 후 직접 요청하고 포커스 자식을 제거한다. | 요청 대기, 기본 포커스, 조상 포커스와 갱신 뒤 복귀를 비교한다. 탐색에서 빠져도 직접 요청은 가능할 수 있다. <a id="case-a05"></a> |
| A06 | [`FocusManager`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/focus_manager.dart#L2219) | 포커스 자식에서 각 키 결과를 반환한다. 조상, 선행·후행 처리기를 둔다. | 자식에서 루트로 가는 순서를 본다. `ignored`는 계속, `handled`는 소비, `skipRemainingHandlers`는 해당 전파 중단이다. 이 판본에서 미처리 시 후행 처리기가 실행될 수 있다. <a id="case-a06"></a> |
| A07 | [`Shortcuts`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/shortcuts.dart#L824) · [`Actions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart#L729) | 논리 키를 재매핑한다. 다른 물리 키로 반복하고 로컬 동작을 끈다. | 활성 조건, 선택 의도, 전달자, 활성 판정, 호출 수와 필드의 텍스트 수락 여부를 기록한다. <a id="case-a07"></a> |
| A08 | [`TextEditingController`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L231) | 편집 값 전체를 준다. 텍스트만 교체하고 선택을 옮긴 뒤 길이 밖 끝점을 시도한다. | 리스너 전달, 선택 방향, 조합 해제와 [범위 거절](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L363)을 본다. 프로그램 변경과 사용자 콜백을 나눈다. <a id="case-a08"></a> |
| A09 | [`EditableText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L4753) | 한글을 조합 범위로 입력하고 범위만 바꾼 뒤 확정하고 실행 취소한다. | 이전·새 텍스트, 조합 종료, 포매터 순서와 변경 콜백 수를 본다. 조합 중인 글자와 확정 글자를 나눈다. <a id="case-a09"></a> |
| A10 | [`LengthLimitingTextInputFormatter`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L447) | 결합 이모지와 결합 부호를 한계에서 쓰고 역방향 선택 위에 붙인다. | 정책별 문자소 수, UTF-16 선택 오프셋과 자르기 시점을 비교한다. <a id="case-a10"></a> |
| A11 | [`TextInputAction`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L3964) | 제출, 다음, 이전과 줄바꿈을 시험한다. 사용자 완료 처리와 읽기 전용으로 반복한다. | 콜백 순서, 조합, 포커스 변경, 연결 상태와 실제 텍스트를 잰다. 지원되지 않는 플랫폼·동작 쌍을 표시한다. <a id="case-a11"></a> |
| A12 | [`SemanticsController`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/controller.dart#L392) | 같은 버튼을 포인터·키보드·의미 경로로 각각 활성화한다. 비활성과 사용자 동작 차단으로 반복한다. | 전달 전 제공 동작, 처리 횟수, 상태 변화와 포커스를 본다. 의미 동작 차단으로 포인터 전달을 단정할 수 없다. <a id="case-a12"></a> |
| A13 | [`MergeSemantics`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7988) | 레이블이 있는 컨트롤과 문구를 묶고 자식 동작 충돌로 반복한다. | 합쳐진 레이블, 남은 플래그, 동작 소유자와 모호성을 남긴다. 병합 노드가 여러 렌더 객체를 나타낼 수 있다. <a id="case-a13"></a> |
| A14 | [`BlockSemantics`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L8008) · [`ExcludeSemantics`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L8046) | 내용 위에 모달을 열고 자식을 장식으로 표시한다. 투명 그리기로 반복한다. | 범위 내 앞 형제, 제외 자손, 남은 포커스 대상과 입력 경로를 비교한다. 그리기 목록만으로는 알 수 없다. <a id="case-a14"></a> |
| A15 | [`IndexedSemantics`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L8101) | 번호 없는 구분선과 두 번째 위임을 추가한다. 밖으로 스크롤한 뒤 돌아와 반전한다. | 구성 인덱스, 의미 오프셋, 표시 범위, 전체 수와 탐색 순서를 본다. 누락과 중복을 확인한다. <a id="case-a15"></a> |
| A16 | [`SemanticsNode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L4212) | 탐색 식별자가 있는 자식을 오버레이로 옮기고 순서를 뒤집은 뒤 탐색 부모를 분리한다. | 실제 부모, 탐색 부모, 입력 순서, 변환과 노드 유실을 비교한다. 불가능한 조회는 표시한다. <a id="case-a16"></a> |
| A17 | [`SemanticsProperties`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L1806) | 수준 0, 1, 6, 7을 준다. 레이블 둘 지정, 링크 플래그 생략, 빈 링크 대상을 각각 시험한다. | 어느 단계의 어떤 단언인지 남긴다. 링크 없음과 빈 URI를 나눈다. <a id="case-a17"></a> |
| A18 | [`SemanticsRole`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L162) | 탭 소속을 깨고 라디오 두 개를 선택한다. 랜드마크 이름을 반복하고 정상·오류 진행 범위를 준다. | 갱신 단언, 진단, 노드 존재와 보존 값을 본다. 중복 레이블은 비어 있지 않은지만 보면 놓친다. <a id="case-a18"></a> |
| A19 | [`MinimumTapTargetGuideline`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/accessibility.dart#L116) | 가운데와 스크롤 경계에 둔다. 축별로 43, 44, 47, 48을 독립 검사한다. | 논리 크기, 적용 지침, 평가·건너뜀 여부와 사유를 기록한다. 회전과 글자 확대 후 반복한다. <a id="case-a19"></a> |
| A20 | [`LabeledTapTargetGuideline`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/accessibility.dart#L230) | 픽셀을 고정하고 의미 레이블과 실시간 갱신을 바꾼 뒤 테마와 글자 크기를 바꾼다. | 레이블 존재, 설명 품질, 실제 안내, 텍스트 대비와 포커스 테두리 잘림을 독립 검사한다. <a id="case-a20"></a> |

## 독립 근거

1. 고정 프레임에서 [`testWidgets`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/widget_tester.dart#L153)는 고정 판본 기준 의미 정보를 기본으로 켠다. 실제 핸들과 뷰를 남긴다. 합성 입력은 [`TestGesture`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/test_pointer.dart#L446)와 [`TestTextInput`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/test_text_input.dart#L40)을 쓴다. [모의 탐색](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/controller.dart#L117)과 기기 포커스 순서는 나눈다.
2. Flutter [테스트 지침](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/accessibility.dart#L785)은 논리 단위로 Android 48 × 48, iOS 44 × 44를 쓴다. [크기 평가기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/accessibility.dart#L140)는 병합, 숨김, 링크, 탭 불가, 경계 노드를 건너뛸 수 있다. 실제 변환과 건너뛴 이유를 각각 보고한다. 글꼴, 배율과 테마를 고정해 텍스트 대비를 따로 본다. 건너뛴 대상은 통과로 세지 않는다.
3. [Android 연결부](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/view/AccessibilityBridge.java#L841)는 [역할 설정](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/view/RoleConfiguratorFactory.java#L28)을 거쳐 식별자·탐색·경계를 매핑한다. [iOS 객체](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/SemanticsObject.mm#L990)는 특성을 조합하고 [실행·조절](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/SemanticsObject.mm#L866)을 제공한다. 기기별 실제 안내, 키보드·스위치 탐색, 플랫폼 뷰와 입력기를 독립 확인한다. 이 근거가 없으면 해당 결과는 미검증이다.

공식 [접근성 검사 안내](https://docs.flutter.dev/ui/accessibility/accessibility-testing)와 [포커스 안내](https://docs.flutter.dev/ui/interactivity/focus)는 절차로 쓴다. 충돌 시 고정 SDK와 대상 앱을 대조한다.
