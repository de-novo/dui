# dui 작업 흐름

[English](../en/workflow.md) | [简体中文](../zh-CN/workflow.md) | 한국어

> 이 문서는 [영어 원문](../en/workflow.md)의 한국어 번역이다. 내용이 다르면 영어가 기준이다.

> 상태: 2026-11-20 결정 · `de-novo/dui`에서 일이 GitHub를 거쳐 가는 방식의 기준 문서. 코드 구조: [아키텍처](architecture.md). 제품 설계: [실행 계약](roadmap.md).

이 문서는 dui가 GitHub Discussions, Issues, Labels, Milestones, Projects 보드, PR을 어떻게 쓰는지 정한다. 도구마다 한 종류의 정보를 맡는다. 다른 곳은 복사하지 않고 링크한다.

## 1. 무엇을 어디에 두나

| 정보 | 기준 | 다른 곳 |
|---|---|---|
| 제품 정의, 스펙, 원칙 | 문서: [실행 계약](roadmap.md), [아키텍처](architecture.md), [지원 프레임워크](supported-frameworks.md) | 링크만 |
| 용어와 번역 | [용어집](../i18n.md) | 용어만 쓰고 다시 정의하지 않는다 |
| 결정 | 결정을 적은 영어 문서의 절, "decided YYYY-MM-DD" 표시 | 링크만 |
| 열린 질문과 제안 | Discussions | 문서나 이슈에서 링크, 끝나면 닫는다 |
| 일 하나와 완료 기준 | Issue | PR 본문에 `Closes #N` |
| 버전 범위와 목표 | Milestone (목표 1~3줄 + 목표 문서 절 링크) | 이슈의 마일스톤 필드만 |
| 진행 상태 | Projects 보드 `Status` 필드 | 라벨이나 이슈 본문에 쓰지 않는다 |
| 분류 | Labels | 글로 옮겨 적지 않는다 |
| 바뀐 내용과 증거 | PR 본문 | 이슈에는 PR 링크만 |
| 릴리스 기록 | CHANGELOG와 GitHub Releases | 고쳐 쓰지 않는다 |

채팅 메시지와 봇 메모는 기준이 아니다. 중요한 것은 24시간 안에 문서, Discussion, 이슈로 옮긴다. 채팅에서 승인된 결정은 PR 본문에 승인 원문과 날짜를 인용한다.

## 2. 흐름

```mermaid
flowchart LR
  I([Idea]) --> D[Discussion<br/>Ideas or RFC]
  D -->|needs a decision| R[RFC conclusion<br/>written into the English doc]
  D -->|work is clear| IS[Issue<br/>one task + done criteria]
  R --> IS
  IS --> M[Milestone + board<br/>Status: Todo]
  M --> B[Branch + commits<br/>signed off]
  B --> PR[PR<br/>Closes #N + evidence]
  PR -->|checks pass, no conflicts,<br/>no review blockers| MG([Merge<br/>issue closes, Status: Done])
```

1. **아이디어나 질문.** `Ideas`에 Discussion을 연다.
2. **결정이 필요함.** `RFC`로 옮기거나 처음부터 RFC로 연다. RFC에는 선택지와 추천안을 적는다.
3. **결정됨.** 그 주제를 맡은 영어 문서에 결론을 적는다(같은 PR에서 zh-CN, ko 파일도, §7 참고). Discussion에 PR을 링크하고 닫는다.
4. **할 일이 정해짐.** 완료 기준을 넣어 이슈를 연다. Discussion과 문서 절을 링크한다. 스펙을 이슈에 복사하지 않는다.
5. **계획.** 이슈에 라벨(§4), 마일스톤(§5)을 달고 보드(§6)에 올린다.
6. **구현.** 브랜치 하나, PR 하나, 목적 하나. PR이 이슈를 닫는다.
7. **머지.** 이슈가 닫히고 보드는 `Done`으로 간다.

결정이 필요 없는 작은 변경은 Discussions를 건너뛴다: 이슈 → PR.

## 3. Discussions

카테고리는 두 개만 쓴다. GitHub 기본 카테고리(Announcements, General, Q&A, Show and tell, Polls)는 쓰지 않는다.

| 카테고리 | 용도 | 끝나는 때 |
|---|---|---|
| `Ideas` | 아직 할 일로 정해지지 않은 제안, 열린 질문, dui 사용 질문 | 할 일이 분명해지면 → 이슈를 열고 서로 링크하고 닫는다. 결정이 필요하면 → `RFC`로 옮긴다 |
| `RFC` | 결정이 필요한 주제: 설계, 아키텍처, 지원 스택, 정책 | 맡은 문서에 PR로 결론을 적고, PR을 링크하고 닫는다 |

| 템플릿 | 칸 | 필수 |
|---|---|---|
| `Ideas` | 한 줄 요약 | 예 |
| | 하고 싶은 것 | 예 |
| | 관련 문서 링크 | 있으면 |
| `RFC` | 배경 | 예 |
| | 선택지 (각각 장단점 한 줄) | 예 |
| | 추천안과 이유 | 예 |
| | 관련 문서 링크 | 있으면 |

- RFC 템플릿에는 "결론" 칸이 없다. 결론은 문서에만 둔다. Discussion 본문을 결론으로 고쳐 쓰지 않는다.
- Discussions는 진행 추적, 할 일 목록, 스펙 본문, 공지에 쓰지 않는다.
- Discussions는 영어, 간체 중국어, 한국어 중 아무 언어로 써도 된다. 결론은 영어로 먼저 쓴다.

## 4. 이슈와 라벨

### 4.1 이슈

이슈 하나 = 할 일 하나 + 완료 기준.

| 규칙 | 내용 |
|---|---|
| 본문 | 체크리스트로 된 완료 기준, 구현하는 문서 절 링크 |
| 이슈가 아닌 것 | 아이디어와 열린 질문(→ Discussions), 상태 메모(→ 보드), 완료 기준 없는 QA·메타·에픽 이슈 |
| 필수 | type, priority, area, platform 라벨 각 1개; 마일스톤; 보드에 올림 |
| 부모·서브 이슈 | 한 일에 PR이 여러 개 필요할 때만. 부모도 자기 완료 기준이 있다. 한 단계까지. 부모와 서브는 한 마일스톤 안에서 닫힌다 |
| 언어 | 모든 기여자가 읽을 수 있게 영어 |
| 닫기 | `duplicate`·`wontfix` 라벨 대신 GitHub 닫힘 사유(completed, not planned, duplicate)를 쓴다. "Not planned"는 이유나 링크를 남긴다 |
| 막힘 | 추측하지 않는다. `needs-decision`을 붙이고 질문과 추천안을 이슈에 남긴다 |

[작업 양식](../../.github/ISSUE_TEMPLATE/task.md)에 기준점, 선행 작업, 담당 파일, 사례 ID와 검증 명령을 기록한다. 시작 전 보드를 확인한다. 공통 스키마나 생성기는 한 담당자가 변경을 조율한다. [PR 양식](../../.github/pull_request_template.md)으로 근거와 남은 과제를 인계한다.

### 4.2 라벨

라벨은 분류만 한다. 상태와 릴리스는 라벨로 표시하지 않는다.

| 묶음 | 값 | 이슈당 |
|---|---|---|
| type | `bug` `feature` `refactor` `chore` `docs` | 1 |
| priority | `P0` `P1` `P2` | 1 |
| area | 아래 8개 | 1 |
| platform | `platform:web` `platform:flutter` `platform:react-native` `platform:ios` `platform:android` `platform:desktop` `platform:shared` | 1 |
| 보조 | `needs-decision` `blocked` | 0~1, 풀리면 뗀다 |

이슈와 PR마다 플랫폼 라벨을 하나씩 붙인다. 데스크톱 앱 입력은 `platform:desktop`, 공통 엔진·뷰어·도구는 `platform:shared`로 분류한다. 버전 범위는 마일스톤으로 표시한다.

**type** — 여러 개에 해당하면 이 순서에서 앞선 것을 고른다:

| 라벨 | 뜻 |
|---|---|
| `bug` | 문서와 다르게 동작한다 |
| `feature` | 사용자(사람 또는 AI 에이전트)가 볼 수 있는 동작을 더하거나 바꾼다. CLI·MCP 출력, 기본값, 문구 포함 |
| `refactor` | 동작은 같고 구조나 이름이 바뀐다 |
| `chore` | 제품 코드 밖: 빌드, CI, 의존성, 릴리스, 레포 관리, 테스트만 추가 |
| `docs` | 문서만. 코드와 문서를 함께 바꾸는 PR은 코드 쪽 type |

**priority**

| 라벨 | 뜻 |
|---|---|
| `P0` | 다른 일을 멈춘다: `main` 고장, 보안·비밀 유출, 열린 마일스톤이 막힘. 메인테이너만 붙인다. 다른 사람은 제안만 한다 |
| `P1` | 지금 마일스톤의 완료 기준에 필요하다 |
| `P2` | 그 밖의 모든 것 |

크기와 난이도는 우선순위가 아니다.

**area** — 이슈당 하나, [아키텍처 §5](../en/architecture.md#5-workspace)의 단위에 대응한다. 최대 8개. area 추가나 변경은 결정(RFC)이다.

| 라벨 | 범위 |
|---|---|
| `area:core` | `dui-core`: model, pipeline, 규칙 엔진, session(Decider), 해시 |
| `area:ports` | `dui-ports`: `TypeOracle`, `Host`, `Renderer` 계약 |
| `area:adapters` | `crates/adapters/*`와 `packages/ts-sidecar`: 언어·호스트·렌더러 어댑터 |
| `area:app` | `dui-app`과 `dui`: 효과 실행기, 캐시, CLI, MCP 서버, 캔버스 서버 |
| `area:rules` | `rules/` 팩과 스키마, `stacks.toml`, `fixtures/` |
| `area:canvas` | GPUI 뷰어(`adapters/render-gpui`, `apps/desktop`)와 `packages/schemas` |
| `area:docs` | `docs/`, README, `CONTRIBUTING.md`, `AGENTS.md` |
| `area:tooling` | `tools/check`, CI 워크플로, 라이선스·의존성 검사, Renovate 설정 |

다른 라벨은 쓰지 않는다. `documentation`, `enhancement`, `question`, `duplicate`, `wontfix`, `invalid` 같은 GitHub 기본 라벨도 포함이다. 옛 라벨 삭제는 되돌릴 수 없으므로 메인테이너 승인이 필요하다(§8).

### 4.3 이슈를 최신으로 유지하기

2026-12-30 결정. dui는 오픈소스이며 이슈를 기준으로 일한다.

- 작은 변경과 에이전트 작업을 포함해 이슈 없이 일을 시작하지 않는다. 모든 PR은 `Closes #N` 또는 `Refs #N`으로 이슈를 밝힌다.
- 이슈가 공개 기록이다. 계획, 결정과 이유, 측정 결과, 남은 과제를 이슈에 남긴다. 채팅과 에이전트 스레드는 기여자가 볼 수 없다.
- 비공개 경로, 장비 이름, 비용, 계정 정보는 이슈에 적지 않는다.

다른 것을 읽지 않은 사람도 이슈만 보고 일을 이어갈 수 있어야 한다. 아래 일이 생기면 그 일을 한 사람이 바로 이슈를 고친다. 하루가 끝날 때까지 미루지 않는다.

| 언제 | 고칠 것 |
|---|---|
| 일을 시작하거나 담당이 바뀔 때 | 보드 상태, 그리고 담당자 지정 또는 작업을 맡았다는 댓글. 기준점과 완료 기준이 현재 `main`에서도 맞는지 확인한다 |
| 범위, 순서, 방법이 바뀔 때 | 지금 유효한 내용만 남도록 이슈 본문을 고친다. 무엇이 왜 바뀌었는지 날짜와 함께 댓글로 남기고, 메인테이너가 정했으면 그 말을 인용한다 |
| 어떤 결정이 다른 이슈의 계획을 대체할 때 | 두 이슈를 서로 링크한다. 대체된 이슈는 이유를 적고 보류하거나 닫는다 |
| PR을 열 때 | 전체를 끝내면 `Closes #N`, 일부면 `Refs #N`. 보드 상태는 `In progress`로 둔다 |
| PR이 머지될 때 | 그 PR이 증명한 완료 기준에 PR 링크와 함께 체크한다. 모두 충족하면 닫고, 아니면 다음 단계를 적는다 |
| 맡은 일 밖의 문제를 찾았을 때 | 재현 방법을 담아 별도 이슈를 연다. 지금 이슈의 범위를 넓히지 않는다 |
| 우선순위가 바뀔 때 | priority 라벨과 마일스톤을 함께 바꾼다 |

- **고정 이슈**: 최대 3개. 현재 계획과 진행 중인 가장 큰 작업을 둔다. 닫히면 lead가 고정을 푼다.
- **정기 확인**: 예정된 상황 보고 전에 lead가 지난 보고 이후의 열린 PR, 머지된 PR, 메인테이너의 결정을 이슈, 마일스톤, 보드와 비교해 다른 점을 고친다. 고치지 못한 것은 보고에 적는다.
- **오래 유지할 규칙**은 지금처럼 맡은 문서에 적는다(§1). 이슈에는 링크만 둔다.

## 5. 마일스톤과 버전

[모듈 경계와 버전](modules.md)

마일스톤 하나 = 버전 하나. 이름은 `vX.Y.Z`만 쓴다. 설명에는 목표 1~3줄과 문서의 목표 절 링크를 둔다.

| 규칙 | 내용 |
|---|---|
| 열린 마일스톤 | 최대 2개: 지금과 다음 |
| 마감일 | 메인테이너가 정한 경우만. 마감을 넘기면 남은 이슈를 다음 마일스톤으로 옮기고 닫는다 |
| 버전 | 현재와 다음 마일스톤만 연다. 이후 작업은 해당 버전을 열 때까지 다음 마일스톤의 P2 백로그에 둔다. [플랫폼 순서](roadmap.md#visual-priority)에 따라 배정한다. 번호를 재사용할 때는 종료된 마일스톤 이름 앞에 보관 표시를 붙여 기록을 유지한다. |
| 채널 | nightly `vX.Y.Z-nightly.YYYYMMDD.N` → 릴리스 후보 `vX.Y.Z-rc.N` → 정식 `vX.Y.Z` |
| 태그 | [플랫폼 검증 기준](roadmap.md#release-gate)에 따라 모든 제품 배포를 중단한다. 기존 승인 요건도 적용한다. |
| 릴리스 노트 | 그 마일스톤에서 머지된 PR로 만든다. 지난 CHANGELOG 항목과 Releases는 고치지 않는다 |

홈페이지와 소스 설치기는 공개된 안정 태그 중 가장 높은 버전을 사용하며, 안정 태그가 없으면 `main`을 사용한다. 릴리스 태그는 해당 커밋의 Cargo 워크스페이스 버전과 일치해야 한다. 태그 없는 체크아웃은 `X.Y.Z-dev+<commit>`과 null인 `tag`를, 소스 아카이브는 `X.Y.Z-dev`를 표시한다. 개발 빌드는 같은 버전의 안정 태그가 나오면 업데이트할 수 있다. 세 언어의 변경 이력에 출시 전 내용을 `## [Unreleased] — vX.Y.Z` 아래 기록한다. 승인된 태그를 게시한 뒤 해당 내용을 날짜가 있는 릴리스 항목으로 옮기고 Unreleased 비교 링크를 갱신한다.

`.github/workflows/release.yml`은 수동 패키지 검사만 수행한다. 배포 파일을 게시하거나 Homebrew를 갱신하지 않는다.

## 6. Projects 보드

레포에 보드 하나. 진행 상태는 `Status` 필드에만 둔다.

```mermaid
stateDiagram-v2
  [*] --> Todo: issue planned
  Todo --> InProgress: work starts
  InProgress --> Done: PR merged, criteria met
  Done --> [*]
```

| 규칙 | 내용 |
|---|---|
| Status 값 | `Todo`, `In progress`, `Done`. PR이 열린 이슈는 `In progress`로 두며, 리뷰 상태는 연결된 PR에서 본다. 막힘은 상태가 아니라 `blocked` 라벨 |
| 뷰 | 마일스톤별, area별, `needs-decision`. 뷰는 늘려도 되고 보드는 늘리지 않는다 |
| 추가 필드 | 없음 |
| 이슈 | 열린 이슈는 모두 보드에 있다. 이슈 본문에 상태를 쓰지 않는다 |

## 7. PR

```mermaid
flowchart LR
  A[Branch from main] --> B[Commits with<br/>Signed-off-by]
  B --> C[PR: Closes #N<br/>checks + evidence]
  C --> D{Checks pass?<br/>No conflicts?<br/>No review blockers?}
  D -->|yes| E([Merge])
  D -->|no| B
```

**브랜치와 커밋**

| 규칙 | 내용 |
|---|---|
| 브랜치 | `feat/`, `fix/`, `refactor/`, `chore/`, `docs/` + 짧은 이름. 대상은 `main` |
| 커밋 | Conventional Commits(`feat:`, `fix:`, `docs:` …), 모두 `git commit -s`로 서명([DCO](../../CONTRIBUTING.md#1-sign-off-every-commit-dco)). 서명 없는 커밋은 머지할 수 없다 |
| 머지 방식 | squash가 아닌 merge commit. 원래 커밋마다 서명이 남게 한다 |

**PR 본문**

| 칸 | 내용 |
|---|---|
| 요약 | 무엇을 왜 바꿨는지 1~3줄 |
| 연결 | `Closes #N`; 따르는 문서 절이나 RFC |
| 검사 | 해당하는 검사(아래)와 결과 |
| 증거 | 동작 변경은 렌더 이미지나 CLI·MCP 출력 |
| 문서 | 바꾼 문서, 또는 "문서 변경 없음"과 이유 |
| 승인 | 되돌릴 수 없는 단계가 있으면 메인테이너 승인 원문과 날짜 |

**해당하는 검사** — [아키텍처 §6.2](../en/architecture.md#62-automated-checks-ci-fails-on-any-violation)의 CI 검사: 워크스페이스 lint, 코어 순수성, `npm run check:deps`, `npm run check:licenses`, `npm run support:matrix -- --check` 최신 여부, 픽스처. crate 소스, Cargo 매니페스트 또는 Rust 빌드와 테스트가 읽는 다른 입력이 바뀌면 `Rust workspace tests` 워크플로가 `cargo test --locked --workspace`를 실행한다. 이 실행은 건드린 crate의 테스트와 `insta` 스냅샷, 그리고 모든 `dui` 통합 테스트 target을 포함한다. 문서만 바꾼 PR은 CI가 필요 없고, 작성자가 링크가 이어지는지와 세 언어 구조가 같은지 확인한다(아래). 검사가 실패하면 검사를 느슨하게 하지 않고 코드를 고친다.

**draft PR은 검사 일부만 실행한다**. draft에서는 `Source style`이 `style-source`만 실행하고, `Rust workspace tests`는 바뀐 crate만 `browserless_expand_cli` 없이 테스트한다. draft를 해제하면 같은 커밋에서 모든 검사를 실행하므로, 전체 검사를 받을 준비가 되면 바로 해제한다. draft에는 `cargo test --locked --workspace`, `style`, `render-web`, `pictures`라는 이름의 검사가 없다. push와 draft 해제가 몇 초 사이에 겹치면 GitHub가 이벤트를 빠뜨릴 수 있다. 이 이름들이 나타나지 않으면 PR을 draft로 바꿨다가 다시 해제한다.

**로컬에서 PR 캡처 비교하기**. 변경 사항이 없는 기준 체크아웃에서 `dui`를 빌드합니다. 비교할 체크아웃에서 `cargo run --locked -p dui-check --example pr-captures -- DUI BASE_DIR HEAD_DIR BASE_SHA HEAD_SHA`를 실행합니다. 기준 실행 파일, 두 체크아웃 경로와 두 커밋의 전체 ID를 순서대로 전달합니다. 이 검증을 선택해 실행할 때 `DUI_CHROMIUM`을 설정합니다. Rust 도구는 양쪽에 같은 실행 파일을 사용하고 Git 인덱스에 있는 파일로 Workspace를 빌드하며 각 아카이브를 별도의 새 홈 디렉터리에서 확인합니다. 종료 코드 `0`은 새 회귀 없음, `2`는 판정 불가, `5`는 회귀를 뜻합니다. 한쪽에만 있는 프로젝트는 따로 표시합니다. 오프라인 사례는 `cargo test --locked -p dui-check --example pr-captures`로 확인합니다.

**PR 검증 편집(2026-12-12 결정, [#1041](https://github.com/de-novo/dui/issues/1041))** — `.github/workflows/pr-verification.yml`은 트리거 유형에 `pull_request` `edited`를 유지하고, `permissions: contents: read`와 건너뛰지 않는 단일 `Compare base and head captures` 작업을 그대로 둔다. GitHub에는 기준 브랜치 변경 전용 트리거가 없고 작성자가 `title`, `body`, `base`를 한 번에 바꿀 수 있다. `edited`를 빼면 기준 브랜치 변경 커버리지를 잃고, 워크플로 수준 동시성 제어는 작업 조건보다 먼저 적용되며, 조건부 `skipped` 작업은 통과로 집계돼 이전 실패를 가릴 수 있고, `contents: read` 권한만으로는 동시 실행·재시도·기준 브랜치 전진·포크 PR 전반에서 `(PR, base ref, base SHA, head SHA, verifier)`의 권위 있는 판정을 원자적으로 증명하고 재사용할 수 없다.

게이트를 약화하지 않고 불필요한 재시작을 줄이는 방법:

1. PR을 열 때 확보된 CLI 출력, 검사 결과, 근거를 초기 PR 본문에 넣는다.
2. **Compare base and head captures**가 대기 중이거나 실행 중일 때 중간 갱신은 일반 PR 댓글로 남긴다.
3. 필요한 최종 PR 본문 수정은 비교가 끝난 뒤 한 번의 편집으로 묶어 반영하고, 그 실행이 끝나면 보고된 base·head SHA를 확인한 뒤 머지한다.

앞으로 메타데이터 전용 편집에서 결과를 재사용하도록 바꾸려면 읽기 전용 권한을 유지하면서 아래 수용 기준 표를 모두 만족해야 한다(`tools/check/examples/pr-captures/policy.rs`가 검증):

| 이벤트 또는 상태 | 필수 결과 |
|---|---|
| 열기, 다시 열기, synchronize(강제 푸시 포함) | 이벤트의 커밋 쌍으로 새 비교 실행 |
| 기준 브랜치 변경(같은 SHA 또는 제목/본문 동시 수정 포함) | 새 비교 실행 |
| 성공 뒤 제목만, 본문만, 또는 둘 다 수정 | 후속 시도가 없을 때만 같은 PR·기준 브랜치와 SHA·head SHA·검증기로 증명된 현재 근거 재사용 |
| 같은 기준 브랜치가 전진하거나 head가 바뀐 뒤의 편집 | 이벤트가 메타데이터만 바뀌었다고 표시해도 새 커밋 쌍 비교 |
| 대기·실행 중 편집, 반복 편집, 푸시나 기준 브랜치 변경과 경합하는 지연 편집 | 대기·실행 중인 비교와 그 실제 결론을 보존. 대체 통과 금지 |
| 회귀(5), 판단 불가(2), 준비 실패, 시간 초과, 취소 또는 재시도 뒤 편집 | 건너뛰기나 합성 성공 금지. 실제로 통과한 비교만 통과를 성립 |
| 누락·미지·혼합 변경, 정보가 제한된 포크, 사용 불가·만료 근거 | 입력이 확인되면 비교 실행. 아니면 근거 확보 전까지 차단. 권한 상승 금지 |
| 전달된 실행 없음(머지 충돌 포함) | 성공 추론 금지. 머지 전에 해결된 커밋 쌍의 근거 필수 |

**세 언어 문서 규칙** — 모든 문서 변경은 [번역 규칙](../i18n.md#rules)을 따른다:

- 영어 파일을 먼저 바꾼다. 같은 PR에서 `zh-CN`과 `ko`를 고치거나, 못 고친 파일마다 "outdated" 배너를 단다.
- 숫자, 링크, 코드, 표, 다이어그램은 똑같이 둔다. 세 파일은 같은 제목, 표, 코드 블록을 유지한다.
- 스펙이나 용어를 바꾸는 코드는 문서 변경과 함께 낸다. 같은 PR이거나 문서 PR이 머지된 뒤다.

**머지 조건** — 셋 다 맞으면 PR을 머지한다:

1. 필수 검사가 모두 통과한다.
2. `main`과 충돌이 없다.
3. 풀리지 않은 리뷰 차단 사항이 없다.

첫째 조건에서는 `cargo test --locked --workspace`, `style`, `render-web`, `pictures`가 정확한 head 커밋에서 각각 초록이어야 한다. 없거나 건너뛰었거나 취소된 검사는 통과가 아니므로 다시 실행한다. `cargo test --locked --workspace`는 PR이 `Rust workspace tests`를 시작하는 파일을 하나도 바꾸지 않았을 때만 없어도 된다.

그러면 리드(메인테이너 또는 레포를 맡은 에이전트)가 추가 승인 없이 머지할 수 있다. PR 하나에 목적 하나.

이 조건에 임시 예외를 두려면 메인테이너의 결정이 필요하다. 범위, 끝나는 때, 대신할 검사를 고정된 계획 이슈에 적는다. DCO, 충돌, 리뷰 차단 사항은 예외로 둘 수 없다.

## 8. 승인

되돌릴 수 있는 일은 바로 하고 모아서 보고한다. 되돌릴 수 없는 일은 메인테이너를 기다린다.

| 바로 하고 보고 | 메인테이너의 명시적 승인 필요 |
|---|---|
| 라벨 붙이기·바꾸기, 마일스톤·보드 배정 | 레포나 산출물 공개 전환 |
| 이슈 다시 쓰기, 끝났거나 중복인 이슈 닫기 | 릴리스 후보·정식 태그 푸시, 패키지 배포 |
| §7을 만족한 PR 머지 | force-push, `main` 기록 고쳐 쓰기, 검사 건너뛰기(`--no-verify`) |
| 문서 정리, 브랜치 정리 | 라벨, 마일스톤, Discussion 등 GitHub 객체 삭제 |
| 로컬 패키징 검사 | 지출, 유료 서비스 추가 |

에이전트의 동의는 승인이 아니다. 되돌릴 수 없는 일 여러 건은 한 번에 묶어 묻는다. 메인테이너가 24시간 안에 답하지 않으면 추천안 중 되돌릴 수 있는 부분만 하고 나머지는 계속 기다린다.

비밀값, 토큰, 일회용 코드, 개인 데이터를 레포, 이슈, PR, Discussions에 쓰지 않는다.
