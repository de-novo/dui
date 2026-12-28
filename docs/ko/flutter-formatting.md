[English](../en/flutter-formatting.md) | [简体中文](../zh-CN/flutter-formatting.md) | 한국어

# Flutter 편집 단위·필터·길이 제한

[편집 경로](flutter-editing.md) · [입력기](flutter-ime.md) · [시나리오](flutter-edit-scenarios.md)

## 측정한 단위

[Flutter 3.50.4 잠금 파일](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/pubspec.lock#L125)의 Dart 3.14.4와 [`characters` 1.4.1](https://pub.dev/packages/characters/versions/1.4.1)을 썼다. 정확한 스칼라 열을 [Dart 문자열 길이](https://api.dart.dev/dart-core/String/length.html), 룬 개수, 문자 순회로 측정했다. 오프셋 0부터 확장 자소 묶음별 UTF-16 길이를 누적했다. 바이트 순서 표시가 없는 별도 UTF-16 인코딩으로 단위를 대조했다. `<CR>`과 `<LF>`는 각각 제어 문자 하나다. 정규화, 앱 실행, 글꼴 측정, 입력기는 개입하지 않았다.

| 텍스트 | 스칼라(십육진수) | UTF-16 | 룬 | 자소 묶음 | 경계 |
| --- | --- | --- | --- | --- | --- |
| `가` | `AC00` | 1 | 1 | 1 | `0 1` |
| `가` | `1100 1161` | 2 | 2 | 1 | `0 2` |
| `각` | `1100 1161 11A8` | 3 | 3 | 1 | `0 3` |
| `é` | `0065 0301` | 2 | 2 | 1 | `0 2` |
| `é` | `00E9` | 1 | 1 | 1 | `0 1` |
| `😀` | `1F600` | 2 | 1 | 1 | `0 2` |
| `🇰🇷` | `1F1F0 1F1F7` | 4 | 2 | 1 | `0 4` |
| `👩🏽‍💻` | `1F469 1F3FD 200D 1F4BB` | 7 | 4 | 1 | `0 7` |
| `👨‍👩‍👦` | `1F468 200D 1F469 200D 1F466` | 8 | 5 | 1 | `0 8` |
| `<CR><LF>` | `000D 000A` | 2 | 2 | 1 | `0 2` |
| `<CR>` | `000D` | 1 | 1 | 1 | `0 1` |
| `<LF>` | `000A` | 1 | 1 | 1 | `0 1` |
| `1️⃣` | `0031 FE0F 20E3` | 3 | 3 | 1 | `0 3` |
| `a👩🏽‍💻나` | `0061 1F469 1F3FD 200D 1F4BB B098` | 9 | 6 | 3 | `0 1 8 9` |
| `ㄱ` | `3131` | 1 | 1 | 1 | `0 1` |
| `가나` | `AC00 B098` | 2 | 2 | 2 | `0 1 2` |
| `가나다` | `AC00 B098 B2E4` | 3 | 3 | 3 | `0 1 2 3` |
| `나🧑‍🎨` | `B098 1F9D1 200D 1F3A8` | 6 | 4 | 2 | `0 1 6` |
| `가<LF>나` | `AC00 000A B098` | 3 | 3 | 3 | `0 1 2 3` |
| `A3９٤9` | `0041 0033 FF19 0664 0039` | 5 | 5 | 5 | `0 1 2 3 4 5` |
| `🧑‍🎨가` | `1F9D1 200D 1F3A8 AC00` | 6 | 4 | 2 | `0 5 6` |

## 필터와 치환

1. [위젯 편집 경로](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L4758)는 텍스트 변경 또는 조합 범위가 펼쳐진 상태에서 접힌 상태로 바뀔 때 포매터에 들어간다. 조합만 바뀌고 여전히 펼쳐져 있으면 진입하지 않는다. [포매터 지침](https://api.flutter.dev/flutter/services/TextInputFormatter-class.html)은 조합 중 변경을 미루라고 권한다. 조합을 포함해 각 단계의 실제 출력을 기록한다.
2. 한 줄이면 [먼저 LF를 제거한다](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L990). 다음은 사용자 포매터 순서이고 길이 제한이 설정되면 래퍼의 제한기가 뒤따른다([Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1554), [Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L1481)). 각 호출은 현재 컨트롤러 값을 이전 값으로, 직전 포매터 출력을 새 값으로 받는다. 예외는 보고된다. 콜백 대조 전에 포매터 연결이 실패했을 때 남은 값을 확인한다.
3. [필터](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L360)는 새 텍스트를 일치 구간과 사이 구간으로 나눈다. 허용 모드는 사이 구간을, 거부 모드는 일치 구간을 치환한다. 비어 있는 금지 구간에는 치환을 넣지 않는다. 선택 기준점, 끝점, 조합 양 끝을 독립 조정한다. [마무리](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L193)는 유효한 선택의 선호 방향과 방향성을 보존하고 접힌 조합을 지운다. [`TextEditingValue.replaced`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L1116)는 특히 UTF-16 길이가 같은 치환을 따로 대조한다.

**재현할 불일치.** [필터 주석](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L226)은 일치 실패 시 현재 값으로 복귀한다고 설명한다. [구현](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L361)은 이전 값을 읽지 않는다. [기존 비교](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/text_formatter_test.dart#L544)에서는 후보 안에 이전 숫자가 남아 있다. `digitsOnly`로 이전 `42`와 후보 `ab`를 비교한다. 소스상 빈 텍스트가 예상되며 호스트 결과는 미확인이다. `A3９٤9`와 `39`도 비교한다. [내장 패턴](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L430)은 ASCII 숫자를 받는다.

## 후보가 제한을 넘을 때

[Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L346)은 null, 제한 없이 세는 −1, 양수 최댓값을 받는다. [Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L329)는 null이나 양수로 단언한다. [제한기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L566)는 제한 안의 후보나 제한이 없는 후보를 그대로 돌려준다. 그 뒤에만 다음 초과 경우를 구분한다.

| `MaxLengthEnforcement` | 조건과 예상 분기 |
| --- | --- |
| `none` | 수락한다. Material에서는 [시맨틱스 최댓값](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1787)이 없어도 [카운터와 자체 오류](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1184)를 남긴다. |
| `enforced` | 정확히 찼고 선택이 접힌 경우 이전 값을 유지한다. 그 외에는 후보를 자소 묶음 단위로 자른다. 이전부터 초과한 경우도 확인한다. |
| `truncateAfterCompositionEnds` | 먼저 정확히 찼고 조합 범위가 유효하지 않은 이전 값을 유지한다. 다음으로 새 조합 범위가 유효하면 허용한다. 그 외에는 자른다. 이 검사에서 유효한 접힌 범위와 빈 특수값은 다르다. |

[Android 기본은 즉시 제한이고 iOS는 지연 절단이다](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L519). [Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/text_field.dart#L1156)은 테마 플랫폼을 넘기고 [Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/text_field.dart#L1101)는 기본 대상 플랫폼을 쓴다. 호스트에서 각각 바꾼다. 컨트롤러에 직접 쓰면 이 편집 경로를 거치지 않는다.

[절단](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_formatter.dart#L543)은 허용한 앞 자소 묶음까지 취한다. 선택은 정렬된 시작·끝을 UTF-16 경계까지 제한해 다시 만든다. 제한 2, 입력 `a👩🏽‍💻나`, 역방향 선택 (9, 1)이면 끝 8, 기준점 1, 끝점 8을 예상한다. 절단 전 시작한 펼친 조합은 거기까지 줄이고 절단점에서 시작한 조합은 지운다. [공식 자소 사례](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/text_formatter_test.dart#L418)와 독립 호스트 읽기를 대조한다. 소스 기반 예상이다.
