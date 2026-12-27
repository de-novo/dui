# dui 아키텍처

[English](../en/architecture.md) | [简体中文](../zh-CN/architecture.md) | 한국어

> 번역 갱신 중. 상세 규칙과 검사 명령은 [영어 원문](../en/architecture.md)을 따른다.

<a id="rust-policy"></a>

**DUI 내부에서 Rust로 구현할 수 있는 것은 Rust로 구현한다.** 제품 코드, 런타임 동작, 어댑터, 개발 도구, 생성기, 검증, 테스트와 픽스처에 모두 적용한다. 가능한 곳에서는 Rust를 WebAssembly로 컴파일한다. 자동 생성한 바인딩을 우선한다. 호스트나 공식 도구가 다른 언어를 요구하면 해당 언어로는 진입점과 값 전달만 구현하고 이유를 PR에 기록한다. 기존 비 Rust 코드는 이전 대상이다. 기존 경로를 제거하기 전에 동등성을 검증하고 알려진 차이는 실제 플랫폼과 대조한다. 개발자 앱은 자체 빌드 산출물을 실행한다.

현재 커밋을 기준 브랜치와 비교하려면 `cargo run --locked -p dui-check -- rust-policy origin/main`을 실행한다. PR 검사는 이름 변경을 포함해 새 `.mjs` 경로를 거부한다. 검토자는 호스트 바인딩이 꼭 필요한지, Rust로 구현할 로직이 남아 있는지 확인한다.

[실행 계약](roadmap.md)은 현재 동작과 전환 목표를 구분한다. `dui-core`는 입출력 없이 같은 입력에 같은 결과를 낸다. `dui-ports`가 경계를 정의하고 CLI가 어댑터를 연결한다. `dui-layout`이 좌표와 텍스트 위치를 결정하고 GPUI는 모델을 그린다.

[결정 사항](../en/architecture.md#4-finalized-decisions-2026-11-20) · [의존성과 검사](../en/architecture.md#6-dependency-direction-and-enforcement) · [작업 절차](workflow.md)
