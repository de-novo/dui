[English](../en/flutter-scroll.md) | [简体中文](../zh-CN/flutter-scroll.md) | 한국어

# Flutter 스크롤과 슬리버 기하

[레이아웃 기준](flutter-layout.md)과 [W24–W31](flutter-widget-scenarios.md)을 사용한다. 슬리버는 스크롤 진행, 다음 자식 배치, 그리기, 입력 판정과 캐시에 서로 다른 길이를 보고한다. 최초 화면이 같아도 각 값이 다를 수 있다. 아래 기대값은 소스에서 도출했으며 실행 결과는 미검증이다.

## 차이를 드러내는 사례

[`SliverFillRemaining`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver_fill.dart#L272)의 기본은 `hasScrollBody = true`, `fillOverscroll = false`다. 세로 뷰포트에서 앞 슬리버 길이를 200으로 고정하고 상단에 붙이지 않는다. 뒤에는 스크롤 가능한 자식을 두고 겹침은 없다. 뷰포트는 논리 단위 600이다. 정지 상태와 100 스크롤 후를 비교한다.

| ID | 스크롤 | 선행 길이 | 앞 배치 길이 | 남은 그리기 | Flutter 자식 길이 | DUI 고정 입력 |
| --- | --- | --- | --- | --- | --- | --- |
| G11 | 0 | 200 | 200 | 400 | 400 | 400 <a id="case-g11"></a> |
| G12 | 100 | 200 | 100 | 500 | 500 | 400 <a id="case-g12"></a> |

- [뷰포트 순서](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport.dart#L810)에서 앞 스크롤 길이와 배치 길이는 독립적으로 누적된다. [스크롤 가능 분기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_fill.dart#L126)는 남은 그림 길이를 쓰고 음의 겹침을 보정한다. 길이가 양수이고 겹침이 없으면 자식에게 주는 주축 고정 길이가 된다. 화면 밖 길이 영·양의 캐시는 별도 분기다.
- [규칙](../../rules/input/native-surroundings.v1.json)은 `viewportMainAxisExtent`와 `precedingScrollExtent`를 지정한다. [검증용 어댑터](../../crates/dui-native-map/examples/bridge/around/scroll/viewport.rs)가 두 값을 [Rust 계산](../../crates/dui-native-map/src/placement/viewport/slivers.rs)으로 전달한다. 스크롤 가능 결과는 `max(0, viewport − before)`다. G12에서는 두 입력이 그대로인데 남은 그리기 길이가 달라진다.
- 이는 소스상 정보 차이다. 제품에서 관측한 차이로 판단하려면 실제 입력, 모델에서 이긴 선언과 최종 공통 경계를 확인해야 한다. `hasScrollBody = false`이면 [자식 고유 크기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_fill.dart#L191)와 남은 길이를 비교하고 [초과 스크롤 분기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_fill.dart#L262)를 따로 시험한다. 모델의 최소 길이에서는 자식 자체 크기도 영향을 준다.

## 슬리버 계약

[제약 입력](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L197) 12개 모두 필수다. [정규화](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L467)와 [디버그 검증](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L508)을 확인한다. NaN은 제외한다. 부호 있는 겹침과 범위 밖 스크롤 오프셋을 구분한다.

| `SliverConstraints` | 의미와 조건 |
| --- | --- |
| `axisDirection`, `crossAxisDirection` | 두 축은 직교해야 한다. 양쪽 부호를 남긴다. |
| `growthDirection`, `userScrollDirection` | 배열 증가 방향과 사용자 이동을 구분한다. |
| `scrollOffset`, `precedingScrollExtent` | 음수가 아닌 로컬 위치와 앞선 슬리버의 전체 스크롤 길이다. |
| `overlap`, `remainingPaintExtent` | 부호 있는 겹침과 음수가 아닌 남은 그리기 길이다. |
| `crossAxisExtent`, `viewportMainAxisExtent` | 음수가 아닌 교차축 제약과 전체 주축 뷰포트다. |
| `remainingCacheExtent`, `cacheOrigin` | 캐시 길이는 음수가 아니며 시작은 영 또는 음수다. |

[기하 입력](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L646) 12개는 선택이다. [자체 조건](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L864)과 [입력 길이와의 관계](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L1411)를 함께 확인한다.

| `SliverGeometry` | 의미와 조건 |
| --- | --- |
| `scrollExtent`, `maxPaintExtent`, `maxScrollObstructionExtent` | 기본 0이다. 전체 스크롤 기여량, 최대 그리기와 고정 가림 길이를 구분한다. |
| `paintOrigin`, `paintExtent` | 둘 다 기본 0이다. 길이는 음수가 아니며 정밀도 오차를 고려한 최대 그리기를 넘지 않는다. 시작과 길이의 합은 남은 범위 안이어야 한다. |
| `layoutExtent`, `hitTestExtent` | 각각 기본은 그리기 길이다. 둘 다 음수가 아니며 배치 길이는 그리기 길이를 넘지 않는다. |
| `cacheExtent` | 명시한 음수가 아닌 값이 없으면 유효 배치 길이를 쓴다. |
| `visible`, `hasVisualOverflow` | 표시는 기본적으로 그리기 길이가 양수일 때 참이다. 넘침은 기본 거짓이다. 다른 계층의 가림은 별도다. |
| `crossAxisExtent`, `scrollOffsetCorrection` | 둘 다 생략 가능하다. 지정한 보정은 0일 수 없다. 최종 위치를 쓰기 전에 보정 단계를 남긴다. |

## 뷰포트와 위임 분기

| 타입 | 값 |
| --- | --- |
| `painting.AxisDirection` | `up`, `right`, `down`, `left` |
| `rendering.GrowthDirection` | `forward`, `reverse` |
| `rendering.ScrollDirection` | `idle`, `forward`, `reverse` |
| `rendering.SliverPaintOrder` | `firstIsTop`, `lastIsTop` |
| `widgets.ScrollViewKeyboardDismissBehavior` | `manual`, `onDrag` |

1. [`ScrollView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L129)는 기본 세로, 정방향이며 내용 크기 맞춤은 꺼져 있다. 주 스크롤을 명시하면 컨트롤러를 함께 지정하지 못한다. 내용 크기 맞춤에는 중앙 키를 쓸 수 없다. 앵커는 `[0, 1]`이고 지정한 의미 자식 수는 음수가 아니어야 한다. 실제 [컨트롤러](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_controller.dart#L72)와 각 [위치](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_position.dart#L189)에 복원된 오프셋까지 남긴다.
2. [`Viewport`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/viewport.dart#L56)는 오프셋이 필수이고 기본은 `down`, 앵커 0, `firstIsTop`과 `Clip.hardEdge`다. [절대 캐시 거리와 뷰포트 배수](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport.dart#L42)를 구분한다. 실제 [기본 250](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport.dart#L289)과 이전 캐시 인자를 본다. 캐시 길이로 구성한 자식 수를 단정할 수 없다.
3. [`ListView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1307)의 해당 생성자에서는 `itemExtent`, `itemExtentBuilder`와 `prototypeItem` 중 최대 하나를 지정한다. 모두 없으면 자식 실측과 추정치를 본다. [명시 목록과 빌더](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_delegate.dart#L353)는 유지 래퍼, 다시 그리기 경계와 의미 인덱스를 더할 수 있다. 기본 목록은 3개를 모두 켠다. 감싸거나 캐시·유지한 항목이 보인다는 보장은 없다.
4. [`ListView.separated`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_view.dart#L1567)는 항목과 구분선 빌더를 쓴다. `findItemIndexCallback`은 항목을, 폐기 예정 `findChildIndexCallback`은 구분선을 포함한 자식을 센다. 둘은 함께 지정할 수 없다. 재정렬 후 키·인덱스 연결을 확인하고 양쪽 인덱스와 의미 인덱스를 구분한다.
5. [고정 격자 수](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L392)와 [타일 최대 길이](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L502)는 다른 정책이다. 수 또는 최대값과 자식 종횡비는 양수, 간격과 명시한 주축 길이는 음수가 아니어야 한다. 교차축 가용 공간에서 항목 사이 간격을 뺀다. 주축 길이를 지정하면 타일 크기에서 종횡비보다 우선한다.

## 경계 검산

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| G13 | 항목 길이 40, 오프셋 80, 뷰포트 100이며 패딩과 구분선은 없다. | 항목이 충분하면 인덱스 2와 3은 모두 보이고 4는 20만 보인다. 80 전후를 비교하고 실제 캐시 인덱스를 기록한다. <a id="case-g13"></a> |
| G14 | 구분선 목록 개수 0, 1, 4를 비교한다. 논리 항목 2를 맨 앞으로 옮긴다. | 위임 슬롯은 0, 1, 7개다. 이동 전 항목 2는 자식 슬롯 4다. 마지막 목록의 기본 의미 수는 4다. <a id="case-g14"></a> |
| G15 | 격자 폭 320, 수 3, 교차 간격 10, 비율 2, 주 간격 8이다. 이후 주축 길이 60을 준다. | 타일 폭 100, 높이 50, 행 간격 포함 이동량 58이다. 높이 지정 후 이동량은 68이다. 타일 크기 고정으로 교차축 순서를 뒤집는다. <a id="case-g15"></a> |
| G16 | 최대 길이 100, 간격 10으로 교차 길이 219, 220, 221을 시도한다. | 고정 판본은 길이를 110으로 나눈 올림과 최소 1을 쓴다. 2, 2, 3을 기대한다. 220에서는 실제 계산 폭 105와 명목 최대값을 대조한다. <a id="case-g16"></a> |
| G17 | 뷰포트 400과 비율 0.75인 `SliverFillViewport`에서 양 끝 패딩을 켜고 끈다. | 항목 길이는 300이다. 패딩이 있으면 양끝 50씩, 없으면 0이다. 소수 페이지와 [복원](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/page_view.dart#L119)을 본다. <a id="case-g17"></a> |
| G18 | 헤더 최소 56, 최대 152, 로컬 오프셋 0, 48, 120이며 늘림과 스냅이 없다. | 단순 축소 높이 152, 104, 56과 [실제 헤더 기하](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_persistent_header.dart#L386)를 비교한다. 고정·부동으로 반복하고 가림은 따로 본다. <a id="case-g18"></a> |
| G19 | 그림 40에 배치 41을 시도한 뒤 보정 0을 준다. 유효한 영 이외의 보정도 따로 준다. | 각 디버그 실패를 본다. 실제 보정이면 [조기 반환과 새 배치](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/viewport.dart#L843)를 확인하고 결과를 수용한다. <a id="case-g19"></a> |
| G20 | 위치 0에서 100으로 옮기고 같은 저장 키로 제거·재생성한 뒤 키를 바꾼다. | [저장 위치](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_controller.dart#L97), 유지 정책, 연결과 범위 제한을 남긴다. 저장 상태 없이 초기값을 바꿔 반복한다. <a id="case-g20"></a> |

G16은 상충 근거를 보존한다. [API 설명](https://api.flutter.dev/flutter/rendering/SliverGridDelegateWithMaxCrossAxisExtent/maxCrossAxisExtent.html)은 상한을 명시한다. 간격이 영이 아닌 [고정 판본 계산](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_grid.dart#L502)은 반례를 준다. 둘 다 기록하고 호스트 타일을 실제 확인한다. 설명에 맞추려고 비교값을 제한하지 않는다.

단계마다 소스 위젯, 위임, 축, 위치, 자식 키, 실제 생성 범위, 가시 영역과 시각을 보존한다. [고정·가변 길이](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_fixed_extent_list.dart#L68)와 [자식 측정 목록](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver_list.dart#L40)을 비교한다. 구성 방식은 [공식 슬리버 안내](https://docs.flutter.dev/ui/layout/scrolling/slivers)를 본다. 관측하지 않은 자식, 플랫폼 물리 효과, 보정이나 중간 프레임은 미확인으로 둔다.
