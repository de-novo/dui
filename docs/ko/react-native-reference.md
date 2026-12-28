[English](../en/react-native-reference.md) | [简体中文](../zh-CN/react-native-reference.md) | 한국어

# React Native 저장 기준 이미지

[UI 지도](react-native-ui.md) · [검사 요청 구분](react-native-visual-tests.md#requests) · [텍스트 폭](react-native-reference-text.md) · [이미지 효과](react-native-reference-images.md)

고정한 [RNTester 소스](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/package.json#L3)에는 [기능 검사](react-native-visual-tests.md)용 PNG `4`개, `605338`픽셀이 있다. 바이트, 크기와 보이는 표시는 확인했다. 원래 빌드, 기기, 서체, 정확한 캡처 판본과 현재 실행의 일치는 `unverified`다. 네이티브 앱, 검사, 시뮬레이터, 에뮬레이터와 뷰어를 실행하지 않았다.

| 저장 이미지 | 픽셀 크기 | 확인한 부분 | 남는 의문 |
| --- | --- | --- | --- |
| [텍스트, iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/screenshots/text-width-mode-ios.png) | 960 × 489 | 아랫줄의 두 번째 배경이 더 좁다. | 세 번째 전체 항목과 아래 경계. |
| [텍스트, Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/screenshots/text-width-mode-android.png) | 238 × 172 | 아랫줄에서 세 번째 배경이 영역 안으로 들어온다. | 윗줄 전체 폭과 세 번째 항목. |
| [미리 받기, Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/screenshots/image-blur-prefetch-android.png) | 238 × 110 | 성공 문구와 흰색이 아닌 이미지 영역. | 원본 바이트, 캐시 적중과 흐림 전 대조군. |
| [색상, Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/screenshots/image-wide-gamut-android.png) | 238 × 289 | 회색 바탕에 합성된 불투명 결과와 단색 빨강 영역. | 원래 표시 색역과 색 차이가 사라진 단계. |

<a id="read"></a>

## 파일 재검사

1. [파일 표](../evidence/react-native/0.89.1/reference/png.tsv)에서 `tester/`는 `83347d9dad0e9049beaa0ed77826832534af0bc2`의 `packages/rn-tester/`다. `crop`은 보관된 캡처, `input`은 번들 또는 인라인 이미지다. 인라인 해시는 데이터 URL 머리말을 뺀 뒤 디코딩한 파일 바이트 기준이다. 원격 소스는 가져오지 않는다. dui 비교 판본은 `b12b2fe853588a214c1574288ebd37ba506077f3`다.
2. [PNG 명세](https://www.w3.org/TR/png-3/)에 따라 시그니처, 청크 경계와 검사값을 확인하고 청크 이름 집합을 기록한다. 파일 바이트, 있으면 압축 해제한 ICC 프로필, 디코딩한 RGBA 행을 SHA-256으로 따로 대조한다. 원래 크기에서 위에서 아래로 채널당 `8`비트, 비선곱 알파로 색 변환을 요청하지 않고 읽는다. FFmpeg와 ImageMagick의 RGBA 바이트가 `6`개 모두 일치했다. 시료 디코딩만 확인한 것이다.
3. 왼쪽 위 기준 픽셀 좌표다. `x0`와 `y0`를 포함하고 `x1`과 `y1`은 제외한다. 캡처 가장자리 접촉을 남긴다. 새 비교에서는 전체 화면, 자른 위치, 상태·내비게이션 바, 뷰포트, 기기 배율, 글자 배율, 환경과 상태를 따로 남긴다. 먼저 같은 OS 안에서 비교한 뒤 OS 차이를 해석한다.
