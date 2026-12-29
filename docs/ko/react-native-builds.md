[English](../en/react-native-builds.md) | [简体中文](../zh-CN/react-native-builds.md) | 한국어

# React Native 모바일 빌드 근거

[UI 지도](react-native-ui.md) · [Android](#android) · [iOS](#ios) · [소스맵](#join) · [관측 한계](react-native-host.md)

[React Native `0.89.1`](react-native-entry.md#inputs)과 그 [공식 판본](https://github.com/react/react-native/tree/83347d9dad0e9049beaa0ed77826832534af0bc2)을 기준으로 삼았다. 같은 파일명에 JS 또는 Hermes 바이트코드가 담길 수 있다. 실제 진입점, 명령, 플랫폼, 디버그 설정, 의존성 잠금, Metro 구성, 엔진과 산출물 해시를 기록한다. 패키지의 번들로 실행 입력을 식별할 수 있지만 마운트된 화면을 알 수는 없다. 이번에는 프로젝트를 빌드하지 않았다.

<a id="android"></a>

## Android 빌드 변형과 생성 파일

[플러그인 개요](https://reactnative.dev/docs/react-native-gradle-plugin)를 고정된 스크립트와 함께 읽는다. 선택한 모듈의 빌드 디렉터리에서 `<variant>` 자리에 실제 변형 이름을 쓴다. 로컬 [APK 또는 AAB](https://developer.android.com/build/building-cmdline)의 식별 정보는 기기별 설치 패키지 집합과 구분해 수집한다.

| 결정 | 이 판본의 근거 | 구분해야 할 실패 |
| --- | --- | --- |
| [진입점](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/gradle-plugin/react-native-gradle-plugin/src/main/kotlin/com/facebook/react/utils/PathUtils.kt#L68) | `ENTRY_FILE`, 설정한 `entryFile`, 존재하는 `index.android.js`, `index.js` 순이다. | 루트나 진입점에 따라 앱이 달라진다. 작업이 사용한 설정을 본다. |
| [디버그 가능 변형](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/gradle-plugin/react-native-gradle-plugin/src/main/kotlin/com/facebook/react/ReactExtension.kt#L105) | 기본값은 `debug`와 `debugOptimized`다. [작업 조건](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/gradle-plugin/react-native-gradle-plugin/src/main/kotlin/com/facebook/react/TaskConfiguration.kt#L51)은 대소문자 구분 없이 이름을 비교한다. | 제외된 변형은 Metro에 의존할 수 있다. 내장 JS 부재만으로 UI가 없다고 판단할 수 없다. 사용자 정의 변형은 별도 확인한다. |
| [번들과 리소스](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/gradle-plugin/react-native-gradle-plugin/src/main/kotlin/com/facebook/react/TaskConfiguration.kt#L29) | `generated/assets/react/<variant>`와 `generated/res/react/<variant>`다. [작업](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/gradle-plugin/react-native-gradle-plugin/src/main/kotlin/com/facebook/react/TaskConfiguration.kt#L65)은 `dev=false`를 요청하고 [두 결과를 연결](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/gradle-plugin/react-native-gradle-plugin/src/main/kotlin/com/facebook/react/TaskConfiguration.kt#L90)한다. | 밀도와 로캘 선택, 글꼴 부재, 이미지 대안을 본다. [`index.android.bundle`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/gradle-plugin/react-native-gradle-plugin/src/main/kotlin/com/facebook/react/ReactExtension.kt#L76) 이름은 바꿀 수 있다. |
| [변형별 Hermes](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/gradle-plugin/react-native-gradle-plugin/src/main/kotlin/com/facebook/react/TaskConfiguration.kt#L44) | [컴파일 단계](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/gradle-plugin/react-native-gradle-plugin/src/main/kotlin/com/facebook/react/tasks/BundleHermesCTask.kt#L98)가 `.hbc`를 원래 번들 위치로 옮긴다. 기본 [옵션](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/gradle-plugin/react-native-gradle-plugin/src/main/kotlin/com/facebook/react/ReactExtension.kt#L127)에 `-O`와 `-output-source-map`이 있다. | 원래 Metro 결과가 있으면 보존한다. 대체된 경로는 이름만 보고 JS로 읽지 않는다. |
| [맵](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/gradle-plugin/react-native-gradle-plugin/src/main/kotlin/com/facebook/react/tasks/BundleHermesCTask.kt#L126) | `intermediates/sourcemaps/react/<variant>` 아래의 `.packager.map`과 `.compiler.map`을 본다. 출력 옵션이 있으면 [합성](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/gradle-plugin/react-native-gradle-plugin/src/main/kotlin/com/facebook/react/tasks/BundleHermesCTask.kt#L108) 대상은 `generated/sourcemaps/react/<variant>`다. | Hermes를 쓰지 않으면 패키저 맵을 최종 경로로 보낸다. 컴파일러 옵션을 빼면 합성이 빠질 수 있다. 해시와 형식이 일치하는지 확인한다. |
| [코드 생성](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/gradle-plugin/react-native-gradle-plugin/src/main/kotlin/com/facebook/react/ReactPlugin.kt#L196) | `generateCodegenSchemaFromJavaScript`와 `generateCodegenArtifactsFromSchema`가 `generated/source/codegen`을 쓴다. [`schema.json`, `java`와 `jni`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/gradle-plugin/react-native-gradle-plugin/src/main/kotlin/com/facebook/react/tasks/GenerateCodegenArtifactsTask.kt#L44)를 확인한다. | 라이브러리가 제공한 생성 파일과 제외 조건을 확인한다. 명령 스키마만으로 관리자의 명령 수신을 확정할 수 없다. |


<a id="ios"></a>

## iOS 빌드 단계와 앱 리소스

스킴, 구성, 대상 SDK, 아키텍처, 의존성 방식과 [아카이브 식별 정보](https://developer.apple.com/documentation/xcode/distributing-your-app-for-beta-testing-and-releases)를 기록한다. 선택한 앱 리소스를 살핀다. 아카이브와 내보낸 패키지의 기록을 나눈다. `main.jsbundle`이 있다는 이유만으로 실제 로드한 스크립트를 추정하지 않는다.

1. [번들 조건](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/scripts/react-native-xcode.sh#L30). `SKIP_BUNDLING`이 먼저 종료시킨다. 디버그 구성에서 시뮬레이터 분기는 `FORCE_BUNDLING`이 없으면 건너뛴다. 실기기 분기는 `DEV=true`로 번들을 만들 수 있다. 디버그 분기 밖의 비어 있지 않은 구성은 `DEV=false`를 쓴다. 스크립트 조건만 읽었고 시뮬레이터와 기기를 사용하지 않았다.
2. [진입점](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/scripts/react-native-xcode.sh#L67). 지정한 `ENTRY_FILE`이 우선한다. 없으면 첫 인수와 비어 있지 않은 `index.ios.js`, `index.js` 사이의 기본 선택을 확인한다. [CLI 재정의](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/scripts/react-native-xcode.sh#L113), 기본값이 `main`인 [`BUNDLE_NAME`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/scripts/react-native-xcode.sh#L125), 대상 플랫폼과 [번들·자산 위치](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/scripts/react-native-xcode.sh#L182)를 남긴다.
3. [엔진과 맵](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/scripts/react-native-xcode.sh#L195). `USE_HERMES=false`이면 번들을 복사한다. 컴파일러 경로는 앱 리소스 위치에 바이너리를 쓴다. 실제 [컴파일러 위치](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/scripts/react-native-xcode.sh#L80)를 남긴다. [`SOURCEMAP_FILE`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/scripts/react-native-xcode.sh#L145)이 비어 있지 않아야 맵을 출력한다. Hermes를 쓰면 [합성 단계](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/scripts/react-native-xcode.sh#L209)에서 중간 맵을 지울 수 있다. 최종 맵과 컴파일러 식별 정보를 보존한다.
4. [자산](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/scripts/xcode/asset-catalog.sh#L25). [`RNAssets.bundle/Assets.car`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/scripts/xcode/asset-catalog.sh#L75)를 찾기 전에 `RCTUseAssetCatalog`와 해당 이미지가 있는지 확인한다. 개별 리소스의 선택 배율과 식별 정보도 따로 확인한다. 구성 변경 전 캐시가 남아 잘못 성공할 수 있다.
5. [CocoaPods 경로](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/scripts/react_native_pods.rb#L29). 해당 설정을 쓰면 `build/generated/ios/ReactCodegen`과 `build/generated/ios/ReactAppDependencyProvider`를 확인한다. 실제 생성·링크 결과를 [코드 생성 선언](https://reactnative.dev/docs/the-new-architecture/using-codegen)과 [등록한 뷰 이름](react-native-views.md#names)에 대조한다. 별도로 지정한 출력은 나눠 보존한다.

<a id="join"></a>

## 원본과 연결하는 조건

플랫폼별로 [Metro 출력 옵션](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/community-cli-plugin/src/commands/bundle/buildBundle.js#L93), [Hermes 모드](https://reactnative.dev/docs/hermes), 소스 판본, 의존성 해시와 [맵 합성](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/scripts/compose-source-maps.js#L14)을 기록한다. 관측한 번들 위치를 옮기기 전에 [일치하는 릴리스 맵](https://reactnative.dev/docs/debugging-release-builds)을 확인한다. 원본 경로와 행·열, 누락 소스와 모호성을 남긴다. 심볼 복원으로 코드 위치를 찾을 수 있다. 특정 마운트 인스턴스까지 연결하려면 관측한 표면, 노드, 상태와 시점도 필요하다.

**RN49**. 식별한 릴리스 산출물과 그 맵을 짝지은 뒤 맵만 이전 빌드의 파일로 바꾸고 다음에는 맵을 뺀다. 이 두 경우 원본 위치를 물려주지 않는다. 올바른 쌍을 복원한다. 같은 렌더 함수에서 나온 두 행으로 반복해 위치만으로 행을 식별할 수 없는지 확인한다. 민감한 번들 내용은 빼고 비식별화한 식별자와 해시를 남긴다.
