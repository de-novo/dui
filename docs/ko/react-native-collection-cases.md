[English](../en/react-native-collection-cases.md) | [简体中文](../zh-CN/react-native-collection-cases.md) | 한국어

# React Native 섹션, 가상 콘텐츠와 이미지

[컴포넌트 경로](react-native-views.md#cases) · [섹션](#section) · [배치](#rules) · [표시](#virtual) · [빈 공간](#collection) · [이미지](#image)

`0.89.1` 소스에 근거한 예측이다. 전환마다 항목 식별자, 실측 배치, 표시 내용, 접근성 자식과 안정된 프레임을 비교한다. 마운트되지 않은 데이터와 원본 근거 부재는 구분한다. 기기와 뷰어 비교는 `unverified`다.

<a id="section"></a>

## RN39 · 빈 섹션에도 있는 위치

섹션 `A`에는 키 `p`와 `q`를 두고 `B`에는 행을 두지 않는다. [`SectionList`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/SectionList.js#L245)는 배열 접근을 제공하고 섹션 머리글 고정을 iOS에서 기본으로 켜며 Android에서 끈다. [`VirtualizedSectionList`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizedSectionList.js#L187)는 섹션마다 위치 두 개를 더해 총 `6`개가 된다. 섹션 키와 항목 추출 함수를 지정하면 [키](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizedSectionList.js#L277) 순서는 `A:header`, `A:p`, `A:q`, `A:footer`, `B:header`, `B:footer`다. 렌더 함수가 없으면 해당 위치가 비어 있을 수 있다.

머리글 고정을 명시적으로 켠다. 목록 머리글이 없을 때 인덱스는 `[0,4]`다. 목록 머리글을 넣으면 `[1,5]`, `A`에 항목을 추가하면 `[1,6]`을 예상한다. 섹션 순서를 바꿔 명시 키와 인덱스 대체를 비교한다. 기본 스크롤 대신 뷰를 쓰는 [중첩 목록 분기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/Lists/VirtualizedList.js#L1537)를 따라간다. 제거 뒤 [가시성](react-native-event-cases.md#window)과 포커스를 다시 본다.

<a id="rules"></a>

## RN40 · 퍼센트의 기준 너비

[`experimental_LayoutConformance`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/LayoutConformance/LayoutConformance.js#L20)에는 모드와 자식이 필수다. 컨테이너는 `display=contents`를 쓴다. 각 모드 안에 실측 너비 `200`, 테두리 없음, 좌우 안쪽 여백 각 `20`인 같은 상대 위치 부모를 둔다. 절대 위치 자식은 너비 `50%`, 바깥 여백 없음, 최소·최대 재정의 없음으로 둔다. 부모가 기준 블록을 만드는지 확인한다.

- [`compatibility`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/YogaLayoutableShadowNode.cpp#L590)는 `YGErrataAll`을 켠다. 가용 내부 너비가 `160`이면 [절대 위치 퍼센트 계산](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/yoga/yoga/algorithm/AbsoluteLayout.cpp#L471)은 `160`을 기준으로 `80`을 낸다.
- [`strict`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/renderer/components/view/YogaLayoutableShadowNode.cpp#L576)는 해당 비트를 뺀다. 이 조건에서 실측 너비에서 테두리를 뺀 값은 `200`이고 결과는 `100`이다. [자동 최소 크기 플래그](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/react/featureflags/ReactNativeFeatureFlagsDefaults.h#L144) 기본값이 `false`라서 다른 [호환 규칙](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactCommon/yoga/yoga/YGEnums.h#L70)은 남는다. 이 플래그는 줄어드는 텍스트 자식으로 반복한다. 중첩 재정의 전후의 상속 모드도 본다.


<a id="virtual"></a>

## RN41 · 숨긴 항목이 남기는 공간

`unstable_VirtualView`를 사용하기 전에 [관리자 구성](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualview/VirtualView.js#L56)을 확인한다. `VirtualView`가 있고 `VirtualViewExperimental`이 없을 때만 전자를 선택한다. 나머지 조합은 후자를 선택한다. 각 조회와 로드 결과를 기록한다. 등록 여부를 확인할 수 없으면 그 지점에서 멈춘다.

실측 `120 × 36`인 [일반 표시 콘텐츠](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualview/VirtualView.js#L163)로 시작한다. [`Hidden`, `Prerender`, `Visible`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualview/VirtualView.js#L119) 순서로 전환한다. 숨김 전환은 자식을 제거하고 대상 사각형의 [최소 너비와 높이](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualview/VirtualView.js#L77)를 합칠 수 있다. `null`을 반환하는 사용자 `hiddenStyle`도 확인한다. 사전 렌더는 전환 작업으로 콘텐츠를 예약하고 표시는 직접 상태를 설정한다. [이벤트 모드와 직전 렌더 상태](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualview/VirtualView.js#L103), [다음 자식](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualview/VirtualView.js#L145), 포커스와 지역 상태 소실을 비교한다. 이벤트만으로 프레임 커밋을 확정할 수 없다.

<a id="collection"></a>

## RN42 · 남은 행과 열의 크기 추정

1. [상수가 로드될 때의 창 크기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualcollection/FlingConstants.js#L13)를 `420 × 840`으로 고정한다. 안정적인 키로 항목 수 `6`, `7`, `8`, `9`를 시험한다. [초기 요청](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualcollection/VirtualCollectionView.js#L97)은 `7`개이고 컬렉션 크기로 제한한다. `9`개일 때 남은 `2`개의 초기 추정치는 `unstable_VirtualColumn`에서 높이 `240`, `unstable_VirtualRow`에서 너비 `120`이다. 열린 채 회전할 때와 모듈을 새로 로드할 때를 비교한다.
2. 양의 겹침 `120`과 실측 간격 `50`을 쓴다. [열](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualcollection/column/VirtualColumnGenerator.js#L40)은 위쪽과 높이를, [행](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualcollection/row/VirtualRowGenerator.js#L40)은 왼쪽과 너비를 본다. 각각 앞의 연속된 가상 형제를 최대 `3`개까지 확인한다. [요청](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualcollection/VirtualCollectionView.js#L177)은 `2.4`를 `3`으로 올리고 남은 `2`개로 제한한다. [빈 공간이 사라지는지](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualcollection/VirtualCollectionView.js#L127) 확인한다.
3. 이전 형제가 없을 때, 실측 간격이 영일 때, 오른쪽에서 왼쪽 순서일 때, 대상 형식이 다를 때를 비교한다. [요소 검사](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/src/private/components/virtualcollection/row/VirtualRowGenerator.js#L34)는 예외를 던질 수 있다. 잘못된 배치와 실제 오류를 기록한다. 관측 누락을 가상의 행으로 채우지 않는다.

<a id="image"></a>

## RN43 · 리소스 선택과 캡션 유지

기록된 자산만 쓴다. 리소스 해시, 크기, 밀도, 잘림, 로드 상태와 이벤트 순서를 고정한다. 후보 선택과 디코딩 결과는 별도로 비교한다.

| 변경 | 소스 예측 | 확인 |
| --- | --- | --- |
| [`source`, `src`, `srcSet` 지정](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/ImageSourceUtils.js#L49) | `2x`만 있으면 `src`가 `1x`로 추가된다. 명시적 `1x`가 있으면 추가하지 않는다. | `srcSet`과 `src`를 차례로 뺀다. 결과 순서와 밀도 불명, 로컬 바이트 부재를 확인한다. |
| 크기가 있는 배열 원소 한 개 | [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/Image.android.js#L201)는 유일한 원소의 크기를 먼저 넣는다. [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/Image.ios.js#L164)의 배열 분기는 기본 스타일과 호출자 스타일을 쓴다. | 단일 객체, 배열, 명시 스타일, 내재 크기 측정을 비교한다. `src` 없이 `srcSet`이 비면 빈 배열이 남아 Android의 첫 원소 읽기가 실패할 수 있다. |
| [`ImageBackground`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/ImageBackground.js#L84) | 부모 스타일이 바깥 뷰 크기를 정한다. 너비와 높이가 `imageStyle`보다 먼저 이미지에 전달된다. 자식은 이미지 뒤에 배치한다. | 부모 너비는 `180`, 안쪽 이미지 너비는 `120`으로 둔다. 실패와 복구 중 캡션, 자르기, 클립과 터치 대상을 비교한다. |
