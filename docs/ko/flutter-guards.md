[English](../en/flutter-guards.md) | [简体中文](../zh-CN/flutter-guards.md) | 한국어

# Flutter SDK 전체의 검사 위치

[전체 소스 분기와 값 경로](flutter-branches.md)

[검사 위치 조회](flutter-guards.md) · [열과 규칙](flutter-guard-fields.md) · [사례 대조](flutter-guard-runs.md) · [다시 던지기](flutter-rethrows.md) · [생성자 검사](flutter-predicates.md)

[dui `1620d9deb`](https://github.com/de-novo/dui/tree/1620d9deb64b0aa56e2f20b23b3c8529b5359647) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[`sites.tsv`](../evidence/flutter/3.50.4/guards/sites.tsv) · [`nested.tsv`](../evidence/flutter/3.50.4/guards/nested.tsv) · [`expressions.tsv`](../evidence/flutter/3.50.4/guards/expressions.tsv) · [`atoms.tsv`](../evidence/flutter/3.50.4/guards/atoms.tsv) · [`numbers.tsv`](../evidence/flutter/3.50.4/guards/numbers.tsv)

요청한 동작을 처음 막을 수 있는 검사부터 본다. [생성자](flutter-predicates.md)가 입력을 받아도 배치, 그리기, 상호작용과 플랫폼 응답에는 뒤따르는 검사가 있을 수 있다. 고정한 프레임워크와 `dart:ui`의 명시적 구문을 조사했다. 소스 경로는 후보다. 이번 분석에서는 앱, 위젯 테스트 모음, 빌드 및 대상 런타임을 실행하지 않았다.

## 실패 경로 찾기

1. [선언](flutter-records.md)을 `sites.tsv`의 `owner`나 정확한 단위와 위치로 찾는다. [입력](flutter-input-paths.md)은 전체 키로 `expressions.tsv`와 `sites.tsv`를 찾는다. 진단 문구에 등장한 값은 결정과 무관할 수 있다.
2. 모드, 앞선 이탈과 둘러싼 분기를 확인한다. 단언 내부 결정은 `inner`로 `nested.tsv`에서 찾는다. `condition` 또는 `expression`으로 `expressions.tsv`의 결합 방식을 확인한다. `atoms.tsv`에서 피연산자 순서를 유지한다.
3. 스칼라 비교 하나는 `numbers.tsv`로 본다. 전체 경로를 판정하기 전에 나머지 피연산자, 널 허용, 입력 기본값과 부모 제약을 복원한다. [공식 호스트](flutter-host.md)와 대조하고 [변환](flutter-conversion.md)과 [그리기](flutter-model.md)를 따로 검토한다.

## 전체 위치 대조

| 소유 선언 그룹 | `assert` | `throw` | `rethrow` | 합계 |
| --- | --- | --- | --- | --- |
| 공개 생성자 표 | 998 | 59 | 0 | 1057 |
| 이미 연결한 다른 생성 대상 | 24 | 1 | 0 | 25 |
| 남은 스냅샷 선언 | 2421 | 325 | 3 | 2749 |
| 나머지 소스 선언 | 2368 | 233 | 6 | 2607 |
| Σ | 5811 | 618 | 9 | 6438 |

[기존 표](../evidence/flutter/3.50.4/constructor-sites.tsv)의 `1082`개 위치를 같은 키로 연결하고 `5356`개 위치를 더했다. 전체 행이 소스 단위 `486`개의 소유 선언 `3557`개로 연결된다. 합계 직전 행에는 다른 생성자 내부 `156`곳이 포함된다. 스냅샷 포함 여부는 리더의 범위다. [모바일 파일 선택](flutter-mobile-scope.md)에는 단언 `5799`곳, 예외 발생 `611`곳과 다시 던지기 `9`곳이 남는다. 나머지 `19`곳도 대조용으로 유지한다.

단언 `5811`개 중 초기화 목록은 `1022`개, 문장은 `4789`개다. 이 중 `120`개는 다른 단언 안에 있다. 예외 발생 `618`개 중 단언 안은 `257`개, 밖은 `361`개다. 다시 던지기 `9`개 중 안은 `1`개, 밖은 `8`개다. 지역 함수 바깥까지 상위를 따라갔다. 가장 가까운 함수에서 멈추면 [상자 제약](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L552)과 [슬리버 배치](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L865)의 외부 단언을 놓친다.

## 독립 대조

- [고정한 분석 입력](flutter-decisions.md)으로 `714`개 단위를 다시 조사했다. 이전 `6429`곳의 소유자, 종류, 위치와 정적 피연산자 타입 및 모든 단언의 조건 표시가 일치했다. 분석 진단은 오류 `0`개, 경고 `247`개, 정보 `877`개다. 반복 조사는 같은 공식 분석기를 썼다. 독립 실행 관측은 없다.
- 공식 인수 위치 `2162`개에 걸친 입력과 단언 쌍 `2648`개가 원래 `directChecks`와 일치했다. 주변 식을 포함한 참조 위치는 `2262`개, 던지는 값 안의 참조를 더하면 `2272`개다. 실패 설명에 쓰여도 실패 원인과 다를 수 있다.
- 일반 대상이 없는 식별자 `20`곳을 다시 봤다. [문자 경계](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/paragraph.dart#L1721)를 포함한 `18`곳은 수신 타입의 이름 있는 [레코드 필드](https://dart.dev/language/records)다. 두 곳은 [그리기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L252)와 [재구성](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L5527)의 널 가능 함수 호출이다. SDK ID를 만들지 않고 실제 위치를 남겼다.

암묵적 예외, 반환값으로만 나타나는 실패, 네이티브 내부와 간접 효과는 별도 근거가 필요하다. 특히 [단언 설정](https://dart.dev/language/error-handling#assert)에 따라 내부 코드 평가 여부가 달라진다. 단언 밖이라는 사실만으로 릴리스 도달을 증명할 수 없다. 단언에서만 호출하는 도우미일 수 있다.
