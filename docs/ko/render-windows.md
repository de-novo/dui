English | [简体中文](../zh-CN/render-windows.md) | [한국어](../ko/render-windows.md)

# Windows 렌더 어댑터: WinUI 3와 WPF

`adapters/render-windows`는 두 Windows 플랫폼 `windows-winui`와 `windows-wpf`를 위한 dui 0.4 G3 어댑터다. 스키마 v1 소스 모델을 읽어 플랫폼 공식 UI 프레임워크로 투영한다. Windows 소스 코드에서 모델을 추출하지는 않는다.

## 상태

이 변경은 macOS(`Darwin 25.5.0`, arm64)에서 작성하고 컴파일 확인했다. macOS 호스트는 두 공식 렌더러를 실행할 수 없으므로 어떤 셀도 공식 렌더러 픽셀 증명이 없다. 따라서 두 열 파일은 모두 **1,382**개 셀을 `no-official-renderer-proof` 이유로 `unsupported`로 표시한다. 지원이라고 주장하는 셀은 없다.

`windows-winui`와 `windows-wpf` 각각의 그룹별 수:

| 그룹 | 지원 | 미지원 |
|---|---:|---:|
| style | 0 | 1,357 |
| when | 0 | 5 |
| node | 0 | 1 |
| role | 0 | 9 |
| motion | 0 | 10 |
| **합계** | **0** | **1,382** |

열에 기록한 의도한 증명 환경은 Windows 11, .NET 10.0 SDK/런타임, 배율 1.0, 글자 배율 1.0이며 WinUI 증명에는 Windows App SDK 2.7.0도 필요하다. 그 환경은 여기서 사용할 수 **없었고** 픽셀 캡처도 만들지 않았다.

## 구조

| 경로 | 목적 |
|---|---|
| `src/Dui.RenderWindows.Core` | 이식 가능한 모델 리더, 스타일 해석, 식 부분집합, 레이아웃 투영, motion 투영 |
| `src/Dui.RenderWindows.Wpf` | WPF visual-tree 투영과 WPF 문자 측정 |
| `src/Dui.RenderWindows.Wpf.Capture` | 실제 Windows 머신용 WPF `RenderTargetBitmap` 캡처 명령 |
| `src/Dui.RenderWindows.WinUI` | WinUI 3 visual-tree 투영과 WinUI 문자 측정 |
| `src/Dui.RenderWindows.WinUI.Capture` | 실제 Windows 머신용 WinUI `RenderTargetBitmap` 캡처 명령 |
| `fixtures/` | 스키마 v1 렌더러 픽스처 |
| `tools/` | 셀 도출, 열 생성, 플랫폼 검증, 픽스처 생성 |
| `tools/model-validator` | 픽스처를 `dui-core`로 검사하는 작은 워크스페이스 밖 Rust 검증기 |

코어 레이아웃 투영은 모델 direction, flex 비슷한 순서와 growth, 기본 grid 트랙과 배치, block/inline/table 근사, 쓰기 방향에 따른 padding·margin, 크기 한계, 위치 지정 상자, token, inheritance, condition, unresolved placeholder, role, layer, transform 데이터를 다룬다. 이것은 구현 기반이며 지원 증명이 아니다. 정확한 브라우저 호환 flex/grid 동작, 변별 선 스타일, box-shadow 목록, backdrop blur, 정밀 문자 조판, 광학 글꼴 크기, 스크롤 동작, 플랫폼 네이티브 motion 재생, 픽셀 단정 등 플랫폼별 공백이 남아 있다.

## 명령

플랫폼 데이터 검사는 `schemas/source-model.v1.schema.json`과 `crates/dui-core/src/source_model/validate.rs`에서 전체 셀 목록을 다시 도출하고, 두 열을 `rules/render/schema.json`에 대해 검증하고, 모든 픽스처를 소스 모델 스키마와 `dui-core`로 검증한다:

```sh
node adapters/render-windows/tools/check.mts
```

스키마나 acceptance table이 바뀌면 결정적 픽스처와 열을 다시 생성한다:

```sh
node adapters/render-windows/tools/write-fixtures.mts
node adapters/render-windows/tools/write-columns.mts
node adapters/render-windows/tools/check.mts
```

모든 .NET 프로젝트를 빌드한다. Windows가 아닌 머신에서는 컴파일 확인일 뿐이다:

```sh
dotnet build adapters/render-windows/Dui.RenderWindows.slnx
```

이식 가능한 코어 스모크 테스트를 실행한다:

```sh
dotnet run --project adapters/render-windows/tests/Dui.RenderWindows.Core.Tests/Dui.RenderWindows.Core.Tests.csproj -- adapters/render-windows/fixtures/*.fixture.json
```

실제 Windows 머신에서는 캡처 명령이 공식 증명의 출발점이다. 이들은 명시적 옵트인 검증 도구이며 기본 dui 렌더 경로가 아니다:

```sh
dotnet run --project adapters/render-windows/src/Dui.RenderWindows.Wpf.Capture/Dui.RenderWindows.Wpf.Capture.csproj -- adapters/render-windows/fixtures/paint.fixture.json paint-wpf.png 390 844 1
dotnet run --project adapters/render-windows/src/Dui.RenderWindows.WinUI.Capture/Dui.RenderWindows.WinUI.Capture.csproj -- adapters/render-windows/fixtures/paint.fixture.json paint-winui.png 390 844 1
```

셀은 해당 공식 렌더러에서 390×844와 1440×920으로 픽스처를 그리고 자동화한 기하/색상 단정이 통과해야만 `supported`로 바꿀 수 있다. RGB 채널 차이는 최대 2까지 허용하고 기하는 캡처 배율에서 정확해야 한다. 그 때 열 항목은 mapping, fixture, 정확한 check 명령을 적어야 한다.
