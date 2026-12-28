[English](../en/flutter-assets.md) | [简体中文](../zh-CN/flutter-assets.md) | 한국어

# Flutter 모바일 자산 구성과 조회

[빌드 근거](flutter-builds.md) · [이미지](flutter-images.md) · [글꼴](flutter-fonts.md) · [셰이더](flutter-shaders.md) · [Compass](flutter-compass-assets.md) · [시나리오](flutter-resource-scenarios.md)

[#1495](https://github.com/de-novo/dui/issues/1495)와 [#2048](https://github.com/de-novo/dui/issues/2048)의 기준은 Flutter 3.50.4 `fd84ba6db81a704a5cc59ea539c3ecc244c930b3`다. 앱 변형, 패키지 그래프, 빌드 입력을 함께 보존한다. 선언 키, 매니페스트 항목, 전달된 바이트, 해석된 제공자, 디코딩된 프레임, 페인팅 결과에는 각각 근거가 필요하다. 이번 조사에서 앱 번들은 빌드하지 않았다.

## 선언에서 포함 판정까지

| 결정 | 고정 판본 동작과 대조 |
| --- | --- |
| [`pubspec.yaml`](https://docs.flutter.dev/tools/pubspec) · [`AssetsEntry`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/flutter_manifest.dart#L828) | 문자열 경로나 `path`가 있는 맵이며 `flavors`, `platforms`, `transformers`는 선택 사항이다. 출처 패키지, 경로 표기, 선언 목록과 유효 집합을 보존한다. 빈 필터는 모두 허용한다. [유효성 검사](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/flutter_manifest.dart#L912)와 포함 판정을 따로 확인한다. |
| [디렉터리](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L1244) · [변형](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L1665) | 끝 슬래시는 직속 파일을 포함한다. 배율 하위 폴더에서 같은 파일명의 변형이 추가될 수 있다. 일반 중첩 폴더는 자체 항목이 필요하다. 디렉터리만 선언하고 기본 파일이 없으면 열거할 직속 파일이 없을 수 있다. [명시한 파일](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L555)은 변형만 있어도 가능하다. 일반 경로에서 파일과 변형이 모두 없으면 실패한다. |
| [패키지](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L423) · [해석](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L1464) | 해석한 패키지 설정과 의존성 종류를 확인한다. 개발 전용 의존성은 기본적으로 건너뛴다. 패키지 항목에는 `packages/<package>/` 접두사가 붙는다. 명시적 패키지 경로는 패키지 라이브러리 루트를 통해 해석될 수 있다. 이 분기를 택하기 전에 앱 로컬 파일 존재를 확인한다. |
| [플레이버와 플랫폼](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L1594) · [테스트 대상](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/commands/test.dart#L887) | 플레이버 집합이 비어 있지 않으면 일치하는 플레이버를 선택해야 한다. 모바일 플랫폼 필터는 OS 이름을 검사한다. `TargetPlatform.tester`는 목록과 무관하게 플랫폼 검사를 통과한다. 테스트 명령은 개발용 자산도 요청한다. 대상 앱에 없는 파일을 사용한 테스트도 통과할 수 있다. |
| [겹침](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L1362) · [셰이더](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L1100) | 같은 항목 URI의 서로 다른 플레이버 집합은 필터링 전에 실패할 수 있다. 셰이더가 자산으로도 선언되거나 자산 디렉터리 접두사에 포함되면 둘 다 선택될지 판단하기 전에 이 검사를 통과하지 못한다. [훅 출력 충돌](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L541)도 따로 확인한다. |

## 플랫폼과 플레이버 대조


파일이 있고 선언 충돌이 없는 일반 파일 하나에 소스 조건을 적용한다. `*`는 빈 필터다. 마지막 행 외에는 동일한 패키지 그래프를 가정한다. 변환과 전달 전의 포함 후보를 계산한 결과다.

| `flavors` | 선택 | `platforms` | 의존성 | Android | iOS | `tester` |
| --- | --- | --- | --- | --- | --- | --- |
| `*` | `∅` | `*` | `main` | 1 | 1 | 1 |
| `red` | `∅` | `*` | `main` | 0 | 0 | 0 |
| `red` | `blue` | `*` | `main` | 0 | 0 | 0 |
| `red` | `red` | `ios` | `main` | 0 | 1 | 1 |
| `red` | `red` | `android` | `main` | 1 | 0 | 1 |
| `*` | `red` | `linux` | `main` | 0 | 0 | 1 |
| `red` | `red` | `*` | `dev` | 0 | 0 | 1 |

1은 포함 가능, 0은 제외다. 후보마다 앱 출력과 [테스트 캐시](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/commands/test.dart#L940)를 독립 확인한다. 캐시 플레이버, SDK, 의존성 추가·삭제, 변환 바이트, 패키지 버전을 포함한다. 타임스탬프나 기존 출력만으로 최신성을 입증할 수 없다.

## 파일과 변환

| 단계 | 남는 값 |
| --- | --- |
| [빌드 대상](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/targets/assets.dart#L137) · [변환 순서](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/build_system/tools/asset_transformer.dart#L73) | [`package`와 `args`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/flutter_manifest.dart#L1003)의 순서, 빌드 모드, [변환](https://docs.flutter.dev/ui/assets/asset-transformation)별 입출력 해시를 기록한다. 일반 파일은 복사하거나 변환할 수 있다. 글꼴은 일부만 포함될 수 있고 셰이더는 컴파일 전 변환될 수 있다. 출력이 없으면 미확인으로 둔다. 분석에서 빠진 사실을 채우려고 프로젝트 변환기를 실행하지 않는다. |
| [`AssetsEntry`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/flutter_manifest.dart#L978) · [`AssetBundleEntry`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L165) | 변경 감지에 영향을 줄 수 있는 소스 차이가 있다. 전자는 동등성에서 URI, 플레이버 집합, 플랫폼 집합을 비교하지만 해시에는 변환기도 포함한다. 후자는 설정 동등성에서 변환기 순서를 비교한다. 이름이 같아도 변환기 순서를 보존한다. 특정 재빌드의 오래된 출력 재사용 여부는 미검증이다. |
| [`AssetManifest.bin`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L956) · [지연 구성요소](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L924) | 도구는 일반·지연 변형 목록을 모으고 기본 경로를 정렬하며 URI 경로를 디코딩한 뒤 `StandardMessageCodec`으로 맵을 인코딩한다. 각 항목은 `asset`과 선택적 `dpr`을 가진 변형을 가리킨다. 전달된 구성요소와 파일을 따로 기록한다. 이 모바일 경로에서 [이전 JSON 매니페스트](https://docs.flutter.dev/release/breaking-changes/asset-manifest-dot-json)는 입력으로 쓰지 않는다. |
| [`FontManifest.json`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L653) · [프레임워크 항목](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L626) | 선언 글꼴 파일에는 [별도 존재 검사](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_tools/lib/src/asset.dart#L1160)가 있다. 프레임워크 글꼴과 셰이더는 기본 변형 목록과 별개로 번들 항목 맵에 들어간다. 매니페스트 열거와 독립적으로 글꼴 패밀리와 실제 파일 경로를 대조한다. |

## 조회와 캐싱

| 조회 | 보존할 근거 |
| --- | --- |
| [`DefaultAssetBundle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7092) · [`rootBundle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/asset_bundle.dart#L381) | 컨텍스트 조회는 상속된 번들을 선택하거나 루트로 돌아간다. 루트 직접 조회는 하위 트리의 대체 번들을 무시한다. [네트워크 번들](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/asset_bundle.dart#L146)은 네트워크 금지 조건에서 별도 제공된 바이트가 필요하다. |
| [`PlatformAssetBundle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/asset_bundle.dart#L326) · [`loadBuffer`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/asset_bundle.dart#L349) | 논리 키와 `flutter/assets`로 보낸 인코딩 경로를 기록한다. 모바일 버퍼 로드는 `ImmutableBuffer.fromAsset`을 직접 거칠 수 있다. 디버그 테스트는 채널 경로를 강제할 수 있다. 응답 부재, 빈 파일, 디코더 실패를 구분한다. |
| [`AssetManifest`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/asset_manifest.dart#L101) · [SDK 기대값](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/test/services/asset_manifest_test.dart#L56) | 모바일 리더는 이진 데이터를 디코딩하고 키별로 필요할 때 변환한다. 없는 키는 널을 반환한다. 콘텐츠 해시를 제거한 뒤 기본 항목이 일치할 수도 있다. 변환된 키는 두 번째 맵으로 이동한다. `listAssets`는 포함 여부로 비교하고 변형 목록별 순서는 보존한다. |
| [`loadString`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/asset_bundle.dart#L91) · [`CachingAssetBundle`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/asset_bundle.dart#L191) | 모바일에서 51,200바이트 미만이면 UTF-8을 직접 디코딩한다. 51,200 이상은 `compute`를 쓴다. Compass JSON 파일 두 개 모두 이 경계를 넘는다. 문자열 캐시 기본값은 참이다. 캐시를 건너뛴 읽기와 명시적 제거를 대조한다. 구조화 데이터와 이진 파싱은 키별 [독립 캐시](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/asset_bundle.dart#L262)를 쓴다. 파싱 실패 후 재시도를 확인한다. |

dui에서는 선택 패키지, 논리 키, 번들 범위, 대상 설정, 변형 경로, 실제 바이트 해시, 디코더와 프레임을 소스에서 결과까지 연결한다. 의존성, 지연 전달, 변환이나 데이터가 빠지면 미해결로 둔다. 식별, 출처, 가용성은 [모델 스타일](flutter-model.md)과 [렌더 판정](flutter-traces.md)에서 독립적이다.
