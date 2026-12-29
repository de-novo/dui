[English](../en/react-native-visual-tests.md) | [简体中文](../zh-CN/react-native-visual-tests.md) | 한국어

# React Native 시각 검사 지점과 한계

[UI 지도](react-native-ui.md) · [예제 목록](react-native-catalog.md) · [경로 검사](react-native-catalog-cases.md) · [시각 검사](react-native-visual-tests.md)

[공식 시각 검사](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/README.md#L7)는 [Android 에뮬레이터](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/.github/workflows/visual-capture-rntester.yml#L56)(Pixel `7`, API `35`)와 [iOS 시뮬레이터](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/.github/workflows/visual-capture-rntester.yml#L101)(iPhone `17` Pro, iOS `26.2`)를 쓴다. 이 작업은 [기본 경로](react-native-host.md) 밖이다. 여기서는 기기, 워크플로, 검사 명령과 앱 코드를 실행하지 않았다. 표는 요청된 증빙을 설명한다. 실행, 이 판본의 이미지, 모델 변환과 양쪽 뷰어 비교는 모두 `unverified`다.

<a id="requests"></a>

## 검사에서 캡처 범위까지

| 조회 | 개수 | 해석 |
| --- | --- | --- |
| [시각 검사 요청](../evidence/react-native/0.89.1/catalog/crops.tsv) | 52 | 검사 파일 `12`개와 서로 다른 이름 지정 대상 `37`개. 공통 `51`개와 iOS 한정 `1`개를 OS별로 펼치면 캡처 `103`개다. |
| [시각 검사 선택자](../evidence/react-native/0.89.1/catalog/selectors.tsv) | 262 | 대기, 누르기, 표시 확인과 캡처의 플랫폼별 행이다. 서로 다른 ID 문자열 `54`개가 있다. 소스 일치는 후보일 뿐이다. |
| [명시적 경로 요청](../evidence/react-native/0.89.1/catalog/routes.tsv) | 123 | 시각 `73`행과 기능 `50`행이다. 기능 요청 중 `6`행은 모듈만 지정한다. 요청별 플랫폼 조건을 유지한다. |
| [기능 검사 선언](../evidence/react-native/0.89.1/catalog/functional.tsv) | 49 | 본 파일 `48`개다. [한 파일](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/flatlist-maintainvisible.yml#L89)에 두 번째 YAML 설정·명령 쌍이 있다. 분리해서 기록했다. 두 번째 실행 여부는 알 수 없다. |

YAML 문서를 위치와 함께 읽어 플랫폼 조건 안의 명령 선언을 소스별 한 번 센다. 태그를 유지한다. 기능 도우미 `3`개와 [시각 도우미](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/helpers/open-example.yml#L3)는 펼치지 않는다. 조건을 감싼 명령 자체는 합계에서 뺀다. 직접 링크 집계에서 수동 검색은 제외한다. 시각 검사 구간은 최근 시작이나 직전 캡처부터다. `order`는 해당 구간 동작이고 `allTaps`는 시작부터 누적한 탭이다. `waitOrAssert`는 대상 순서다. 제한 시간이 있는 대기로 마지막 프레임이 그려진 시각을 알 수 없다.

선택자는 모듈, 상대 경로 JS 의존 파일과 단일 예제 부모에서 `testID` 리터럴을 찾는다. 단일 리터럴 일치 `204`행, [`scrollable`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterModuleContainer.js#L84)로 한쪽을 고른 부모 `32`행, 예제 처리기까지 좁힌 스크롤 버튼 `10`행, 전달한 레이블 `12`행과 텍스트만 확인하는 `4`행이다. `firstSource`는 선택한 소스나 전달 경로의 시작이다. 마운트된 트리, 활성 분기, 접근성 노출, 잘림과 유일성은 다시 확인한다.

<a id="rn91"></a>

## RN91 · 검사 목록에서 빠진 사례 찾기

검사 요약 `10`개에 예제 키 `35`개가 있고 모두 해당 검사가 있다. [텍스트 요약](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/suites/text.md#L3)은 `6`개다. [폭 계산](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/text-width-mode.yml#L6)과 [마지막 줄 잘림](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/text-last-line-clipping.yml#L6)이 `2`개를 더한다. 두 검사는 콘텐츠를 기다리지만 캡처 전 별도 애니메이션 대기가 없다. 줄 끝, 기준선, 아래로 뻗는 획과 마지막 표시 픽셀을 비교한다. 획이 잘려도 텍스트 확인은 성공할 수 있다.

<a id="rn92"></a>

## RN92 · 중간 컴포넌트를 거쳐 대상 추적

[입력 검사](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/text-input.yml#L44)는 `5`회 눌러 스타일 `6`장을 요청한다. [예제](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/TextInput/TextInputSharedExamples.js#L685)는 오프셋 `0`부터다. 버튼의 `cycle-styles`와 `textTestID`에서 [내부 텍스트](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterButton.js#L31)로 가는 `cycle-styles-label`을 추적한다. 캡처는 버튼 아래부터고 확인한 레이블은 캡처 밖이다. 여섯 번째로 눌러 처음으로 돌아오는지 보고 글자를 키운 뒤 필드, 안내 문구, 여러 줄 잘림과 초점을 확인한다.

<a id="rn93"></a>

## RN93 · 고정 헤더 스크롤과 반전

[검사](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/scroll-view.yml#L51)는 `invertStickyHeaders`를 고르고 끝과 시작 버튼을 쓴다. [초기 설정](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/ScrollView/ScrollViewExample.js#L1279)은 `false`다. [반전 버튼](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/ScrollView/ScrollViewExample.js#L1297)은 별도 조작부로 탭 순서에 없다. 이 기본 캡처를 유지하고 반전 후 같은 스크롤 순서를 따로 제안한다. 고정되는 가장자리, 표시 헤더 경계, 가리지 않은 첫 행과 실제 스크롤 오프셋을 비교한다.

중복 버튼 ID는 [세로](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/ScrollView/ScrollViewExample.js#L238), [가로](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/ScrollView/ScrollViewExample.js#L841) 또는 [헤더](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/ScrollView/ScrollViewExample.js#L1291) 소유자와 참조로 구분한다. 끝점 판정 전 방향, 뷰포트, 콘텐츠 크기와 실제 남은 거리를 확인한다.

<a id="rn94"></a>

## RN94 · 누르는 중과 손을 뗀 뒤의 결과

- [터치 피드백](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/touchable.yml#L17)은 두 번째 캡처 전에 탭, 확인과 대기를 요청한다. 누르는 순간, 해제와 결과 로그를 따로 남긴다. [이벤트 순서](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Touchable/TouchableExample.js#L172), 강조와 취소를 점검한다. 경로가 `pressed`로 끝나도 누르고 있던 프레임의 근거는 없다.
- [스위치 검사](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/switch.yml#L21)는 두 조작부를 모두 바꾼 뒤 쌍을 확인한다. 첫 탭 뒤에도 지점을 추가한다. [표시 문구](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L20), 소유 상태, 손잡이 위치, 트랙 색과 접근성 체크 상태를 각각 비교한다. [비활성 조작부](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/switch.yml#L40)는 동작 거부를 보려면 눌러 봐야 한다. 캡처는 초기 모습만 다룬다.

<a id="rn95"></a>

## RN95 · 캡처 경계와 허용 오차 점검

[쌓임 순서](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/view.yml#L48), [테두리](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/border.yml#L3), [버튼 레이블](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/button.yml#L3), [이미지](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/image.yml#L3)와 [변환](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/transform.yml#L3)을 비교한다. 전체 맥락과 캡처 영역을 모두 쓴다. 상위 잘림, 높이 효과, 가리는 요소, 변환된 입력 영역, 배율과 자산 식별자를 유지한다. 캡처 밖의 픽셀은 알 수 없다.

[공식 기본값](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/config.json#L2)은 안티앨리어싱 픽셀을 포함하며 색 임계값 `0`, 허용 차이 `0`픽셀이다. 변환 예외 `3`개는 `0.1`, 안티앨리어싱 제외와 최대 `100`픽셀을 쓴다. [크기 불일치](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/.github/workflow-scripts/visual/compare.js#L42)는 별도다. ID별 조건을 고정한다. 이를 dui에 그대로 적용하거나 크기를 바꿔 차이를 숨기거나 기준 부재를 통과로 보지 않는다.

<a id="rn96"></a>

## RN96 · 기능 검사 기준 이미지 분리

[Android](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/.github/workflows/e2e-android-rntester.yml#L72)와 [iOS](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/.github/workflows/e2e-ios-rntester.yml#L83)는 기능 검사도 참조한다. [텍스트 폭](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/text-width-mode.yml#L21), [Android 이미지 흐림](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/image-blur-prefetch.yml#L38), [Android 광색역](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/.maestro/image-wide-gamut.yml#L45)은 `assertScreenshot`에서 `thresholdPercentage`를 `95`로 둔다. 저장된 플랫폼 기준 `4`개는 따로 유지한다. 원본 크기, 비교 도구, 소스 판본, 로케일, 서체와 기기 설정을 확인한다. 보관 PNG나 설정 비율만으로 앱 또는 뷰어와의 일치도를 알 수 없다.
