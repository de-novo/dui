[English](../en/react-native-system.md) | [简体中文](../zh-CN/react-native-system.md) | 한국어

# React Native 시스템 UI 요청

[UI 지도](react-native-ui.md) · [입력](react-native-actions.md#fields) · [터치와 창](react-native-gesture.md) · [애니메이션](react-native-motion.md) · [시스템 UI](react-native-system.md)

앱 UI, 요청, 실제 표시된 OS 창과 소유자 반응을 따로 기록한다. [`Modal`](react-native-value-cases.md)은 선언된 자식을 가질 수 있다. 명령으로 연 알림창이나 선택기에는 해당 앱 자식이 없을 수 있다. 대화상자 트리를 지어내거나 외부 동작 완료를 추정하지 않는다. 비식별 예제와 독립적으로 제공된 관측을 사용한다. 모든 사례는 `unverified`다.

<a id="rn80"></a>

## RN80 · 알림창 버튼 순서와 닫기

[공개 API](https://reactnative.dev/docs/alert)와 [예제](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Alert/AlertExample.js#L59)를 비교한다. 제목, 메시지, 버튼 순서, 역할, 활성, 표시 텍스트, 콜백과 닫기 전후 초점을 보존한다. 실제 버튼 순서가 소스 배열과 같다고 가정하지 않는다.

- [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Alert/Alert.js#L112)는 대화상자 모듈이 없으면 조기 반환한다. `cancelable` 기본은 `false`다. 생략하면 `OK`를 준다. 빈 배열에서는 JS 버튼이 없다. 처음 `3`개까지만 남겨 마지막은 긍정, 그 전은 부정, 앞은 중립이다. 긍정 레이블 누락·빈 값은 `OK`로 돌아간다. `1`개부터 `4`개까지 비교한다. [전경, 대기와 저장된 상태](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/dialog/DialogModule.kt#L53), [클릭과 닫기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/dialog/DialogModule.kt#L77), 액티비티 부재를 본다. 대기한 창은 즉시 표시와 경로가 다르다.
- [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Alert/Alert.js#L101)는 일반 알림창을 기본 프롬프트 스타일로 전달한다. [버튼 키](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Alert/Alert.js#L192)는 원래 인덱스를 유지한다. 취소, 파괴적 동작, 선호 키는 각 역할에서 마지막 할당이 이긴다. 마지막 버튼의 레이블이 비면 빠질 수 있다. 필터 후 [네이티브 기본값](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTAlertManager.mm#L89)과 [선호 선택](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTAlertManager.mm#L186)을 확인한다.

<a id="rn81"></a>

## RN81 · 프롬프트 안에서 입력

[iOS 예제](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Alert/AlertExample.js#L256)를 쓴다. [프롬프트](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Alert/Alert.js#L175) 기본은 `plain-text`다. 합성 빈 데이터로 `default`, `secure-text`, `login-password`를 비교한다. 필드 수, 가림 표시, 기본 텍스트 위치, 키보드, 초점, 취소와 [콜백 형태](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTAlertManager.mm#L161)를 본다. 네이티브 쌍 결과는 객체이고 [JS 버튼 선언](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Alert/Alert.js#L27)은 선택 문자열을 설명한다. 형태와 가림 상태만 남긴다. Android 분기는 이 프롬프트를 표시하지 않는다.

[네이티브 필드 생성](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTAlertManager.mm#L110)에서 일반·가림 단일 필드는 기본값을 받는다. 두 필드 중 첫 필드가 기본값과 키보드 유형을 받고 둘째는 입력을 가린다. 남은 버튼이 없으면 일반 알림창은 현지화된 확인을 제공하고 입력형은 취소도 제공한다.

<a id="rn82"></a>

## RN82 · 기준 뷰가 있는 시트와 비활성 선택지

- [`ActionSheetIOS` 예제](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/ActionSheetIOS/ActionSheetIOSExample.js#L185)의 [선택지](https://reactnative.dev/docs/actionsheetios) 순서를 고정한다. 파괴적 인덱스나 목록, 취소, 비활성 인덱스와 [처리된 색조](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/ActionSheetIOS/ActionSheetIOS.js#L91)를 비교한다. 첫째·마지막 유효 인덱스를 본다. 비활성 인덱스가 선택지 수와 같으면 [네이티브 조기 반환](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTActionSheetManager.mm#L186)에 걸린다. 취소와 파괴적 동작이 겹치면 [파괴적 분기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTActionSheetManager.mm#L154)를 먼저 평가한다. 스타일, 실제 활성과 콜백 수를 따로 본다.
- 휴대폰과 [태블릿 기준 뷰](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTActionSheetManager.mm#L52)를 비교한다. 기준 뷰 이동·부재, 표시 주체 없음, 앱 확장, [최근 시트 닫기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTActionSheetManager.mm#L219)와 시트 없이 닫기를 확인한다. 확인 못 한 콜백은 미해결로 둔다.

<a id="rn83"></a>

## RN83 · 공유 시트와 완료

[메시지](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Share/ShareExample.js#L22), URL 단독, 둘 다, 빈 문자열, 둘 다 없음을 쓴다. [진입 검사](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Share/Share.js#L81)는 `message`와 `url` 중 하나 이상이 문자열이어야 한다. 빈 문자열도 통과한다. [공개 결과](https://reactnative.dev/docs/share)와 수신자가 본 내용을 구분한다.

- [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Share/Share.js#L98)는 `title`과 `message`를 넘기고 `dialogTitle`은 별도로 준다. URL만 있어도 진입 검사는 통과하지만 [선택기 인텐트](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/share/ShareModule.kt#L37)의 본문에는 URL이 없다. 모듈은 선택기를 열면 `sharedAction`으로 완료한다. 여는 데 실패하면 거절될 수 있다. 수신자 선택이나 전달 여부는 알 수 없다.
- [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Share/Share.js#L134)는 메시지, URL, 제목, 처리한 색조, 숫자 기준점과 제외 목록을 넘긴다. [항목 없음](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTActionSheetManager.mm#L255), 준비 오류, [완료 오류·성공·취소](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/CoreModules/RCTActionSheetManager.mm#L285)를 비교한다. JS 콜백은 성공 플래그가 거짓일 때 `dismissedAction`으로 매핑한다. 활동 유형이 있고 오류 없이 미완료면 해당 네이티브 성공 콜백에 진입하지 않는다. 무응답을 닫기로 만들지 않는다.

<a id="rn84"></a>

## RN84 · 안내창, 권한 요청과 소유 UI

[예제](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/PermissionsAndroid/PermissionsExample.js#L32)는 결과에 따라 보이는 상태를 바꿀 수 있다. 앱 안내, [Android 시스템 결정](https://developer.android.com/training/permissions/requesting)과 소유 상태를 분리한다. [참조 문서](https://reactnative.dev/docs/permissionsandroid)는 API `23` 미만 기기도 설명한다. 고정한 [프레임워크 최솟값](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/gradle/libs.versions.toml#L3)은 `24`다. 이전 판본의 분기는 이 대상에서 제외한다.

- [안내창](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/PermissionsAndroid/PermissionsAndroid.js#L250)은 제공된 설명, 시스템이 안내를 권하는 상태와 대화상자 모듈이 필요하다. 대화상자 동작 콜백은 어떤 버튼인지 구분하지 않고 권한을 요청한다. 취소, 부정 버튼과 표시 실패를 따로 점검한다. 이 분석에서는 권한을 요청하지 않는다.
- [네이티브 요청](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/permissions/PermissionsModule.kt#L69)은 즉시 `granted`가 될 수 있다. 허용되지 않으면 안내 필요 여부를 다시 봐서 `denied`와 `never_ask_again`을 구분한다. 액티비티가 없으면 거절될 수 있다. 권한별 결과가 다른 [일괄 요청](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/permissions/PermissionsModule.kt#L107)과 빈 요청을 비교한다. [Android 외 대체 경로](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/PermissionsAndroid/PermissionsAndroid.js#L238)는 단건 거부, 일괄 [빈 맵](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/PermissionsAndroid/PermissionsAndroid.js#L287)을 돌려준다. 결과만으로 OS 창이 떴다고 할 수 없다.

<a id="rn85"></a>

## RN85 · 잠시 나타나는 텍스트

- [예제](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/ToastAndroid/ToastAndroidExample.js#L23)에 [`SHORT`와 `LONG`](https://reactnative.dev/docs/toastandroid), 위·가운데·아래와 비대칭 오프셋을 쓴다. [네이티브 상수](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/toast/ToastModule.kt#L23)가 플랫폼 시간과 위치를 고른다. [오프셋](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/toast/ToastModule.kt#L47)은 정수로 변환한다. 실제 시작·소멸, 보이는 줄과 잘림을 따로 기록한다. [iOS 대체 경로](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ToastAndroid/ToastAndroidFallback.js#L13)는 경고하고 임시 상수를 쓴다.
- 기기와 대상 버전을 고정한다. Android `11` 이상에서 API `30` 이상을 대상으로 하면 [위치와 오프셋](https://developer.android.com/reference/android/widget/Toast#setGravity%28int,int,int%29)으로 텍스트 토스트를 옮길 수 없다. Android `12` 이상에서 API `31` 이상을 대상으로 하면 [앱 아이콘과 `2`줄 제한](https://developer.android.com/guide/topics/ui/notifiers/toasts)을 확인한다. 글자 배율과 가용 폭을 바꾼다. 위치 요청 자체는 독립 픽셀 근거가 아니다.
