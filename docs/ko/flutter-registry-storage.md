[English](../en/flutter-registry-storage.md) | [简体中文](../zh-CN/flutter-registry-storage.md) | 한국어

# Flutter 생성자 필드와 지연되는 의존 관계

[등록 입력](flutter-registry.md) · [표 사용법](flutter-registry-fields.md) · [읽기와 쓰기](flutter-registry-access.md) · [타입 변경](flutter-registry-values.md) · [모델 쓰기](flutter-registry-writes.md) · [대조 절차](flutter-registry-cases.md)

[dui `7571ef08d`](https://github.com/de-novo/dui/tree/7571ef08d0a305d44562ff317fcf12df502fea2f) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[`constructors-01`](../evidence/flutter/3.50.4/registry/constructors-01.tsv) · [`constructors-02`](../evidence/flutter/3.50.4/registry/constructors-02.tsv) · [`storage-01`](../evidence/flutter/3.50.4/registry/storage-01.tsv) · [`storage-02`](../evidence/flutter/3.50.4/registry/storage-02.tsv)

생성자는 인자를 그대로 넘기거나 다른 객체를 만들거나 나중에 콜백이 실행될 때 읽을 값을 캡처할 수 있다. [`TextFormField.cursorWidth`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_form_field.dart#L216)의 `sdk26851.44`에서 세 관계를 모두 본다. `double` 값은 `TextField.cursorWidth`에 전달될 수 있다. 자식을 만드는 데도 쓰이고 `FormField.builder`가 캡처한다. 자식과 빌더 자체의 타입은 `double`이 아니다.

## 경로 복원

[`steps-01`](../evidence/flutter/3.50.4/registry/steps-01.tsv) · [`steps-02`](../evidence/flutter/3.50.4/registry/steps-02.tsv) · [`steps-03`](../evidence/flutter/3.50.4/registry/steps-03.tsv) · [`expressions`](../evidence/flutter/3.50.4/registry/expressions.tsv)

1. [생성자 인자](flutter-input-paths.md)에서 시작한다. `sdk`와 인자 순번을 함께 쓴다. 내부 생성자나 필드는 [파일과 위치](flutter-record-fields.md)를 키로 쓸 수 있다. 모바일 선택 여부를 유지한다. `18,428`단계 중 `32`단계는 제외 단위에 있다.
2. 파일에 걸쳐 `rx`를 따른다. 바인딩은 필드 초기화 인자, 상위 인자, 리다이렉트다. 초기화 식이나 다른 생성자 인자에 연결될 수도 있다. 식 안에서는 요소 식별자로 모든 참조를 센다. 대상이 같아도 위치를 분리한다.
3. 바깥 식과 타입 대입 후의 기대 타입을 비교한다. 색인한 참조 `3,869`건 모두 분석기의 엄격한 할당 가능성 조회를 통과했다. 내부 참조 타입, 연산, 분기와 클로저는 따로 확인한다.
4. 아래 등급에서 가장 약한 단계를 우선 최소화한다. 다음은 길이, 마지막은 순서대로 나열한 `rx`로 정한다. 바인딩과 단순 참조 비용은 같다. 등급과 별개로 수신 위치가 클로저 안인지 확인한다.

| 등급 | 단계 | 기존 도달 쌍 | 추가 | 의미 |
| --- | --- | --- | --- | --- |
| `bind` · `plain` | 14,712 + 1,521 | 12,086 | 0 | 바인딩 또는 단순 식별자다. 같은 값이 전달돼도 시점을 확인한다. |
| `checked` | 7 | 12 | 0 | 캐스트나 null 검사가 실패할 수 있다. |
| `selected` | 332 | 383 | 0 | 선택 피연산자, 대체값, 분기를 확인한다. |
| `computed` | 106 | 120 | 0 | 앞선 [전달 그래프](flutter-handoffs.md)가 계산을 찾았다. |
| `nested` | 1,528 | 1,160 | 312 | 식에서 검사, 읽기, 생성, 호출 등 다른 연산 안에 입력이 있다. |
| `callback` | 222 | 6 | 216 | 해당 단계의 참조가 모두 전달 식 안의 함수 표현식에 있다. |

## 두 집계가 다른 이유

기존 의존 관계 조사는 직접 넘긴 함수 리터럴과 소스 길이 `2,000`단위 이상인 인자 앞에서 멈췄다. 서로 다른 인자와 필드 `13,767`쌍에 도달했다. 더 좁은 [전달](flutter-handoff-fields.md) 규칙은 생성자 안에서 이 중 `12,601`쌍을 다시 연결한다. 나머지 `1,166`쌍은 감싸는 식에서 참조를 확인했다. 조건의 참조는 결과값을 공급하지 않아도 선택을 바꿀 수 있다.

이번 조사는 그 인자들도 유지한다. 생성자 `14`개의 입력 `369`개에서 필드 `11`개까지 `528`쌍이 추가됐다. `FormField.builder`가 캡처하는 `182`쌍과 [`_SemanticsBase.properties`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4178)로 이어지는 `154`쌍이 포함된다. 전체에서 처음 등장한 필드는 `sdk46119.2`가 도달한 `SystemContextMenu.onSystemHide` 하나다. 새 등록 필드나 일치하는 게터 읽기는 생기지 않았다. 원래 ID와 두 경로 열을 모두 유지한다.

`14,295`쌍 중 기존 경로 `1`개가 새 순위로 달라진다. [`StrutStyle.fromTextStyle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/strut_style.dart#L350)의 `sdk29354.12`는 `rx08618`과 `rx08619`를 모두 확인한다. 패키지 값은 문자열 보간과 이후 초기화 양쪽에서 선택된 글꼴에 영향을 줄 수 있다. 실제 선택된 문자열과 패키지를 보존한다.

## 추적 한계

`expressions`에서 참조 `687`건은 함수 안에 있다. `closures`는 안에서 밖으로 읽는다. `marker`는 연산 하나를 요약하고 `operations`와 `contexts`는 순서를 보존한다. 각 문맥에서 연산, 해석된 이름, 세부값, 타입을 읽는다. `resolved`는 색인된 대상만 나열한다. `read`의 참조 위치를 다시 확인한다. 행과 열만 있으면 시작 파일 기준이다.

매개변수 `59`개에서 온 참조 `65`건은 [`outside`](../evidence/flutter/3.50.4/registry/outside.tsv) 에서 멈춘다. 이 중 `11`건은 [wrap](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/wrap.dart#L23)을 포함한 두 라이브러리의 [`_AxisSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L20) 표현 생성자를 가리킨다. 나머지 `54`건은 Dart 또는 고정 의존성 안에 있다. 대상 위치는 [외부 단위](flutter-access-bases.md)와 [`more-sources`](../evidence/flutter/3.50.4/registry/more-sources.tsv) 를 본다. 모두 같은 할당 검사를 통과했다. 해당 대상 내부의 저장은 추정하지 않았다.
