[English](../en/react-native-reference-images.md) | [简体中文](../zh-CN/react-native-reference-images.md) | 한국어

# React Native 이미지 입력과 저장된 결과

[원본 기준](react-native-reference.md) · [파일 요약](../evidence/react-native/0.89.1/reference/png.tsv) · [측정 영역](../evidence/react-native/0.89.1/reference/images.tsv) · [이미지 API](https://reactnative.dev/docs/image)

`rgba`는 바이트 일치 선택이고 `!`는 제외다. `fromY`는 포함, `untilY`는 제외한다. 선택한 픽셀을 감싼 범위 안의 모든 픽셀이 `rectValues`와 사각형 해시의 대상이다. 이미지 다운로드, 앱 실행, 흐림 처리와 색 변환을 요청하지 않았다.

<a id="rn100"></a>

## RN100 · 미리 받기와 흐림 결과 분리

1. [예제](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Image/ImageExample.js#L973)는 시각에 의존하는 원격 URI를 마운트 동안 유지한다. 두 상태는 대기로 시작한다. 미리 받기가 완료되면 이미지가 마운트되고 거절되면 나타나지 않는다. 정리 후 늦게 온 미리 받기 결과는 이 소유자를 갱신하지 않는다. [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/modules/image/ImageLoaderModule.kt#L302)는 디스크에 미리 받기를 요청한다. 그 뒤 로드나 오류는 별도 신호다. 고정 바이트와 시계로 빈 캐시, 적중, 누락, 지연과 교체된 소스를 확인한다. 실시간 네트워크는 끈다.
2. [요청 반경](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Image/ImageExample.js#L1002)은 `15`다. [Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/image/ReactImageView.kt#L207)는 픽셀로 바꿔 소수부를 버린 뒤 `2`로 정수 나눗셈을 한다. 영이면 이 처리를 제거한다. 제안한 밀도 `1`과 `3`이면 각각 `7`과 `22`다. [처리기 연결](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/ReactAndroid/src/main/java/com/facebook/react/views/image/ReactImageView.kt#L471)을 확인한다. [iOS Fabric](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/React/Fabric/Mounting/ComponentViews/Image/RCTImageComponentView.mm#L175)은 아주 작은 양수 기준을 넘는 반경에서 비동기 처리를 시작한다. [이미지 배율](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/RCTImageBlurUtils.mm#L52)도 커널에 영향을 준다. 완료 전 소스를 바꾸고 최종 표시 이미지를 확인한다.
3. [캡처](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/screenshots/image-blur-prefetch-android.png)에서 가로 `[4,68)`, 세로 `[23,87)`인 흰색 외 영역에 RGBA 값 `2059`종이 있다. 같은 URI의 흐림 전 비교 원본이 없다. 흐림의 양과 원인은 `unverified`다. [크기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Image/ImageExample.js#L1072), 자른 위치, 디코더와 캐시 상태를 고정하고 같은 바이트에서 반경 생략, 영과 양수를 비교한다.

<a id="rn101"></a>

## RN101 · 투명 원본과 불투명 합성 결과

[로컬 자산](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Image/ImageExample.js#L32)은 `1280` × `625`다. 완전 투명 `320177`개, 부분 투명 `5113`개, 불투명 `474710`개다. [예제](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Image/ImageExample.js#L1028)는 [단색 회색 배경](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Image/ImageExample.js#L1326) 위에 그린다. 스타일 이름은 체크무늬를 연상시키지만 실제 선언은 `#cccccc`, 안쪽 여백 `4`다. `(0,31)`에서 시작하는 `80` × `80` 영역 중 `3331`픽셀이 그 회색과 같다. 저장된 출력 픽셀은 모두 불투명하다.

원본 알파 채널, [크기 조절 선택](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/Image.android.js#L304), 잘림과 최종 배경을 보존한다. 다른 배경과 이미지 없는 대조군에서 투명·부분 투명 가장자리를 비교한다. 저장된 합성 결과만으로 임의 픽셀의 원래 알파를 복원할 수 없다.

<a id="rn102"></a>

## RN102 · 로드 후에도 색 차이가 사라지는 경우

- [인라인 원본](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Image/ImageExample.js#L52)에는 RGBA 값 `17`종, ICC 이름 `kCGColorSpaceDisplayP3`와 `cICP` 바이트 `12,13,0,1`이 있다. [보관 캡처](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/screenshots/image-wide-gamut-android.png)의 가로 `[86,150)`, 세로 `[183,247)` 영역 `4096`픽셀은 모두 `#ff0000ff`다. 캡처에 `iCCP`와 `cICP`가 없다. 어떤 단계에서 차이를 잃었는지는 알 수 없다. [옆 이미지](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Image/ImageExample.js#L1041)는 소스가 달라 동일 콘텐츠의 색 비교 대조군으로 쓸 수 없다.
- [Android 광색역](https://developer.android.com/training/wide-color-gamut)은 기기 능력과 창 설정에 달려 있다. [액티비티 선언](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/android/app/src/main/AndroidManifest.xml#L67)에는 명시적인 광색역 요청이 없다. 병합된 매니페스트와 실제 창, 디코딩한 비트맵, 출력 형식, 디스플레이, 캡처 API와 출력 프로필을 확인한 뒤 원인을 판단한다. [로드 확인](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/image-wide-gamut.yml#L31)은 색을 비교하지 않는다. 같은 내용에 출처 색공간을 명시하고 변환 전 표본을 보존한 뒤 지정한 색공간에서 다시 비교한다.

<a id="rn103"></a>

## RN103 · 데이터 부재와 뒤늦은 완료

[`blurRadius`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/ImageProps.js#L191)는 컴포넌트 입력이다. [고정한 dui 스타일 등록부](https://github.com/de-novo/dui/blob/b12b2fe853588a214c1574288ebd37ba506077f3/rules/input/native.v1.json#L22673)에 이미지 크기 조절과 색조 매핑은 있지만 이 prop의 React Native 직접 항목은 없다. 일반 필터가 이미지 전용 효과를 표현하거나 RGBA 값이 프로필까지 보존한다고 가정하지 않는다. 소스, 디코딩한 자산 식별자, 알파 방식, 색 정보, 효과 단계, 소유 상태와 누락 근거를 나눠 추적한다.

초기 자리표시자, 완료, 오류, 소스 교체와 마운트 해제를 비교한다. 추후 격리 검사에서는 앞선 결과를 나중 결과 뒤에 전달한다. 선택 상태의 경계를 유지하고 오래된 결과를 검증에 쓰지 않는다. 필요한 자산이 없으면 결손을 표시한다. 그릴 수 없으면 사유와 `unrenderable`을 남긴다. 독립 비교가 없으면 `unverified`로 둔다.
