[English](../en/react-native-host-cases.md) | [简体中文](../zh-CN/react-native-host-cases.md) | 한국어

# React Native 호스트 검사와 반례

[UI 지도](react-native-ui.md) · [빌드 연결](react-native-builds.md#join) · [실행 한계](react-native-host.md#limits) · [입력](#inputs) · [사례](#cases)

<a id="inputs"></a>

## 상위 프로젝트 검사에서 실제 참조하는 항목

[`0.89.1` 판본](https://github.com/react/react-native/tree/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native)을 직접 확인한다. [패키지 압축 파일](react-native-entry.md#inputs)만으로 이 검사 파일을 확보할 수 없다. 표에서 `rn/`은 그 커밋의 `packages/react-native/`다. `-itest.js`로 끝나는 경로는 `189`개이며 그중 `20`개는 `-benchmark-itest.js`로 끝난다. 구문만 분석하고 단언은 실행하지 않았다.

| 색인 | 집계 단위 | 대조 방법 |
| --- | --- | --- |
| [컴포넌트](../evidence/react-native/0.89.1/host/components.tsv) | `32`개 항목 중 공개 경로만 `19`개, 둘 다 `2`개, 내부 경로만 `2`개, 양쪽 모두 미탐지 `9`개다. | `case`로 [컴포넌트 사례](react-native-views.md#cases)를 찾는다. `View`, `Text`, `SafeAreaView`, `unstable_VirtualView`의 내부 경로를 따로 둔다. |
| [JSX 위치](../evidence/react-native/0.89.1/host/tags.tsv) | `77`개 파일에서 항목과 파일 쌍 `117`개, 시작 태그 `1824`개다. 벤치마크 파일 `10`개의 쌍 `11`개와 태그 `62`개를 포함한다. | `react-native`에서 이름 있는 값 가져오기 `106`개와 직접 `require` 멤버 연결 `2`개로 `21`개 항목, 파일 `71`개, 태그 `1793`개다. 내부 쌍 `9`개에 태그 `31`개가 있다. 한 줄의 여러 태그는 줄 번호를 반복한다. |
| [관측 위치](../evidence/react-native/0.89.1/host/observations.tsv) | 파일과 이름 쌍 `294`개, 이름 `25`개, 파일·이름·줄 조합 `3580`개다. | 해당 파일에서 `Fantom`, `NativeFantom`의 직접 메서드와 일부 `*.` 접미 형태를 센다. `coLocated`는 같은 파일에 있다는 뜻이다. 호출 대상은 다른 객체일 수 있다. |

`experimental_LayoutConformance`를 `LayoutConformance`로 가져오는 식의 파일 내부 값 별칭을 연결한다. 내부 가져오기 경로를 보존한다. 이 어휘 대조는 임의의 래퍼, 조건부 연결, 가려진 이름, 실행 순서, 동적 컴포넌트를 풀 수 없다. 예를 들어 [벤치마크](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/__tests__/View-vs-ViewNativeComponent-benchmark-itest.js#L34)는 컴포넌트 값을 순회하고 [목록 벤치마크](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Lists/__tests__/VirtualizedList-stickyHeaders-benchmark-itest.js#L77)는 정적 메서드를 사용한다. 태그 미탐지로 검사 부재를 확정할 수 없다.

<a id="cases"></a>

## 제안 검사와 거부 조건

모든 사례는 `unverified`다. 입력한 상태, 대상, 표면, 동작, 관측 시각과 독립 근거를 나눠 저장한다. 상위 프로젝트의 단언으로 기기 결과를 추정하지 않는다.


<a id="rn50"></a>

### RN50 · 탐색, 기록과 상태 식별

매개변수가 있는 알려진 등록 경로에서 [소스 전용 아카이브](react-native-host.md#dui)를 먼저 본다. `sourceSnapshot`, `screenId`, `runtime`, `observedPath`, 논리 `width`와 로컬 PNG를 대조한다. 디코딩 크기는 별도로 본다. 이전 스냅샷, 모르는 ID, 모호한 선언, 기록 디렉터리 밖 경로나 잘못된 이미지는 거부한다. 가져오기에 성공해도 내용과 상태를 검토한다.

[중복 판정](https://github.com/de-novo/dui/blob/7c3829c69dc2043796b55a8575a5cc8eaf57e6bd/crates/dui/src/native_capture.rs#L140)은 `screenId`, `runtime`, `width`를 쓴다. 같은 매니페스트에서 셋이 같으면 값이나 경로가 달라도 충돌한다. 같은 원본 실행에 각각 가져오고 상태, 동작, 테마 표시는 외부에 보존한다. [상태 생성](https://github.com/de-novo/dui/blob/7c3829c69dc2043796b55a8575a5cc8eaf57e6bd/crates/dui/src/native_capture.rs#L186)은 `observedPath`와 런타임을 전달하며 스위치 값이나 테마가 없다. 너비를 다르게 꾸미거나 이전 관측을 덮어쓰지 않는다.

<a id="rn51"></a>

### RN51 · 기하와 글자 배율

[고정 부모와 백분율 자식](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/View/__tests__/View-itest.js#L35)에서 시작한다. `100 × 100`과 `20 × 50` 논리 상자, 부모 기준과 절대 좌표, 평탄화와 마운트 변화를 본다. 새 루트에서 너비를 `320`으로 바꾸고 줄바꿈하는 텍스트와 함께 글자 배율을 `1`에서 `1.5`로 바꾼다. 루트 해제 후 전역 크기가 복원되는지 확인한다. 수치 포함 옵션으로 근거가 달라져도 배치가 유지되는지 본다. 대역만으로 글리프, 기준선 또는 줄 수 통과를 판정하지 않는다.

<a id="rn52"></a>

### RN52 · 제어된 변경과 복귀

[스위치 이벤트](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/__tests__/Switch-itest.js#L90)에서 `value=false`에 `true`를 전달한다. 콜백 수, 페이로드, 소유자 수락, 반영된 속성, 네이티브 명령, 실제 손잡이 위치를 나눈다. 수락·거부·비활성 상태를 비교한다. 직접 전달한 이벤트는 실제 터치 판정을 건너뛸 수 있다. 각 OS에서 비활성 제어를 독립 확인한다.

<a id="rn53"></a>

### RN53 · 플랫폼과 리소스 대조

[표시기 검사](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ActivityIndicator/__tests__/ActivityIndicator-itest.js#L27)는 Android의 기본·큰 크기·숫자 지정 크기 `20`, `36`, `42`를 본다. [`InputAccessoryView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/__tests__/InputAccessoryView-itest.js#L18)는 Android에 출력이 없다고 기대한다. 두 결과로 iOS 분기를 확정할 수 없다. [등록한 `100 × 100` 이미지](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/__tests__/Image-itest.js#L1047), 오류, 미등록 URI를 비교한다. 이벤트 순서와 디코딩한 실제 자산을 별도로 확인한다. 원격 요청은 필요 없다.

<a id="rn54"></a>

### RN54 · 스크롤, 시간과 오래된 결과

안정된 항목 키를 정하고 [스크롤](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/__tests__/ScrollView-maintainVisibleContentPosition-itest.js#L80)한 뒤 앞에 행을 추가한다. 키와 오프셋 추적을 남긴다. 안정화 전에 [네이티브 이벤트](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ScrollView/__tests__/ScrollView-itest.js#L184)를 큐에 넣는다. 전달 전, 작업 루프 후, 정한 프레임 수 이후를 비교한다. 같은 입력으로 반복한다. 이전 결과가 오기 전에 선택을 바꾸고 취소 또는 시간 초과를 준다. 새 선택과 그 정적 대체 결과를 유지해야 한다. 플랫폼 근거가 없으면 관성, 잘림, 접근성 초점과 표시 시점은 미검증이다.
