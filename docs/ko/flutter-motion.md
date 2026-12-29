[English](../en/flutter-motion.md) | [简体中文](../zh-CN/flutter-motion.md) | 한국어

# Flutter 애니메이션과 프레임 근거

[고정 SDK](flutter-audit.md)와 [DUI 기준](https://github.com/de-novo/dui/tree/2533adf13b631aad0ce9aeac82ed48e347987050)에서 [W49–W52](flutter-widget-scenarios.md), 경로 전환, 물리와 제스처 전달을 다룬다. M01–M20은 소스에서 도출한 검사다. 애니메이션은 실행하지 않았다.

## 판정 해석 전 규칙 집계

[동작 입력](../../rules/input/motion-inputs.v1.json)은 Flutter 묶음 80개에 항목 189개다. 서로 다른 문자열 185개는 고정 경로 71개와 와일드카드 패턴 114개다. [판정 순서](https://github.com/de-novo/dui/blob/535fc4ba0da5986bd8ff7b423559d2b352e3eeae/crates/dui-native-map/examples/bridge/surroundings/content/verdicts/motion.rs)는 첫 일치 묶음을 선택하고 일치가 없을 때만 [동작 표](../../rules/input/motion.v1.json)를 찾는다.

| 판정 | 묶음 | 고정 경로 | 패턴 | 첫 일치 |
| --- | --- | --- | --- | --- |
| `converted` | 51 | 43 | 73 | 631 |
| `needs-context` | 16 | 9 | 24 | 1533 |
| `not-visual` | 11 | 17 | 18 | 1535 |
| `open` | 2 | 5 | 0 | 5 |

두 입력 열은 중복을 포함한다. 첫 일치는 별도의 겹침 검사다. [선언](flutter-declarations.md)에서 매개변수 행을 빼고 SDK 전체 경로로 중복을 제거한 34,603개 표기를 사용한다. 양 끝을 고정하고 `*`는 점을 포함하는 임의 길이의 부분 문자열로 본다. 표를 찾기 전 3,704개가 일치하며 89개는 여러 묶음에 걸리고 79개는 판정이 다르다. 넓은 패턴은 무관한 대상도 포함한다. 이 값은 규칙 우선순위만 측정한다.

고정 경로 71개 중 68개가 해당 집합에 바로 있다. 분석기는 `widgets.AnimatedGrid.physics`와 `widgets.AnimatedList.physics`를 [상속 필드](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_scroll_view.dart#L651)에서, `cupertino.CupertinoSheetRoute.delegatedTransition`을 [비공개 믹스인](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/sheet.dart#L818)에서 찾는다. 3개 모두 수신자 경로로 남긴다.

| 중복 표기 | 첫 묶음 | 뒤 묶음 |
| --- | --- | --- |
| `widgets.ScrollPhysics.tolerance` | 3 `converted` | 37 `needs-context` |
| `physics.Simulation.tolerance` | 3 `converted` | 37 `needs-context` |
| `widgets.PageTransitionsBuilder.*` | 58 `converted` | 59 `needs-context` |
| `widgets.ModalRoute.delegatedTransition` | 58 `converted` | 59 `needs-context` |

두 근거를 보존한다. 측정한 시뮬레이션은 허용 오차를, 플랫폼 경로는 알려진 전환을 제공할 수 있다. 앱 콜백, 사용자 정의 경로와 바뀌는 목표는 여전히 맥락이 필요하다. 미해결 경로 5개는 모두 `velocity`로 끝난다. 플링을 정하기 전에 드래그 표본, 콜백, 단위, 부호와 실제 사용을 확인한다.

`gestures.DragEndDetails.velocity`, `gestures.LongPressEndDetails.velocity`, `gestures.ScaleEndDetails.velocity`, `gestures.TapDragEndDetails.velocity`, `widgets.DraggableDetails.velocity`

## 상수 식별자와 값 형태


[Curves](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L1467) 필드 43개와 [Easing](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/motion.dart#L161) 필드 9개를 한정 이름으로 연결했다. 52개 모두 이징 키 65개에 있다. 숫자 인자를 순서대로 비교하면 직접 지정한 삼차 곡선 41개가 일치하고, 마지막 끝점을 (1, 1)로 두면 연결형 삼차 곡선 두 개도 일치한다. `Easing.linear`의 대각선 제어점은 항등 함수로 표현된다.

나머지 필드 8개는 전용 곡선이다. `linear`, `decelerate`, [바운스](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L1275), [탄성](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L1341)을 중간 지점에서 비교한다. 탄성 기본 주기는 0.4다. [곡선 계산](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L396)은 x축 오차 0.001 미만을 허용한다. 같은 인자여도 같은 프레임 표본을 보장할 수 없다. 소비자가 값을 제한할 때까지 초과량을 보존한다.

| 호출 | 규칙 | SDK 입력 |
| --- | --- | --- |
| `CatmullRomCurve` | `through` | `controlPoints!, tension=0.0` |
| `Cubic` | `bezier` | `a!, b!, c!, d!` |
| `ElasticInCurve` | `elastic` | `period=0.4` |
| `ElasticInOutCurve` | `elastic` | `period=0.4` |
| `ElasticOutCurve` | `elastic` | `period=0.4` |
| `FlippedCurve` | `flipped` | `curve!` |
| `Interval` | `interval` | `begin!, end!, curve=Curves.linear` |
| `SawTooth` | `sawtooth` | `count!` |
| `Split` | `split` | `split!, beginCurve=Curves.linear, endCurve=Curves.easeOutCubic` |
| `ThreePointCubic` | `joined` | `a1!, b1!, midpoint!, a2!, b2!` |
| `Threshold` | `threshold` | `threshold!` |

`!`는 필수다. 호출 11개 외에 내부 키 `$fling`과 `$zoom`이 남는다. [구간](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L176)은 [0, 1] 안에서 시작 ≤ 끝이고 같은 경우도 본다. [분기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L238)의 양 끝, [임곗값](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L280)과 같은 값, 반복 [톱니](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L138)의 경계, [스플라인](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/curves.dart#L930) 모양 유효성을 따로 확인한다.


## 컨트롤러, 시간과 접근성

| 소유자 | 실행별 기록 |
| --- | --- |
| [AnimationController](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_controller.dart#L230) | `vsync`는 필수다. 기본 범위는 [0, 1], 상한 ≥ 하한이다. 초기값을 빼면 하한이다. 값을 대입하면 진행을 멈추고 범위를 제한한다. 무경계 생성자는 음·양 무한대 사이의 0에서 시작한다. `dismissed`, `forward`, `reverse`, `completed`와 틱 활성 여부를 구분한다. |
| [방향과 시간](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_controller.dart#L645) | 호출에 시간을 명시하지 않고 유한한 양의 범위이면 남은 거리의 절댓값을 범위로 나눈 뒤 방향별 시간을 곱한다. 역방향은 `reverseDuration` 우선이고 없으면 `duration`이다. 무한 범위는 전 시간을 쓴다. 필수 시간 누락, 시간 영과 범위 영을 따로 확인한다. |
| [AnimationBehavior](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_controller.dart#L59), [fling](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_controller.dart#L773) | 묶음 10은 `animationBehavior`를 `not-visual`로 보고 묶음 11은 `disableAnimations`를 변환한다. 둘 다 필요하다. 동작 줄이기와 `normal`이 겹치면 보간 시간은 0.05배, 플링 초기 속도는 200배다. 무경계 기본인 `preserve`는 1배를 유지한다. 플링 동작은 호출에서 재지정할 수 있다. |
| [AnimationStyle](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_style.dart#L29), [CurvedAnimation](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animations.dart#L424) | 스타일 생략값은 소비 위젯이 결정한다. `noAnimation`은 양쪽 시간을 영으로 둔다. 진행 중 방향을 바꿔도 끝점까지 현재 곡선을 유지할 수 있다. 상위 상태와 `reverseCurve`를 포함한 실제 곡선을 기록한다. |
| [반복](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_controller.dart#L714) | 기본은 양 경계, 컨트롤러 시간, 재시작, 무기한 반복이다. 주기는 양수이며 횟수 지정 시 양의 정수이고 경계 안에서 최소 ≤ 최대인지 본다. 현재값으로 시작 위상을 정한다. [RepeatingAnimationBuilder](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/repeating_animation_builder.dart#L144)는 일시 정지, 모드와 변경을 별도로 제어한다. |
| [TickerMode](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/ticker_provider.dart#L25), [Ticker](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/scheduler/ticker.dart#L106), [timeDilation](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/scheduler/binding.dart#L37) | 틱을 막아도 활성 상태에서 시간은 흐를 수 있다. 프레임 시각, 스케줄러 기준점, 초기 1인 `timeDilation`, 경과 시간, 활성과 음소거 여부, 앱 생명주기와 뷰 가시성을 기록한다. 공급자가 이 모드를 따르는지도 확인한다. |
| [stop](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_controller.dart#L886), [TickerFuture](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/scheduler/ticker.dart#L433) | 시작, 교체, 중단, 취소, 재설정, 리스너 제거와 해제를 추적한다. 컨트롤러 중단은 기본 취소다. 취소한 기본 퓨처는 대기 상태로 남을 수 있고 `orCancel`은 `TickerCanceled`를 보고한다. 해제 후 사용을 끝낸다. |

## 변경에서 프레임까지

| 출처 | 기록 시 확인할 점 |
| --- | --- |
| [ImplicitlyAnimatedWidgetState](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L390), [TweenAnimationBuilder](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/tween_animation_builder.dart#L105) | 초기 장착, null 목표, 같은 목표, 변경과 중단을 구분한다. 기존 트윈은 평가된 값에서 목표를 다시 정한다. 곡선이 함께 바뀌면 그 평가도 달라질 수 있다. 갱신된 식별자와 `onEnd`를 따로 기록한다. |
| [Tween](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween.dart#L267), [TweenSequence](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween_sequence.dart#L45) | 실제 타입, 보간, null 가능성과 연결 순서를 보존한다. 비어 있지 않은 시퀀스의 양수 가중치가 구간을 결정한다. 경계는 다음 구간에 속하며 마지막 끝점은 마지막 구간에서 평가한다. |
| [AnimatedSwitcher](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_switcher.dart#L274), [AnimatedCrossFade](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_cross_fade.dart#L123), [AnimatedSize](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/animated_size.dart#L27) | 런타임 타입과 키, 나가는 자식, 역방향 진행률, 쌓임 순서, 레이아웃 빌더, 클립, 포커스 제외와 의미 정보를 저장한다. 빠르게 교체하면 나가는 자식이 여러 개 남을 수 있다. |
| [AnimatedPositioned](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/implicit_animations.dart#L1129), [SlideTransition](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L190), [FadeTransition](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/transitions.dart#L588) | 상위 레이아웃의 변화와 배치한 자식의 비율 이동, 회전 수와 라디안, 불투명도와 적중·의미 정보를 구분한다. 현재 글 방향으로 정렬과 `transformHitTests`를 평가한다. |
| [PageTransitionsTheme](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/page_transitions_theme.dart#L754), [PageRouteBuilder](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/pages.dart#L89), [Hero](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/heroes.dart#L170) | 내비게이터, 플랫폼, 진입·복귀, 주·보조 진행률, 위임 전환, 매칭 태그와 상자, 이동 경로, 오버레이, 자리 표시자와 제스처 취소를 기록한다. 테마, 사용자 빌더와 드래그는 다른 경로를 고를 수 있다. |
| [Simulation](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/physics/simulation.dart#L36), [Tolerance](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/physics/tolerance.dart#L9), [SpringDescription](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/physics/spring_simulation.dart#L23), [BouncingScrollSimulation](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_simulation.dart#L18) | 시간은 초로, 위치, 속도, 완료, 경계와 허용 오차를 함께 기록한다. 일반 허용 오차 기본은 0.001이다. 감쇠비 기본은 1이고 기간·반동 생성자의 기본은 500 ms와 0이다. 스크롤은 실제 시뮬레이션, 유효 새로 고침 빈도와 픽셀 비율을 남긴다. |

## 표본 추출 절차


시계 하나를 고르고 로케일, 글꼴, 픽셀 비율, 뷰포트, 동작 설정, 키, 목표와 데이터를 고정한다. 자동 테스트 호스트에서 첫 틱을 잡고 [pump](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/widget_tester.dart#L651)로 표본 시각 사이의 차이를 진행한다. 큰 간격도 한 번의 그리기 기회다. 경과 시간, 값과 속도, 상태 변화, 완료, 재빌드, 배치, 그리기, 적중과 의미 정보를 순서대로 기록한다. 프레임 수를 제한한다. [pumpAndSettle](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/widget_tester.dart#L692)은 무기한 동작에서 시간 초과가 날 수 있고 중간 프레임을 가린다.

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| M01 | 기본 경계에서 −1, 0.25, 2를 넣고 재설정한다. | 예상값은 0, 0.25, 1, 0이다. 리스너 순서와 초기 상태를 무경계와 비교한다. <a id="case-m01"></a> |
| M02 | 0.25에서 400 ms 선형 전진을 시작하고 0, 150, 300, 301 ms를 본다. | 남은 시간 300 ms, 값은 0.25, 0.625, 1, 1이다. [보간](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_controller.dart#L966)은 경과 시간이 기간을 초과했는지 본다. 마지막 틱에서 [완료](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_controller.dart#L934)를 확인한다. <a id="case-m02"></a> |
| M03 | 역방향 시간 200 ms로 0.75에서 복귀하고 호출에 200 ms를 명시해 반복한다. | 남은 150 ms와 전체 200 ms를 비교한다. 목표 순서가 바뀌어도 상태 방향을 보존한다. <a id="case-m03"></a> |
| M04 | 동작 줄이기에서 0부터 1까지 400 ms 선형 보간 중 10 ms를 본다. | `normal`은 0.5, `preserve`는 0.025가 예상된다. 같은 컨트롤러에서 설정을 끄고 비교한다. <a id="case-m04"></a> |
| M05 | 동작 줄이기에서 속도 1로 플링한 뒤 음수 속도와 동작 재지정을 쓴다. | `normal`의 초기 속도 200, 경계 밖 목표, 제한된 값과 허용 오차를 확인한다. 모든 시뮬레이션에 배율을 적용하지 않는다. <a id="case-m05"></a> |
| M06 | 서로 다른 역방향 곡선을 두고 전진 도중 역전한 뒤 완료 상태에서도 역전한다. | 중단 때 유지된 전진 곡선과 완료 후 새로 선택한 방향을 비교한다. <a id="case-m06"></a> |
| M07 | 시작과 교체 후 취소 여부별로 중단하고 해제한다. | 퓨처 결과, 취소 오류, 마지막 값과 리스너 수를 남긴다. 시간 누락은 디버그에서 따로 검사한다. <a id="case-m07"></a> |
| M08 | 0부터 0과 1 사이를 주기 100 ms, 횟수 2로 왕복한다. | 50, 100, 150, 200 ms에 0.5, 1, 0.5, 0을 예상한다. [반복 완료](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_controller.dart#L998), 방향과 속도를 별도로 본다. <a id="case-m08"></a> |
| M09 | 100 ms에 틱을 막고 200 ms 진행한 뒤 재개한다. 명시적 일시 정지로 반복한다. | 경과 시간 차이, 중단된 콜백, 재개 첫 표본과 위상 보존을 비교한다. <a id="case-m09"></a> |
| M10 | 0에서 3으로 갈 때 0.5에서 [정수](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween.dart#L473)와 [계단](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/tween.dart#L501)을 본다. | 반올림은 2, 내림은 1이다. 음수에서도 반복한다. <a id="case-m10"></a> |
| M11 | 가중치 1과 3인 구간에 서로 다른 경계값을 둔다. | 0.25 직전과 정각, 마지막 표본을 비교한다. 단언을 켜고 영 가중치를 검사한다. <a id="case-m11"></a> |
| M12 | 같은 입력에 선형 구간 [0.25, 0.75]와 임곗값 0.5를 준다. | 0.5에서 각각 0.5와 1이 예상된다. 양 끝이 같은 구간과 불연속은 별도 기준으로 본다. <a id="case-m12"></a> |
| M13 | 암시적 폭을 100에서 200으로 선형 변경하다 중간에 목표를 50으로 바꾼다. | 곡선이 같으면 150에서 다시 시작하고 중간에 100이다. 곡선과 글자 배율을 따로 바꾼다. <a id="case-m13"></a> |
| M14 | 같은 타입·키로 교체한 뒤 키를 연속해서 바꾼다. | 제자리 갱신, 동시 이탈, 잘린 크기, 겹치는 동안 포커스와 의미 정보를 비교한다. <a id="case-m14"></a> |
| M15 | 폭 120인 자식에 글 방향을 명시하고 (0.25, 0)만큼 이동한다. | 수평 이동 +30, −30을 비교한다. 상위 상자는 고정하고 `transformHitTests`를 전환한다. <a id="case-m15"></a> |
| M16 | 자식 아래에 버튼을 두고 투명하게 만든 뒤 포인터 차단을 추가한다. | 픽셀, 적중 대상, 포커스와 `alwaysIncludeSemantics`를 독립 비교한다. <a id="case-m16"></a> |
| M17 | 위치와 크기 변경 중 테마와 글자 배율을 각각 다른 프레임에 바꾼다. | 변경마다 제약, 실제 상자, 줄바꿈, 트윈 교체와 색을 남긴다. <a id="case-m17"></a> |
| M18 | 공유 태그가 있는 화면에 진입해 대화형 전환 도중 돌아간다. | 양쪽 전환 시계, 경로, 오버레이 소유권, 취소와 포커스 복원을 비교한다. 태그 누락과 중복으로 반복한다. <a id="case-m18"></a> |
| M19 | 같은 오프셋과 속도로 60, 120 Hz에서 제한형·반동형 스크롤을 비교한다. | 위치, 경계 초과, 부호와 첫 완료 틱을 비교한다. 속도 타입만으로 콜백을 추정하지 않는다. <a id="case-m19"></a> |
| M20 | 사용자 시뮬레이션 또는 무한 동작에서 다음 프레임을 잃고 표본 한도에 도달한다. | 마지막 관측 시각과 불확실성을 남긴다. 시간 초과, 일시 정지, 취소, 대기와 완료를 구분한다. <a id="case-m20"></a> |

## DUI에서 확인할 범위


실제 대상과 시간을 [Rust 규칙](../../crates/dui-native-map/src/motion/mod.rs), [곡선](../../crates/dui-native-map/src/motion/curves.rs), [타이밍](../../crates/dui-native-map/src/motion/timing.rs), [모델 트랙](../../crates/dui-core/src/source_model/animation.rs), [표본 추출](../../crates/dui-core/src/motion/running.rs), [프레임 명령](../../crates/dui/src/motion_frame.rs)까지 추적한다. 같은 시각의 기하와 GPUI 픽셀을 대조한다. `AnimationReducedMotion`에는 `Finish`와 `Omit`이 있다. M04와 M05는 유효 시간이나 속도 또는 동등한 프레임 근거가 필요하다. 전역 설정만 있으면 컨트롤러 선택은 미해결이다.

기존 [물리](../../fixtures/native-motion/flutter-physics.json)와 [화면 전환](../../fixtures/native-motion/flutter-routes.json) 파일에는 각각 호스트 행 15개와 8개가 있다. [표본](../../fixtures/native-motion/samples.json)에는 출처와 Flutter 묶음 20개가 있다. 플랫폼별로 거르면 [시간](../../fixtures/native-motion/timings.json) 16개, [프레임](../../fixtures/native-motion/frames.json) 61개, [공유 사례](../../fixtures/native-motion/shared.json) 2개다. 행마다 출처를 남기며 중첩 파일을 합산하지 않는다. 독립 앱·기기·GPUI 비교는 미검증이다. [컨트롤러 API](https://api.flutter.dev/flutter/animation/AnimationController-class.html)와 [테스트 시계](https://api.flutter.dev/flutter/flutter_test/WidgetTester/pump.html)를 참고한다.
