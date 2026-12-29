[English](../en/flutter-guard-runs.md) | [简体中文](../zh-CN/flutter-guard-runs.md) | 한국어

# Flutter 비교 입력과 실행 순서

[검사 위치 조회](flutter-guards.md) · [열과 규칙](flutter-guard-fields.md) · [사례 대조](flutter-guard-runs.md) · [다시 던지기](flutter-rethrows.md) · [생성자 검사](flutter-predicates.md)

[dui `1620d9deb`](https://github.com/de-novo/dui/tree/1620d9deb64b0aa56e2f20b23b3c8529b5359647) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[`sites.tsv`](../evidence/flutter/3.50.4/guards/sites.tsv) · [`nested.tsv`](../evidence/flutter/3.50.4/guards/nested.tsv) · [`expressions.tsv`](../evidence/flutter/3.50.4/guards/expressions.tsv) · [`atoms.tsv`](../evidence/flutter/3.50.4/guards/atoms.tsv) · [`numbers.tsv`](../evidence/flutter/3.50.4/guards/numbers.tsv)

[위젯 시나리오](flutter-widget-runs.md)에서 소유자와 분기, 앞선 조건을 고정한다. 처음 닿은 연산, 수락된 값과 렌더 결과를 따로 확인한다. 아래 사례는 소스 예측이 있는 검증 제안이다. 단일 비교 성공으로 위젯을 검증할 수 없다.

## 수치 비교 하나

`numbers.tsv`는 한쪽 수치 상수가 알려진 기본 비교 `1283`곳을 선별한다. 대상 값은 `int` `529`곳과 `double` `754`곳이다. `atom`으로 `atoms.tsv`에 연결한다. `side`는 변하는 피연산자 쪽이다. `relation`은 이 값을 왼쪽에 두므로 원래 오른쪽인 `17`곳은 비교 방향을 뒤집었다. `limit`은 상수다. [네이티브 숫자 표현](https://dart.dev/resources/language/number-representation)을 적용한다.

- `samples`와 `results`를 함께 읽는다. `T`와 `F`는 지역 참거짓이다. `x`는 이웃값이 없음을 뜻한다. 정수는 직전, 같은 값, 직후를 본다. `ca53632`는 경계가 무한대라 부호 있는 `64`비트 최솟값, 영과 최댓값을 쓴다.
- [실수](https://api.dart.dev/dart-core/double-class.html)는 표현 가능한 직전 값, 경계와 직후 값을 쓴다. 이어서 음의 무한대, 양의 무한대, 음의 영과 `NaN`을 본다. 같음 비교에서 구분하지 않아도 영의 부호를 유지한다.
- 별도 Dart 산술 대조에서 참 `3332`건과 거짓 `3516`건, 총 `6848`건을 재현했다. 정수 거리나 실수 표현으로 인접 쌍 `2547`개를 확인했다. 무한대 바깥 이웃 `17`곳에는 값이 없다. 합성한 수치 입력이다. 음의 길이, 불가능한 접근자 결과나 앞에서 거부된 값은 연산에 닿지 않을 수 있다.

## 동작과 함께 대조

| 근거 | 대조와 변형 | 확인 항목 |
| --- | --- | --- |
| [`gx6102`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/sliver.dart#L1706) · [`FC593`](flutter-predicate-bounds.md#fc593) | `sdk45796.2`를 `0`에서 `1`로 바꾼다. `ca53631`은 거짓에서 참으로 바뀐다. `ca53632`는 유한 정수와 양의 무한대를 비교한다. | `cp53600`은 둘 다 필요하다. 첫째가 실패하면 둘째는 생략한다. 양수 비율이어도 맞는 그룹 부모가 필요하다. |
| [`gx3346`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L865) · `gx3347` | 그리기 길이 `20`에서 배치 길이를 `20`에서 `21`로 바꾼다. 순서를 복원하고 계산한 그리기 초과분 `1e-10`과 `1.0000000000000002e-10`을 대조한다. | `ca35395`는 더 큰 배치 길이를 찾는다. `ca35397`은 차이가 허용 오차를 초과하는지 본다. 반올림 후 실제 뺄셈을 확인한다. 둘 다 예외 한 곳이 있는 지역 도우미에 닿을 수 있다. |
| [`gx2496`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L552) · `gx2497` | 한 축의 `NaN`, 양쪽 음수 최솟값과 최솟값보다 작은 최댓값을 대조한다. 하나씩 넣고 조합한다. | 처음 실패한 분기, 진단 필드와 실제 적용 시 조건을 기록한다. 지역 도우미의 예외 위치만으로 어느 축인지 알 수 없다. |
| [`gx1990`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tabs.dart#L622) · [`sdk00059`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L76) | 탭 `40×20`과 합산 여백 `40×20`, `41×10` 및 `30×21`을 쓴다. | `ca23539`는 `Size`의 두 축을 본다. `cp23524`가 결과를 뒤집는다. 뒤 두 사례는 면적이 작아도 서로 다른 축에서 실패한다. |
| [`gx0607`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/picker.dart#L346) · `ca04321` | 고정판의 상수 출처 둘을 대조한다. 둘 다 `0.003`이다. | 이 일관성 검사는 독립 위젯 입력이 없다. 가변 경계 수에서 빼고 SDK 변경 뒤 다시 본다. |
| [`gx0396`에서 `gx0400`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/animation/animation_controller.dart#L721) | 기간을 생략하고 기본 지속시간 유무를 바꾼다. 구간 반전, 경계 초과와 횟수 `0`, `1` 및 `null`을 각각 본다. | 단언 앞 대체값, 순서와 범위를 본다. `cp01934`는 널 또는 양수를 허용한다. 뒤의 강제 기간 읽기를 따로 본다. |
| [`gx4510`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L363) | UTF-16 단위 `4`개인 합성 문자열에서 끝을 `4`와 `5`에 둔다. 선택을 뒤집고 조합 범위를 바꾼다. | 길이 초과는 단언 밖에서 예외가 날 수 있다. 통과 뒤 조합 상태가 남는지 본다. 이 비교만으로 글자소 경계를 확정할 수 없다. |
| [`gx4651`에서 `gx4655`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L1163) | 마운트한 동기 변경, 해제한 상태, 생성 직후 미마운트 상태와 비동기 결과를 반환하는 콜백을 대조한다. | 첫 단언과 결과 검사 사이에 [콜백](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L1203)이 실행된다. 이미 한 변경과 이후 재구성 요청을 나눈다. |
| [`gx5800`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scroll_controller.dart#L171) · `gx5801` | 스크롤 위치 `0`개, `1`개와 `2`개를 연결한다. 접근자와 [스크롤바 진단](flutter-rethrows.md#gx5957)을 따로 본다. | 첫 단언은 존재, 다음은 하나인지 확인한다. 뒤의 단일 항목 읽기는 단언을 생략해도 따로 실패할 수 있다. |
