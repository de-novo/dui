[English](../en/react-native-entry.md) | [简体中文](../zh-CN/react-native-entry.md) | 한국어

# React Native의 iOS와 Android 진입점

[UI 분석](react-native-ui.md) · [버튼 사례](#button) · [플랫폼 조건](#platform) · [집계 기준](#counts) · [출처](#inputs)

<a id="button"></a>

## 같은 버튼에서 처음 갈리는 지점

**RN01**. `Button`에 제목 `Save`와 호출 횟수를 세는 누름 처리기를 둔다. 색과 상태는 지정하지 않고 한 번에 한 조건씩 바꾼다. 아래는 소스에 따른 예상이다. 플랫폼별로 확인한 뒤 양쪽 뷰어를 대조한다.

| 변경 | iOS | Android | 보존할 근거 |
| --- | --- | --- | --- |
| [초기 트리](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Button.js#L162) | `TouchableOpacity`, `Save` | `TouchableNativeFeedback`, `SAVE` | [바깥 누름 대상과 안쪽 글자](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Button.js#L258), 접근성 이름, 기준선과 터치 영역을 나눠 비교한다. |
| [기본 레이어](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Button.js#L305) | 글자 `#007AFF`, 크기 `18` | 배경 `#2196F3`, 높이 효과 `4`, 반경 `2`. 글자 `white`, 굵기 `500`. | 둘 다 글자를 가운데 정렬하고 여백 `8`을 둔다. 픽셀 비교 전에 레이어별 역할을 확인한다. |
| [`color`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Button.js#L224)를 `#305060`으로 지정 | 글자 | 배경 | 값의 참 여부와 배열 순서를 검사한다. 제거 뒤 같은 레이어를 기록한다. |
| `disabled`를 생략하고 [`aria-disabled`를 `true`로 설정](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Button.js#L234) | 글자 `#cdcdcd` | 글자 `#a1a1a1`, 배경 `#dfdfdf`, 높이 효과 `0` | [비활성 스타일](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Button.js#L330)이 마지막이다. 노출 상태와 탭 후 실제 호출 수를 확인한다. |
| 이어서 `disabled`를 `false`로 지정 | 지정 글자색 복원 | 지정 배경색 복원 | 전달 직전의 `disabled` 값을 확인한다. 비활성 시 호출 `0`회, 유효한 활성 탭은 `1`회를 기대한다. |

`disabled`는 명시 속성, `aria-disabled`, `accessibilityState.disabled` 순서로 null이 아닌 첫 값을 쓴다. 생략과 `false`를 구분한다. [빈 `aria-label`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Button.js#L263)에는 `accessibilityLabel`을 쓴다. `importantForAccessibility`의 `no`는 `no-hide-descendants`로 바뀐다. 네이티브 트리에서 초점과 하위 노드를 확인한다. 계산된 제목만으로 읽어 줄 내용을 확정할 수 없다.


<a id="platform"></a>

## 혼동하기 쉬운 분기

| 입력 | 첫 분기 | 독립 검증 |
| --- | --- | --- |
| `DrawerLayoutAndroid` | [Android 서랍](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/DrawerAndroid/DrawerLayoutAndroid.android.js#L106). [iOS 대체 경로](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/DrawerAndroid/DrawerLayoutAndroidFallback.js#L31)는 `UnimplementedView`를 두며 열기와 닫기에서 오류가 난다. | 자식 표시, 서랍 이동, 명령 실패를 구분한다. |
| `ProgressBarAndroid` | [Android 컨트롤](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ProgressBarAndroid/ProgressBarAndroid.android.js#L59). [다른 분기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/ProgressBarAndroid/ProgressBarAndroid.js#L39)는 위와 같은 대체 뷰를 고른다. | [개발용 테두리](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/UnimplementedViews/UnimplementedView.js#L31) 뒤에 호출자 스타일이 온다. 빨간 윤곽으로 진행 상태를 판정할 수 없다. |
| [`InputAccessoryView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/TextInput/InputAccessoryView.js#L55) | iOS는 `React.Children.count`가 `0`이면 `null`을 반환한다. Android는 경고 후 `null`을 반환한다. | 빈 자식과 채운 자식, 연결된 입력 ID와 키보드 초점을 대조한다. 의도적으로 빈 반환을 그리기 누락으로 세지 않는다. |
| [`SafeAreaView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/SafeAreaView/SafeAreaView.js#L30) | iOS는 네이티브 안전 영역 컴포넌트를 고른다. Android는 `View`를 쓴다. | 인셋과 부모 안쪽 여백을 고정하고 플랫폼별 콘텐츠 경계를 기록한다. |
| [`ImageBackground`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Image/ImageBackground.js#L83) | 바깥 뷰와 안쪽 이미지, 그 위의 자식으로 나뉜다. | `style`과 `imageStyle`을 각각 바꾸고 실제 이미지 경계와 겹침을 기록한다. |
| [`Animated.ScrollView`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/components/AnimatedScrollView.js#L50) | Android에서 `refreshControl`과 `style`이 모두 null이 아니면 부모와 자식을 뒤집는 경로를 쓴다. | 하나씩 빼고 변환을 받는 노드를 대조한다. 속성을 펼치기 전 `scrollEventThrottle` 값은 `0.0001`이다. |

[`TouchableNativeFeedback`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableNativeFeedback.js#L263)과 [`TouchableWithoutFeedback`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Touchable/TouchableWithoutFeedback.js#L228)은 모두 자식 요소 하나를 받아 복제한다. 그 자식의 터치 영역과 전달된 처리기를 비교한다. 배치 박스를 하나 더 만들면 기준이 달라진다.


<a id="counts"></a>

## 수를 세는 기준

[실행 진입표](../evidence/react-native/0.89.1/entry/roots.tsv)는 `index.js`의 [첫 getter](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/index.js#L34)부터 [나중에 추가되는 속성](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/index.js#L430)까지 다룬다. `name`을 찾고 `ios` 또는 `android`와 `member`를 읽는다. `role`은 탐색용 분류다. `warn`은 최상위에서 `warnOnce`를 호출한다는 뜻이다. 위 플랫폼 사례 중 앞의 5개를 포함해 8개에 해당한다. 추가 경고와 적용 조건은 선택된 모듈에서 확인한다.

| 집합 | 개수 | 범위 |
| --- | --- | --- |
| `Components` | 38 | 기본 화면 항목 26개, 실험 또는 불안정 화면 항목 6개, 보조 항목 5개와 `EventEmitter`다. `StatusBar`는 시스템 영역을 바꾼다. |
| `APIs` | 60 | 환경, 애니메이션, 입력과 네이티브 호출은 화면, 접근성 상태 또는 다음 동작에 영향을 주는 곳만 추적한다. 시스템 대화상자는 분리한다. |
| [추가 속성](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/index.js#L422) | 2 | `Touchable`은 실행 경로와 호환 선언에 남아 있다. `__DEV__`에서 `InteractionManager`를 읽으면 실패한다. 두 이름 모두 기본 선언에는 없다. |
| [Flow](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/index.js.flow#L25), [기본 TypeScript](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/package.json#L33) | 339 | 각각 타입 내보내기 241개와 값 또는 네임스페이스 98개다. 노출 이름, 분류, 출처 모듈 문자열과 내부 이름이 일치한다. |
| [`react-native-legacy-deep-imports`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/types_DEPRECATED/index.d.ts#L73) | 417 | 고유 이름은 392개다. 값, 클래스 또는 네임스페이스 선언이 있는 이름 85개 중 78개가 위 98개와 겹친다. 오버로드와 타입·값 쌍은 보존한다. |

[선언표](../evidence/react-native/0.89.1/entry/declarations.tsv)는 조건 3개에 걸친 1,095건을 보존한다. `root`는 내보내기 위치다. `source`는 [목록 패키지](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/virtualized-lists/index.d.ts#L10)까지 포함해 별표 내보내기를 추적한 명시 이름 또는 선언 위치다. `kind`는 구문 기준이다. 네임스페이스는 실제로 타입만 제공할 수 있다. `module`의 기준은 `source`이고 점은 직접 선언을 뜻한다. 타입 판정에는 프로젝트의 공식 도구만 쓴다.

[모듈표](../evidence/react-native/0.89.1/entry/modules.tsv)는 파일로 연결되는 최상위 접근자 98개와 [`Animated` getter 6개](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Animated/AnimatedExports.js#L32)를 플랫폼 2개에서 추적한다. 로컬 [`unstable_batchedUpdates` 메서드](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/index.js#L374)와 개발 모드 거부에는 대상 파일이 없다. 파일 접근자에는 `Touchable`이 들어간다. 선택 208건이 고유 파일 113개에 닿는다. 최상위 접근자 10개는 플랫폼에 따라 파일이 다르다. `unstable_VirtualView`와 `VirtualViewMode`는 한 파일을 공유한다. 이 파일들의 JSX 시작 태그 83개에는 비활성 분기도 포함된다. 자식 복제나 이후 팩터리는 여기에 JSX 태그가 없어도 출력을 만들 수 있다.


<a id="inputs"></a>

## 대조 재현

[dui `e4dcf1f07`](https://github.com/de-novo/dui/blob/e4dcf1f0724aed833ee3f2b32b38e95dbcced070/scripts/platforms/reference/pins.json#L287)과 [`0.89` 계열](https://reactnative.dev/versions)을 기준으로 한다. 아래 앱 패키지 둘의 Git 판본은 [`83347d9da`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/package.json#L29)다. 생성 선언과 호환 선언은 배포 아카이브를 쓴다. 레지스트리 `dist.integrity`와 압축 파일의 SHA-256을 확인한다.

| 아카이브 | 접두어 | SHA-256 |
| --- | --- | --- |
| [`react-native@0.89.1`](https://registry.npmjs.org/react-native/-/react-native-0.89.1.tgz) | `rn/` | `283050926c8393ae21ce2479df2bde828c9dc51071c2c2a5d4295557c21573bc` |
| [`@react-native/virtualized-lists@0.89.1`](https://registry.npmjs.org/@react-native/virtualized-lists/-/virtualized-lists-0.89.1.tgz) | `lists/` | `60cfa879db4ed21db436d06f22de72725ad6de6f7fdfe97e788c2045a9e584ca` |
| [`flow-parser@0.336.0`](https://registry.npmjs.org/flow-parser/-/flow-parser-0.336.0.tgz) | `Flow` | `cc21cdb62e1cd6989ebd8adcf347456ba2a3da66a89aa131d67e0cbf3a039a95` |

1. [파일 목록](../evidence/react-native/0.89.1/entry/files.tsv)은 최상위 `index.js`와 `index.js.flow`, `Libraries`, `src`, `types_generated`, `types_DEPRECATED`, 목록 패키지에서 `.js`, `.js.flow`, `.ts` 또는 `.tsx`로 끝나는 파일을 담는다. `lines`는 줄바꿈으로 나눈 개수로 마지막 빈 조각을 포함한다. Flow 677개와 TypeScript 324개를 각각 [지정 파서](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/package.json#L161)와 `@babel/parser 7.29.21`로 구문만 읽었다.
2. 이 [플랫폼 파일](https://reactnative.dev/docs/platform-specific-code)은 플랫폼 접미어, `.native.js`, `.js` 순서로 대조한다. 후순위 파일은 `laterFiles`에 둔다. `siblingDts`는 선택한 접미어를 붙인 뒤 생략하는 순서로 생성 선언 트리에서 파일명을 맞춘 것이다. 대시는 해당 표에 항목이 없음을 뜻한다. 프로젝트의 사용자 지정 [Metro 탐색](https://metrobundler.dev/docs/resolution), 조건, 실제 가져오기 지점과 네이티브 가용성은 따로 확인한다.
3. [스타일 목록](https://github.com/de-novo/dui/blob/e4dcf1f0724aed833ee3f2b32b38e95dbcced070/rules/input/native-inputs/react-native.v1.json), 공개 입력, 실제 마운트 노드와 그리기 결과를 분리한다. 비공개 하위 경로, 외부 패키지, 앱 고유 래퍼는 최상위 집계에서 제외한다.
