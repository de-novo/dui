[English](../en/react-native-view-config.md) | [简体中文](../zh-CN/react-native-view-config.md) | 한국어

# React Native 뷰 속성과 이벤트 등록

[UI 지도](react-native-ui.md) · [호스트 입력](react-native-host-inputs.md) · [뷰 설정](react-native-view-config.md) · [화면 검사](react-native-input-cases.md)

[호스트 입력](react-native-host-inputs.md)은 세 사실을 구분한다. JS 타입에 필드가 있을 수 있다. 선택한 뷰 설정에 키나 리스너가 있을 수 있다. 네이티브 쓰기가 배치, 픽셀, 접근성 의미를 바꿀 수 있다. 표는 앞의 두 소스 검사를 돕는다. 실제 전달은 모두 `unverified`다.

<a id="static"></a>

## 정적 등록

[`NativeComponentRegistry.get`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/NativeComponentRegistry.js#L55)은 런타임 제공자를 조회한다. 결과가 없을 때 브리지 없는 모드가 아니면 네이티브 조회가 우선이다. [네이티브 조회](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/ReactNative/getNativeComponentAttributes.js#L40)와 전달된 정적 설정은 다를 수 있다. 어떤 설정이 있었고 무엇을 골랐는지, 검증 플래그와 진단을 기록한다. [글자 클래스](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/TextNativeComponent.js#L82)는 정적 조합 함수를 직접 부른다. 가상 글자와 선택 가능 글자에는 대체 분기가 있다.

[정적 색인](../evidence/react-native/0.89.1/inputs/static.tsv)은 계층·OS·종류·키별 `963`행이다. [조합 함수](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/ViewConfig.js#L27)는 속성과 두 이벤트 사전을 각각 병합하며 개별 설정 키가 마지막에 온다. 개별 설정 `491`행 중 `68`행이 같은 사전의 기본 키와 겹친다. `RCTTextEffect` 항목 `2`개에는 여기서 선택한 주 OS 경로가 없다. 중첩된 [스타일 처리](react-native-processing.md)는 별도 목록에 있다.

| 기본 설정 | 속성 | 직접 이벤트 | 단계별 이벤트 | 이 기본 설정에만 있는 속성명 |
| --- | --- | --- | --- | --- |
| [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/BaseViewConfig.ios.js#L434) | 195 | 8 | 22 | 24 |
| [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/BaseViewConfig.android.js#L462) | 210 | 16 | 21 | 39 |

공통 속성명 `171`개도 값을 독립적으로 확인해야 한다. [`ConditionallyIgnoredEventHandlers`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/ViewConfigIgnore.js#L39)는 iOS에 키를 더한다. [제스처 표기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/NativeComponent/ViewConfigIgnore.js#L19)는 주입될 수 있는 객체를 표시한다. 표시한 `4`행은 식별 가능하게 남긴다. 등록만으로 제스처 지원 설치나 실제 이벤트를 추정하지 않는다.

<a id="templates"></a>

## Codegen 입력

[템플릿 후보](../evidence/react-native/0.89.1/inputs/codegen.tsv)는 추가 필드가 없는 명세까지 `15`개 명세를 조사한 결과로 개별 필드 `78`개다. [공식 생성기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-codegen/src/generators/components/GenerateViewConfigJs.js#L68) 기준 일반 속성 `44`개, 색상 속성 `19`개, 색상 배열 `1`개의 처리가 다르다. 직접 등록 `12`개와 단계별 등록 `2`개를 [이름 변환](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-codegen/src/generators/components/GenerateViewConfigJs.js#L183), [조건부 속성](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-codegen/src/generators/components/GenerateViewConfigJs.js#L281), [등록명](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-codegen/src/generators/components/GenerateViewConfigJs.js#L216)까지 추적한다. `attributePlatform`은 선택된 호스트의 OS 내에서만 읽는다.
후보를 채택하기 전에 [실제 빌드 산출물](https://reactnative.dev/docs/the-new-architecture/using-codegen)을 확인한다. 명세 `9`개는 `interfaceOnly`를 설정한다. [기술자 생성기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-codegen/src/generators/components/GenerateComponentDescriptorH.js#L85)는 이 정의를 건너뛴다. [변환 전 런타임 보조 함수](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Utilities/codegenNativeComponent.js#L40)는 별도 이름과 조회 경로가 있다. 선택된 이름은 [관리자 근거](react-native-views.md#ledger)와 함께 보존한다.

<a id="cross"></a>

## 키가 보이지 않을 때의 판정

[설정 비교](../evidence/react-native/0.89.1/inputs/config.tsv)에는 선택된 호스트·OS 쌍 `35`개와 해당 경로 없는 행 `3`개가 있다. `19`쌍은 직접 쓴 개별 설정, `16`쌍은 템플릿 후보다. 이름이 있는 [배치](../evidence/react-native/0.89.1/inputs/placements.tsv)를 선택된 OS별로 펼치면 `3900`개다. 아래는 정확한 이름 일치 기준이다. 열린 타입은 열거한 위치가 없다.

| 속성 | 리스너 | 위치 수 | 다음 확인 |
| --- | --- | --- | --- |
| Y | — | 2049 | 설정 함수, 처리기, 배치 또는 네이티브 상태 |
| Y | Y | 655 | 한 이벤트의 등록과 전달 |
| — | Y | 536 | 직접·버블·캡처 리스너 |
| — | — | 660 | 래퍼 소비, 플랫폼 필터, 자식 경로 또는 미해결 경로 |

이 숫자는 이름 대응을 센다. 누락으로 보고하기 전에 [화면 검사](react-native-input-cases.md)를 적용한다. 어느 행도 네이티브 실행, 모델 지원, 픽셀 일치를 입증하지 않는다.
