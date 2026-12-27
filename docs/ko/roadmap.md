# dui 실행 계약과 로드맵

[English](../en/roadmap.md) · [한국어](../ko/roadmap.md) · [简体中文](../zh-CN/roadmap.md)

여기서 시작한다. 빌드 또는 저장 후 화면을 재현하고 어떤 상태와 입력이 결과를 만들었는지, 어떤 근거가 빠졌는지 설명한다. 결정은 영어 문서, 작업은 GitHub에서 관리한다. 마일스톤은 목표이며 현재 지원 범위는 별도로 검증한다.

<a id="default-pipeline"></a>
<a id="execute-built-js"></a>
<a id="compile-level"></a>
<a id="never"></a>

## 실행과 근거

1. 빌드 산출물 또는 개발자가 시작한 로컬 서버의 응답을 읽는다. 컴파일된 CSS를 사용한다. 소스 분석은 위치, 후보 상태와 표시가 명확한 정적 미리보기를 제공한다. 타입은 프로젝트의 공식 도구에서만 읽는다.

2. 고정 시각과 시드, 통제된 리소스, 취소 및 메모리·시간 제한 아래 웹 빌드를 실행한다. 현재 리비전의 성공 결과만 미리보기를 교체한다. 실패 이유를 남긴다. 카드를 채우려고 브라우저나 시뮬레이터, 에뮬레이터를 시작하지 않는다. 명시적 검증은 분리한다.

<a id="swappable-renderers"></a>
<a id="gpui-app-boundary"></a>
<a id="swiftui-screen-discovery"></a>

3. 관측한 입력마다 노드, 부분, 상태, 단위, 순서, 환경과 출처를 유지한다. Rust가 의미를 해석해 버전이 있는 공통 모델로 변환한다. 표현할 수 없는 최종값은 `unmodeledStyle`에 남긴다. `dui-layout`이 좌표와 글자 위치를 계산하고 GPUI가 그린다. SwiftUI 경로 발견은 선언만 입증한다.

4. 시작 상태, 동작, 제공된 응답과 결과 상태로 전이를 기록한다. 후보와 관측한 전이를 구분한다. 픽셀 일치만으로 상태를 합치지 않는다. 저장 시 영향받는 상태와 뷰포트를 갱신하고 뒤늦게 도착한 이전 결과는 버린다.

## 구현 기준점 `33208a58f`

웹 워커는 아직 Node를 사용하며 클라이언트는 jsdom에 의존한다. V8 내장은 전환 목표다. 네이티브 Rust 변환기는 검증 도구에 연결돼 있고 CLI 의존성에는 없다. 기존 지원표는 등록 사례를 집계한다. 실제 앱 지원 여부는 별도로 검증한다. 기준점을 바꾸면 이 사실을 재확인한다.

<a id="release-gate"></a>

## 플랫폼을 완전히 지원한 뒤에만 배포한다

**현재 배포 중단. 아직 지원 완료를 입증한 플랫폼은 없다.** 첫 대상은 Web이다. 마일스톤은 작업 계획이며 배포를 시작하지 않는다. nightly·후보·정식 배포 전에 정확히 해당 커밋을 [#2046](https://github.com/de-novo/dui/issues/2046) 기준으로 검사한다.

1. 평가 전에 공식 플랫폼 판본, 전체 공개 UI 목록, 적용 환경과 상호작용 경로를 확정한다. 제외 근거를 남긴다. 목표 달성을 위해 미지원 기능을 제외할 수 없다.
2. 모든 해당 입력·상태·단위·기본값·조합·값 유형에 규칙, 실행 예제, 회귀 근거가 필요하다. 유한 집합은 전수 검사한다. 열린 값 범위는 규칙과 경계, 잘못된 입력을 검증한다. 분모 미확정, 미지원, 대체 표시, 미관측이 남으면 통과할 수 없다.
3. 실제 프로젝트에서 배포할 CLI의 새 빌드·핫리로드·배치·그리기·상태 재생·접근성을 독립적인 원본 관측과 대조한다. 허용 오차는 검사 전에 정한다. 미해결 실패가 없어야 하며 이미 지원한 플랫폼도 재검증한다.
4. 검토한 지원표, 예제, 세 언어 문서에 근거 리비전을 명시한다. 승인 전에 설치를 검증한다. 증거가 없으면 실패하는 자동 검사를 갖춘 별도 변경을 검토하고 메인테이너가 명시적으로 승인한 뒤에만 배포를 재개한다. 배포 없는 패키징 검증은 계속할 수 있다.

<a id="v030"></a>

## v0.3.0 · 웹 실행과 검증

지원 여부를 판정하기 전에 Web 조사 범위와 비교 환경을 확정한다([#2047](https://github.com/de-novo/dui/issues/2047)). 브라우저 엔진별 차이도 포함한다([#681](https://github.com/de-novo/dui/issues/681)). 배포 판정([#2046](https://github.com/de-novo/dui/issues/2046))에는 모든 적용 사례의 독립 검토와 동일한 후보 빌드의 오프라인 설치 검증([#176](https://github.com/de-novo/dui/issues/176))이 필요하다. 데모 성공은 해당 사례만 입증한다.

먼저 [#2037](https://github.com/de-novo/dui/issues/2037)과 [#2040](https://github.com/de-novo/dui/issues/2040)을 독립적으로 진행한다. 워커 기능을 Rust로 옮기기 전에 입력을 고정하고 클라이언트·서버 결과와 실패, 자원 제한을 비교한다. 상태 전이([#1753](https://github.com/de-novo/dui/issues/1753)), 연속 저장([#1931](https://github.com/de-novo/dui/issues/1931)), 데스크톱·웹 출력([#2039](https://github.com/de-novo/dui/issues/2039))을 390×844와 1440×920에서 검증한다. 저장부터 그리기까지 중앙값과 p95, 누락 건수를 기록한다. 전환한 경로는 외부 Node 없이 작동해야 한다. 동등성을 입증한 뒤 이전 구현을 제거한다.

Rust 지원표에 안정적인 사례 ID를 추가하고([#2040](https://github.com/de-novo/dui/issues/2040)) 실행 예제를 연결한 뒤([#2041](https://github.com/de-novo/dui/issues/2041)) CI에서 일치 여부를 검사한다([#2042](https://github.com/de-novo/dui/issues/2042)). 모서리 반경, 글자 상속, 잘림, 비활성 컨트롤과 미지원 값 한 건부터 시작한다. 세 언어로 실행 명령과 예상 결과를 제공한다.

서버 연결은 [#1745](https://github.com/de-novo/dui/issues/1745)를 따른다. 사례 ID를 확정한 뒤 [#2043](https://github.com/de-novo/dui/issues/2043)에서 재생과 상태 식별을 검증한다. CLI 외부 프로세스 제거는 [#2044](https://github.com/de-novo/dui/issues/2044)에서 별도로 다룬다. 컴파일된 CSS는 [#393](https://github.com/de-novo/dui/issues/393)에서 대조한다.

<a id="v040"></a>

## v0.4.0 · Flutter 지원 검증과 웹 회귀 검사

최종 판정은 [#2048](https://github.com/de-novo/dui/issues/2048)에서 한다. 같은 커밋의 Flutter 전체 지원 근거와 Web 회귀 결과가 필요하다. 그 밖의 백로그는 확정한 플랫폼 요구 사항에 영향을 줄 때 배포를 차단한다.

공식 호스트가 노출하는 정보를 확인한다([#1495](https://github.com/de-novo/dui/issues/1495)). Flutter부터 배포 CLI에 연결한다([#2038](https://github.com/de-novo/dui/issues/2038)). 초기 상태, 상호작용, 테마 또는 글자 배율 변경을 원본과 대조한다. Flutter 전체 기준과 Web 회귀 검사를 통과해야 한다. 이후 마일스톤에서 Android Views, Compose, iOS, macOS, React Native, GPUI에서 같은 사례를 검증한다. 이후 GTK, Qt, WinUI를 개별 검증한다. 릴리스에는 명시적 승인이 필요하다.

## 변경마다 남길 근거

산출물마다 이슈와 브랜치를 하나씩 사용한다. 수정 전 담당 파일과 사례 ID, 선행 이슈와 기준 커밋을 기록한다. 규칙·테스트·예제·지원표·문서를 같은 PR에서 갱신한다. 생성기가 다루지 못하는 사례는 실행 가능한 픽스처와 누락 사유를 남긴다. 선언, 관측, 변환, 그리기, 독립 비교, 회귀 검증을 따로 기록한다. 미해결 사례와 다음 재현 절차를 남긴다.

[Architecture](../en/architecture.md) · [SDK](platform-inventory.md) · [Matrix](support-matrix.md) · [Model](source-model.md) · [Workflow](workflow.md)
