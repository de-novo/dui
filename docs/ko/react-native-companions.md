[English](../en/react-native-companions.md) | [简体中文](../zh-CN/react-native-companions.md) | 한국어

# RNTester에서 사용하는 React Native UI 패키지

[UI 지도](react-native-ui.md) · [배포본 입력](react-native-companions.md) · [시작 화면](react-native-starter.md) · [팝업 메뉴](react-native-popup.md)

[RNTester 의존성](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/package.json#L29)과 [Metro 워크스페이스](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/metro.config.js#L30)에 별도 UI 패키지 두 개가 있다. [시작 화면](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/NewAppScreen/NewAppScreenExample.js#L15)은 두 모바일 플랫폼에서, [팝업](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/rn-tester/js/examples/PopupMenuAndroid/PopupMenuAndroidExample.js#L17)은 Android에서 확인한다. 핵심 내보내기와 [예제 위치](react-native-catalog.md#totals)에 추가로 더하지 않는다. 두 모듈은 이미 플랫폼 등록 `3`건에 포함됐다.

<a id="releases"></a>

## 배포 파일과 저장소 대조

두 레지스트리 매니페스트는 `0.89.1`, `MIT`와 `gitHead` `83347d9dad0e9049beaa0ed77826832534af0bc2`를 기록한다. 아카이브 바이트를 각 레지스트리의 SHA-512 무결성 값과 대조했다. 아래 SHA-256은 이번에 읽은 배포본 식별자다. dui 대조 판본은 `0559353dac40cbea4e3e523e52030ef95e282468`다. 의존성은 설치하지 않았다.

| 레지스트리 | SHA-256 | 소스 | 배포 | 일치 |
| --- | --- | --- | --- | --- |
| [`@react-native/new-app-screen`](https://registry.npmjs.org/@react-native/new-app-screen/0.89.1) | `8c65f1888a93057a99568bfa0b20d9c57d39ea24f0e261686716f4a0b4e53f0c` | 9 | 9 | 9 |
| [`@react-native/popup-menu-android`](https://registry.npmjs.org/@react-native/popup-menu-android/0.89.1) | `e3acd729559cd030de05023ea782976a1868c7de7324e6a32c2284484284f470` | 31 | 29 | 28 |

[파일 대조표](../evidence/react-native/0.89.1/companion/files.tsv)에서 아카이브 경로는 패키지 폴더를 `package/`로 바꾼다. 양쪽에 존재할 때 크기와 바이트 해시를 모두 남겼다. 메뉴는 소스에만 [`index.d.ts`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/index.d.ts#L10)와 [배포 스크립트](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/scripts/prepublish-popup-menu-android.js#L39)가 있다. [Gradle 파일](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/android/build.gradle.kts#L14)은 `4`줄이 다르다. 배포본에는 카탈로그 참조 자리에 컴파일 SDK `37`, 도구 `37.0.0`, 최소 SDK `24`가 있다. 소스 프로젝트 의존성은 `com.facebook.react:react-android`로 바뀐다. 로컬 RNTester 빌드와 설치된 패키지를 비교하기 전 실제 해석 결과를 본다.

<a id="lookup"></a>

## 진입점과 타입 근거

- [시작 화면 내보내기](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/package.json#L16)는 이름 있는 [`NewAppScreen`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/index.js#L13)으로 이어진다. [인접 선언](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/index.d.ts#L12)과 [구현](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/new-app-screen/src/NewAppScreen.js#L39)에 파일 이름과 안전 여백이 모두 있다. 입력 전체를 생략하거나 정의하지 않았을 때 기본값이 적용된다. 일부 여백만 주거나 널을 넣는 경우는 이 계약 밖이다.
- [메뉴 진입점](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/package.json#L10)이 [기본 내보내기와 인스턴스 타입](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/index.js#L11)을 다시 내보낸다. 배포된 [내부 선언](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/js/PopupMenuAndroid.d.ts#L16)은 변경 가능한 배열, 필수 `onDismiss`, 정의되지 않을 수 있는 자식과 `(number) => void`의 타입 표기가 없는 매개변수 `number`가 있다. [Android Flow 선언](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native-popup-menu-android/js/PopupMenuAndroid.android.js#L33)은 읽기 전용 배열, 선택적인 닫힘 콜백, 노드, 널 대상이 가능한 참조와 숫자 선택값을 받는다. 타입 파일은 명시적 내보내기 없이 클래스 선언으로 끝난다. 모듈과 콜백 타입은 사용하는 프로젝트의 공식 컴파일러로만 확인한다.

두 패키지 모두 기본 호스트 실행을 입증하지 않는다. [격리·도구 한계](react-native-host.md#limits)를 지키며 등록·글꼴·자산·플랫폼 서비스 누락을 남긴다. 이 묶음의 실행·접근성·시각 결과는 전부 `unverified`다.
