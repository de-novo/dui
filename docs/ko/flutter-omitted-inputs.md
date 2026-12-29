[English](../en/flutter-omitted-inputs.md) | [简体中文](../zh-CN/flutter-omitted-inputs.md) | 한국어

# Flutter · 인수를 생략하면 어떻게 되는가?

[기본값](flutter-input-defaults.md) · [위치](../evidence/flutter/3.50.4/omission/positions.tsv) · [생성자](../evidence/flutter/3.50.4/omission/indirect.tsv) · [선언](../evidence/flutter/3.50.4/omission/contracts.tsv) · [수신자 선택](../evidence/flutter/3.50.4/omission/receivers.tsv)

**호출부부터 찾는다.** 범위 슬라이더는 도형 쪽에서 생략을 허용하는 겹침 여부도 직접 전달한다. 필드 탐색이 끝난 뒤 테마에서 밝기를 계산할 수 있다. 선언, 수신자, 전달 인수와 그리기 결과를 각각 확인한다.

[dui `8ed81ec41`](https://github.com/de-novo/dui/tree/8ed81ec4100c7222927f09f31bbf22b5e09f2e24) · Flutter `3.50.4` · Dart `3.14.4` · analyzer `14.8.0` · [#2033](https://github.com/de-novo/dui/issues/2033)

## 인수 위치 대조

각 [입력 키](flutter-input-paths.md)의 점 앞에서 호출 대상 ID를 얻는다. 위치 24,194개 중 23,634개는 해당 선언에 내보내기와 모바일 표시가 모두 있다. 가져오기로만 도달하는 458개와 범위 밖 102개는 구분한다. 내보낸 집합에서 필수이면서 null을 허용하는 인수는 1,119개다. null 명시와 생략은 규칙이 다르다.

| 연결 | 수 | 해석 |
| --- | --- | --- |
| `member` | 11,029 | 생성자가 `fields`에서 [내보낸 멤버](flutter-public-inputs.md)에 하나 이상 도달한다. 모든 대상을 보존한다. |
| `otherTarget` | 1,436 | 그 밖의 대상 809개다. 이 필드 탐색에서 공개 집합에 닿지 않아도 위치 50개는 등록된 읽기 대상이나 쓰기 대상에 닿는다. |
| `body` | 295 | 필드 기록이 없다. 다른 사용 238개, 이름 단서 27개, 검사 28개, 참조 없음 2개다. |
| `method` · `function` · `setter` | 9,856 · 462 · 556 | 호출과 생성을 구분한다. 마지막 그룹에는 라이브러리 설정자 2개가 포함된다. |

[간접 위치 1,731개](../evidence/flutter/3.50.4/omission/indirect.tsv)에서 `input`을 찾는다. 인수 표의 `fields`와 `reach`를 따른다. `spelling`은 이름으로 찾은 등록 단서 624개를 보존한다. `grade`, `goal`과 `usePath`는 [전달 탐색](flutter-handoffs.md)에 연결한다. 속성을 배정하기 전에 선택된 필드를 확인한다.

**FO14 · 테마.** [`sdk27075.15`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L423-L448)에서 밝기 명시, 어두운 색 구성표와 함께 생략, 둘 다 생략을 비교한다. 명시한 인수, 색 구성표, 마지막으로 `Brightness.light` 순으로 정한다. 지정한 두 값이 충돌하면 디버그 단언에 걸린다. 이 대조에서는 시드와 기본 색상표를 제외한다. 표면과 그 위의 글자색을 따로 확인한다.

## 인터페이스에 기본 표현식이 없는 경우

`no-body` 위치 127개를 [선언 표](../evidence/flutter/3.50.4/omission/contracts.tsv)에 모두 남겼다. 내보낸 모바일 입력 104개, 가져오기로만 도달한 창 관련 선언 위치 16개, 모바일 범위 밖 7개다. 데스크톱이나 Web 동작을 추정하지 않는다. [구현 후보](flutter-implementation-fields.md)와 [수신자](../evidence/flutter/3.50.4/omission/receivers.tsv)를 `input`과 `route`로 연결한다. 이름 있는 인수는 이름으로, 위치 인수는 순번으로 맞춘다. 이름 있는 인수의 순서가 바뀐 경로와 인수 쌍은 63개다.

범위 안의 120개가 경로 355개에서 1,147쌍을 만든다. 25쌍은 명시된 `false`를 선택하고 1,121쌍은 암시적 `null`에 닿는다. 남은 `sdk28186.3` → `ir028862`는 여전히 추상 `InputBorder.paint`에 연결돼 미해결이다. `first`로 실제 사용 지점을 찾는다. null을 대체, 복사, 무시하거나 단언으로 검사할 수 있다. [앞선 탐색](flutter-implementation-unread.md)에서 `noRead`인 인수 11개는 화면 효과를 판단하기 전에 별도 사용 근거가 필요하다.

| ID | 그룹 | 입력 | 쌍 | 대조 |
| --- | --- | --- | --- | --- |
| FO01 | 그리기 | 7 | 8 | 아래 배율, 경로, 자리표시자 기준선과 이미지 크기를 비교한다. |
| FO02 | `SceneBuilder` | 12 | 12 | 새 레이어와 재사용을 대조한다. 배경 그룹을 바꿀 때는 필터를 고정한다. |
| FO03 | `SemanticsUpdateBuilder` | 2 | 2 | [레이블이나 힌트가 없으면](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L2225-L2228) 네이티브 호출에 빈 문자열이 전달된다. 실제 동작과 안내를 확인한다. |
| FO04 | 진단 | 3 | 33 | 표시된 오버레이에서 쓰이지 않는 검사기 서식은 앱 콘텐츠에서 제외한다. |
| FO05 | `PointerEvent` · `handleTapCancel` | 24 | 693 | 로컬 위치나 취소만 바꾼다. 이벤트 클래스마다 보존한 필드와 최종 수신자를 비교한다. |
| FO06 | `CupertinoLocalizations` | 1 | 1 | [기본 날짜 문구](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/localizations.dart#L433-L440)에서 `7`일만 제공한 경우와 월요일을 함께 준 경우를 비교한다. 언어와 선택일은 유지한다. |
| FO07 | 슬라이더 | 22 | 63 | 트랙, 눈금, 손잡이와 값 표시를 따로 대조한다. |
| FO08 | `InputBorder` · `InteractiveInkFeatureFactory` | 8 | 46 | 입력란을 고정한다. 레이블 틈 위치나 잉크 클립 중 하나만 바꾼다. |
| FO09 | 그리기 | 10 | 103 | 두 방향의 방향성 테두리와 그라데이션을 비교한다. 이미지 다시 그리기와 삽입 구간 크기를 따로 확인한다. |
| FO10 | 배치 | 7 | 19 | [Flow](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flow.dart#L350-L370)는 생략 시 항등변환을 쓴다. 노출 영역, 축과 스크롤 범위 일부만 제공한 경우도 구분한다. |
| FO11 | `MethodCodec` | 2 | 4 | 실패가 화면에 전달될 때만 메시지와 상세 정보를 독립적으로 바꾼다. |
| FO12 | 위젯 | 6 | 104 | 상속한 한 측면을 바꾼다. 동작 컨텍스트, 경로 결과와 핸들 탭은 따로 시험한다. |
| FO13 | 창 관리 | 16 | 59 | 가져오기 근거만 남긴다. 화면 대조 전 모바일에서 노출되는 경로를 확인한다. |

## FO07 · 레이블과 손잡이 겹침

1. [`sdk24653.6`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/range_slider_parts.dart#L206-L221)에서 `isOnTop`을 찾는다. 조사한 본문 없는 인수 중 두 생략 결과가 모두 나온 유일한 경우다. [패들](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider_value_indicator_shape.dart#L605-L639)은 `false`를 지정한다. [직사각형](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider_value_indicator_shape.dart#L335-L368), [둥근 모양과 물방울](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/range_slider_parts.dart#L1275-L1383)은 null을 허용하지만 선을 선택할 때 값이 있다고 강제한다. 도형을 직접 시험할 때 글자 배율과 넘침 크기를 포함해 나머지 입력을 모두 제공하고 이 인수만 생략한다. 해당 식까지 가면 null 강제 사용으로 오류가 예상된다. `sizeWithOverflow`는 패들에서 순번 `9`가 `14`로 바뀐다.

2. 실제 슬라이더는 두 레이블을 모두 보이게 하고 활성화한다. [아래쪽 레이어](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/range_slider.dart#L1704-L1763)에는 `false`가 전달된다. [위쪽 레이블](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/range_slider.dart#L1765-L1851)은 LTR에서 두 레이블 반너비의 합에 시작 오프셋을 더하고 끝 오프셋을 뺀 값과 중심 간격을 비교한다. RTL에서는 오프셋 차이를 뒤집는다. 위쪽 손잡이는 선호 손잡이 너비와 비교한다. 둘 다 경계 미만일 때만 참이다. 마지막으로 선택한 손잡이를 바꿔 반복한다.

3. 반너비 `18`과 `22`, 양쪽 오프셋 영, 손잡이 너비 `20`에서 간격 `19, 20, 39, 40`을 시험한다. 레이블과 손잡이 순으로 예상 표시는 `11, 10, 10, 00`이다. 구별되는 겹침 선 색을 사용한다. 글자 배율 변경 뒤 너비를 다시 측정해 반복한다. 슬롯만 맞아도 어느 분기가 그렸는지는 알 수 없다.

## FO01 · 크기 한쪽을 생략한 경우

- [`Canvas.scale`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L7795)은 `sy`가 없으면 `sx`를 쓴다. `sx=2`에서 `sy` 생략과 `sy=1`을 비교한다. [자리표시자](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/text.dart#L3764-L3783)의 기준선 오프셋 생략과 영을 비교한다. 기본값은 배율 적용 전 높이다. 기준선 정렬에 필요한 기준선 정보를 디버그에서 확인한다.

- 원본 `3 × 2`에서 [이미지 설명자](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L9113-L9132)는 양수가 아닌 목표 치수를 생략으로 처리한다. 모두 생략하면 `3 × 2`다. 높이 `3`만 주면 [반올림](https://api.dart.dev/dart-core/num/round.html)해 너비 `5`가 된다. 너비 `4`만 주면 [절삭](https://api.dart.dev/dart-core/num/operator_truncate_divide.html)해 높이 `2`가 된다. 따라서 너비 `1`만 주면 높이 `0`을 다음 단계로 보낼 수 있다. 네이티브 디코딩 결과는 미확인이다.

모든 예측은 `unverified`다. 수신 선택, 입력, 적용값, 모델 변환, 배치, 각 뷰어와 독립 비교를 구분한다. 앱이나 테스트를 실행하지 않았다.
