[English](../en/react-native-screen-cases.md) | [简体中文](../zh-CN/react-native-screen-cases.md) | 한국어

# React Native 첫 화면 검증 계획

[UI 지도](react-native-ui.md) · [프로젝트와 CLI](react-native-screen.md) · [스위치 경로](react-native-switch.md) · [화면 시나리오](react-native-screen-cases.md)

각 제안 사례를 iOS와 Android에서 따로 확인한다. [고정 앱 진입점](react-native-screen.md#entries)에서 시작하고 다른 접미사가 없으면 `rntester://example/SwitchExample/basic`을 쓴다. A와 B는 [첫 번째와 두 번째 조작부](react-native-switch.md#ownership)다. 전부 `unverified`다. 공식 검사에서 확인한 것은 동작과 캡처 요청이다.

<a id="series"></a>

## RN104 · 인스턴스 확정

앱 데이터 스냅샷, 언어·방향, 밝은 테마, 기본 글자 크기와 고정 화면 크기에서 시작한다. [도우미](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/helpers/open-example.yml#L3)가 종료·재실행 후 링크를 두 번 보내고 iOS에서 열기를 확인할 수 있다. 각 전달, 탐색 변화와 마운트 ID를 기록한다. 목록·이전 경로·재마운트와 대상 인스턴스를 구분할 수 없으면 중단한다. 링크를 한 번만 보내는 대조군도 남긴다.

<a id="rn105"></a>

## RN105 · 네 가지 조합 추적

| 단계 | A, B | 독립 확인 |
| --- | --- | --- |
| [처음 실행](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/switch.yml#L17) | `Off, On` | A는 `purple`을 요청한다. B의 기본 외관, 두 손잡이 경계와 문구를 각각 기록한다. |
| [A 탭](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/switch.yml#L21) | `On, On` | B를 누르기 전 캡처를 추가한다. A는 `yellow`를 요청하고 B는 값과 식별자를 유지해야 한다. |
| [B 탭](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/switch.yml#L23) | `On, Off` | [양쪽 문구와 종료 시점](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/switch.yml#L25)을 보고 네이티브 값과 접근성 상태도 맞춘다. |
| A 추가 탭 | `Off, Off` | B는 유지된다. 두 대상이 여전히 독립적으로 동작하는지 본다. |
| B 추가 탭 | `Off, On` | 초기 배치와 대조하고 초점·이력은 별도로 보존한다. |

[검사](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/switch.yml#L7)의 표시 대기는 `15000` ms, 애니메이션 대기는 `5000` ms다. 경과 시간, 네이티브 변경, JS 확정, 프레임과 안정화 시각을 따로 기록한다. 시간 초과, 모호한 선택자 또는 호스트 분리 시 짝을 무효화한다. 추가 지점은 별도로 관측해야 한다.

<a id="rn106"></a>

## RN106 · 변경 거절

[`controlled`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L308)를 선택한다. `controlled-switch`에는 소유자 갱신이 없다. 한 번 눌러 네이티브 임시 변화, 전송된 경우 [복귀 명령](react-native-switch.md#control), 최종 거짓 값을 기록한다. 빠른 재탭과 안정화 후 탭을 구분한다. 정지 화면 하나로는 손잡이 걸림, 중복 변경과 복귀 지연을 놓친다.

<a id="rn107"></a>

## RN107 · 비활성 조작부

[`disabled`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L98)에서 [초기 문구](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/switch.yml#L37) 확인 후 각 행에서 터치와 접근성 실행을 따로 시도한다. 소유자 변경 없이 `Off, On`이 유지될 것으로 예상한다. 실제 초점 이동·활성 상태·안내·색을 기록한다. 공식 캡처는 이 시도 전이다.

<a id="rn108"></a>

## RN108 · 형제 간 공유 상태

[`events`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L163)에서 `event-switch-top`을 누르면 한 쌍의 두 조작부와 공통 문구가 함께 바뀌는지 확인한다. [다른 쌍](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L192)은 참으로 시작해 참을 유지한다. 이어 그 쌍의 아래쪽을 바꾼다. 동기화에 따른 갱신과 중복 사용자 이벤트를 분리한다. 기본 화면처럼 행별로 독립이라고 보면 이 관계를 놓친다.

<a id="rn109"></a>

## RN109 · 트랙·손잡이·주변 픽셀

[`custom-colors`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L138)는 손잡이 `#0000ff`, 꺼짐 `#ff0000`, 켜짐 `#00ff00`을 요청한다. 두 [체크 단언](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/visual-tests/flows/switch.yml#L83)과 부분별 마스크, 전환 종료, 별도 사례의 비활성 대비, 색 공간과 노출 배경을 비교한다. iOS 윤곽이나 Android 물결 효과는 단색 채움과 구분한다.

[`transparent-thumb-color`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L270)의 `transparent`와 `#FF000000`도 같은 트랙 위에서 비교한다. 원래 토큰, 알파, 합성과 드러난 픽셀을 보존한다. 전체 모듈에서 이름이 없는 [알림](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L242), [파란 배경과 흰 손잡이](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L260), [iOS 추가 항목](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L341)의 [비활성 조작부 뒤 `#ffa500`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/Switch/SwitchExample.js#L216)도 본다. 알림 전후의 초점 이동·복귀를 확인한다. 이름이 없는 행은 소스와 인스턴스로 식별하며 경로 접미사를 만들지 않는다.


<a id="rn110"></a>

## RN110 · 화면 유지 중 테마 변경

`On, Off`에서 밝게 → 어둡게 → 밝게 바꾼다. [테마 선택](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L270), [문구 기본값](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterText.js#L34), [밝은 테마 문구](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterTheme.js#L60) `#000000ff`와 [어두운 테마 문구](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterTheme.js#L101) `#ffffffff`를 남긴다. [그룹 배경](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L318)의 [`#f2f2f7ff`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterTheme.js#L71) → [`#000000ff`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/components/RNTesterTheme.js#L112)은 실제 보이는 곳에서만 확인한다. A의 명시 색은 유지하고 B의 기본색과 호스트의 조작부 재생성 여부를 본다. 어두운 테마에서 새로 실행한 경우는 자체 초깃값과 대조한다.

<a id="rn111"></a>

## RN111 · 글자 크기 확대

`On, Off`, 너비와 테마를 고정한다. iOS 기본 및 이름이 있는 더 큰 콘텐츠 크기 범주와 Android가 지원하는 글자 배율 `1.0`·`1.3`을 비교한다. 동등하다고 가정하지 않고 OS별 실제 설정을 기록한다. 글꼴, 적용 크기, 기준선, 문구 경계, 줄 수, 행 높이, 겹침, 초점 표시와 터치 영역을 잰다. 기본값으로 돌아온 뒤 RTL에서도 반복한다. 재실행은 별도 계열이다.

<a id="rn112"></a>

## RN112 · 창 경계와 주변 조작부

실제 [창 높이](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L111) `599`·`600`·`601`을 [딥 링크 이력](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L302) 유무별로 본다. 이력이 있고 첫 번째 높이일 때만 주변 조작부를 숨기도록 요청한다. [iOS 네이티브 탭과 보고된 안쪽 여백](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L338), [Android 상태·탐색 요소](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/RNTesterAppShared.js#L374), 뒤로 가기, 콘텐츠 원점과 전체 창 기준 캡처 위치를 확인한다. 기기 픽셀과 논리 높이를 구분한다.

<a id="rn113"></a>

## RN113 · 서비스 부재와 오래된 결과

향후 [제한된 호스트](react-native-host.md#limits)에서 iOS 탭이나 Android 스위치 측정이 없는 경우를 요청한다. 처음 누락된 등록 또는 서비스를 기록한다. 소스 대체 결과의 표시를 유지하고 확인된 그리기 실패에만 사유와 `unrenderable`을 붙인다. 모르는 기하는 비우고 미관측 결과는 `unverified`로 둔다. 이전 응답 전에 선택을 바꾸고 시간 초과로도 반복한다. 새 선택을 덮거나 채우기 위해 에뮬레이터를 실행하지 않는다.

<a id="rn114"></a>

## RN114 · 판정과 회귀 검사

1. 독립 플랫폼 실행마다 원본 전체 프레임과 부분 캡처, 이벤트 시각, 네이티브 계층과 접근성 근거를 둔다. 패키지·OS·빌드·경로·동작 순서·인스턴스·자산·설정을 기록한다. 테스트 선택자나 보관 이미지만으로는 부족하다.
2. 측정값마다 버전이 있는 모델의 필드나 공백, 공통 배치, `390 × 844`와 `1440 × 920`에서 양쪽 GPUI 뷰어까지 추적한다. 같은 입력으로 노드별 좌표·문구·조작부 부분·누락 자산·차이를 남긴다. 측정별 허용 오차를 미리 정한다. 전체 픽셀 점수가 통과해도 값 오류·오래된 프레임·문구 소실·조작부 잘림·근거 없는 자산은 거부한다.
3. 동일 입력으로 반복하고 OS별 차이를 따로 남긴다. 추후 공통 부분이 바뀌면 기존 Web·Flutter 사례를 재확인한다. 실제 근거 확보 전에는 [#2241](https://github.com/de-novo/dui/issues/2241)을 열어 둔다. [시연](https://github.com/de-novo/dui/issues/2247)은 시각 지원 이후이며 배포 승인을 뜻하지 않는다.
