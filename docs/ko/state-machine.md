# 애플리케이션 상태 추출과 재현

[English](../en/state-machine.md) | [简体中文](../zh-CN/state-machine.md) | 한국어

**2026-12-28 설계 결정.** 목표는 계층과 병렬 영역을 표현하는 플랫폼 독립적인 확장 유한 상태 머신(EFSM)이다. 빌드 리비전과 제어된 입력을 바탕으로 화면에 도달한 경로, 다음에 가능한 동작, 아직 모르는 부분을 설명한다. 이 문서는 목표 계약을 정의한다. [웹 구현 순서](roadmap.md#web-implementation-order)와 [출시 조건](roadmap.md#release-gate)은 그대로 적용한다.

<a id="visual-milestones"></a>

## Rust 상태 머신 마일스톤

그래프 판단은 `dui-core`, 탐색과 취소는 `dui-app`에서 담당한다. 이 로직과 플랫폼 연동, 검증을 Rust 2024로 구현한다. 실행 중인 객체는 어댑터에 둔다. 호스트가 Rust를 직접 불러올 수 없을 때만 TypeScript로 연결한다. 기존 구현을 제거하기 전에 결과와 실패 동작, 자원 제한을 비교한다.

- **v0.0.1 · Web.** 화면에 보이는 컨트롤에서 키보드, 포인터, 터치 동작을 재현한다. 탐색 기록, 제어된 세션과 응답의 차이, 화면이나 다음 동작을 바꾸는 시간 이벤트를 보존한다([#2219](https://github.com/de-novo/dui/issues/2219)–[#2224](https://github.com/de-novo/dui/issues/2224)). 후보, 관측, 차단, 미방문 동작을 구분한다. 화면이 같아도 서로 다른 이력을 유지한다.
- **v0.0.1 · 검증.** 두 GPUI 뷰어에서 선택한 경로를 복원한다([#2228](https://github.com/de-novo/dui/issues/2228)). 실제 프로젝트의 동작, 다음 선택지, 최종 화면을 390×844와 1440×920에서 독립 기록과 대조한다([#2229](https://github.com/de-novo/dui/issues/2229)). 연속 저장과 오류 복구 후 최신 리비전을 처음부터 실행한 결과와 비교하고 이전 결과를 거부한다. 미확인 항목과 누락된 갱신을 보고한다.
- **v0.0.2–v0.0.5.** Flutter, React Native, iOS, Android 어댑터를 순서대로 추가한다. 각 플랫폼에서 공통 모델로 실제 전이 하나와 다음 동작을 독립적으로 검증한다.
- **v0.1.0.** 소스 조건과 효과([#2225](https://github.com/de-novo/dui/issues/2225)), 계층·병렬 영역([#2226](https://github.com/de-novo/dui/issues/2226)), 동등성이 입증된 경로 재사용([#2227](https://github.com/de-novo/dui/issues/2227))을 안정화한다. 구체적인 화면이나 다음 동작에 필요한 부분만 앞당긴다. 근거가 없는 부분은 뷰어에 명시한다.
- **v0.2.0.** 데스크톱 앱에도 같은 재현 검증을 적용한다.

## 1. 모델과 의미

**제어 상태**는 동작 모드를 나타낸다. **구성**은 한 단계에서 활성화된 상태들, 알려진 변수 값과 환경을 기록한다. 유한한 제어 상태로도 무한히 많은 구성을 표현할 수 있다. 각 실행은 공백을 명시한 유한 그래프를 기록한다.

- 원자 상태에는 자식이 없다. 복합 상태는 해당 영역에서 활성 자식 하나를 선택한다. 병렬 상태는 모든 영역을 활성화하며 각 영역이 따로 자식을 선택한다. 최종 상태에 도달하면 해당 영역이 완료된다. 선택을 알 수 없으면 명시한다. 중첩, 독립성, 완료에는 각각 근거가 필요하다.
- 전이 규칙은 이벤트, 전이 직전 구성에 대한 선택적 조건(가드), 순서가 있는 변경 효과를 통해 출발 상태와 도착 상태를 연결한다. 영역 간 이벤트 순서를 보존한다. 미해결 충돌과 알 수 없는 조건이나 효과를 명시한다. 조건을 확인하지 못했다는 이유로 동작을 허용하지 않는다.
- 관찰된 전이는 시작 구성과 결과 구성, 동작, 순서가 있는 외부 입력과 근거를 참조한다. 관찰 식별자와 제어 상태 식별자를 구분한다. 실행 후 화면이 그대로여도 동작을 기록한다. 비활성 컨트롤을 발견한 사실만으로 실행된 전이를 만들지 않는다.

예를 들어 상품이 1개인 장바구니와 2개인 장바구니는 ‘비어 있지 않음’이라는 제어 상태를 공유할 수 있다. 각각에서 상품 하나를 빼면 결과 구성이 달라진다. 두 번의 실행만으로 모든 수량에 대한 일반 규칙을 확정할 수 없다.

## 2. 추출과 책임 분담

[엔진 경계](architecture.md#engine-boundaries)를 따른다. 소스 어댑터는 후보 값의 범위, 분기, 의존 관계와 위치를 제공한다. 타입은 프로젝트의 공식 컴파일러에서만 얻는다. 실행할 수 없어도 후보는 보존한다. 소스 없이 빌드를 실행할 수 있으면 관찰을 보존하고 누락된 소스 연결을 표시한다.

기존 Host가 빌드 또는 서버 입력을 제공한다. 플랫폼 어댑터가 실행 중인 객체의 핸들, 콜백과 큐를 관리한다. 실행마다 가능한 작업과 부족한 기능을 기록한다. 동작의 공통 의미와 함께 플랫폼 이벤트의 세부 정보도 보존한다. 기존 포트 세 개를 유지한다.

dui-core의 Rust 코드가 순수 그래프 판정과 버전이 있는 사실 데이터를 담당한다. dui-app은 탐색과 취소를 조율한다. CLI가 어댑터를 연결하고 GPUI는 모델을 읽는다. 직렬화 필드를 추가하기 전에 [소스 모델](source-model.md)과 스키마 변경을 조율한다. 독립적인 소비자나 의존성 경계가 필요할 때만 크레이트를 추가한다.

## 3. 탐색과 재현

[제어된 입력](https://github.com/de-novo/dui/issues/1753)과 [제한된 웹 동작](https://github.com/de-novo/dui/issues/2186)부터 시작한다. 동일한 리비전, 진입점, 환경, 예제 저장소 데이터, 시계, 시드와 응답 일정을 복원한다. 같은 지점의 다른 동작을 시도하기 전에 그 지점까지의 입력을 순서대로 재현한다. 포커스, 입력, 타이머, 응답과 관찰 시점을 기록한다. 근거에 비밀 정보를 남기지 않는다.

짧은 경로부터 탐색하고 동작 순서를 일정하게 유지한다. 깊이, 단계 수, 시간과 메모리를 제한한다. 미방문 분기와 중단 사유를 기록한다. 실패한 시도와 성공한 관찰을 분리한다. 픽셀, 트리 또는 해시가 같다는 근거만으로 경로를 합치지 않는다. 동등성이 불확실하면 두 이력을 모두 보존한다.

## 4. 검증과 구현 순서

1. 먼저 [기록된 단계를 공통 모델로 변환한다](https://github.com/de-novo/dui/issues/2192). 첫 클릭에는 화면 변화가 없고 두 번째 클릭에서 결과가 갈리는 경우, 비활성 동작, 응답 누락을 검사한다. 두 이력, 미방문 분기와 공백을 보존한다. 대상이 없는 참조와 리비전이 섞인 기록을 거부한다.
2. [첫 웹 재현](https://github.com/de-novo/dui/issues/2043)에서는 매번 초기화한 실행끼리 다음 동작과 입력 순서까지 대조한다. 재현 검증을 후보 출처 및 관찰과 구분해 기록한다. 두 뷰어에서 390×844와 1440×920으로 제품 실행 경로를 확인한다.
3. [저장 후](https://github.com/de-novo/dui/issues/1931) 이전 리비전의 결과를 거부한다. 영향받은 경로를 다시 계산하고 의존 관계가 불확실하면 전체를 재실행한다. 식별 정보, 근거, 레이아웃과 그리기 결과를 처음부터 실행한 결과와 비교한다. 입력 크기, 시간, 최대 메모리와 반복 작업량을 보고한다.
4. 근거가 있는 사례로 계층과 병렬 영역을 검사한다. 추가 플랫폼은 각각 독립적으로 검증한다. 자격 검증 시 유한 영역은 전수 검사하고 열린 영역은 규칙, 경계와 잘못된 값을 검사한다. 표본만으로 완전성을 확정할 수 없다.

## 5. 변환 테스트

`cargo test --locked -p dui-core state_machine`을 실행한다. Rust 순수 함수 `dui_core::state_machine::project`는 한 리비전의 실행 기록을 빌려 쓴다. 성공한 단계마다 같은 관찰을 재사용하더라도 재현 식별자와 방문 순번으로 구분되는 방문 기록을 만든다. 공백은 현재 방문 지점에 남긴다. 참조한 관찰이 없으면 변환 전체를 거부한다. 합성 기록을 사용하는 이 테스트는 워커 실행, 직렬화 스키마, 뷰어 또는 지원 매트릭스 결과를 검증하지 않는다.

## 6. 웹 빌드 재현

저장소 루트에서 `npm ci` 후 실행한다. [클라이언트](../../fixtures/state-replay/client.ts)는 예제임을 명시한 세션을 읽는다. [입력](../../fixtures/state-replay/inputs.json)은 검색창에 포커스를 맞추고 텍스트를 바꾼 뒤 두 번 클릭하고 503 응답 후 재시도한다. 첫 클릭은 마크업을 바꾸지 않는다. 두 번째 클릭은 실패를 표시한다. 재시도하면 `Recovered`가 표시된다.

```sh
cargo build --locked -p dui
app=$(mktemp -d)
cp fixtures/state-replay/index.html fixtures/state-replay/catalog.built.css "$app/"
node_modules/.bin/tsc --ignoreConfig --target es2022 --module esnext --skipLibCheck --outDir "$app" fixtures/state-replay/client.ts
run=$(target/debug/dui --offline map "$app" | jq -r .output)
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --inputs fixtures/state-replay/inputs.json --execute --width 390 --height 844 --out "$run/search.json"
jq '.executedDocument.replay.steps[] | [.kind, .targetId, .outcome]' "$run/search.json"
```

선택한 상태의 [execution.replay 계획](web-viewer.md#replay-example)에 사례 `id`와 1–16개의 `steps`를 지정한다. 각 단계에는 `kind`와 문서 ID나 [트리 주소](#target-scope)로 요소를 가리키는 `targetId`가 있다. `input`에만 `sampleId`와 UTF-16 코드 단위 512개 이내의 합성 `value`를 지정한다. 텍스트를 교체하고 `input`과 `change` 이벤트를 보낸다. 앱이 입력을 화면이나 로그에 표시할 수 있으므로 합성 데이터만 사용한다.

각 동작 후 같은 제한 워커에서 안정화를 기다린 뒤 다음 대상을 찾는다. [모델](source-model.md#action-replay)은 모든 명령의 결과를 기록한다. `disabled`와 `readOnly`는 해당 명령만 건너뛴다. `missing`, `ambiguous`, `unsupported`는 남은 명령을 `unvisited`로 남긴다. 건너뛴 명령에는 전이 간선이 생기지 않는다. DOM 이벤트 전달만으로는 키보드, 신뢰된 포인터 입력이나 히트 테스트 동작을 검증할 수 없다.

`cargo test --locked -p dui --test browserless_expand_cli --test exploration_deadlines exploration::`로 390×844와 1440×920에서 게스트와 예제 세션을 확인하고 요청 변형, 실패와 복구를 검사한다.

## 7. 다음 동작 탐색

§6의 빌드에서 이어서 실행한다. 장애 응답까지 명시한 계획을 재현한 뒤 그 화면에서 두 가지 선택을 시도한다.

```sh
jq '.states.default.execution.replay.steps |= .[:4]' fixtures/state-replay/inputs.json > "$app/outage.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs "$app/outage.json" \
  --explore --explore-depth 1 --explore-runs 3 --out "$run/graph-replay.json"
jq '.replays[] | [.id, .forkedAt, .trace.replay.steps[-1].targetId, .trace.pages[-1].requests]' "$run/graph-replay.json"
```

첫 경로(`r0`)는 503 응답 후 방문 4에서 끝난다. 두 자식 경로 모두 앞선 단계를 반복한다. `r1`은 Search를 다시 클릭하고 `r2`는 Retry를 클릭해 200 응답을 받는다. 초기 화면부터 탐색하려면 `execution.replay`를 생략한다. 게스트로 실행하려면 샘플 세션 저장소와 해당 출처를 제거한다.

빌드와 함께 계획을 보관하려면 빌드된 `index.html` 및 `outage.json` 옆에 `dui.json`을 두고 `{"sourceInputs":"outage.json"}`을 작성한다. `dui map`을 다시 실행하고 `--explore`와 `--replay`에서 새 아카이브를 사용한다. 두 명령 모두 `--inputs`를 생략하면 저장된 입력을 읽는다. 저장된 샘플을 변경하면 기록된 경로가 무효가 된다.

`--explore`는 버전 1 그래프를 `--out`에 쓴다. 각 경로는 재생 기록이 있으면 검증한 내용을 `trace.replay`에 보관한다. `trace.pages`는 초기 관찰에서 시작해 실제로 실행한 동작마다 관찰을 하나씩 추가한다. 구성 ID는 재생 경로와 방문 번호의 쌍이다. 단계와 페이지 참조는 해당 기록을 기준으로 한다. 마크업이 같아도 방문을 합치지 않는다. 소스 슬롯과 각 분기 경로는 원본 모델을 가리키는 포인터와 함께 후보로 남는다. 각 구성의 `regions`에는 관찰한 컨트롤 상태와 포커스가 함께 기록된다. 예를 들어 활성화된 텍스트 필드는 편집 가능하거나 읽기 전용일 수 있다. 기록된 컨트롤 중 포커스가 있는 항목이 없으면 포커스 경로는 미상으로 남는다. DOM 중첩에서 앱의 가드, 효과, 계층이나 병렬성을 추론하지 않는다.

- 탐색은 트리 순서대로 버튼, 텍스트 컨트롤, 체크박스, 라디오 버튼, 선택 목록과 [제스처 리스너](#pointer-replay)가 있는 영역을 최대 128개 기록한다. ID 또는 [트리 주소](#target-scope)를 사용하며 방문할 때마다 누락 항목과 사유를 남긴다.
- 버튼 실행과 항목 선택, 텍스트 필드 포커스 또는 편집, 다른 컨트롤 포커스 순서로 시도한다. 각 그룹 안에서는 문서 순서를 따른다. 자동 편집에는 합성 문자열 `sample`을 사용한다. 그래프는 입력 참조를 기록한다. 각 형제 경로는 새 워커에서 시작하며 앞선 모든 관찰값을 재현해야 한다. 두 번째 실행도 일치해야 한다. 마지막 그룹에서는 포커스가 있는 폼 컨트롤에 [키보드 동작](#keyboard-replay)을 시도한다.
- `--explore-depth`는 기본 4단계, 최대 16단계를 추가한다. `--explore-runs`는 초기 계획을 포함해 기본 12회, 최대 64회다. 경로당 총 16단계, 앞선 경로를 포함해 전체 시도에 계획된 256단계, 30초, 보관하는 직렬화 기록 8 MiB로 제한한다. 워커의 시간과 메모리 제한도 계속 적용된다. CLI 요약에 경과 시간과 워커 측정값을 별도로 표시한다.
- 변경 추적을 포함한 오프라인 빌드 탐색에서는 각 경로의 첫 실행이 호스트의 컨트롤 검사를 해당 방문 시점의 문서에서 측정한다. 다른 경로의 상자 위치와 크기는 가져오지 않는다. 앱이 직접 위치나 크기를 읽으면 경로를 다시 시작하고 두 번째 실행이 검사를 측정한다. 같은 탐색의 이후 경로도 마찬가지다. 주소가 바뀐 뒤처럼 레이아웃을 얻지 못한 검사는 최종 상자를 사용하는 두 번째 실행이 답한다. 독립 실행으로 결과를 재현해야 한다. `--replay`로 경로를 복원할 때도 같은 방식으로 측정한다. 서버가 제공하는 페이지는 단일 재생과 같은 방식으로 측정한다.
- `gaps`는 막힌 단계와 이후 실행하지 않은 단계를 기록한다. `unvisited`는 정책이나 제한으로 건너뛴 선택지, `unresolved`는 응답 대기와 누락 컨트롤, `failed`는 실패한 시도와 재현 불일치를 나열한다. 탐색 시간이 다 되면 도중에 중단된 시도는 `failed`, 대기 중인 선택지는 `unvisited`로 기록한다. 사유는 모두 `time-limit`이다. 보고서에 원본 요청 URL이나 응답 본문을 넣지 않는다. `httpStatus`는 관찰한 경우에만 기록한다. 원장 참조는 각 실행에 한정된다.
- 보고서를 교체하기 전에 모델, 아카이브 스냅샷, 선택한 입력과 모든 경로에서 읽은 파일을 검사한다. 소스 모델이 바뀌면 다시 매핑한다. 같은 아카이브와 빌드의 변경 추적은 §10에서 설명한다. 뷰어 반영은 [#1931](https://github.com/de-novo/dui/issues/1931)에서 추적한다.

경로를 화면 모델로 변환하려면 원래 입력과 경로 ID를 함께 전달한다.

```sh
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs "$app/outage.json" \
  --replay "$run/graph-replay.json" --replay-id r2 --out "$run/recovered.json"
jq '.executedDocument.replay.steps[-1]' "$run/recovered.json"
```

CLI는 빌드를 다시 실행하고 모델과 입력의 해시, 선택한 경로에서 읽은 파일, 환경과 모든 단계를 확인한 뒤 출력을 교체한다. 예제 입력이 달라지거나 빌드 스크립트의 공백만 바뀌어도 그 경로는 유효하지 않다. [#2767](https://github.com/de-novo/dui/issues/2767) 이전에 저장한 그래프에는 이동한 컨트롤의 위치가 잘못 기록되어 있을 수 있다. 그런 경로도 거부된다. `replay-mismatch`가 나오면 `--explore`로 다시 탐색한다. 그래프에는 입력의 해시가 들어간다. 그래프만 공유해도 합성 데이터를 사용한다.

<a id="cached-replay"></a>

### 캐시된 스타일시트로 경로 복원

연결된 스타일시트는 DOM이 그대로여도 컨트롤을 옮길 수 있다. 탐색과 복원 중에 셸은 기존 리소스 캐시에서 초기 문서의 외부 스타일시트와 그 안에서 가져온 시트, 글꼴 소스를 조회한다. 오프라인 실행과 같은 URL, MIME, 요청 모드, 무결성 검사와 바이트 한도를 적용한다. 캐시를 채우기 위한 요청은 보내지 않는다. 명시한 에셋 접두사에는 기존 로컬 해석 규칙이 적용된다.

캐시 적중, 응답 거부, 응답 누락은 서로 다른 입력이다. 응답 바이트나 헤더가 바뀌거나 누락된 시트를 읽을 수 있게 되면 저장한 경로가 무효화된다. 그래프에는 결합한 다이제스트를 저장한다. 라이브 세션은 경로를 다시 검사할 조회 키를 내부에 보관한다. 가져온 규칙의 위치를 정할 수 없으면 캐스케이드가 미해결로 남는다. 컨트롤을 조사할 때 좌표를 확인할 수 없으면 포인터 접근 여부가 미확인으로 남는다. 앱 자체가 확인되지 않은 사각형을 읽으면 모델에 `layout-read-unknown`도 기록한다.

[CLI 회귀 테스트](../../crates/dui/tests/browserless_expand_cli/exploration/cached.rs)는 [빌드 진입점](../../fixtures/state-replay/cached.html)에 사용할 별도 캐시를 준비한다. 390×844와 1440×920에서 128×48 버튼을 확인하고 복원한 모델과 상자를 새 실행 결과와 대조한다. [#2309](https://github.com/de-novo/dui/issues/2309)에서 이 경계를 추적한다.

```sh
cargo test --locked -p dui --test browserless_expand_cli exploration::cached::
```

<a id="replay-cases"></a>

## 8. 재현 사례와 근거

[사례 파일](../../fixtures/state-replay/cases.json)은 [예제](../../fixtures/state-replay/inputs.json)에서 동작 인덱스를 선택한다. [Rust 매트릭스](../../rules/support-matrix.v1.json)의 `replayCases`에 `web.catalog.<id>.<width>x<height>`와 픽스처 해시, 참조 리비전, [회귀 테스트](../../crates/dui/tests/browserless_expand_cli/exploration.rs)를 기록한다. `npm run support:matrix -- --check`와 §6의 테스트를 실행한다. 21개 사례를 390×844 및 1442×920에서 검사해 예상 결과 40개를 확인한다. 이 결과만으로 웹 지원을 인증할 수 없다.

| ID | 세션 | 예상 결과 |
| --- | --- | --- |
| `focus` | guest | `Ready`, 검색창 포커스 |
| `cached` | guest | `Focused`, 캐시된 스타일로 계산한 컨트롤 크기 |
| `edit` | guest | `Ready`, 값 변경 |
| `disabled` | guest | `disabled` → `focus query` |
| `armed` | sample | `Ready`, 마크업 유지 |
| `guest` | guest | `Guest` |
| `loading` | sample | `Loading`, 응답 대기 |
| `empty` | sample | `Empty`, 200 |
| `success` | sample | `Found`, 200 |
| `failure` | sample | `Failed`, 요청 거부 |
| `outage` | sample | `Failed`, 503 |
| `retry` | sample | `Recovered`, 200 |
| `live` | guest | `r1` → `Guest` |
| `refresh` | guest | `r1` → `Details` → `Blue` |
| `choices` | guest | `accept express plus green` |
| `keyboard` | guest | `invalid shortcut go cancelled send` |
| `targets` | guest | `first right shadow slot frame` |
| `pointer` | guest | `open close grab release grab cancel drop touch scroll resize done` |
| `history` | guest | `Cart` |
| `variants` | sample | `Ready` |
| `schedule` | sample | `tick tick timeout abort retry left right feed news offline feed restored socket update closed socket online` |
| `graph` | sample | `tick tick timeout abort retry left right` |

[빌드된 스타일시트](../../fixtures/state-replay/catalog.built.css)는 비대칭 모서리, 상속된 텍스트, 잘림과 비활성 컨트롤을 다룬다. `caret-animation: manual`은 `unmodeledStyle`에 남는다. [스타일 매트릭스](support-matrix.md)는 스타일 근거를 따로 집계한다. 루트 글꼴 크기, 버튼 텍스트 측정, 신뢰된 입력, 전체 상호작용 범위와 다른 플랫폼은 미검증 상태다.

## 9. 실행 중인 서버의 페이지 재현

§6의 빌드와 아카이브를 사용한다. 실행 중인 로컬 HTTP 서버가 `$app`을 제공하도록 설정하고 아래 `origin`에 해당 루프백 주소를 지정한다. 같은 요청에는 같은 파일을 반환해야 한다. 게스트 계획은 화면 변화가 없는 클릭에서 끝난다. `r1`은 Search를 다시 클릭해 `Guest`를 표시한다.

```sh
origin=http://127.0.0.1:5173
jq '.states.default.execution |= (del(.sessionStorage) | .replay.steps |= .[:3])' \
  fixtures/state-replay/inputs.json > "$run/guest.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --server "$origin" --width 390 --height 844 --inputs "$run/guest.json" \
  --explore --explore-depth 1 --explore-runs 2 --out "$run/live.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --server "$origin" --width 390 --height 844 --inputs "$run/guest.json" \
  --replay "$run/live.json" --replay-id r1 --out "$run/guest-model.json"
```

두 명령에 같은 출처와 경로를 사용한다. 경로는 기본 `/`이며 `--execute-route`로 지정할 수 있다. 각 경로는 새 워커에서 실행한다. 그래프는 관찰한 페이지, 스크립트, 스타일과 기타 응답을 바이트 해시로 식별한다. 원본 주소와 응답 본문은 저장하지 않는다. 출력 교체 직전에 리소스를 다시 검사한다. 응답 거부, 탐색 중 변경, 재현 불일치가 발생하면 기존 파일을 보존한다. 읽은 코드에서 실행하지 않은 이벤트 핸들러만 바뀌어도 경로가 무효가 된다.

한 번 실행할 때 최초 문서 읽기와 최종 리소스 검증의 기본 제한 시간은 각각 10초다. `--execute-timeout-ms`로 최대 30초까지 지정하며 각 HTTP 응답은 헤더를 포함해 32 MiB로 제한한다. 실행 중인 서버를 여러 차례 읽으므로 요청 사이의 원자적 스냅샷을 보장할 수 없다.

## 10. 저장 후 갱신

§6에서처럼 dui를 빌드한 뒤 저장소 루트에서 실행한다. [클라이언트](../../fixtures/state-replay/refresh.ts)는 첫 버튼을 누를 때만 [상세 정보](../../fixtures/state-replay/details.ts)를 불러온다. 서버에서 변경을 추적하려면 같은 출력 디렉터리를 제공하고 §9의 `--server "$origin"`을 추가한다.

```sh
app=$(mktemp -d)
cp fixtures/state-replay/refresh.html "$app/index.html"
cp fixtures/state-replay/catalog.built.css "$app/"
node_modules/.bin/tsc --ignoreConfig --target es2022 --module esnext --skipLibCheck --outDir "$app" fixtures/state-replay/refresh.ts
run=$(target/debug/dui --offline map "$app" | jq -r .output)
printf 'app=%s\n' "$app"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --explore --follow --explore-depth 1 --explore-runs 3 \
  --out "$run/following.json"
```

첫 결과가 나온 뒤 출력된 `app=…` 할당문을 두 번째 터미널에 복사하고 그곳에서 다음 명령으로 수정한다.

```sh
sed 's/Details/Blue/' "$app/details.js" > "$app/details.new"
mv "$app/details.new" "$app/details.js"
```

첫 `"status":"ok"` 줄에는 실행한 경로가 3개로 표시된다. 다음 줄의 `refresh.executedPaths`는 1이고 `refresh.reusedPaths`는 2다. 진입 화면과 요약 경로는 그대로다. `refresh.js`를 수정하면 3개 모두 무효가 된다. 방문하지 않은 선택지 수는 따로 집계한다. §7에 따라 최신 그래프에서 `r1`을 복원한다. Ctrl+C로 추적을 종료한다.

매 검사 후 1초 뒤에 다시 확인한다. 모델, 아카이브, 선택한 입력, 환경과 각 경로의 시작부터 읽은 파일 또는 서버 응답을 확인한다. 같은 프로세스 안에서만 재사용한다. 근거가 없거나 의존성 기록이 8 MiB를 넘으면 새로 실행한다. 실패한 경로가 다른 경로를 막지 않는다. 그래프를 출력하고 실패한 경로는 `--follow` 없는 탐색처럼 이유와 함께 `failed`에 적는다. 그다음 검사는 모든 경로를 다시 탐색하며, 같은 그래프는 다시 출력하지 않는다. `--server`를 쓸 때도 같다. 다만 빌드를 쓰는 중일 때처럼 마지막 그래프를 만들 때 있던 파일을 서버가 더는 주지 않아 실패하면 오래된 결과로 본다. 페이지가 없어진 파일을 계속 요청하는 동안에는 계속 기다린다. `--follow`가 없을 때 탐색 중에 한 경로만 읽는 파일을 저장하면 그 경로가 한 번 실패로 나올 수 있다. 이때는 다시 탐색한다. 오래된 결과, 실행 중단, 시간 초과 시에는 기존 파일을 보존하고 `waiting` 줄로 문제를 알린다. 이미 확인한 로컬 입력이 바뀌면 워커를 취소할 수 있다. 출력 교체 직전에 서버 응답까지 확인한다. [회귀 테스트](../../crates/dui/tests/browserless_expand_cli/exploration/live/refresh.rs)는 390×844와 1440×920에서 전체 그래프와 복원한 모델을 비교한다. 여기서는 CLI 출력을 측정한다. 마지막으로 그려진 프레임은 [#1931](https://github.com/de-novo/dui/issues/1931)에서 추적한다.

<a id="native-choices"></a>

## 11. 기본 선택 컨트롤

§6을 마친 뒤 [선택 예제 클라이언트](../../fixtures/state-replay/choices.ts)를 빌드하고 [순서가 지정된 계획](../../fixtures/state-replay/choices.json)을 사용한다.

```sh
app=$(mktemp -d)
cp fixtures/state-replay/choices.html "$app/index.html"
cp fixtures/state-replay/catalog.built.css "$app/"
node_modules/.bin/tsc --ignoreConfig --target es2022 --module esnext --skipLibCheck --outDir "$app" fixtures/state-replay/choices.ts
run=$(target/debug/dui --offline map "$app" | jq -r .output)
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/choices.json \
  --explore --explore-runs 1 --out "$run/choices-graph.json"
jq '.replays[0].trace.replay.steps[5], .transitions[5]' "$run/choices-graph.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/choices.json \
  --replay "$run/choices-graph.json" --replay-id r0 --out "$run/choices-model.json"
```

배송을 수락하고 빠른 배송과 Plus를 각각 두 번 선택한 후 Green을 추가하고 Red를 해제한 뒤 적용한다. 결과는 `accept express plus green`이다. 여섯 번째 단계에서는 마크업을 그대로 유지하면서 선택 상태와 가능한 동작이 `select tags green`에서 `deselect tags green`으로 바뀐다. 선택된 라디오 버튼을 다시 누르면 `click`이 발생한다. 같은 항목을 다시 선택해 변화가 없을 때는 `input`과 `change`가 발생하지 않는다.

체크박스와 라디오 버튼에는 `click`을 사용한다. `select`는 단일 또는 다중 선택 목록에서 항목 하나를 선택한다. `deselect`는 다중 선택 목록에서만 항목 하나를 해제한다. 목록의 `targetId`와 항목의 `optionId`를 지정한다. 워커는 두 대상을 다시 찾아 소속 관계와 상위 요소의 비활성 여부를 확인한다. 변경 시 `input`과 `change`가 차례로 발생한다. 페이지 전체에서 항목을 최대 128개 기록한다. ID가 없거나 중복된 항목, 숨김·비활성 트리(hidden 또는 inert) 안의 항목, 한도를 넘은 항목은 `omitted`에 집계한다. disabled 상태인 항목은 근거에 남긴다. CSS 적중 판정과 신뢰된 입력은 별도로 검사한다.

[CLI 회귀 테스트](../../crates/dui/tests/browserless_expand_cli/exploration/choices.rs)는 두 크기에서 자동 탐색, 경로 복원과 [예상 이벤트 순서](../../fixtures/state-replay/choices-expected.json)를 확인한다. Linux에서 빌드된 클라이언트를 독립적으로 비교하려면 `cargo test --locked -p dui --bin dui chromium::replay_reference::native_choices -- --ignored --nocapture`를 실행한다. 이 비교 테스트를 명시적으로 실행할 때만 Chromium을 연다.

<a id="keyboard-replay"></a>

## 12. 키보드와 제출 버튼

§6에 이어 [키보드 예제](../../fixtures/state-replay/keyboard.ts)를 빌드하고 [12개 명령](../../fixtures/state-replay/keyboard.json)을 실행한다.

```sh
app=$(mktemp -d)
cp fixtures/state-replay/keyboard.html "$app/index.html"
cp fixtures/state-replay/catalog.built.css "$app/"
node_modules/.bin/tsc --ignoreConfig --target es2022 --module esnext --skipLibCheck --outDir "$app" fixtures/state-replay/keyboard.ts
run=$(target/debug/dui --offline map "$app" | jq -r .output)
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/keyboard.json \
  --explore --explore-runs 1 --out "$run/keyboard-graph.json"
jq '.replays[0].trace.replay.steps[1].keyboard, .replays[0].trace.replay.steps[11].keyboard' "$run/keyboard-graph.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/keyboard.json \
  --replay "$run/keyboard-graph.json" --replay-id r0 --out "$run/keyboard-model.json"
```

빈 필수 입력란에서 Enter를 누르면 `invalid`가 발생한다. `Ctrl+k`는 앱의 단축키를 실행한다. 샘플 값을 넣고 Tab을 누르면 비활성 컨트롤을 건너뛴다. Shift+Tab으로 입력란에 돌아와 Enter를 누르면 `go`로 제출한다. 앱은 `cancel`에서 Space 기본 동작을 취소한다. `send`에서는 Space의 `keyup` 뒤에 버튼이 작동한다. 최종 문구는 `invalid shortcut go cancelled send`다.

탐색기는 포커스가 있는 폼 컨트롤에서 Tab과 Shift+Tab을 제시하고 가능한 경우 활성화를 시도한다. 단축키는 계획에 명시한다. 키는 합성 입력이다. 신뢰된 입력, 문자 조합, 문서 밖으로의 이동, 이미지 제출은 미검증 상태다. 샘플 편집에는 `input`을 사용한다. [증거 필드](source-model.md#action-replay)를 참고한다.

[CLI 회귀 테스트](../../crates/dui/tests/browserless_expand_cli/exploration/keyboard.rs)는 두 크기에서 [이벤트 순서](../../fixtures/state-replay/keyboard-expected.json), 포커스, 가능한 동작과 복원한 폼을 확인한다. 독립 브라우저 검사는 `cargo test --locked -p dui --bin dui chromium::replay_reference::native_keyboard -- --ignored --nocapture`로 실행한다.

### 실시간 폼 상태와 포커스

[포커스 예제](../../fixtures/state-replay/focus.ts)는 키보드와 선택 사례가 사용하는 시계와 폼 필드를 확인한다. 포커스 검사가 대기 중인 프레임을 제거하고 포커스를 받은 입력란을 비활성화한다. 문서에서 관측한 순서는 `delivery@0 delivery@15 page@16`이다. 각 문서는 대기 중인 첫 검사를 유지한다. 이미 사라진 문서는 검사 대상에서 빠진다. 검사 자체는 시계를 진행시키거나 새 상태를 제시하지 않는다.

Rust가 [시간 관리](../../adapters/browserless-execute/rules/instants.rs), [필드 선택과 출처](../../adapters/browserless-execute/rules/document/fields.rs), [탭 순서](../../adapters/browserless-execute/rules/document/traversal.rs), [제출 버튼 선택](../../adapters/browserless-execute/rules/document/keyboard.rs)을 담당한다. Node와 jsdom 호스트는 실제 객체의 참조를 유지하고 속성을 읽고 마크업을 파싱하며 문자열을 비교하고 이벤트를 전달한다. 수정한 `value` 속성은 현재 마크업과 비교한다. 예제에서는 `saved`의 출처가 `markup`, 바뀐 선택의 출처가 `property`이며 파일 값은 기록하지 않는다.

[입력](../../fixtures/state-replay/focus.json)과 함께 390×844 및 1440×920에서 [CLI 회귀 테스트](../../crates/dui/tests/browserless_expand_cli/exploration/choices.rs)를 실행한다. 기존 관측 내용을 확인하며 릴리스 판정은 추가하지 않는다.

```sh
cargo test --locked -p dui --test browserless_expand_cli deferred_focus_and_changed_markup
cargo test --locked -p dui-check --example worker-rules
```

<a id="target-scope"></a>

## 13. DOM 트리별 대상 식별

§6에 이어 [대상 식별 예제](../../fixtures/state-replay/targets.ts)를 빌드하고 [명령 5개](../../fixtures/state-replay/targets.json)를 실행한다.

```sh
app=$(mktemp -d)
cp fixtures/state-replay/targets.html "$app/index.html"
cp fixtures/state-replay/targets.built.css "$app/"
node_modules/.bin/tsc --ignoreConfig --target es2022 --module esnext --skipLibCheck --outDir "$app" fixtures/state-replay/targets.ts
run=$(target/debug/dui --offline map "$app" | jq -r .output)
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/targets.json \
  --explore --explore-runs 1 --out "$run/targets-graph.json"
jq '.replays[0].trace.pages[0] | {controls,omissions}' "$run/targets-graph.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/targets.json \
  --replay "$run/targets-graph.json" --replay-id r0 --out "$run/targets-model.json"
```

첫 버튼은 자기 자리에 새 버튼을 만든다. 주소가 `@1.2.1.1~1`에서 `@1.2.1.1~2`로 바뀌고, 이전 주소를 다시 쓰면 `missing`이 된다. 계획은 `clone` 버튼 두 개 중 두 번째 버튼, 열린 섀도 루트 안의 버튼, 슬롯에 배정된 자식, 접근 가능한 자식 문서의 버튼을 차례로 작동시킨다. 결과는 `first right shadow slot frame`이다. 문서 리스너는 섀도 루트의 버튼을 `panel`로, 슬롯의 자식을 `slotted`로 관측한다.

각 방문 기록은 `access.focus`와 `access.pointer`를 구분한다. 측정한 상자를 뷰포트와 직사각형 오버플로 영역으로 잘라낸 뒤 남은 영역의 중심점을 검사한다. 형제 요소가 그 점을 가려도 포커스는 가능할 수 있다. `off` 버튼은 390×844에서는 화면 밖에, 1440×920에서는 안에 있다. 상자가 불명확하거나 쌓임 순서를 판단할 수 없거나 자식 트리를 측정하지 못하면 공백을 기록한다. `click`은 포인터 적중 여부와 별개로 DOM 활성화를 요청한다.

탐색 한도는 요소 4096개, 주소 구간 48개, 컨트롤 128개다. `omissions`는 숨김, 비활성 영역, 미배정 자식, 접근 불가 프레임, 닫힌 루트, 미지원 컨트롤, 모호한 주소와 한도 초과를 구분한다. 접근할 수 없는 경계는 한 번만 세며 내부를 열거하지 않는다. [CLI 회귀 테스트](../../crates/dui/tests/browserless_expand_cli/exploration/targets.rs)와 [브라우저 관측값](../../fixtures/state-replay/targets-expected.json)을 참고한다. 독립 브라우저 검사는 `cargo test --locked -p dui --bin dui chromium::replay_reference::targets::native_targets -- --ignored --nocapture`로 실행한다. 포커스를 옮기면 상위 요소가 스크롤될 수 있어 좌표부터 확인한다.

<a id="pointer-replay"></a>

## 14. 포인터 캡처, 드래그, 터치와 뷰포트 변경

§6을 마친 뒤 [제스처 예제](../../fixtures/state-replay/pointer.ts)를 빌드한다. [11개 명령](../../fixtures/state-replay/pointer.json)으로 선택지를 열고 닫은 다음 다른 요소 위에서 캡처한 포인터를 놓는다. 다시 누른 동작을 취소하고, 항목을 끌어 놓고, 컨트롤을 터치한 다음 목록을 스크롤한다. 창 크기를 바꾸면 마지막 버튼이 활성화된다.

```sh
app=$(mktemp -d)
cp fixtures/state-replay/pointer.html "$app/index.html"
cp fixtures/state-replay/pointer.built.css "$app/"
node_modules/.bin/tsc --ignoreConfig --target es2022 --module esnext --skipLibCheck --outDir "$app" fixtures/state-replay/pointer.ts
run=$(target/debug/dui --offline map "$app" | jq -r .output)
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/pointer.json \
  --explore --explore-runs 1 --out "$run/pointer-graph.json"
jq '.replays[0].trace.replay.steps[] | [.targetId,.gesture,.outcome,.motion]' "$run/pointer-graph.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/pointer.json \
  --replay "$run/pointer-graph.json" --replay-id r0 --out "$run/pointer-model.json"
```

390×844와 1440×920에서 목록은 모두 0에서 48 CSS 픽셀로 이동한다. 최종 640×720 창에 `open close grab release grab cancel drop touch scroll resize done`이 표시된다. [CLI 회귀 테스트](../../crates/dui/tests/browserless_expand_cli/exploration/pointer.rs)는 새 실행에서 좌표 6개, 앱 이벤트 20개와 가능한 동작을 확인한다. `cargo test --locked -p dui --bin dui chromium::replay_reference::pointer::native_pointer -- --ignored --nocapture`를 실행해 [실제 브라우저 관측값](../../fixtures/state-replay/pointer-expected.json)과 대조한다.

탐색기는 직접 등록된 리스너와 현재 포인터 상태를 근거로 `hover`, `leave`, `press`, `release`, `cancel`, `touch`를 제안할 수 있다. 드래그 목적지, 휠 이동량과 새 창 크기는 입력 계획에 지정한다. 워커는 합성 이벤트를 보낸다. 이 사례는 데이터 없는 드롭의 수락 여부를 확인한다. 파일 전송(#2152), CSS 호버 그리기, 연속적인 장치 움직임, 페이지 확대와 모든 스크롤 위치 복원(#315)은 미검증이다. 창 크기를 바꾸면 클라이언트와 미디어 쿼리가 읽는 크기를 기록한다. 변경 후 레이아웃은 별도 검증이 필요하다.

<a id="history-replay"></a>

## 15. 한 문서 안에서의 방문 기록

§6을 마친 후 [라우터](../../fixtures/state-replay/history.ts)를 빌드하고 [동작 11개](../../fixtures/state-replay/history.json)를 재생합니다. 앱이 상품 링크를 `pushState`로 처리하고 상세 링크는 프래그먼트로 이동합니다. `back`과 `forward`의 `targetId`는 `history`입니다.

```sh
app=$(mktemp -d)
cp fixtures/state-replay/history.html "$app/index.html"
cp fixtures/state-replay/catalog.built.css "$app/"
node_modules/.bin/tsc --ignoreConfig --target es2022 --module esnext --skipLibCheck --outDir "$app" fixtures/state-replay/history.ts
run=$(target/debug/dui --offline map "$app" | jq -r .output)
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/history.json \
  --explore --explore-runs 1 --out "$run/history-graph.json"
jq '.replays[0].trace.replay.steps[] | [.targetId,.kind,.outcome,(.navigation|map(.kind))]' "$run/history-graph.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/history.json \
  --replay "$run/history-graph.json" --replay-id r0 --out "$run/history-model.json"
```

세 번째 동작은 쿼리를 바꾸고 항목 3을 유지합니다. 네 번째 동작은 같은 주소를 추가해 항목 4를 만듭니다. 화면 문구가 `Catalog`로 같아도 앞뒤로 이동하면 가능한 동작이 달라집니다. `Details`에서 돌아와 `cart`를 한 번 누르면 항목을 추가한 뒤 교체합니다. 이전의 앞으로 가기 항목은 사라지고 `Cart`가 표시됩니다.

[CLI 테스트](../../crates/dui/tests/browserless_expand_cli/exploration/history.rs)는 두 화면 크기에서 동일 빌드와 명시적으로 지정한 루프백 서버를 각각 실행해 복원한 모델과 새로 실행한 모델을 비교합니다. [독립 대조](../../crates/dui/src/chromium/replay_reference/history.rs)는 브라우저 방문 기록을 읽고 [항목 순서와 문구](../../fixtures/state-replay/history-expected.json)를 확인합니다. §11에 따라 브라우저를 설정하고 `cargo test --locked -p dui --bin dui chromium::replay_reference::history:: -- --ignored --nocapture`를 실행합니다.

한 문서 안의 방문 기록만 관측합니다. 차단된 목적지, 열 수 없는 문서, 확인한 목록 범위 밖의 이동은 경로를 멈추고 이후 동작을 미방문으로 남깁니다. 서버는 링크를 대신해 다른 문서를 가져오지 않습니다. [방문 기록 근거](source-model.md#action-replay)를 참고하세요.

<a id="replay-departure"></a>

### 화면을 떠나는 단계

재생은 맵의 한 화면에 속합니다. 첫 단계 전의 페이지가 요청한 컴포넌트를 입증해야 합니다. 첫 페이지에 없던 컴포넌트를 이후 단계가 대신 입증할 수는 없습니다. 각 단계 후 [경로 규칙](../../crates/dui-expand/src/replay_route.rs)이 페이지가 거친 주소를 맵과 비교합니다. 모델과 단순한 주소만 읽으므로 어떤 페이지 호스트에서도 쓸 수 있습니다.

| 단계 후의 페이지 | 결과 |
| --- | --- |
| 다른 화면의 경로 또는 경로 패턴 | 그 화면으로의 전이. 공유 레이아웃이 출발 컴포넌트를 유지해도 같음 |
| 같은 화면에서 쿼리, 프래그먼트 또는 경로 매개변수만 다름 | 같은 화면의 상태 |
| 맞는 화면이 없고 페이지가 출발 컴포넌트를 계속 입증함 | 주소만 바뀐 같은 화면의 상태 |
| 맞는 화면이 없고 페이지가 컴포넌트를 더 이상 입증하지 못함 | 해결되지 않은 목적지, `unmapped` |
| 맞는 화면이 여러 개 | 해결되지 않은 목적지, `ambiguous` |
| 다른 출처 또는 인증 정보가 든 주소 | 해결되지 않은 목적지, `external`. 주소는 차단된 채로 남고 아무것도 가져오지 않음 |
| 주소는 같고 컴포넌트가 없음 | 진단 `replay-left-component`가 붙은 같은 화면의 상태 |

리디렉션은 마지막 화면으로 이어집니다. 도중에 거친 주소는 `via`에 남고, 맵에 선언된 리디렉션도 따라갑니다. 앱의 다른 문서로 가는 링크도 같은 방식으로 목적지를 기록합니다. 런타임은 문서 하나만 유지하므로 그 단계의 결과는 `documentUnavailable`로 남습니다.

화면을 떠난 단계는 `departure`로 기록합니다.

```json
{
  "step": 2,
  "route": "/orders/42",
  "to": { "kind": "screen", "screen": "route:/orders/:id" },
  "via": ["/old-orders"],
  "inputs": { "queryKeys": ["page"], "storage": [], "sessionStorage": ["token"], "cookies": [] }
}
```

`step`은 `steps`에서 0부터 시작하는 인덱스이며 동작을 가리킵니다. 이후 단계는 모두 `unvisited`입니다. 그 단계들은 목적지 실행에 속합니다. 출발 화면은 그 단계 직전 자기 페이지의 모델을 유지합니다. dui는 그 앞까지의 단계를 다시 실행하고, 반복되지 않으면 결과를 거부합니다. 그래프 추적에는 이 단계의 페이지가 없고 이유가 `departure`인 공백으로 나옵니다. 탐색은 그 지점에서 이어지지 않습니다. 모든 화면의 아카이브는 이 단계를 [`Screen.departures`](#saved-departures)에 남기고 진단 `browserless-replay-departure`로 목적지를 알립니다.

`inputs`에는 이름만 있습니다. 같은 값으로 목적지를 실행하려면 `initialState`에서 같은 단계를 재생합니다. `route`와 `via`는 쿼리와 프래그먼트가 없는 경로입니다. 외부 `route`는 출처와 경로이거나, `mailto:`처럼 주소의 스킴만 담습니다. 경로 자체에 비공개 값이 있을 수 있으므로 모델이나 그래프를 공유하기 전에 검토하세요. 커버리지 보고서는 [검토한 경로만](web-viewer.md) 표시하며 `departure`를 복사하지 않습니다.

<a id="saved-departures"></a>

**모든 화면의 아카이브.** `dui expand --all-screens`는 이런 단계를 해당 화면의 선택 목록 `departures`에 기록합니다.

```json
{
  "state": "signed-out", "replay": "open-orders", "step": 1, "action": "click",
  "element": "src/Login.tsx#Login/4",
  "route": "/orders",
  "to": { "kind": "screen", "screen": "route:/orders" },
  "inputs": { "queryKeys": [], "storage": [], "sessionStorage": [], "cookies": [] }
}
```

- `state`는 화면을 떠난 단계를 시작할 때의 상태이며 `default`일 때도 씁니다. 상태 이름은 모델이 아니라 `source-inputs.json`에만 있습니다. 그래서 모델 검사는 이름이 있는지만 확인하고 그런 상태가 존재한다고 주장하지 않습니다. 상태 이름을 바꾸면 다음 `dui expand`까지 예전 이름이 남습니다.
- `element`는 그 단계가 동작한 이 화면의 요소입니다. 없으면 `elementReason`이 이유를 알립니다. `treeAddress`(페이지 안의 위치로 대상을 가리킨 단계), `history`(뒤로 또는 앞으로 이동), `missing`과 `several`(그 ID를 가진 요소가 없거나 둘 이상)입니다.
- `replay`는 직접 붙인 재생 이름이며 그대로 기록합니다. 비공개 데이터를 넣지 마세요.
- 실행이 상태를 알 수 없으면 항목을 쓰지 않고 진단과 그 이유를 남깁니다.

뷰어는 카드가 보여 주는 상태에서 본 링크만 관측된 것으로 표시합니다. 다른 상태에서 본 단계는 링크를 그대로 두고, 상세 정보에 그 상태의 이름을 표시합니다. 한 요소가 서로 다른 곳으로 이어졌다면 모두 나열합니다. 어떤 재생도 떠나지 않은 화면에는 목록이 없습니다. 이전 아카이브에는 진단만 있으며 그 문구를 데이터로 읽지 않습니다.

390×844와 1440×920에서 이 사례들을 확인하려면 `cargo test --locked -p dui --test browserless_expand_cli replay_navigation::`를 실행합니다.

<a id="input-variants"></a>

## 16. 응답 및 세션 예제 입력

§6에 따라 [목록 앱](../../fixtures/state-replay/variants.ts)을 빌드합니다. [입력 파일](../../fixtures/state-replay/variants.json)은 `load` 동작을 한 번 지정합니다. 대기, 빈 목록, 서비스 장애 예제부터 함께 실행합니다. `r3`을 선택하면 장애 화면을 다시 엽니다.

```sh
app=$(mktemp -d)
cp fixtures/state-replay/variants.html "$app/index.html"
cp fixtures/state-replay/catalog.built.css "$app/"
node_modules/.bin/tsc --ignoreConfig --target es2022 --module esnext --skipLibCheck --outDir "$app" fixtures/state-replay/variants.ts
run=$(target/debug/dui --offline map "$app" | jq -r .output)
jq '.states.default.execution.variants |= .[0:3]' fixtures/state-replay/variants.json > "$run/samples.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs "$run/samples.json" \
  --explore --explore-depth 1 --explore-runs 4 --out "$run/variants-graph.json"
jq '{variants, next: [.configurations[] | {id,availableActions}]}' "$run/variants-graph.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs "$run/samples.json" \
  --replay "$run/variants-graph.json" --replay-id r3 --out "$run/variants-model.json"
```

기준 화면은 `Ready`와 `open`을 표시합니다. 대기 중에는 `Loading`이 표시되고 버튼이 없습니다. 빈 목록이면 `refresh`, HTTP 503이면 `retry`가 나타납니다. `.[3:5]`로 HTTP 403과 요청 실패를, `.[5:8]`로 비로그인, 쿠키 누락, 편집 권한을 확인합니다. `.[2:3]`과 `--explore-runs 5`로 재시도 후 `Ready`에 도달하는 경로를 따라갑니다. [CLI 회귀 테스트](../../crates/dui/tests/browserless_expand_cli/exploration/variants.rs)는 동작 계획 없이도 `load`를 찾습니다.

기준 경로가 정확히 일치하는 동일 출처 경로를 요청하거나 지정한 저장소 키를 모두 읽으면 해당 예제 입력을 시도합니다. 쿠키 읽기는 쿠키 모음에 접근했다는 근거만 제공합니다. `waiting`과 `failure`는 기존의 전체 요청 모드를 선택합니다. `response`는 선언한 리소스 하나를 대체합니다. `session`은 문자열로 키 값을 제공하고 `null`로 키를 제거합니다. 합성 값만 사용합니다. 각 분기는 같은 동작 순서로 처음부터 실행합니다. 예제 입력이 있는 변경 추적 세션은 탐색을 다시 실행하고 결과가 같으면 갱신을 생략합니다.

`cargo test --locked -p dui --bin dui chromium::replay_reference::variants:: -- --ignored --nocapture`로 [통제한 HTTP와 브라우저 저장소](../../crates/dui/src/chromium/replay_reference/variants.rs)를 [관측한 동작](../../fixtures/state-replay/variants-expected.json)과 비교합니다. [근거와 한도](source-model.md#action-replay)를 참고하세요.

<a id="ordered-deliveries"></a>

## 17. 전달 순서, 취소와 재연결

§6에 따라 [클라이언트](../../fixtures/state-replay/schedule.ts)를 빌드하고 [시간표](../../fixtures/state-replay/schedule.json)로 실행합니다. 앱이 반복 타이머를 시작하고 시간 제한 콜백에서 이전 요청을 취소합니다. 재시도 후 두 응답 중 마지막에 도착한 응답에 따라 확인할 수 있는 결과가 달라집니다.

```sh
app=$(mktemp -d)
cp fixtures/state-replay/schedule.html "$app/index.html"
cp fixtures/state-replay/catalog.built.css "$app/"
node_modules/.bin/tsc --ignoreConfig --target es2022 --module esnext --skipLibCheck --outDir "$app" fixtures/state-replay/schedule.ts
run=$(target/debug/dui --offline map "$app" | jq -r .output)
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/schedule.json \
  --explore --explore-runs 1 --out "$run/schedule-graph.json"
jq '.replays[0].trace.pages[] | {timeMs, deliveries}' "$run/schedule-graph.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/schedule.json \
  --replay "$run/schedule-graph.json" --replay-id r0 --out "$run/schedule-model.json"
```

12 ms에 앱이 요청을 취소합니다. 30 ms에 `inspect-right`와 `listen`이 나타납니다. 입력 사본에서 `delayMs` 값 6과 14를 맞바꾸고 다시 탐색하면 `inspect-left`가 나타납니다. `listen`으로 EventSource를 다시 연결하고 첫 번째 WebSocket이 닫힌 뒤 두 번째 WebSocket을 엽니다. 48 ms의 다음 동작은 `done`입니다. 기록은 반복 타이머에서 취소한 세 번째 호출과 열지 않은 채널을 구분합니다. [회귀 테스트](../../crates/dui/tests/browserless_expand_cli/exploration/schedule.rs)는 시간표가 맞지 않아도 마지막으로 검증한 화면이 유지되는지 확인합니다.

Chromium과 `openssl`이 있는 환경에서 `cargo test --locked -p dui --bin dui chromium::replay_reference::schedule:: -- --ignored --nocapture`를 실행합니다. [명시적으로 켜는 루프백 서버](../../crates/dui/src/chromium/replay_reference/schedule.rs)는 첫 결과를 관측한 뒤 두 번째 응답을 보냅니다. 워커의 가상 시각과 독립적으로 [앱 이벤트와 다음 동작](../../fixtures/state-replay/schedule-expected.json)을 확인합니다. [근거와 한도](source-model.md#action-replay)를 참고하세요.

<a id="replay-visit"></a>

## 18. 방문한 화면 다시 열기

앞 절의 [두 동작을 실행하는 클라이언트](../../fixtures/state-replay/schedule.ts)는 `r0`에서 화면을 세 번 방문합니다. §6에 따라 클라이언트를 빌드하고 전체 경로를 기록한 뒤 같은 리비전의 1번 방문을 다시 엽니다. 두 명령에서 같은 뷰포트를 사용합니다.

```sh
app=$(mktemp -d)
cp fixtures/state-replay/schedule.html "$app/index.html"
cp fixtures/state-replay/catalog.built.css "$app/"
node_modules/.bin/tsc --ignoreConfig --target es2022 --module esnext --skipLibCheck --outDir "$app" fixtures/state-replay/schedule.ts
run=$(target/debug/dui --offline map "$app" | jq -r .output)
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/schedule.json \
  --explore --explore-runs 1 --out "$run/schedule-graph.json"
revision=$(jq -r .revision "$run/schedule-graph.json")
jq '.transitions[] | {from, action, to, guard, effects}' "$run/schedule-graph.json"
target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --execute --width 390 --height 844 --inputs fixtures/state-replay/schedule.json \
  --replay "$run/schedule-graph.json" --replay-id r0 \
  --replay-revision "$revision" --replay-visit 1 --out "$run/visit.json" | jq .visitResult
```

0번 방문에서는 `start`를 사용할 수 있습니다. 1번 방문에서는 `tick tick timeout abort retry left right`와 `inspect-right`, `listen`이 나타납니다. 2번 방문에서는 `done`을 사용할 수 있습니다. [선택한 방문의 예상 결과](../../fixtures/state-replay/graph-expected.json)는 `index.html` 2행 1열의 입력 컴포넌트를 가리킵니다. 이 링크는 컴포넌트의 위치입니다. 핸들러와 가드, 추론한 효과는 여전히 알 수 없습니다. 소스 경로는 기록된 작업 트리에서 매핑한 앱 디렉터리를 기준으로 해석합니다. 소스가 없으면 저장소 루트나 다른 작업 트리의 같은 이름 파일로 대체하지 않습니다.

CLI는 기록한 경로와 빌드를 검증한 후 더 짧은 경로가 필요하면 새 페이지에서 해당 지점까지 실행합니다. 원래 경로에서 관측한 의존성만 허용합니다. 입력 변경, 알 수 없는 방문, 바뀐 전이, 오래된 빌드, 비교 실패가 발생하면 이전 모델을 유지합니다. 두 선택 옵션을 모두 생략하면 기존처럼 전체 경로를 복원합니다. `cargo test --locked -p dui --test browserless_expand_cli exploration::graph::`로 [방문 선택 회귀 테스트](../../crates/dui/tests/browserless_expand_cli/exploration/graph.rs)를 실행합니다. 이 검사는 [뷰어 입력](source-model.md#action-replay)을 확인합니다. 데스크톱과 WebAssembly의 화면, 포커스, 그리기는 각각 대조해야 합니다.

<a id="replay-view"></a>

### 두 뷰어에서 기록한 방문 확인하기

위의 빌드와 `run`을 사용합니다. `DUI_GPUI_WEB_DIR`은 [빌드한 뷰어](web-viewer.md)를, `DUI_DESKTOP_BIN`은 같은 리비전의 네이티브 빌드를 가리키게 합니다. 원래 실행과 두 로컬 뷰를 서로 다른 디렉터리에 저장합니다. 데스크톱 창을 닫으면 WebAssembly 뷰어를 시작할 수 있습니다.

```sh
views=$(mktemp -d)
export DUI_REPLAY_VIEWS="$views"
export DUI_BIN="$PWD/target/debug/dui"
for size in 390x844 1440x920; do
  record="$views/$size.json"
  "$DUI_BIN" --offline expand "$run/source-model.json" --component 'index.html#document' \
    --execute --width "${size%x*}" --height "${size#*x}" --inputs fixtures/state-replay/schedule.json \
    --explore --explore-runs 1 --out "$record"
  revision=$(jq -r .revision "$record")
  "$DUI_BIN" --offline expand "$run/source-model.json" --component 'index.html#document' \
    --execute --width "${size%x*}" --height "${size#*x}" --inputs fixtures/state-replay/schedule.json \
    --replay "$record" --replay-id r0 --replay-revision "$revision" --replay-visit 1 \
    --replay-view --replay-source --out "$views/$size/graph.json"
done
"$DUI_BIN" desktop --replay-view "$views/390x844" --width 390 --height 844
"$DUI_BIN" --offline serve "$views/1440x920" --viewer gpui --no-execute
```

CLI가 빌드와 기록된 모든 경로를 확인한 다음 각 미리보기에 필요한 구간까지 동작을 재생합니다. 로컬 `graph.json`에는 버전 1 `replayView`와 그 체크섬 `replaySha256`이 들어 있습니다. 체크섬으로 수정 여부를 감지할 수 있지만 보낸 사람을 인증할 수는 없습니다. 아카이브 하나의 한도는 미리보기 32개와 64 MiB입니다. 어느 한도를 넘더라도 실행 횟수나 깊이를 줄여 다시 기록합니다. 확인에 실패하면 이전 그래프를 유지합니다.

뷰어는 선택한 리비전과 재생 경로에서 방문 번호에 맞는 화면을 기록 당시 뷰포트로 엽니다. 방문 번호는 0부터 시작합니다. 방향키로 미리보기 사이를 이동하고 Tab과 Shift+Tab으로 컨트롤 사이를 이동합니다. Enter로 방문을 선택하거나 소스 줄을 열고 닫습니다. 두 뷰어는 같은 모델을 사용하며 방문을 바꿀 때 앱 코드를 실행하지 않습니다. 검사 패널은 관찰한 상태와 동작, 소스 후보, 차단된 동작, 실패한 경로, 미방문 분기를 구분합니다. 전이 조건과 효과를 뒷받침하는 근거가 없으면 알 수 없음으로 표시합니다.

실행 순서를 지정한 기록에서는 **Scheduled events**에 선택한 방문의 가상 시각과 마지막으로 전달된 이벤트가 표시됩니다. 전달과 취소 건수는 직전 방문 이후의 집계입니다. 대기 중인 이벤트에는 예정 시각이 있습니다. 아직 시작하지 않은 요청이나 연결의 이벤트는 별도로 표시합니다. 방문 1에서는 6건이 전달되고 2건이 취소됐으며 12건은 요청이나 연결이 시작되지 않았습니다. 30 ms에 Fetch 4가 마지막으로 도착합니다. 두 지연 시간을 바꾸면 Fetch 3이 마지막으로 도착해 `inspect-left`를 사용할 수 있습니다.

`--replay-source`를 지정하면 확인된 로컬 소스 한 줄이 포함됩니다. 생략하면 해당 줄을 아카이브에 넣지 않습니다. 위치 정보가 없거나 오래됐거나 지원되지 않으면 검사 패널에 그 이유가 나타납니다. 저장된 발췌문은 기록한 리비전의 내용이며 이후 편집 내용을 읽지 않습니다. 아카이브와 캡처는 로컬 프로젝트 데이터로 취급합니다.

[네이티브 검사](../../apps/desktop/src/snapshot/replay_tests.rs)와 [WebAssembly 검사](../../crates/dui/src/chromium/replay_reference/viewer/visits.rs)를 각각 실행합니다. 후자는 검증용으로 로컬에 설치한 Chromium이 필요합니다. 두 검사 모두 [픽스처](../../fixtures/state-replay/graph-expected.json)를 실행하고 390×844와 1440×920에서 화면을 저장합니다.

```sh
DUI_REPLAY_PICTURES=$(mktemp -d) cargo test --locked --manifest-path apps/desktop/Cargo.toml \
  -- navigate_verified_visits --ignored --test-threads=1
DUI_REPLAY_WEB_PICTURES=$(mktemp -d) cargo test --locked -p dui --bin dui \
  -- visit_tour --ignored --test-threads=1
```

<a id="project-replay"></a>

## 19. 독립 관찰과 재생 비교

[사례 파일](../../fixtures/state-replay/projects.json)은 빌드 리비전, 잠금 파일, 세션, 동작 순서와 예상 결과를 고정한다. 마지막 화면에서 컨트롤 위치와 크기의 각 값에 2 CSS 픽셀 오차를 허용한다. [뷰어 빌드 도구](web-viewer.md), 데스크톱 GPU 또는 지원하는 소프트웨어 백엔드, Chrome과 pnpm 10.34.10이 필요하다. Chrome이 일반적인 경로에 없으면 `DUI_CHROMIUM`을 지정한다. `--reference`에서만 브라우저를 시작한다. 출력 디렉터리는 로컬 아카이브, 빌드 파일과 화면 캡처가 들어 있으므로 비공개로 유지한다.

[검색 예제](../../fixtures/state-replay/client.ts)에서 비로그인과 실패 후 복구 경로를 실행한다. 대시보드는 컴파일한 빌드를 사용하고 소스 컴파일러의 타입은 이 검사에 사용하지 않는다. 두 엔진에 같은 주석 전용 원격 스타일시트를 제공한다. 독립 검사는 실제 포커스 이동, 입력과 클릭을 실행하고 접근성 트리와 컨트롤 위치를 읽는다. CLI는 제한된 실행을 기록하고 각 방문을 처음부터 재생해 복원한다. 방문마다 표시된 결과나 선택된 탭, 컨트롤의 이름과 역할, 선택 여부, 사용 가능 여부와 포커스를 비교한다. 문구가 그대로여도 실행한 동작의 순서와 내용을 확인한다. 최종 레이아웃을 새 환경에서 실행한 결과와 비교하고 오래된 리비전과 편집한 전이도 거부한다.

```sh
npm ci
root=$(mktemp -d)
git clone https://github.com/satnaing/shadcn-admin.git "$root/project"
git -C "$root/project" checkout --detach e16c87f213a5ba5e45964e9b67c792105ec74d26
(cd "$root/project" && pnpm install --frozen-lockfile && pnpm run build)
cargo build --locked --manifest-path apps/desktop/Cargo.toml
(cd adapters/render-gpui && trunk build --release --locked --cargo-profile release-wasm --public-url ./ --dist target/web)
export DUI_DESKTOP_BIN="$PWD/apps/desktop/target/debug/dui-desktop"
export DUI_GPUI_WEB_DIR="$PWD/adapters/render-gpui/target/web"
cargo run --locked -p dui-check -- replay-project --reference "$root/project" "$root/evidence"
cargo run --locked -p dui-check -- replay-project --check "$root/evidence"
cp -R "$root/evidence" "$root/wrong"
case_dir="$root/wrong/web.replay.project.guest.390x844"
cp "$case_dir/invalid-edge.json" "$case_dir/graph.json"
cargo run --locked -p dui-check -- replay-project --check "$root/wrong"
```

처음 두 검사는 성공해야 하고 마지막 명령은 수정한 복사본에서 실패해야 한다. `--check`는 빌드 없이 보관한 근거와 `project-replay.json`을 다시 비교한다. 관찰 누락, 입력 변경과 보고서 불일치는 실패로 처리한다. 행별 파일 해시, 시도 횟수, 탐색과 복원 시간, 보관한 그래프 바이트 수와 워커 최대 RSS를 확인한다. 각 뷰어는 자신이 새로 그린 화면을 재현해야 한다. 컨트롤 위치와 문제 수는 따로 비교한다. 크기마다 5번 연속 저장하고 해당 번호의 WebAssembly 화면이 그려지기까지 걸린 시간의 중앙값과 최근접 순위 p95를 구한다. 갱신이 누락되면 검사가 실패한다.

문제 수와 함께 `knownGaps`를 확인한다. 검색 예제에서 Web에만 [시스템 글꼴 대체](web-viewer.md#system-ui-line-break)가 한 건 나타날 수 있다. 뷰어는 첫 보고 항목이 짧으면 `firstUnrenderable`에 기록한다. 차이가 있을 때는 속성, 값과 사유가 모두 `catalogWebFont`와 일치해야 한다. 건수만 있거나 다른 글꼴 대체 또는 추가 실패가 있으면 검증에 실패한다. 대시보드에는 이 예외가 없다.

`web.replay.project`는 390×844와 1440×920에서 3개 경로를 기록한다. 비활성 동작 시도에는 나가는 전이가 없다. 같은 화면에 머무는 동작도 다음 선택을 바꿀 수 있다. CLI는 시계와 시드를 고정한다. 독립 관찰 범위는 지정한 단계로 한정되며 가능한 동작의 총수는 알 수 없다. 이 결과로 Web을 인증하거나 두 뷰어의 픽셀이 일치한다고 판단할 수 없다.
