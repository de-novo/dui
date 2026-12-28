[English](../en/flutter-keyboard.md) | [简体中文](../zh-CN/flutter-keyboard.md) | 한국어

# Flutter 키보드 설정과 반환 액션

[편집](flutter-editing.md) · [자동 완성](flutter-autofill.md) · [입력기](flutter-ime.md) · [시나리오](flutter-edit-scenarios.md)

## 위젯에서 메시지까지

Flutter 3.50.4. [서비스 생성자](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L534), [위젯 설정](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L5406), [직렬화](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L818)를 비교한다. 표는 위젯 재정의 전 서비스 생략값이다. `∅`는 기본식 없음이다. 스마트 치환은 가림 입력이면 기본 비활성, 그 외에는 활성이다. 마지막 열의 `=`는 [그룹 연결](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/autofill.dart#L848)에서 클라이언트 값을 최상위로 전달함을 뜻한다. `D`는 그 위치에서 서비스 기본값을 쓴다.

| 매개변수 | 서비스 기본값 | 메시지 키 | 그룹 |
| --- | --- | --- | --- |
| `viewId` | `∅` | `viewId` | `=` |
| `inputType` | `TextInputType.text` | `inputType` | `=` |
| `readOnly` | `false` | `readOnly` | `D` |
| `obscureText` | `false` | `obscureText` | `=` |
| `autocorrect` | `true` | `autocorrect` | `=` |
| `smartDashesType` | `∅` | `smartDashesType` | `=` |
| `smartQuotesType` | `∅` | `smartQuotesType` | `=` |
| `enableSuggestions` | `true` | `enableSuggestions` | `=` |
| `enableInteractiveSelection` | `true` | `enableInteractiveSelection` | `D` |
| `actionLabel` | `∅` | `actionLabel` | `=` |
| `inputAction` | `TextInputAction.done` | `inputAction` | `=` |
| `keyboardAppearance` | `Brightness.light` | `keyboardAppearance` | `=` |
| `textCapitalization` | `TextCapitalization.none` | `textCapitalization` | `=` |
| `autofillConfiguration` | `AutofillConfiguration.disabled` | `autofill` | `=` |
| `enableIMEPersonalizedLearning` | `true` | `enableIMEPersonalizedLearning` | `D` |
| `allowedMimeTypes` | `[]` | `contentCommitMimeTypes` | `D` |
| `enableDeltaModel` | `false` | `enableDeltaModel` | `D` |
| `hintLocales` | `[]` | `hintLocales` | `D` |
| `enableInlinePrediction` | `∅` | `enableInlinePrediction` | `D` |

그룹은 최상위 19개 중 12개를 전달한다. 나머지 7개는 기본값과 다른 입력을 주고 클라이언트별 설정을 직렬화한 중첩 `fields`와 대조한다. 비활성이면 최상위 `autofill`은 빠진다. 스마트 대시와 따옴표는 인덱스 문자열, 로케일 힌트는 언어 태그다. null 가능 값의 [복사](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L747)에 null을 주면 대개 원래 값을 유지한다. 동등성은 MIME 문자열을 리스트 내용으로, `hintLocales`는 리스트의 동등 연산자로 비교한다.

## 키보드 타입

[선언 순서](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L229)에서 [메시지 이름](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L246), [Android 디코딩](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/engine/systemchannels/TextInputChannel.java#L750), [Android 입력 타입](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/plugin/editing/TextInputPlugin.java#L254), [iOS 타입 선택](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterTextInputPlugin.mm#L106)으로 연결한다. Android는 클래스 또는 변형을 줄여 썼다. iOS는 `UIKeyboardType` 뒤의 이름이다. 요청값이며 실제 키, 키보드, 수락 내용은 미확인이다.

| 인덱스 | `TextInputType` | 메시지 | Android | iOS |
| --- | --- | --- | --- | --- |
| 0 | `text` | `text` | `TEXT` | `Default` |
| 1 | `multiline` | `multiline` | `MULTI_LINE` | `Default` |
| 2 | `number` | `number` | `NUMBER` | `NumberPad` |
| 3 | `phone` | `phone` | `PHONE` | `PhonePad` |
| 4 | `datetime` | `datetime` | `DATETIME` | `NumbersAndPunctuation` |
| 5 | `emailAddress` | `emailAddress` | `EMAIL_ADDRESS` | `EmailAddress` |
| 6 | `url` | `url` | `URI` | `URL` |
| 7 | `visiblePassword` | `visiblePassword` | `VISIBLE_PASSWORD` | `ASCIICapable` |
| 8 | `name` | `name` | `PERSON_NAME` | `NamePhonePad` |
| 9 | `streetAddress` | `address` | `POSTAL_ADDRESS` | `Default` |
| 10 | `none` | `none` | `NULL` | `off` |
| 11 | `webSearch` | `webSearch` | `URI` | `WebSearch` |
| 12 | `twitter` | `twitter` | `EMAIL_ADDRESS` | `Twitter` |

- [`numberWithOptions`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L109)의 `signed`, `decimal`, `password`는 기본 false다. 불리언 조합 8개와 null 가능 형태를 확인한다. Android는 숫자 플래그를 독립적으로 더한다. iOS는 부호, 소수, 일반 숫자 순으로 확인한다. 보안 입력은 따로 본다.
- [Android 텍스트 플래그](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/plugin/editing/TextInputPlugin.java#L291)는 가림, 교정, 제안, 대문자 처리에 따라 달라진다. [편집기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/plugin/editing/TextInputPlugin.java#L338)는 액션 레이블, 로케일 힌트와 API 26 개인화 학습 플래그도 적용한다. [iOS](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterTextInputPlugin.mm#L1082)는 보안 입력, 키보드 외관, 대문자 처리, 선택, 스마트 문장 부호, 교정을 설정한다. 이 판본에서 iOS 17 이상은 인라인 예측 플래그가 없거나 null이면 끈다.
- [사용자 정의 컨트롤](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L2654)은 플랫폼 요청을 `none`으로 바꿀 수 있다. 원래 타입과 최종 메시지 타입을 별도로 남긴다.

## 반환 액션과 포커스

[플랫폼 목록](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L2073)과 [연결 단언](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L2132)을 본다. 줄표는 실제 모바일 OS 검사에서 제외됨을 뜻한다. 데스크톱 호스트의 테마만 바꾸면 이 단언을 놓칠 수 있다. 각 열은 [Android 액션 접미사](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/embedding/engine/systemchannels/TextInputChannel.java#L529), [iOS 반환 키 접미사](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterTextInputPlugin.mm#L172), 첫 열의 액션을 받은 [위젯의 기본 처리](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L3788)다.

| `TextInputAction` | `IME_ACTION` | `UIReturnKey` | 기본 포커스 의도 |
| --- | --- | --- | --- |
| `none` | `NONE` | — | 포커스 유지 |
| `unspecified` | `UNSPECIFIED` | `Default` | 포커스 유지 |
| `done` | `DONE` | `Done` | 포커스 해제 |
| `go` | `GO` | `Go` | 포커스 해제 |
| `search` | `SEARCH` | `Search` | 포커스 해제 |
| `send` | `SEND` | `Send` | 포커스 해제 |
| `next` | `NEXT` | `Next` | 다음 요청 |
| `previous` | `PREVIOUS` | — | 이전 요청 |
| `continueAction` | — | `Continue` | 포커스 유지 |
| `join` | — | `Join` | 포커스 유지 |
| `route` | — | `Route` | 포커스 유지 |
| `emergencyCall` | — | `EmergencyCall` | 포커스 유지 |
| `newline` | `NONE` | `Default` | 한 줄일 때만 해제 |

- OS 단언이 꺼져 있으면 매핑 없는 액션은 Android `UNSPECIFIED` 또는 iOS `Default`로 간다. [Android 편집기 콜백](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/android/io/flutter/plugin/editing/InputConnectionAdaptor.java#L464)은 `NONE`에서 `newline`을 보낸다. [iOS 기본 반환](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/shell/platform/darwin/ios/framework/Source/FlutterTextInputPlugin.mm#L1582)은 `newline`을 보내고 줄 바꿈을 허용한다. 특정 반환 키는 해당 액션을 보내고 삽입을 막을 수 있다. 실제 받은 액션을 기록한다.
- [위젯 액션 선택](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L5427)의 기본값은 키보드 타입에 따른다. 여러 줄 처리는 `maxLines`를 별도 검사한다. 여러 줄 필드는 `newline`에서 완료 처리를 건너뛴다. 다른 경로로 [완료 처리](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L3964)에 들어가면 `onEditingComplete`가 있으면 호출한다. 없으면 조합을 지우고 표의 포커스 요청을 적용한다. 이어서 `onSubmitted`가 있으면 현재 텍스트로 호출한다. 해당 콜백과 이탈 액션이 함께 있으면 예약한 [연결 재시작](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/editable_text.dart#L4211)과 연결 유지 검사를 본다.
- [`receiveAction`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_test/lib/src/test_text_input.dart#L231)은 네이티브 변환 뒤의 액션을 제공한다. 원래 키에는 독립 플랫폼 증거를 짝짓는다. 시험에서 트리거됐다는 사실만으로 설치 키보드의 반환 레이블이나 액션을 확인할 수 없다.
