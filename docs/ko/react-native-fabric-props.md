[English](../en/react-native-fabric-props.md) | [简体中文](../zh-CN/react-native-fabric-props.md) | 한국어

# 모바일 속성에서 Fabric 필드까지

[UI 지도](react-native-ui.md) · [Fabric 필드](react-native-fabric-props.md) · [값과 초기화](react-native-fabric-defaults.md) · [사례](react-native-fabric-cases.md) · [미연결 이름](react-native-key-routes.md)

Android의 `includeFontPadding`을 보자. 입력란 하나에 같은 이름으로 기본값 2개가 생길 수 있다. [문단과 입력란 필드](react-native-fabric-defaults.md#padding), 직렬화한 차이, 뷰에 적용된 여백, 글자 기준선을 차례로 비교해야 줄이 움직인 원인을 찾을 수 있다.

## 필드 찾기

1. [이름표](../evidence/react-native/0.89.1/fabric/names.tsv)에서 철자가 같은 행의 `fields`에 있는 `FC`를 찾는다. 노드가 정해질 때까지 모든 소유 클래스를 남긴다. `numberOfLines`의 `FC019`와 `FC183`은 Android 입력란에 함께 관여할 수 있다. `FC120`은 문단에 속한다.
2. [등록](../evidence/react-native/0.89.1/native/bindings.tsv)의 `descriptor`로 [노드](../evidence/react-native/0.89.1/fabric/nodes.tsv)를 찾고 `FN` 번호로 [경로](../evidence/react-native/0.89.1/fabric/paths.tsv)를 찾는다. 생성자는 `hierarchy`, 명시적 설정 함수 호출은 `dispatch`에서 [유형](../evidence/react-native/0.89.1/fabric/types.tsv)을 펼친다. 경로를 정한 후 `alias`를 따라간다. 유형 별칭에는 추가 필드가 없다.
3. [필드표](../evidence/react-native/0.89.1/fabric/fields.tsv)에서 `owner`, `sourceScope`, `key`를 대조한다. `declaration`과 선택된 분기를 확인한다. [Android 쓰기](react-native-android-writes.md) 또는 [iOS 읽기](react-native-ios-writes.md)는 따로 기록한다. [렌더링 과정](https://reactnative.dev/architecture/render-pipeline)에 따라 배치, 마운트, 표시 프레임을 구분한다.

## 이름으로 대조할 수 있는 범위

양방향 색인에는 철자 638개가 있다. 원시 키 425개 중 355개는 소유 클래스 하나, 61개는 2개, 8개는 3개, `removeClippedSubviews`는 4개에서 나타난다. 나머지 213개 이름은 이 조사에서 원시 키와 직접 일치하지 않는다. 아래 행은 서로 겹친다. 각 열에서 경로 끝의 이름은 한 번씩만 센다.

| 출처 | 이름 | 원시 키 일치 | 직접 일치 없음 |
| --- | --- | --- | --- |
| [공개 속성](../evidence/react-native/0.89.1/props/owners.tsv) | 408 | 228 | 180 |
| [호스트 선언](../evidence/react-native/0.89.1/inputs/declarations.tsv) | 323 | 243 | 80 |
| [SDK 스타일 이름](../evidence/react-native/0.89.1/style/inventory.tsv) | 156 | 153 | 3 |
| [Android 어노테이션](../evidence/react-native/0.89.1/android/setters.tsv) | 253 | 239 | 14 |
| [Android 기본 위임](../evidence/react-native/0.89.1/android/base.tsv) | 53 | 46 | 7 |
| [iOS 멤버 조회 이름](../evidence/react-native/0.89.1/ios/members.tsv) | 147 | 134 | 13 |

`roles`에는 공개·호스트 분류를 합쳤다. `stylePaths`는 SDK 경로 157개 중 `overflow`가 쓰이는 두 범위도 구분한다. `registryPaths`는 [스타일 별칭](react-native-styles.md)을, `candidates`는 `allPaths`로 이어진 [모델 속성 96개](../evidence/react-native/0.89.1/style/properties.tsv)를 따른다. 적용 전에 [실제 변환](react-native-model.md)을 확인한다. 테두리 조합 이름 등 원시 키 36개에는 같은 이름의 공개 속성, 호스트 입력, SDK 스타일이 없다.


[iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/Image.ios.js#L193)와 [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/Image.android.js#L303)에서 이미지 `objectFit`이 `resizeMode`가 되는 지점을 확인한다. [텍스트](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Text/Text.js#L198)는 `userSelect`를 `selectable`로, `verticalAlign`을 `textAlignVertical`로 처리한다. [입력란](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/TextInput.js#L549)에는 자체 정렬 단계가 있다. 레지스트리에만 있는 테두리 경로 9개는 스타일 통과 여부와 실제 변을 먼저 확인한다. 관측되지 않은 변은 미해결로 둔다.

## 노드가 참조할 수 있는 유형

등록 28행 중 27행이 여기서 노드 이름 25개로 연결된다. 스크롤 두 등록과 단일·여러 줄 입력 두 등록은 각각 이름을 공유한다. `VirtualViewExperimental`과 일치하는 노드는 찾지 못했다. 노드 선언 28개 중 나머지 3개는 `RawText`, `RootView`, `UnimplementedView`다. 텍스트·루트 제약·대체 표시를 추적하기 위해 내부 노드를 남겼다. 디버그 오버레이는 목록에만 둔다.

경로 50개는 헤더 선택을 펼친 결과다. `android`는 Android 헤더, `cxx`는 iOS 대조에 쓰는 공통 C++ 별칭을 적용한다. 노드 소스 디렉터리의 플랫폼 제한을 따른다. 공통·생성 헤더는 [등록이나 마운트](react-native-views.md)에서 OS를 제외해도 두 조합을 모두 적었다. 사용 전에 실제 빌드 대상, 포함 헤더, 등록, 마운트된 클래스를 확인한다.

[가로 콘텐츠](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/scrollview/platform/android/react/renderer/components/scrollview/AndroidHorizontalScrollContentViewShadowNode.h#L21)는 `ViewProps`를 따른다. 생성된 `AndroidHorizontalScrollContentViewProps`와 `VirtualViewExperimentalProps`는 이 노드 계층에 나타나지 않는다. [선택 가능한 텍스트](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/text/SelectableParagraphShadowNode.h#L19)는 `ParagraphShadowNode`를 따른다. 소유 클래스와 철자의 조합을 한 번씩 센다. `repeatedCtor`와 `repeatedSetter`는 여러 층에 같은 키가 있음을 표시한다. 목록으로 평가 순서를 정하지 않는다.

## 목록 재대조 방법

dui `924afe703ff0d9ac8cea316a573d6d3998a88469`와 RN `83347d9dad0e9049beaa0ed77826832534af0bc2`를 사용한다. [react-native@0.89.1](https://registry.npmjs.org/react-native/-/react-native-0.89.1.tgz)을 `rn/`으로 펼친다. SHA-256은 `283050926c8393ae21ce2479df2bde828c9dc51071c2c2a5d4295557c21573bc`다. 유형·필드·노드 표에서 인용한 97개 파일 중 93개는 해당 커밋과 바이트가 같다. 나머지 4개는 배포본의 `React/FBReactNativeSpec/react/renderer/components/FBReactNativeSpec/`에만 있다. 그 안의 `Props.h`, `Props.cpp`, `ShadowNodes.h`, `ShadowNodes.cpp`를 사용한다. 프로젝트의 [실제 생성 결과](https://reactnative.dev/docs/the-new-architecture/using-codegen)는 따로 확인한다.

[코어](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/core/Props.h#L60)와 컴포넌트 `*Props.h`에서 시작한다. 테스트, TV, 구형 연동, [전달 헤더](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/rncore/Props.h)는 제외한다. 직접 작성한 유형 27행과 생성 클래스 15개를 센다. 모바일 `*ShadowNode.h`와 생성 별칭을 따르고 추상 도우미를 제외한다. 주석을 빼고 그룹 이름을 펼쳐 키 조회·초기값·설정 함수를 따로 비교한다. 소스의 철자만 대조했다. 전처리·타입 검사·실행·그리기·지원 판정은 하지 않았다.
