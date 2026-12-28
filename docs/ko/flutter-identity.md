[English](../en/flutter-identity.md) | [简体中文](../zh-CN/flutter-identity.md) | 한국어

# Flutter 요소 식별과 상태 소유권

[상태 색인](flutter-state-index.md) · [컨트롤](flutter-transitions.md) · [생명주기](flutter-lifecycle.md) · [복원](flutter-restoration.md) · [시나리오](flutter-lifecycle-scenarios.md)

선언 위치, 분기와 반복 회차, 부모 슬롯, 키 비교, 마운트된 요소, 상태 수명을 구분한다. 재사용한 위젯 설정 하나가 여러 번 구체화될 수 있다. 살아 있는 요소 하나가 여러 설정을 받을 수도 있다. 화면 상태를 비교하기 전에 프레임과 변화 원인을 기록한다. [SDK 판본](flutter-declarations.md)에서 규칙을 확인했다. 개별 식별과 전이에는 호스트 근거가 필요하다.

## 생성자 입력

| 공개 구체 타입 | 타입 | 명시적 생성자 | `key` | 필수 | 입력 보유 타입 | 없음 |
| --- | --- | --- | --- | --- | --- | --- |
| `Widget` | 544 | 689 | 682 | 1 | 540 | 4 |
| `StatefulWidget` | 229 | 291 | 290 | 1 | 229 | 0 |

리디렉션을 포함해 명시적 공개 생성자 선언을 소유자별로 센다. [`Dismissible`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/dismissible.dart#L102)은 키가 필수다. 나머지 681개 입력 중 670개는 상위 생성자의 널 기본값을 물려받고 4개는 리디렉션을 거쳐 널이 되며 7개는 암시적 널이다. 인수 생략과 내부 키 생성은 별개의 사실이다.

| 예외 | 소스 규칙 |
| --- | --- |
| [`SearchAnchor.bar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/search_anchor.dart#L175) | 비공개 하위 타입으로 리디렉션된다. `SearchAnchor.new`와 비교할 때 실제 타입을 확인한다. |
| [`RenderObjectToWidgetAdapter`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/adapter.dart#L25) · [`WidgetToRenderBoxAdapter`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7109) | 컨테이너나 렌더 박스의 `GlobalObjectKey`. |
| [`RepaintBoundary.wrap`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7593) · [`KeyedSubtree.wrap`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L8135) | `ValueKey<Object>`는 자식 키가 없을 때 자식 인덱스를 쓴다. 키 없는 자식의 순서를 바꾸면 대응도 달라질 수 있다. |
| [`ErrorWidget.new`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5641) · [`ErrorWidget.withDetails`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5650) | 생성할 때마다 새 `UniqueKey`. |
| [`SelectableRegionSelectionStatusScope`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/selectable_region.dart#L3524) | 비공개 생성자만 있다. 구체 타입에는 포함되고 공개 생성자 행은 없다. |

## 대응과 갱신

| 확인 | 판정 경계 |
| --- | --- |
| [`Widget.canUpdate`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L384) · [`updateChild`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L4040) | 후보의 런타임 타입과 키를 `==`로 비교한다. 널 키끼리도 일치할 수 있다. 위젯 설정이 같은 빠른 경로에서는 `update` 호출 없이 슬롯만 옮길 수 있다. 새 설정이 대응하면 요소를 갱신할 수 있다. 실패하면 기존 자식은 비활성화된다. |
| [`Key`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/key.dart#L44) · [`ValueKey`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/key.dart#L145) · [`ObjectKey`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L90) | 문자열 키 팩토리는 `ValueKey<String>`를 택한다. 값 키는 런타임 타입과 값의 동등성, 객체 키는 런타임 타입과 객체 동일성을 비교한다. [`UniqueKey`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/key.dart#L72)는 자신과만 같다. 표시 문자열로 이 관계를 복구할 수 없다. |
| [`updateChildren`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L4206) · [`findIndexByKey`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_delegate.dart#L532) | 대응 가능한 앞뒤 구간과 중간 구간에서 키가 있는 기존 자식을 구분한다. 키가 없는 상태가 데이터 레코드를 따라간다고 단정하지 않는다. 지연 생성에서는 키로 새 인덱스를 찾는 과정과 못 찾은 경우까지 기록한다. |
| [`GlobalKey`](https://api.flutter.dev/flutter/widgets/GlobalKey-class.html) · [`_retakeInactiveElement`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L4499) · [`finalizeTree`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L3357) | 고유 전역 키의 호환되는 하위 트리는 같은 프레임 안에 부모를 이동할 수 있다. 비활성화, 재활성화, 의존성 변경을 기록한다. 비활성 상태로 남은 요소는 마무리 단계에 언마운트된다. 키를 새로 만들거나 다음 프레임으로 미루면 이 재사용 기회를 잃는다. |

## 상태 수명과 리스너

| 계기 | 순서와 근거 |
| --- | --- |
| [`StatefulElement`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5921) · [`_firstBuild`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5966) | 상태 생성과 연결 뒤 `initState` 한 번, `didChangeDependencies`, 빌드 순이다. 상속 의존성은 뒤 단계에서 등록한다. 같은 선언도 마운트별로 초깃값이 다를 수 있다. |
| [`update`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L6004) · [`performRebuild`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5996) | 새 설정을 먼저 저장하고 `didUpdateWidget`에 이전 설정을 넘긴다. 재구성이 강제된다. 대기 중이던 의존성 알림이 빌드 전에 개입할 수 있다. 초기화 때 읽은 값과 현재 필드를 따로 기록한다. |
| [`setState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L1162) · [`mounted`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L975) | 빌드 대상으로 표시하기 전에 동기적으로 값을 바꾼다. 퓨처 반환은 콜백 계약 위반이다. 예약된 프레임과 실제 빌드된 프레임을 구분한다. [언마운트](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L6046) 때 상태를 폐기하고 요소 연결을 끊는다. 오래된 콜백과 구독을 취소한다. OS 종료 시 `dispose`가 호출된다는 보장은 없다. |
| [`dependOnInheritedWidgetOfExactType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5099) · [`getInheritedWidgetOfExactType`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5110) | 전자는 가장 가까운 일치 제공자에 의존성을 만들고 후자는 한 번 읽는다. 제공자의 변경에는 [알림 규칙](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L6421)이 적용된다. 항목 필터, 조회 실패, 재활성화 시 의존성 변경도 보존한다. |
| [`InheritedNotifier`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/inherited_notifier.dart#L93) · [`ValueListenableBuilder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/value_listenable_builder.dart#L113) | 알림 객체와 현재 값을 구분한다. 전자는 재구성 전의 여러 알림을 모을 수 있다. 후자는 처음 읽고, 소스가 바뀌면 기존 구독 해제 후 새 소스에서 읽고 구독하며, 폐기 때 해제한다. 리스너 수와 결과 빌드 수를 독립적으로 비교한다. |
| [`ValueNotifier`](https://pub.dev/documentation/listen/1.0.1/listen/ValueNotifier-class.html) · [`foundation`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/foundation.dart#L14) | 세터는 이전 값과 다음 값을 `==`로 비교한다. 일반 리스트 내부만 수정하고 같은 리스트를 대입하면 알림이 없을 수 있다. 다른 리스트와 사용자 정의 동등성 사례로 대조한다. [워크스페이스 잠금](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/pubspec.lock#L673)과 [공식 아카이브](https://pub.dev/api/packages/listen/versions/1.0.1)의 `listen` 1.0.1 및 해시 `47501a08016a43fcad79252439d723f50f14f88fa7bfd8a177e0a417e5c9e1f2`가 일치한다. |
| [`FutureBuilder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/async.dart#L603) · [`StreamBuilder`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/async.dart#L431) | 퓨처가 같으면 구독을 유지한다. 교체 시 이전 콜백 식별자를 무효화한다. 동기 완료는 대기를 건너뛸 수 있다. [스트림 교체](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/async.dart#L111) 때 구독을 취소하고 다시 연결한다. 대기 중 유지한 데이터, 활성 데이터, 오류, 완료를 구분한다. 빌더 호출에는 전이의 일부만 나타날 수 있다. |

## 컨트롤러 교체와 재설정

| 소유자 | 경계 |
| --- | --- |
| [`TextField`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1275) · [`didUpdateWidget`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1302) | 외부 컨트롤러가 없으면 복원 가능한 지역 컨트롤러를 만든다. 외부에서 지역으로 바꾸면 기존 편집 값으로 시작한다. 반대 방향은 지역 객체의 등록을 해제하고 폐기한다. 포커스 소스 교체 시 해당 리스너는 별도로 옮긴다. [폐기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1366) 때 소유 객체를 해제한다. |
| [`EditableText`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L3485) · [`TextFormField`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L394) | 외부 폼과 내부 편집 리스너를 모두 관측한다. 외부 컨트롤러 교체만으로 표시 문자열이 바뀔 수 있다. 텍스트, 선택, 조합 범위, 포커스, 폼 값을 각각 기록한다. 외부 컨트롤러 관리는 제공자 책임이다. |
| [`TextFormField`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L194) · [`initState`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L381) · [`reset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L432) | 컨트롤러와 널이 아닌 초기 텍스트를 함께 주면 단언을 위반한다. 상태는 초기 텍스트를 한 번 보관한다. 재설정은 그 문자열을 쓴 뒤 현재 위젯의 초깃값을 읽는 [`FormFieldState.reset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/form.dart#L687)을 호출한다. 키를 유지하고 설정을 바꾼 뒤 두 값과 콜백을 대조한다. 불일치가 지속되는지는 관측이 필요하다. |
| [`AutomaticKeepAliveClientMixin`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/automatic_keep_alive.dart#L425) · [`PageStorageBucket`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/page_storage.dart#L104) | 지연 자식 유지에는 `wantKeepAlive`, 변경 시 요청 갱신, 믹스인 빌드 계약과 처리할 조상이 필요하다. 제거된 자식은 명시적 식별자나 비어 있지 않은 조상 키 경로를 사용해 남아 있는 버킷에서 값을 다시 읽을 수 있다. 어느 경우도 프로세스 종료 후 생존을 보장하지 않는다. |

dui에서는 선언 입력 및 출처와 관측값, 소유자 수명, 원인, 의존성, 이벤트 순서, 프레임을 분리한다. 해석하지 못한 동등성, 컨트롤러 공유와 보이지 않는 조상 결정은 미확인으로 둔다. 화면 일치만으로 리스너 해제, 폐기, 포커스 이전, 데이터 복원을 입증할 수 없다. [변환 한계](flutter-conversion.md)와 [독립 호스트 검사](flutter-host-scenarios.md)를 참고한다.
