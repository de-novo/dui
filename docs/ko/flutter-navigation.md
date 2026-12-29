[English](../en/flutter-navigation.md) | [简体中文](../zh-CN/flutter-navigation.md) | 한국어

# Flutter 탐색과 화면 상태

[정적 연결](flutter-routes.md)은 소스 후보다. 보이는 목적지를 식별하려면 들어온 요청, 선택한 스택, 페이지와 경로 식별, 결정과 완료 시각, 보이는 오버레이 항목, 활성 프레임과 반환 결과를 기록한다. [Flutter 3.50.4](flutter-builds.md), [탐색 안내](https://docs.flutter.dev/ui/navigation)와 앱에서 실제 해석한 패키지 판본을 사용한다. [시나리오](flutter-route-scenarios.md)는 미검증이다.

## 프레임워크 라우팅

| 단계 | 고정 판본 동작 | 독립 관측 |
| --- | --- | --- |
| [실행](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L1433) | 표준 WidgetsApp 내비게이터에서 플랫폼 기본 경로가 `/`가 아니면 `initialRoute`보다 우선한다. 맞춤 초기 경로 생성과 라우터 설정은 별도 경로다. | 플랫폼 요청, 앱 진입점과 선택 경로를 남긴다. 앱 외곽만 재빌드해도 초기 선택이 반복된다고 볼 수 없다. |
| [초기 스택](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L3010) | `/a/b` 기본 생성은 `/`, `/a`, `/a/b`를 시도한다. 중간 누락은 빠질 수 있다. 마지막 경로가 없으면 임시 스택을 버리고 기본 경로를 시도한다. | 시도와 살아남은 경로를 나눈다. 중간 정의 유무별 복귀 대상을 비교한다. |
| [이름 경로](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L1552) | `/`에는 널이 아닌 `home`이 우선한다. 그 외에는 `routes`에서 정확한 이름을 찾고 `onGenerateRoute`를 시도한다. 널이 허용되지 않으면 [Navigator](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L4674)가 `onUnknownRoute`를 호출할 수 있다. [잘못된 홈 조합](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart#L376)은 단언 사례다. | 인수와 반환 경로 타입을 남긴다. 이름 맵 키는 슬래시로 시작하지 않아도 된다. 맵 키의 콜론은 자동 매개변수 의미를 갖지 않는다. |
| [Router](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/router.dart#L770) | 경로 정보는 파서와 델리게이트를 거친다. 새 요청으로 대체된 해석 결과는 폐기될 수 있다. 초기, 복원, 새 설정마다 진입 메서드가 있다. | 의도 순서, 완료 순서와 확정 상태를 기록한다. 먼저 들어간 요청의 델리게이트 부수 효과는 따로 확인한다. |
| [페이지](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L4146) | [페이지 호환성](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L763)은 실행 타입과 키를 사용한다. 페이지 차이 계산은 연결된 페이지 없는 경로도 고려한다. [제거 알림](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L3291)을 관측한다. | 전환 전, 도중, 후의 페이지 설정과 경로 인스턴스를 기록한다. 시트나 대화상자의 소유자와 상태 유지를 따로 확인한다. |
| [복귀](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/navigator.dart#L5572) | `maybePop`은 경로 제거 없이 요청을 처리할 수 있다. [PopScope](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/pop_scope.dart#L89), [전달 우선순위](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/router.dart#L1147), 로컬 이력과 선택한 내비게이터를 확인한다. | 처리, 실제 제거, 결과 전달과 퇴장 중 보이는 상태를 구분한다. [경로 알림](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/routes.dart#L2433), 포커스와 접근성 의미를 관측한다. 호스트의 복귀 요청으로 플랫폼 제스처를 검증할 수 없다. |

## 독립 판본인 go_router 패키지

여기서는 [18.2.1](https://pub.dev/packages/go_router/versions/18.2.1)을 기준으로 삼는다. [Compass 명세](flutter-compass.md)는 다른 메이저를 지정한다. 두 판본의 `lib/` 아래 Dart 파일 24개와 23개는 각각 공식 소스 판본과 바이트 단위로 일치했다. [변경 이력](https://pub.dev/packages/go_router/changelog)에 따르면 17.0.0부터 셸 탐색의 루트 관찰자 알림이 기본이며 18.0.0부터 분리 UI 패키지를 쓴다. 실제 잠금과 앱 재정의를 확인하고 적용한다.

| 메타데이터 | Dart | Flutter | 판본 | SHA-256 |
| --- | --- | --- | --- | --- |
| [18.2.1](https://pub.dev/api/packages/go_router/versions/18.2.1) | `^3.12.0` | `>=3.44.0` | [b5ff0f19a9](https://github.com/flutter/packages/tree/b5ff0f19a92c4fce98dd5ccd5dc2545e448511c3/packages/go_router) | `e6a22be350fee0b36b17cbb9f786fec804d314b9187149353877a575ef25ef2c` |
| [16.3.0](https://pub.dev/api/packages/go_router/versions/16.3.0) | `^3.7.0` | `>=3.29.0` | [9ec29b6d23](https://github.com/flutter/packages/tree/9ec29b6d23e79e8cb83a29ad29311c903d7cd07d/packages/go_router) | `d8f590a69729f719177ea68eb1e598295e8dbc41bbc247fed78b2c8a25660d7c` |

## 요청 해석 후 전환 관측

| 연산 | 참조 동작과 확인 |
| --- | --- |
| [초기 위치](https://github.com/flutter/packages/blob/b5ff0f19a92c4fce98dd5ccd5dc2545e448511c3/packages/go_router/lib/src/router.dart#L656) | `overridePlatformDefaultLocation` 기본값은 거짓이다. 명시한 위치가 있고 플랫폼 기본 URI가 `/`이면 그 위치를 쓴다. 다른 플랫폼 URI는 우선할 수 있다. 재정의하려면 초기 위치를 명시한다. 정규화 후와 리디렉션 후의 요청 URI를 확인한다. |
| [대응](https://github.com/flutter/packages/blob/b5ff0f19a92c4fce98dd5ccd5dc2545e448511c3/packages/go_router/lib/src/configuration.dart#L358) | [URI 정규화](https://github.com/flutter/packages/blob/b5ff0f19a92c4fce98dd5ccd5dc2545e448511c3/packages/go_router/lib/src/configuration.dart#L244), 순서상 처음 성공하는 최상위 대응, 중첩 분기, 기본값이 참인 [대소문자 구분](https://github.com/flutter/packages/blob/b5ff0f19a92c4fce98dd5ccd5dc2545e448511c3/packages/go_router/lib/src/route.dart#L287)과 [매개변수 제약](https://github.com/flutter/packages/blob/b5ff0f19a92c4fce98dd5ccd5dc2545e448511c3/packages/go_router/lib/src/path_utils.dart#L114)을 확인한다. [이름 구성](https://github.com/flutter/packages/blob/b5ff0f19a92c4fce98dd5ccd5dc2545e448511c3/packages/go_router/lib/src/configuration.dart#L284)은 경로 매개변수를 인코딩한다. 반복 쿼리, 조각, 추가 데이터와 페이지 키를 보존한다. |
| [진입 조건](https://github.com/flutter/packages/blob/b5ff0f19a92c4fce98dd5ccd5dc2545e448511c3/packages/go_router/lib/src/parser.dart#L108) | `onEnter`가 막을 수 있다. 허용되면 최상위, 경로별 리디렉션 순서로 본다. [기본 제한](https://github.com/flutter/packages/blob/b5ff0f19a92c4fce98dd5ccd5dc2545e448511c3/packages/go_router/lib/src/router.dart#L59)은 5다. 순환과 [제한](https://github.com/flutter/packages/blob/b5ff0f19a92c4fce98dd5ccd5dc2545e448511c3/packages/go_router/lib/src/configuration.dart#L605) 오류를 따로 기록한다. 비동기 [퇴장 거부](https://github.com/flutter/packages/blob/b5ff0f19a92c4fce98dd5ccd5dc2545e448511c3/packages/go_router/lib/src/delegate.dart#L284)와 의존성 변경 후 재평가를 확인한다. |
| [스택](https://github.com/flutter/packages/blob/b5ff0f19a92c4fce98dd5ccd5dc2545e448511c3/packages/go_router/lib/src/parser.dart#L256) | `go`는 새 대응 목록을 고른다. `push`는 명령형 대응을 추가한다. `pushReplacement`는 기존 대응을 제거하고 보통 새 키로 추가한다. `replace`는 보통 키를 재사용한다. 제거 후 기반이 비면 두 교체 경로 모두 새 대응 목록을 반환한다. 분기별 페이지 식별과 유지 상태를 본다. |
| [셸](https://github.com/flutter/packages/blob/b5ff0f19a92c4fce98dd5ccd5dc2545e448511c3/packages/go_router/lib/src/route.dart#L983) | 분기 내비게이터, 부모 키, 활성 인덱스, 이력, 비활성 마운트 페이지와 복원 범위를 남긴다. [`goBranch`](https://github.com/flutter/packages/blob/b5ff0f19a92c4fce98dd5ccd5dc2545e448511c3/packages/go_router/lib/src/route.dart#L1599)는 저장한 대응 목록을 복원하거나 분기 초기 위치로 갈 수 있다. 분기와 [루트 관찰자](https://github.com/flutter/packages/blob/b5ff0f19a92c4fce98dd5ccd5dc2545e448511c3/packages/go_router/lib/src/route.dart#L512)의 전달을 따로 검증한다. |

안정적인 원본 화면 참조, 실행별 스택 출현, 관측한 전환을 구분한다. 전후 페이지 키, 입력 사건이나 리디렉션, 응답 순서와 결과를 기록한다. 취소한 동작, 차단된 시도와 재사용 경로는 화면 경로가 같아도 별도 근거가 필요하다. 관측한 목적지로 누락된 소스 연결을 조용히 채우지 않는다.
