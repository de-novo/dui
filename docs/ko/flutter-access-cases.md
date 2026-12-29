[English](../en/flutter-access-cases.md) | [简体中文](../zh-CN/flutter-access-cases.md) | 한국어

# Flutter 접근 경로 대조 사례

[조회](flutter-access-paths.md) · [연결 규칙](flutter-access-rules.md) · [상속한 정의](flutter-access-bases.md) · [시나리오](flutter-scenario-index.md)

[dui `6b830816f`](https://github.com/de-novo/dui/tree/6b830816f712b2d1431c2505f60347ad2fcce82a) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

기존 [상태](flutter-lifecycle-scenarios.md), [편집](flutter-edit-scenarios.md)과 [입력](flutter-interaction-scenarios.md) 시나리오에 다음 대조를 적용한다. 고정 판본에서의 정적 예상이며 실행 결과는 수집하지 않았다. 속성 하나를 바꿀 때 소유자, 가져오기, 프레임과 다른 입력은 고정한다.

| 시작점 | 단일 입력 변경 | 결과 판별 |
| --- | --- | --- |
| `sdk39513` · `x0302` · `sdk39520` | [`TextEditingController.value`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L300)에 동등한 편집 값을 대입한 뒤 유효한 선택 범위만 다르게 대입한다. 단언을 켜고 조합 범위를 텍스트 밖까지 늘려 반복한다. | Flutter 세터가 조합 범위를 검사해 `x0303`에 전달한다. [`d12:555C7`](../evidence/flutter/3.50.4/external-targets.tsv)과 `x0302`를 비교한다. 동등하면 알림이 중단된다. 편집 값 전체의 읽기와 리스너 호출 수를 따로 기록한다. |
| `sdk31807` · `x0311` · `x0312` · `x0315` | [등록 대상을 설정](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/selection.dart#L267)하고 같은 대상을 다시 설정한 뒤 대상을 바꾸고 제거한다. [선택할 콘텐츠](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/selection.dart#L295) 유무에 따라 반복한다. | 리스너 연결과 실제 등록 상태를 비교한다. 같은 등록 대상을 다시 지정하면 조기 반환한다. 이전과 새 소유자를 독립 확인하고 선택한 `SelectionGeometry`를 보존한다. |
| `x0295` | 최대 길이 `1`을 강제하고 분해된 악센트 문자 하나와 그 뒤에 다른 글자를 붙인 경우를 비교한다. 조합 상태와 강제 정책을 바꾼다. [잘리는 위치](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L545)를 확인한다. | [문자소 확장](../evidence/flutter/3.50.4/access/dependencies.tsv)을 선택 및 조합 오프셋과 대조한다. 사용자가 인식하는 글자와 UTF-16 코드 단위를 따로 센다. 허용한 텍스트, 범위와 지연한 자르기를 기록한다. |
| `x0421` · `x0376` | 단위 행렬에서 부모 내부의 평행 이동으로 바꾼다. 같은 자식과 포인터 좌표에서 [`transformHitTests`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L1606)를 켜고 끈다. | 배치 경계, 그려진 위치와 [적중 대응](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L2719)을 비교한다. 원래 위치와 이동 위치를 확인한다. 역변환할 수 없는 경우는 별도 경계로 둔다. |
| `x0157` | 바이트 `01 02 03 04`에서 각 명시한 순서, 순서 생략과 마지막 바이트 누락에 따라 [부호 없는 값](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/foundation/serialization.dart#L199)을 읽는다. | 빅 엔디언은 `0x01020304`, 리틀 엔디언은 `0x04030201`이다. 래퍼는 생략 시 `Endian.host`를 사용한다. 메시지에 값을 쓰기 전에 바이트 오프셋과 실패를 확인한다. 바이트 해석만으로 표시를 판정할 수 없다. |
| `sdk31306` · `sdk31311` · `sdk30880` | 그리기 전후 [구체적 레이어 읽기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L1238)를 비교하고 적합한 수신자에서 [보호된 쓰기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L3171)를 확인한다. | `BackdropFilterLayer?`와 `ContainerLayer?`의 접근 방향이 다르다. 널, 재사용과 교체를 구분한다. 상속한 쓰기로 공개 설정 입력이 생기지 않는다. |
