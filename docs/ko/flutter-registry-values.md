[English](../en/flutter-registry-values.md) | [简体中文](../zh-CN/flutter-registry-values.md) | 한국어

# Flutter 입력 타입과 수신 값 비교

[이름만 일치한 모든 쌍 추적](flutter-origin-spelling.md) · [근거](flutter-origin-fields.md)

[등록 입력](flutter-registry.md) · [표 사용법](flutter-registry-fields.md) · [읽기와 쓰기](flutter-registry-access.md) · [필드 경로](flutter-registry-storage.md) · [모델 쓰기](flutter-registry-writes.md) · [대조 절차](flutter-registry-cases.md)

[dui `7571ef08d`](https://github.com/de-novo/dui/tree/7571ef08d0a305d44562ff317fcf12df502fea2f) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[`comparisons`](../evidence/flutter/3.50.4/registry/comparisons.tsv) · [`reads`](../evidence/flutter/3.50.4/registry/reads.tsv) · [`sides`](../evidence/flutter/3.50.4/registry/sides.tsv)

`input`과 `fr`로 연결한다. 왼쪽은 매개변수 타입이다. 오른쪽은 수신자 타입을 대입한 게터 반환 타입이며 `fr2921`만 세터 인자다. 이름 일치는 소유 타입과 공개 매개변수명으로 판정한다. 위치 인자도 포함한다. 이름만으로 값 수용, 저장, 변환은 확인할 수 없다.

| `match` | 같은 이름 | 다른 이름 | 의미 |
| --- | --- | --- | --- |
| `storage` | 3,923 | 1,271 | 선택 필드에서 끝나는 의존 관계다. [단계](flutter-registry-storage.md)를 확인한다. |
| `read` | 580 | 1,540 | 게터가 도달한 필드를 읽는다. 게터 본문 `461`개에서 참조 위치 `999`개가 `2,420`개 연결을 만들며 이 중 `4`개는 지연된다. 실제 인스턴스와 분기를 확인한다. |
| `name` | 49 | 0 | 이번 검사에서는 이름만 맞았다. 팩토리 대상, 계산된 읽기, 별도 컨트롤을 확인한다. |

합집합은 위치 `5,314`곳, 키 `3,524`개에 걸친 대조 `7,363`건이다. 나머지 키 `216`개는 연결 `81`개, 묶음 `1`개, 미변환 `134`개다. 정적 멤버와 엔진 결과 등 실제 출처에서 검토한다. `owners`는 등록 타입을 생성자 소유 타입과 비교한다. `self`는 같은 타입, `base`는 상위, `child`는 하위, `other`는 양방향 모두 기록된 관계가 없는 경우다. 중첩 객체나 형제 타입도 같은 필드에 도달할 수 있다.

## 타입 방향을 모두 확인하기

`bits`의 숫자 `9`개를 왼쪽부터 읽는다. 분석기 타입 동일성, 양방향 하위 타입, 양방향 [엄격한 할당 가능성](https://pub.dev/documentation/analyzer/latest/dart_element_type_system/TypeSystem/isAssignableTo.html), null 제거 후 양방향 하위 타입, 왼쪽과 오른쪽 각각의 null 허용 여부 순이다. 각 쌍은 순방향이 먼저다. 기록은 고정 분석기에서 얻었다.

`same`은 `5,324`건이다. `leftNull` `425`건과 `rightNull` `47`건은 null을 제거한 뒤 양방향 하위 타입이 일치한다. `narrow`는 `7`건, `wide`는 `22`건, null을 제거해야 좁아지는 `narrowNN`은 `7`건이다. `neither`는 `1,531`건이다. 문자열로 더 큰 객체를 만들 때 바깥 식이 유효해도 이 결과가 나올 수 있다. `sides`에서는 별칭에서 정의로, 또는 보조 쓰기에서 주 읽기로 비교한다. 별칭 [타입 분류](flutter-alias-types.md)도 같은 방향이다.

## 동일 이름에서 추가 확인이 필요한 열두 사례

이름이 일치하는 `4,552`건 중 `4,198`건은 타입도 같다. 또 `342`건은 바깥 null을 제거하면 일치한다. 다음 `12`건은 값의 영역이 더 달라진다.

| 입력 | 수신자 | 읽기와 대조 |
| --- | --- | --- |
| `sdk00351.1` · `sdk00351.3` | `fr0259` · `fr0261` | [`Color.from`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L153)은 실수 알파와 녹색을 받는다. 예전 [정수 채널](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L221)은 `255`를 곱해 반올림하고 범위를 제한한다. `0.5`를 넣으면 해당 채널의 기대값은 `128`이다. 색 공간과 실수 성분도 보존한다. |
| `sdk00357.3` · `sdk00362.2` | `fr0260` | [`Color.fromARGB`와 `Color.fromRGBO`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L178)는 정수 `g`를 받는다. `255`와 `256`에서 하위 바이트를 `255`로 나눈 값과 대조한다. 정규화한 `g`와 `green`을 구분한다. |
| `sdk11077.36` · `sdk11794.19` · `sdk11925.2` · `sdk27473.20` | [`fr0946`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/date_picker_theme.dart#L425) · [`fr1072`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu.dart#L397) · [`fr1084`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/dropdown_menu_theme.dart#L55) · [`fr2408`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/time_picker_theme.dart#L277) | `Object?` 위치에 `null`, `InputDecorationTheme`, `InputDecorationThemeData`를 넣는다. 선택적 데이터 게터를 대조한다. 다른 객체로 단언을 검사하고 이후 캐스트를 따로 확인한다. |
| `sdk27075.5` · `sdk27075.43` | [`fr2345`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L389) · [`fr2307`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L535) | `ThemeData`는 대응 래퍼에서 데이터를 꺼내거나 데이터를 직접 받으며 다른 객체는 `ArgumentError`로 거부한다. null 기본값은 따로 검사한다. 추출 뒤 등록된 묶음 타입을 확인한다. |
| `sdk39833.4` · `sdk39866.4` | `fr3236` | [`FadeInImage.memoryNetwork`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/fade_in_image.dart#L227)와 [`FadeInImage.assetNetwork`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/fade_in_image.dart#L325)는 문자열을 받는다. 이미지 공급자와 선택적 크기 조정을 따라간다. 로컬 근거로 캐시 치수와 로드 실패를 대조한다. 등록 사유 `element`는 유지한다. |
