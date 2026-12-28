[English](../en/react-native-processing.md) | [简体中文](../zh-CN/react-native-processing.md) | 한국어

# React Native 스타일 처리 경로

[스타일 목록](react-native-styles.md) · [변환 사례](react-native-transform-cases.md) · [그리기 사례](react-native-paint-cases.md)

`matrix(1, 0, 0, 1, 12, 8)` 같은 문자열은 같은 숫자 여섯 개가 든 목록과 처리 경로가 다를 수 있다. 비교 전에 이름, 원본 형태, 빌드 모드, 플랫폼, 기능 플래그, 최종 수신자와 채택값을 기록한다. [SDK 입력](react-native-entry.md#inputs)은 `0.89.1`, dui 참조는 `fa6c72325f5b232645732ac771efe0eba8bd335b`다. 여기의 모든 실행 및 픽셀 비교는 `unverified`다.

<a id="routes"></a>

## 처리 경로 선택

| 근거 | 행 | 범위 |
| --- | --- | --- |
| [`attributes`](../evidence/react-native/0.89.1/processing/attributes.tsv) | 156 | 스타일 이름, 소유 경로, JS 선택 지점, 플래그 양쪽, 네이티브 후보와 규칙 목적지 |
| [`fields`](../evidence/react-native/0.89.1/processing/fields.tsv) | 113 | 스타일 경로 15개 아래의 중첩 멤버, 튜플 위치와 축 맵 항목 |
| [`terms`](../evidence/react-native/0.89.1/processing/terms.tsv) | 542 | 바깥과 안쪽 선택지. 치수, 색과 애니메이션 원천은 이름이 있는 경계로 둔다. |
| [`operations`](../evidence/react-native/0.89.1/processing/operations.tsv) | 16 | 선언, JS 검증, 배열 경로, CSS 경로와 dui 판독기의 변환 이름 |
| [`variants`](../evidence/react-native/0.89.1/processing/variants.tsv) | 33 | 글꼴 옵션, 공통 변환 경로 둘, 플랫폼 파일의 이름 일치와 대응하는 글꼴 태그 |

1. 소유 경로 157개에서 각각 [속성 등록](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ReactNativeStyleAttributes.js#L83)을 따라간다. 이름 156개는 직접 전달 122개, `shadowOffset` 크기 비교 1개, 항상 처리하는 `fontVariationSettings` 1개와 조건부 처리 32개다. 조건부 처리에는 색 18개와 배경 이름 4쌍이 포함된다. 전체 처리 함수는 서로 다른 12개다. 직접 전달하는 항목도 뒤에서 바뀔 수 있다.
2. `enableNativeCSSParsing`의 [JS 대체값](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/featureflags/ReactNativeFeatureFlags.js#L417)과 [네이티브 기본값](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/featureflags/ReactNativeFeatureFlagsDefaults.h#L220)은 모두 `false`다. 켜면 [선택 지점](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/ReactNativeStyleAttributes.js#L27)에서 조건부 항목을 이 JS 처리기 없이 넘긴다. 두 계층에서 실제 플래그를 기록한다. 네이티브 파서가 허용하는 문자열과 배열은 다를 수 있다. 참조가 비어 있으면 이 조회에서 직접 대응 지점을 찾지 못했다는 뜻이다.

3. `style`, `member`와 `alternative`를 함께 따른다. 숫자 사이 점은 하나부터 센 합집합 선택 단계를 구분한다. 튜플은 영부터 센다. `[]`은 원소이고 세로줄은 선택지나 별칭 단계를 구분한다. 필드 표에는 이름이 필요한 멤버 92개, 선택 멤버 14개, 튜플 위치 5개와 맵 항목의 양쪽 2개가 있다. 실험용 배경 별칭 4개만 합치면 79곳이다. [바깥 선택지](react-native-styles.md)에 이 합계를 더하지 않는다.
4. `dui/` 참조에는 고정한 저장소 트리를 쓴다. 같은 경로를 [출력 후보](../evidence/react-native/0.89.1/style/links.tsv)에 연결한다. [입력 준비 함수](https://github.com/de-novo/dui/blob/fa6c72325f5b232645732ac771efe0eba8bd335b/crates/dui-native-map/src/inputs/react_native.rs#L7)는 제한된 입력을 다룬다. 규칙 목적지만으로 유효한 값, 그리기 동작이나 이미지 일치를 확정하지 않는다. 변환 실패 시 원천을 보존한다. 어휘 밖의 알려진 채택값은 `unmodeledStyle`로 남긴다.

<a id="limits"></a>

## 먼저 검증할 경계

- 기존 [변환 테스트](https://github.com/de-novo/dui/blob/fa6c72325f5b232645732ac771efe0eba8bd335b/crates/dui-native-map/tests/react_native_transforms.rs#L20)마다 실제 연산 목록을 재확인한다. 정렬, 단위 변환, 원점, 순서, 행렬 크기와 거부된 멤버 하나가 각각 결과를 바꿀 수 있다. 인용한 테스트는 기존 소스이며 이번에 실행하지 않았다.
- [종횡비와 글꼴 축 테스트](https://github.com/de-novo/dui/blob/fa6c72325f5b232645732ac771efe0eba8bd335b/crates/dui-native-map/tests/react_native_styles.rs#L107)를 실제 선택된 JS 및 네이티브 경로와 대조한다. 폰트 파일, 사용 가능한 축과 실제 선택된 서체를 보존한다. 색, 그림자, 레이어는 최종 표면과 잘림도 필요하다.
