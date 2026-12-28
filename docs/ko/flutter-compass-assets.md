[English](../en/flutter-compass-assets.md) | [简体中文](../zh-CN/flutter-compass-assets.md) | 한국어

# Flutter Compass 자산과 반복 항목 식별

[Compass 탐색](flutter-compass.md) · [빌드 입력](flutter-assets.md) · [선택](flutter-images.md) · [시나리오](flutter-resource-scenarios.md)

[공식 사례](https://docs.flutter.dev/app-architecture/case-study)에서 유용한 반례가 나온다. [로컬 구성](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/config/dependencies.dart#L99)에서는 선택한 활동 참조 하나가 서로 다른 데이터 두 행에 대응할 수 있다. 데이터 출현, 요소 키, 선택 참조를 구분한다. 소스와 데이터에서 확인한 결과다. 표시 행, 콜백, 최종 예약 화면은 관측하지 않았다.

## 소스 자산


판본 `a5bccd247163b1017d2eb9320cf3b94a95ccfb5e`. [매니페스트](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/pubspec.yaml#L43)의 경로 4개를 모두 Git 트리의 경로, 크기, 블롭 식별자와 대조했다. 아래 SHA-256은 빌드 전 원본 바이트 기준이다. 파일 합계는 2,128,794바이트다. [로컬 서비스](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/services/local/local_data_service.dart#L49)는 `rootBundle`로 JSON 문자열을 읽고 프로필 자산 경로를 제공한다. 운영 서비스는 다른 데이터를 반환할 수 있다.

| 입력 | 바이트 | 행 × 키 또는 크기 | SHA-256 |
| --- | --- | --- | --- |
| [`assets/activities.json`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/assets/activities.json) | 1,995,467 | 2,723 × 10 | `b602f109709f6e88ab5f99bc9dbd345694faa16a68df694b996330a23677f2bb` |
| [`assets/destinations.json`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/assets/destinations.json) | 81,231 | 137 × 7 | `f09ffb50df91bd0ba3fcb04b536a4e89739ee6794b1e700ffa926f3720b77fbe` |
| [`assets/logo.svg`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/assets/logo.svg) | 10,174 | 179 × 41 · `viewBox` | `b295a2b0ffe5c84915b7fdd91314f65f30a0b172884020eeb94a5f508b3364cf` |
| [`assets/user.jpg`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/assets/user.jpg) | 41,922 | 400 × 400 · JPEG | `580f72e5217cfdde749b197a84004a32779a8c447f081dee8e6f71a2d41a2f65` |

| 집합 | 행 | 키 | 서로 다른 `ref` | 서로 다른 `name` | 서로 다른 `imageUrl` | URL 누락 |
| --- | --- | --- | --- | --- | --- | --- |
| `activities` | 2723 | 10 | 2578 | 2584 | 2721 | 0 |
| `destinations` | 137 | 7 | 137 | 136 | 137 | 0 |

각 집합에서 관측한 키 구성은 한 가지다. 목적지 참조 137개가 모두 활동 데이터에 있고 범위 밖의 참조는 없다. 목적지마다 활동 행 18–20개가 있다. 목적지마다 태그가 3개다. 411개는 출현 횟수다. 원문 문자열과 0부터 시작하는 입력 위치를 기준으로 세고 대소문자를 보존한다. 관측한 최솟값·최댓값으로 스키마 규칙을 추론하지 않는다.

| 필드 | 관측 입력과 해석 |
| --- | --- |
| `ref` · `name` · `imageUrl` | 두 파일에서 문자열이다. 목적지 두 곳이 표시 이름을 공유한다. 활동 참조 94개가 중복되며 최대 8번씩 등장한다. |
| `country` · `continent` · `knownFor` · `tags` | 목적지 문자열들과 목록이다. 소스 데이터에는 대륙 레이블 7개가 있다. 지역화한 레이블은 따로 대조한다. |
| `description` · `locationName` · `destinationRef` · `familyFriendly` | 활동 문자열들과 불리언이다. 참 2,190건, 거짓 533건이다. |
| `price` · `duration` | 가격은 정수 1–5다. 기간은 1–152이며 1.5가 54건, 2.5가 6건이다. [디코더](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/domain/models/activity/activity.g.dart#L13)가 [`toInt`](https://api.dart.dev/dart-core/num/toInt.html)를 써서 각각 1과 2가 된다. 원래 숫자와 타입 변환값을 함께 보존한다. 기간의 직접 표시는 미확인이다. |
| `timeOfDay` | `any` 1,424 · `morning` 569 · `afternoon` 307 · `evening` 242 · `night` 181 |

## 선택 하나가 두 행에 대응하는 경우


[목적지 필터](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/repositories/activity/activity_repository_local.dart#L19) 뒤 [낮과 저녁 분류](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/view_models/activities_viewmodel.dart#L70)를 적용한다. 앞의 세 시간 레이블에서 낮 2,300건, 뒤 두 레이블에서 저녁 423건이 나온다. `slovenia`만 저녁 활동이 없다. [빈 섹션 제목](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activities_title.dart#L28)을 로드 오류와 구분한다.

아래 목적지는 둘 다 `Okavango Delta`로 표시되며 소스 위치는 16과 88이다. [결과](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/results_screen.dart#L160)는 목적지 참조로 구분한다. 서로 다른 목적지·활동 참조 조합 2,721개 중 두 쌍이 두 번씩 등장한다. 표는 해당 쌍의 원본 위치와 필터 후 위치를 소스 순서로 보여 준다. 각 쌍은 가격과 이미지 URL이 같다.

| `destinationRef` | `ref` | 원본 | 낮 | 저녁 | 낮 위치 | 차이 |
| --- | --- | --- | --- | --- | --- | --- |
| `botswana` | `scenic-helicopter-flight` | `[320, 331]` | 17 | 3 | `[2, 11]` | `description`, `locationName` |
| `okavango-delta` | `wildlife-photography-workshop` | `[1762, 1767]` | 17 | 3 | `[12, 16]` | `description`, `locationName`, `duration`, `timeOfDay`, `familyFriendly` |

1. [행 빌더](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activities_list.dart#L38)는 키가 있는 항목마다 별도의 패딩 부모를 둔다. 다른 부모 아래 같은 지역 키가 있다는 사실로 형제 키 충돌을 확정할 수 없다. 소스 위치는 이 판본 안에서만 각 출현을 식별한다.
2. 빈 선택에서 중복 항목 중 하나를 고른다. [집합](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/view_models/activities_viewmodel.dart#L30)에는 참조 하나가 들어가고 양쪽 [행 검사](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activities_list.dart#L43)는 모두 참이 될 수 있다. 각각 스크롤해 나타낸 뒤 [선택 수와 활성 동작](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activities_screen.dart#L166)을 [체크박스](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activity_entry.dart#L60)와 대조한다.
3. 유효한 목적지와 날짜로 저장한다. [저장 목록](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/view_models/activities_viewmodel.dart#L144)에 참조 하나가 있어도 [예약 필터](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/domain/use_cases/booking/booking_create_use_case.dart#L66)는 두 행을 반환할 수 있다. [예약 항목](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/booking/widgets/booking_body.dart#L29)을 대조한 뒤 선택을 해제하고 두 표시가 모두 지워지는지 확인한다. 고유 참조로 같은 과정을 대조한다.

## 외부 자산과 글꼴


서로 다른 활동 URL 2,721개와 목적지 URL 137개는 겹치지 않는다. [로컬 대륙 URL](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/services/local/local_data_service.dart#L16) 7개와 [로그인 URL](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/auth/login/widgets/tilted_cards.dart#L26) 3개를 더하면 서로 다른 소스 문자열은 2,868개다. 온라인 가용성, 캐시 적중, 실제 경로 방문 여부는 알 수 없다. 이미지 URL로 요청을 보내지 않았다.

예제의 Dart 소스 111개 파일에서 다음 직접 호출 표기를 확인했다. SVG 패키지 디코더, 프로필 클립과 치수, 네트워크 로드와 오류, 글꼴 출처를 독립 추적한다. 패밀리 메서드 호출만으로 글꼴 포함이나 선택을 입증하지 못한다. 허용된 로컬 픽스처가 없으면 원격 입력은 미확인이다.

| 호출 | 위치 |
| --- | --- |
| `CachedNetworkImage` | [`ui/activities/widgets/activity_entry.dart#L32`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/activities/widgets/activity_entry.dart#L32) |
| `CachedNetworkImage` | [`ui/auth/login/widgets/tilted_cards.dart#L83`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/auth/login/widgets/tilted_cards.dart#L83) |
| `CachedNetworkImage` | [`ui/booking/widgets/booking_body.dart#L60`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/booking/widgets/booking_body.dart#L60) |
| `CachedNetworkImage` | [`ui/booking/widgets/booking_header.dart#L148`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/booking/widgets/booking_header.dart#L148) |
| `CachedNetworkImage` | [`ui/results/widgets/result_card.dart#L26`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/result_card.dart#L26) |
| `CachedNetworkImage` | [`ui/search_form/widgets/search_form_continent.dart#L100`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_continent.dart#L100) |
| `GoogleFonts.openSans` | [`ui/core/ui/tag_chip.dart#L102`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/core/ui/tag_chip.dart#L102) |
| `GoogleFonts.openSans` | [`ui/search_form/widgets/search_form_continent.dart#L120`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/search_form/widgets/search_form_continent.dart#L120) |
| `GoogleFonts.rubik` | [`ui/home/widgets/home_title.dart#L70`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/home/widgets/home_title.dart#L70) |
| `GoogleFonts.rubik` | [`ui/results/widgets/result_card.dart#L66`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/results/widgets/result_card.dart#L66) |
| `Image.asset` | [`ui/home/widgets/home_title.dart#L38`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/home/widgets/home_title.dart#L38) |
| `SvgPicture.asset` | [`ui/auth/login/widgets/tilted_cards.dart#L90`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/ui/auth/login/widgets/tilted_cards.dart#L90) |
| `rootBundle.loadString` | [`data/services/local/local_data_service.dart#L60`](https://github.com/flutter/samples/blob/a5bccd247163b1017d2eb9320cf3b94a95ccfb5e/compass_app/app/lib/data/services/local/local_data_service.dart#L60) |
