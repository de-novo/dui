[English](../en/flutter-input-probes.md) | [简体中文](../zh-CN/flutter-input-probes.md) | 한국어

# Flutter 입력 위치별 값 비교

[위치 조회](flutter-input-paths.md) · [생략과 널](flutter-input-defaults.md) · [열거형 목록](flutter-enums.md) · [기존 사례](flutter-argument-cases.md)

[dui `756beee0e`](https://github.com/de-novo/dui/tree/756beee0ef1d747d103c7885ea95736e0f1b4133) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

`probe`로 첫 변화를 고른다. 문서화된 의존성 때문에 둘을 함께 바꿔야 하는 경우 외에는 다른 입력을 고정한다. 바깥 타입 또는 선정한 정확한 클래스 이름으로 중복 없이 나눴다. 열은 전체 위치, 생성자 위치와 분석기가 널 리터럴을 허용하는 위치를 센다. 여기서 제안한 모든 관측은 `unverified`다.

| 구분 | 위치 | 생성자 | 널 허용 | 비교할 사항 |
| --- | --- | --- | --- | --- |
| `binary` | 2085 | 1493 | 478 | 두 값을 비교한다. 널 허용 플래그는 상속과 미결정 상태를 따로 조사한다. |
| `enum` | 1932 | 1192 | 788 | 한 번에 공개 항목 하나만 바꾼다. 동등한 결과를 합치기 전에 수신 분기, 플랫폼과 테마를 확인한다. |
| `number` | 3612 | 1860 | 1142 | 단위를 유지한다. 알려진 경계마다 같은 값, 가장 가까운 유효 쪽과 거부 쪽을 시험한다. 유한성과 연동 범위는 따로 확인한다. |
| `time` | 270 | 151 | 94 | 시계, 달력과 로캘을 고정한다. 양 끝, 허용되는 영 길이와 한 틱 또는 하루 변화를 비교한다. |
| `text` | 1060 | 637 | 580 | 배율과 방향 시험에는 내용을 고정한다. 실제 텍스트나 패턴 타입이 허용할 때 빈 값, 줄바꿈이나 일치 여부를 바꾼다. |
| `record` | 1 | 1 | 1 | 쌍 전체의 부재와 완전한 쌍을 비교한다. 허용하면 한 항목을 고정하고 다른 항목을 바꾼다. |
| `sequence` | 667 | 385 | 257 | 요소 타입, 길이, 순서와 중복을 확인한다. 형식화 바이트에는 오프셋, 단위와 정렬을 유지한다. |
| `generic` | 226 | 68 | 87 | 원본 호출에서 타입 상한과 실제 타입을 확인하고 해당 타입의 허용 값과 거부 값을 비교한다. |
| `callback` | 1602 | 1149 | 1124 | 등록, 호출, 전달 값, 반환값과 이후 재빌드를 비교한다. 부재는 허용될 때만 확인한다. |
| `notify` | 408 | 251 | 218 | 초깃값과 소유자를 고정한다. 신호, 교체와 분리를 비교한다. 퓨처는 완료나 오류를 포함한다. |
| `resolved` | 337 | 236 | 336 | 빈 상태와 도달 가능한 복합 상태를 비교한다. 해석 결과, 대체값과 컨트롤러 갱신을 따로 기록한다. |
| `environment` | 1135 | 122 | 134 | 같은 위젯 입력을 유지하며 상속 설정 하나를 바꾼다. 로컬 재정의와 대조한다. |
| `geometry` | 1880 | 739 | 720 | 해당하는 제약의 강약, 방향 해석이나 좌표 변환을 비교한다. 레이아웃, 그리기와 적중 영역을 구분한다. |
| `paint` | 2614 | 1727 | 2206 | 명시 값과 상속 대안을 비교한다. 해당하는 색 공간, 알파, 변 순서, 반경과 클립 맥락을 유지한다. |
| `child` | 2012 | 1508 | 1325 | 조상 구조를 고정하고 동일성, 교체나 부모 관계를 비교한다. 키와 슬롯을 따로 보존한다. |
| `typed` | 4330 | 1442 | 1538 | 기타 클래스다. 정확한 타입, 생성자나 제공자와 소비 멤버를 추적한다. 이 분류로 숫자 범위, 콜백 값이나 시각 효과를 추론하지 않는다. |
| `dynamic` | 22 | 7 | 22 | 소비자의 형 변환, 검사와 조회를 추적한다. 타입이 열려 있어도 이후 단계에서 거부될 수 있다. |
| `void` | 1 | 0 | 1 | [`PopupMenuDivider.represents`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/popup_menu.dart#L162)는 필수 `void` 인자와 항상 거짓을 반환하는 본문이 있다. 인자 효과와 결과를 따로 확인한다. |

## 시그니처 안쪽

중첩 [타입 표](flutter-input-paths.md)는 `key`에 전체 `input`과 `part` 경로를 더한다. 점을 따라 왼쪽부터 읽는다. 순번은 하나부터 시작한다. `presence`는 콜백 인자의 필수 또는 선택 여부다. `kind`, `type`, `typeSource`, `alias`와 `aliasSource`는 해당 부분을 설명한다. `suffix`의 `none`과 `question`은 해석 후 타입 표기다. 제네릭에는 여전히 치환이 필요할 수 있다.

- `CupertinoApp.routes`의 [`sdk02418.5`](../evidence/flutter/3.50.4/nested/cupertino-01.tsv)는 `type1`이 문자열 키, `type2`가 빌더다. `type2.arg1`은 컨텍스트, `type2.return`은 위젯이다. 경로 등록만으로 방문을 입증할 수 없다.
- `CupertinoDatePicker.selectionOverlayBuilder`의 [`sdk02835.16`](../evidence/flutter/3.50.4/nested/cupertino-01.tsv)은 빌더 부재와 널 반환을 모두 허용한다. 호출 시 `arg2:columnCount`와 `arg3:selectedIndex`는 필수 명명 인자다. 세 판단을 따로 시험한다.
- `RawFloatingCursorPoint.startLocation`의 [`sdk36146.2`](../evidence/flutter/3.50.4/nested/services.tsv)는 널 허용 레코드다. `field1`은 `Offset`, `field2`는 `TextPosition`이다. 각 위치는 널을 허용하지 않는다.

입력 2,974개에 세부 항목 5,152개가 있고 최대 깊이는 4다. 직접 콜백 위치 1,602개에 더해 입력 44개에 중첩 콜백 타입 45개가 있다. 타입이 `Function` 또는 `Function?`뿐인 입력 5개는 구체적 시그니처가 없어 `typed`에 둔다.

## 유한 선택지

`typeSource`를 [항목 표](../evidence/flutter/3.50.4/variants.tsv)의 `owner`에 연결한다. `path`, `name`과 영부터 시작하는 [선언 순서](https://dart.dev/language/enums) `ordinal`을 확인한다. `id`와 `site`로 선언을 찾는다. 값을 고르기 전에 `public`과 `deprecated`를 확인한다. 순번은 전송 인코딩을 정의하지 않는다.

열거형 224개에는 공개 항목 910개와 비공개 `ContentSensitivity._unknown` 하나가 있다. 비공개 항목은 출처 대조용으로만 남긴다. 직접 입력 1,932개가 열거형 189종을 쓴다. 입력 128개에 중첩된 130곳은 25종을 쓴다. 타입 집합은 겹칠 수 있다. 로컬 검사를 통과하는 공개 항목을 시험하고 허용되면 생략과 명시적 널도 분리한다.
