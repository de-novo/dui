# 스타일 래퍼 손실의 원인과 수정 지점

[English](../en/style-loss-causes.md) · [简体中文](../zh-CN/style-loss-causes.md) · [한국어](../ko/style-loss-causes.md)

## 빌드된 CSS의 캐스케이드 교체 (#404)

| 질문 | 근본 원인 | 근거와 판단 |
|---|---|---|
| 라이브러리의 선택자 명시도를 쓰면 v1 모델이 유지되는가? | 기존 추출기는 인식하지 못한 형제 선택자에 최대 가중치를 준다. 라이브러리의 명시도 계산에서는 `#home`이 `.missing + .card`보다 우선한다. | 기존 모델은 네 방향의 패딩을 모두 미확정으로 기록했다. 두 후보는 4개 모두 12px로 기록하고 다른 선언을 출처로 가리켰다. Chrome도 두 너비에서 12px로 계산했다. 불확실성과 선언 출처를 보존할 수 있을 때까지 v1 동작을 유지한다. [입력 사례](https://github.com/de-novo/dui/issues/404#issuecomment-7213701875) · [출력 실측](https://github.com/de-novo/dui/issues/404#issuecomment-7218235319) |
| 공식 TSX 추출 57건에서 왜 차이가 드러나지 않았는가? | 명시도 함수를 호출한 추출은 5건이었다. Tailwind 추출 4건에서 발생한 864회 호출은 두 구현 모두 미확정으로 처리했다. 나머지 1건의 `.external div` 호출 3회는 두 구현의 가중치가 모두 1025였다. | 복원한 simplecss 0.2.2 후보와 기존 구현의 모델 JSON은 57건 모두 바이트 단위로 일치했다. 별도로 돌린 형제 선택자에서는 네 방향 패딩과 출처 선언이 바뀌었다. 이후 교체 검증에는 공식 사례와 이 반례를 함께 사용한다. [호출별 해시와 대조군](../../experiments/cascade-tsx-fixture-parity/README.md) |
| 토큰 검사로 v1 명시도를 보존하면서 수작업 코드를 줄일 수 있는가? | 라이브러리는 명시도의 각 항목을 255에서 멈춘다. 기존 함수는 클래스 가중치를 계속 더하므로 클래스 256개가 255개보다 우선할 수 있다. | 두 줄짜리 후보로 교체하자 모델을 생성한 경계 사례 9개 중 6개가 달라졌다. 클래스 256개에서는 두 모델 모두 미확정이었지만 가리키는 선언이 달랐다. 토큰 검사 후보는 함수 본문이 16줄(기존 14줄)이었고 함수 단독 비교에서 생성 문자열 22,621개 중 3,065개의 반환값이 달랐다. 기존 함수를 유지한다. [함수 비교와 CLI 대조군](../../experiments/cascade-specificity-guard/README.md) |
| Servo 선택자 매칭을 실제로 실행하면 WASM 비용은 얼마인가? | 이전 호출 프로그램에서는 컴파일러가 사용하지 않는 매칭 코드를 제거할 수 있었다. | 파서와 노드 3개로 구성된 릴리스 WASM은 87,771바이트였다. `selectors` 0.43.0 매칭을 켜면 30,774바이트가 늘어 총 118,545바이트가 됐다. 빌드 순서를 뒤집어도 두 해시는 같았다. Node에서 ID·자식·형제 선택자의 결과는 각각 1, 1, 0이었다. [WASM 실행 및 실측](../../experiments/cascade-matcher-wasm-run/README.md) |
| 미디어 쿼리 파서를 교체하면 기존 너비 판정이 유지되는가? | Lightning CSS는 `calc(390px)` 같은 표현을 px 기준값으로 정규화하지만 고정 버전은 이를 미확정으로 남긴다. 반대로 기존 함수가 받아들이는 `390.px`를 라이브러리는 거부한다. | 쿼리 107개를 너비 7개에서 비교해 749건 중 658건이 일치했다. 경계값·부등호·압축기의 부정 조건·소수 임계값 364건은 모두 같았다. 후보가 기존 미확정을 판정한 경우는 84건, 기존 판정을 미확정으로 바꾼 경우는 7건이었다. 모델 단위 대조에는 기존 추출기를 사용했다. [입력별 판정과 소스 범위](../../experiments/cascade-media-parity/README.md) |
| 너비 판정이 바뀌면 v1 모델 JSON도 바뀌는가? | 라이브러리가 미확정 미디어 조건을 참으로 판정하면 해당 선언의 값이 확정된다. 거짓으로 판정하면 앞선 선언이 승자가 될 수 있다. | 쿼리 19개를 너비 390과 1440에서 추출해 모델 18건이 달라졌고, 16건은 같았으며 4건은 양쪽 모두 같은 파싱 오류였다. 달라진 16건은 기존 선언에서 네 방향 패딩이 12px로 확정됐다. 나머지 2건은 기본 8px 선언으로 출처도 바뀌었다. 실험용 추출기는 라이브러리가 미리 계산한 판정값을 읽었다. [모델 쌍과 원본 범위](../../experiments/cascade-media-model-parity/README.md) |
| 라이브러리가 패딩을 전개하면 v1 값과 출처가 유지되는가? | 실험용 어댑터는 좌우 값이 다를 때 왼쪽에서 오른쪽으로 쓰는 방향을 가정해 논리 방향을 정했다. 라이브러리는 단순 계산식을 확정하고 사용자 정의 속성 참조는 호출자가 해석하도록 남겼다. | 스타일시트 13개를 두 너비에서 비교해 모델 16건이 일치하고 10건이 달라졌다. `8vw`는 양쪽 모두 미확정이었지만 값에 기록된 텍스트와 사유가 달랐다. 확인한 출처 224곳은 모두 원문과 일치했다. v1 패딩 처리를 유지한다. [파서 실행 결과와 입력 사례](../../experiments/cascade-padding-parity/README.md) |
| 요소 하나에서 패딩 어댑터의 실행 비용은 얼마였는가? | 후보는 추출할 때마다 Node를 시작해 Lightning CSS를 실행했고 기존 32줄짜리 축약형 함수도 유지했다. | 좌우 대칭 패딩은 모델 바이트가 같았고 추출 시간 중앙값은 기존 0.1714ms, 후보 32.0739ms였다. 비대칭 패딩은 모델이 달랐고 중앙값은 각각 0.2017ms와 32.0689ms였다. 두 번 예열한 뒤 각 입력과 구현별로 11회씩 교차 측정했다. [측정 원자료와 모델](../../experiments/cascade-padding-cost/README.md) |

## 저장 후 화면 갱신 실험에서 확인한 원인

| 단계 | 근거와 영향 | 수정 지점 또는 남은 질문 |
|---|---|---|
| 증분 추출 | shadcn-admin에서 텍스트를 편집하면 재사용 파일 207개의 import 검사를 건너뛰어 감시 모델에 진단 20개 중 16개만 남았다. 같은 소스에서 검사를 다시 실행하면 4개가 복원되고 정규화한 모델이 새 추출 결과와 바이트 단위로 일치했다. [강제 재검사](../../experiments/style-wrapper-round2/invalidation-admin-cause/README.md) | 고정한 버전에서 파일별 import 진단을 캐시하자 제목 편집 2회와 원복 모두 새로 추출한 모델과 일치했다. 누락된 import 대상 파일을 만들면 다시 검사해 해당 경고를 제거했고, 중복 진단은 없었다. [캐시 재사용 및 대조 실험](../../experiments/style-wrapper-round2/invalidation-import-replay/README.md) |
| import 진단 복구 후 저장 지연 | 기존 admin 측정에서는 감시기가 진단 4개를 누락해 새 모델과 일치하지 않았다. 복구 버전에서는 매번 모델 원복을 확인한 뒤 편집했다. 60건 모두 화면에 표시됐고 진단 20개를 포함한 정규화 모델이 새 추출 결과와 일치했다. | 390×844에서 66ms 이내에 반영된 반복 편집은 전체·라우트·중립 필드 갱신 각각 5/9, 7/9, 3/9건이었다. 1440×920에서는 세 방식 모두 0/9건이었다. 비교 40건 모두 `route:/403` 카드의 출력만 바뀌었다. 이 바이너리는 렌더러 반환 ID를 기록하지 않았다. [첫 편집·반복 편집 지연과 원자료](../../experiments/style-wrapper-round2/invalidation-admin-replay-timing/README.md) |
| 화면 반영 관찰 | 비활성 카드의 홈 제목은 `pointer-events: none`을 상속해 포인터 검사에서 바깥 프레임이 잡혔다. 390px에서 동일 영역을 캡처하면 지정한 색상 픽셀 5,841개가 보였고 불투명하게 가리면 사라졌다. | 픽셀 대조군으로 검증한 관찰기로 24건 중 21건의 시간을 얻었다. 나머지 3건은 390px에서 예제 제목이 화면 밖에 있었다. [픽셀 대조군](../../experiments/style-wrapper-round2/invalidation-paint-control/README.md) |
| 갱신 대상 선택 | 두 선택적 갱신 방식 모두 스타일시트 편집 시 모든 카드를 갱신했다. 상속 색상 변경에서는 전체 갱신 대조군의 카드 4개가 바뀌었지만 두 방식 모두 루트 5개를 호출했다. 공유 색상 편집에서는 5개 모두 바뀌었다. | 상속 색상의 갱신 대상을 줄이려면 값을 사용하는 카드를 추적해야 한다. 공유 색상 편집은 대조군으로 유지한다. [편집별 관찰](../../experiments/style-wrapper-round2/invalidation-paired/evidence/style-cohort-warm/NOTE.md) |
| 렌더러 호출 집계 | AstroPaper의 반복 편집 18건에서 루트 45개가 같은 순서로 두 번 기록됐다. 원본 복원 후 대기는 150ms였고 전체 추출은 200.871–263.005ms 걸렸다. 후속 1440px 대조 실험에서 150ms 대기 시 반복 편집 6건 모두 복원·편집 패치가 측정 창에 함께 들어와 90번 반환했다. 직전 복원이 모델과 화면에 반영된 뒤 시작하면 6건 모두 편집 패치 하나와 반환 45번만 기록됐다. 기존 기록에는 마지막 패치만 남아 있다. [실시간 대조 실험](../../experiments/style-wrapper-round2/invalidation-astro-restore-control/README.md) [추적 기록 분석](../../experiments/style-wrapper-round2/invalidation-astro-cause/README.md) admin은 마운트된 화면 5개가 하나의 루트를 공유해 컴포넌트 ID만으로 각 카드를 구분할 수 없었다. | 별도 계측으로 카드 인스턴스별 진입·반환을 확인했다. 119/160건에서 반환 대상이 일치했고, 예상 카드마다 정확히 한 번 반환하고 모델도 일치한 경우는 83/160건이었다. admin 비교 40건 모두에서 변경되지 않은 인스턴스 5개가 추가로 호출됐다. [직접 계측](../../experiments/style-wrapper-round2/invalidation-renderer-entry/README.md) |
| AstroPaper 복원 시점 | 150ms만 기다리면 직전 복원이 다음 편집의 측정 구간에 들어올 수 있다. 복원 리비전 적용과 원래 제목 표시를 확인한 뒤 편집하자 두 너비에서 반복 편집 36건 모두 직전 복원에 이어 편집 패치 하나만 받았다. | 전체 42건에서 전체 갱신은 카드 45개를 한 번씩 반환했고, 라우트·중립 필드 갱신은 편집한 홈 카드 하나만 한 번 반환했다. 42건 모두 두 프레임 뒤에 편집한 문구가 보였고 감시 모델이 새로 추출한 Astro 모델과 일치했다. 66ms 이내에 표시된 편집은 0건이었다. [복원을 기다린 실험과 측정값](../../experiments/style-wrapper-round2/invalidation-astro-isolated/README.md) |
| admin의 공유 오류 화면 | `/403`을 편집하면 해당 컴포넌트와 이를 가져오는 오류 라우트 컴포넌트가 갱신 대상에 들어간다. 마운트된 화면 5개가 이 라우트 컴포넌트 ID를 메모 키로 공유해 내용이 그대로인데도 다시 반환됐다. 영향받은 루트 컴포넌트로 조회하면 40건 모두에서 실제 반환된 화면 6개와 일치했다. | 중립 필드 방식이 지정한 화면은 16개였고 실제 반환된 화면은 6개였다. 인스턴스 단위로 범위를 좁히더라도 두 카드가 실제로 같은 변경 입력에 의존하면 둘 다 갱신해야 한다. [조회 키 대조 실험과 반례](../../experiments/style-wrapper-round2/invalidation-shared-instance-control/README.md) |
| admin의 상속 스타일 갱신 | 제목을 3바이트 줄이자 스타일 선언의 소스 위치가 이동했다. 위치까지 비교하면서 상속 스타일 변경으로 판정했고, `ForbiddenError` 내부의 두 인스턴스를 통해 `Button`이 갱신 대상에 들어갔다. [단계별 검증](../../experiments/style-wrapper-round2/invalidation-admin-button-cause/README.md) | 소스 위치를 모델에 보존하고 비교에서만 제외하자 제목 편집 시 서버가 선택한 화면이 16개에서 6개로 줄었다. 저장된 모델의 복사본에서 색상값을 바꾸거나 선언 순서를 뒤집어 최종 `direction` 값을 바꾸면 두 비교 방식 모두 16개를 선택했다. 이 실험에서 측정한 범위는 서버의 화면 선택까지다. [값·순서 대조 실험](../../experiments/style-wrapper-round2/invalidation-style-value-control/README.md) |

## Linux의 GTK 그리드 열 병합

| 실험 대상 | 원인 | 픽셀 근거 |
|---|---|---|
| GTK 4.14.5 · `layout.grid` | 첫 자식이 차지하는 열을 2개에서 1개로 줄이자 할당 너비가 논리 픽셀 100에서 40으로 줄었다. 이 실험에서는 중립 모델의 열 수와 GTK 배치 값이 함께 바뀐다. | 두 뷰포트 모두에서 60 × 18 논리 픽셀 영역만 달라졌다. 배율 1에서는 기기 픽셀 1,080개, 배율 2에서는 4,320개다. 배율 1에서 원본과 변경 전 변환 결과는 모든 픽셀이 일치했다. [네이티브 캡처와 검증 범위](../../experiments/style-wrapper-round2/gtk-grid-native/README.md) |
| GTK 4.24.1 · `layout.grid` | 격리된 Ubuntu 26.10 환경에서 목표 버전을 실행했다. 프로세스가 로드한 GTK 라이브러리의 해시가 해당 환경의 파일과 일치했다. | 390×844와 1440×920, 배율 1과 2의 네 조합에서 원본·변환 결과·반복 캡처 PNG가 각각 일치했다. 열 병합을 줄이면 모든 조합에서 60 × 18 논리 픽셀 영역만 달라졌다. [목표 버전 네이티브 캡처](../../experiments/style-wrapper-round2/gtk-grid-pinned/README.md) |
| GTK 4.24.1 · `flow.block` | 상자 간격 6px에 인접 여백 7px와 9px가 더해져 두 자식 사이가 22px 벌어졌다. | 네 가지 너비·배율 조합 모두 원본·대상·반복 PNG가 일치했다. 간격만 없애면 두 번째 자식이 6px, 위 여백만 없애면 9px 이동했다. [네이티브 대조군](../../experiments/style-wrapper-round2/gtk-flow-block/README.md) |
| GTK 4.24.1 · `flow.inline` | GTK 텍스트 이터레이터와 위젯 할당 좌표 모두 자식의 x좌표가 35였다. 앵커를 마지막 텍스트 뒤로 옮기자 버퍼 오프셋이 5에서 12로, x좌표가 35에서 87로 바뀌었다. | 두 너비와 두 배율에서 원본·변환 결과·반복 캡처가 일치했다. 앵커를 옮기면 배율 1에서 기기 픽셀 840개, 배율 2에서 3,160개가 달라졌다. GSK 스냅샷 16개가 각각 X11 화면에서 직접 읽은 픽셀과 정확히 일치했다. [네이티브 대조군](../../experiments/style-wrapper-round2/gtk-flow-inline/README.md) |

## M1에서 측정한 Android 비지연 Grid

| 단계 | 근본원인과 근거 | 영향 | 검증한 수정과 대조군 |
|---|---|---|---|
| 중립 의미 매핑 → View 배치 | Compose는 첫 항목에 두 행을 할당한다. 레지스트리는 `rowSpan: 2`를 원본 잔여 정보로 보존하지만 View 계획에서 빠뜨려 GridLayout은 한 행만 할당한다. | 세 사각형을 54×18픽셀로 고정했을 때 마지막 형제의 시작점은 Compose (62, 26), View (8, 26)이다. 서로 겹치지 않는 54×18 영역 두 개가 두 너비에서 각각 관측한 1,944픽셀 차이 전체를 설명한다. | 실험용 계획에 항목별 행 병합 값을 보존하면 형제가 (62, 26)에 놓인다. Compose 원본을 고정한 채 두 너비 모두 차이가 0이 됐다. |
| 배치 대조군 | 자식 높이를 18픽셀과 36픽셀로 각각 고정하고 행 병합만 바꾸면 Compose의 마지막 형제가 각각 (+54, 0), (+54, −18) 이동한다. 기존 View에서는 위치가 그대로다. | 두 높이에서 각각 1,944픽셀 손실이 생겼고, 수정 후 모두 복원됐다. | 자식 너비를 고정하고 열 병합만 바꾼 두 대조군은 두 뷰포트 모두 차이가 0이었다. |
| 캡처 및 빌드 | 앞선 Linux 호스트는 android-34만 설치돼 SDK 조회에서 멈췄다. M1에서는 기존 compile SDK 37.1, JDK 17, Gradle 9.3.1, AGP 9.1.1을 사용했다. | Robolectric SDK 33 네이티브 Canvas로 13개 조건 × 뷰포트 2개 × 툴킷 2개 × 반복 2회에 해당하는 전체 프레임 PNG 104개를 얻었다. 반복 차이는 모두 0이었다. | mdpi에서 비지연 Compose Grid와 Android View를 독립적으로 그렸다. 별도 Gradle 실행에서 PNG 해시 104개가 모두 재현됐다. 에뮬레이터 캡처는 보류한다. |

[M1 환경](../../experiments/style-wrapper-round2/android-grid-source/evidence/host.txt) · [전체 프레임 측정값](../../experiments/style-wrapper-round2/android-grid-source/evidence/results.json) · [열 병합 대조군](../../experiments/style-wrapper-round2/android-grid-source/evidence/column-placement.json) · [390 비교](../../experiments/style-wrapper-round2/android-grid-source/evidence/plate-paired-390.png) · [1440 비교](../../experiments/style-wrapper-round2/android-grid-source/evidence/plate-paired-1440.png) · [이전 Linux 빌드](../../experiments/style-wrapper-round2/android-grid-source/evidence/linux-sdk34/gradle.txt)

## v1 체크리스트의 손실 판정 근거

아래 수치는 390·1440에서 체크리스트 판정에 사용한 후보의 전체 프레임 오차다. 뒤에 나오는 기존 카드와 개별 수정 대조군은 입력 조건이 다르다.

| 플랫폼과 의미 | 390 / 1440 | 원인·대조군·남은 불확실성 |
|---|---|---|
| Web `flow.block` | 3200/3200 | 매핑에서 서로 맞닿은 두 마진이 빠진다. 두 값을 보존하면 Chrome이 24px로 병합하고 프레임이 일치한다. [근거](../../experiments/style-wrapper-round2/web-layout-plates/README.md) |
| Web `layout.axis` | 386/4557 | flex basis·grow·shrink와 정렬이 빠진다. 이 필드를 복원하면 두 전체 프레임이 일치한다. 390px 화면의 고정 크롭에는 아이콘이 들어오지 않는다. [근거](../../experiments/style-wrapper-round2/web-layout-plates/README.md) |
| Web `control.action` | 836/836 | 등록된 버튼은 disabled를 보존한다. 카드에서 글꼴을 상속해 크기가 55.28×25px가 된다. 브라우저 기본 글꼴과 disabled를 함께 적용한 대조군은 정답의 46.39×21px와 일치한다. [근거](../../experiments/style-wrapper-round2/web-registered-actions/README.md) |
| Web `scroll.axis` | 4320/4320 | 스크롤 영역에서 두 축의 overflow와 8px 마진이 빠진다. 클리핑만 복원하면 1,280픽셀이 남고 마진도 복원하면 0이 된다. [근거](../../experiments/style-wrapper-round2/web-layout-losses/README.md) |
| Web `navigation.destination` | 623/623 | 계획 생성기가 요소 선택자를 처리하지 못해 오른쪽 마진 12px가 빠진다. 마진 복원 시 차이는 0이다. href만 추가해도 픽셀은 그대로이며 로컬 이동은 저장된 목적지를 따른다. [근거](../../experiments/style-wrapper-round2/web-registered-actions/README.md) |
| Web `length.resolve` | 0/0 | CSS 재생 결과는 일치하지만 em의 기준을 포함 블록으로 기록한다. 독립 대조군에서 width의 em은 요소 글꼴, font-size의 em은 부모 글꼴을 따랐다. [근거](../../experiments/style-wrapper-round2/web-length-bases/native-reference/README.md) |
| iOS `flow.inline` | 3145/3145 | UILabel은 문자열 구간을 RTL 시각 순서로 오른쪽에 배치하고, 결합한 SwiftUI 텍스트는 LTR 순서로 왼쪽에 배치한다. 시작점을 129px 옮겨 맞춰도 2,567픽셀이 다르다. 이 중 구간 순서만으로 설명되는 픽셀 수는 미확인이다. [근거](../../experiments/style-wrapper-round2/ios-inline/README.md) |
| iOS `text.run` | 778/778 | 줄바꿈한 텍스트는 양쪽 모두 잉크 띠 3개, 잉크 2,367픽셀이다. 이 배치에서 글리프 픽셀이 다르고 한 단어 대조군은 일치한다. 래스터와 셰이핑 각각의 기여도는 미확인이다. [근거](../../experiments/style-wrapper-round2/ios/README.md) |
| iOS `image.fit` | 24/24 | contain의 가장자리 표본은 일치한다. 이미지 경계에서 24픽셀이 다르고 채널 차이의 최댓값은 29다. 샘플링 방식의 기여도는 미확인이다. [근거](../../experiments/style-wrapper-round2/ios/README.md) |
| iOS `control.edit` | 167/167 | 두 필드를 같은 17pt 글꼴과 안쪽 여백으로 새 호스트에 배치하면 일치한다. 원래 167픽셀 차이를 일으킨 호스트 조건은 미확인이다. [근거](../../experiments/style-wrapper-round2/ios-control-causes/README.md) |
| iOS `control.action` | 1710/1710 | 비활성 UIKit 버튼을 bordered 구성으로 바꾸면 325픽셀이 남는다. 활성·비활성 버튼의 입력 처리는 기대와 일치한다. 남은 차이는 버튼 외형에서 확인해야 한다. [근거](../../experiments/style-wrapper-round2/ios-control-causes/README.md) |
| iOS `list.items` | 1397/1397 | 초기 행 키는 일치한다. SwiftUI는 컬렉션 뷰, UIKit은 기본 테이블 뷰를 쓴다. 세 가지 행 순서 모두 네이티브 행 외형이 다르다. [근거](../../experiments/style-wrapper-round2/ios/README.md) |
| iOS `navigation.destination` | 46951/216151 | 화면 전환 기록은 일치한다. 상단 116pt 띠는 상태 영역 여백과 내비게이션 바로 구성된다. 목적지 배경을 안전 영역 뒤까지 칠하면 두 너비에서 각각 436픽셀이 남는다. 시스템 UI 영역 안에서 244픽셀, 밖에서 192픽셀이 다르다. 제목이나 뒤로 가기 버튼의 글리프가 각각 얼마나 기여하는지는 미확인이다. [근거](../../experiments/style-wrapper-round2/ios-navigation-cause/README.md) |
| Android `flow.inline` | 24/24 | View는 ReplacementSpan으로 인라인 콘텐츠를 그린다. 계획만 바꾸면 156픽셀이 달라진다. span 치수와 글리프 그리기의 영향은 분리 검증이 필요하다. [근거](../../experiments/style-wrapper-round2/android-field-independent/README.md) |
| Android `layout.axis` | 1159/1159 | 배치 대조군에서 아이콘은 양쪽 모두 x=116에서 시작한다. 행 레이블 높이는 Compose 48px, View 40px다. 전체 차이에는 텍스트 그리기도 포함된다. [근거](../../experiments/style-wrapper-round2/android-field-independent/README.md) |
| Android `layout.grid` | 1944/1944 | 자식 크기를 고정해도 rowSpan이 빠지면 마지막 형제가 54px 이동한다. 값을 보존하면 두 전체 프레임이 일치한다. [근거](../../experiments/style-wrapper-round2/android-grid-source/README.md) |
| Android `text.run` | 1120/1120 | 너비 90px에서 텍스트 컨테이너 높이는 각각 76px와 79px다. 텍스트 여백과 글리프 배치는 독립적으로 검증해야 한다. [근거](../../experiments/style-wrapper-round2/android-field-independent/README.md) |
| Android `control.edit` | 15769/15769 | Material TextField와 EditText는 같은 200×80 영역에 다른 장식을 그린다. 계획의 값만 바꾸면 171픽셀이 달라진다. [근거](../../experiments/style-wrapper-round2/android-field-independent/README.md) |
| Android `control.action` | 940/940 | Material과 View 버튼의 최소 크기와 외형이 다르다. 계획의 레이블만 바꾸면 160픽셀이 달라진다. 외형 차이별 기여도는 미확인이다. [근거](../../experiments/style-wrapper-round2/android-field-independent/README.md) |
| Android `navigation.destination` | 224/224 | archive 경로는 올바른 목적지에 도달한다. Compose는 offset 적용 전에 16px 사각형을 칠하고 View는 두 축에 4px 마진을 준다. 사각형 위치가 같은 other 경로는 일치한다. [근거](../../experiments/style-wrapper-round2/android-list-nav-independent/README.md) |
| Android `style.winner` | 0/0 | padding과 background 순서를 뒤집으면 Compose에서 2,448픽셀이 달라진다. View에서는 setter 순서를 바꿔도 동일하다. 수식어 순서와 각 단계의 경계를 보존해야 한다. [근거](../../experiments/style-wrapper-round2/android-field-independent/README.md) |
| Android `style.default` | 320/320 | CompositionLocal 제공 범위 밖에서 Compose는 로컬 기본값을, View는 테마 배경을 쓴다. 기본값이 정해지는 위치에서 값을 해석해야 한다. [근거](../../experiments/style-wrapper-round2/android-field-independent/README.md) |
| Android `length.resolve` | 0/0 | 두 구현 모두 배치 전에 너비를 계산하고 Compose는 dp 상수를 적용한다. 고정 입력에서 부모 제안 크기 변경에 대한 반응은 미확인이다. [근거](../../experiments/style-wrapper-round2/android-field-independent/README.md) |
| macOS `flow.inline` | 381/381 | LTR 텍스트를 세로로 4pt 옮기면 잉크가 일치한다. RTL 대조군은 정렬 후에도 173픽셀이 남는다. 줄 시작점과 쓰기 방향을 따로 확인해야 한다. [근거](../../experiments/style-wrapper-round2/macos/README.md) |
| macOS `text.run` | 337/337 | 레이블을 (2, 4)만큼 옮기면 판정 임계값에서 글리프가 일치한다. 원본 프레임에는 위치 오차가 남는다. [근거](../../experiments/style-wrapper-round2/macos/README.md) |
| macOS `image.fit` | 12/12 | 캡처 방향을 바로잡은 뒤에도 늘려 그린 표식은 SwiftUI 9×8, AppKit 8×7이다. 차이는 늘린 이미지의 가장자리에 남는다. [근거](../../experiments/style-wrapper-round2/macos-image-orientation/README.md) |
| macOS `control.edit` | 2465/2465 | 양쪽 모두 동일한 편집을 받아들이고 비활성 상태에서는 거부한다. SwiftUI는 둥근 필드를, AppKit은 사각 테두리를 그린다. 값과 별도로 컨트롤 외형을 검증한다. [근거](../../experiments/style-wrapper-round2/macos-hosted/README.md) |
| macOS `control.action` | 230/230 | 두 레이블 모두 어두운 글리프가 222픽셀이다. 글리프 위치는 물리 픽셀 하나, 버튼 외형 너비는 0.5pt 다르다. [근거](../../experiments/style-wrapper-round2/macos-button-label/README.md) |
| macOS `list.items` | 24440/24440 | 삽입 후 행 키는 일치한다. AppKit 행 시작점(10, 32, 54pt)이 SwiftUI(0, 22, 44pt)보다 10pt 낮다. 그리기 비교에서 툴킷의 행 안쪽 여백을 보존한다. [근거](../../experiments/style-wrapper-round2/macos-hosted/README.md) |
| macOS `navigation.destination` | 59052/59052 | 선택과 상세 화면 색상은 일치한다. 사이드바 외형이 다르고 인자 표식은 SwiftUI만 그린다. 이 측정에서는 두 원인의 픽셀 수를 따로 집계하지 않았다. [근거](../../experiments/style-wrapper-round2/macos-hosted/README.md) |
| macOS `style.winner` | 2100/2100 | padding이 SwiftUI의 바깥 장식을 60×44로 키운다. AppKit은 원래 40×24 뷰에 마지막 setter를 적용한다. 장식 순서에 따른 각 경계를 보존해야 한다. [근거](../../experiments/style-wrapper-round2/macos/README.md) |

## 이전 픽스처 측정

아래 표는 처음 확인할 수 있는 실패 단계와 관측한 결과를 구분한다. 같은 픽셀 수가 나와도 원인이 같다고 가정하지 않는다. 단일 변수를 바꾼 대조 실험이 없는 경우 픽셀 전체를 한 원인에 귀속하지 않는다. 웹 수치는 RGB 채널 차이 20 초과 기준이다. [웹 원자료](../../experiments/wrapper-followup/web-measure/evidence/results.json) · [추출 결과](../../experiments/run39-rule-fixtures/evidence/results.json) · [카드 기본 스타일과 노드 처리](../../apps/canvas/src/features/model/modelDocument.ts)

| 픽스처 | 단계와 원인 | 관측 근거 | 영향 | 수정 지점 또는 판별 실험 |
|---|---|---|---|---|
| 웹 블록 흐름 | 의미 매핑 → 배치. 간격 하나로 바꾸면서 두 블록의 인접 마진을 잃는다 | 녹색 상자는 y=20에 그려진다. 원본 마진 24px·16px를 복원하면 정답 y=44가 된다 | 두 너비 모두 3,200픽셀 | 배치 엔진에서 마진을 병합할 때까지 양쪽 선언을 유지 |
| 웹 flex | 의미 매핑 → 배치. 자식의 basis·grow·shrink와 부모의 정렬을 잃는다 | 390에서 아이콘은 x=371에 너비 19px다. Chrome은 x=366, y=7에 너비 24px로 그린다 | 386 / 4,557픽셀. 390의 고정 크롭은 0 | 부모·자식 필드를 각각 유지하고 전체 화면으로 판정 |
| 웹 스크롤 | 의미 매핑 → 배치. 축 하나로는 overflow 단축 선언의 두 축과 스크롤 영역의 마진을 잃는다 | 녹색 내용은 80×90으로 보이며 두 축과 마진을 복원하면 80×36으로 잘린다 | 두 너비 모두 4,320픽셀 | 양쪽 축의 overflow와 원본 마진을 보존 |
| 웹 grid | 추출. 고정 트랙과 열 병합이 소실됨 | v1에 span이 없었고 재생 후 병합 상자 폭이 160→108px로 정답과 일치 | 두 너비 모두 래퍼 적용 뒤 오차 0 | 트랙·아이템 span을 출처와 함께 보존 |
| 웹 overlay | 추출→layout. 부모의 물리적 왼쪽 마진이 미해결 | 부모 x=0/28, 자식 x=24/52. 로컬 간격은 양쪽 모두 24 | 잘못된 부모 원점이 자식 전체를 이동 | 부모 margin-left 보존. 자식 offset 유지 |
| 웹 important | 추출·style. 우선순위가 표시된 값을 미해결로 저장 | 기존 카드의 유색 픽셀 0. 레이어·중요도 반영 뒤 배경색과 네 방향 18px 패딩 일치 | 기존 카드 내용이 보이지 않음 | 값과 우선순위를 분리하고 선언 승자를 선택 |
| 웹 image.fit | 추출과 paint 입력이 각각 실패 | 기존 모델에 fit 누락. cover 복원 후에도 정책이 PNG를 막아 0×0. 동일 자산 허용 뒤 32×24 디코딩 | 불일치 1,536→1,669→0px | 선언 보존과 아카이브 자산 재생을 독립 검증 |
| 웹 fit 모드 식별 | 검증 입력의 한계. 두 띠는 자르기와 늘이기 차이를 가릴 수 있음 | 16×16 원본에서 contain과 scale-down이 구별됨. 세 자산에서 모드 10쌍 모두 구별 | 재생 30/30건이 반복 편차 이내. 구별된 맞춤 영역의 최소 차이는 338픽셀 | 원본 크기와 중심을 벗어난 표식, 잘못된 모드 대조군을 보존. [모드별 측정](../../experiments/style-wrapper-round2/fit/README.md) |
| 웹 text.run | 스타일 → 배치. 카드가 문단 마진을 초기화 | 두 블록 모두 90×96, 줄 높이 24px. 카드 영역을 16px 내리면 기준을 넘는 글자 차이가 0 | 원래 프레임에서 2,808픽셀 차이 | 그린 카드의 문단 마진을 복원하고 두 너비에서 재측정 |
| 웹 control.edit | 의미 매핑→paint. 입력 요소가 자리표시자로 대체됨 | 모델에는 두 값이 있고 렌더러가 input을 미해결 처리 | 1,332px 불일치, 네이티브 필드 외관 손실 | inert 입력 요소에 값과 포커스 상태를 따로 매핑 |
| 웹 control.action | 그리기에서 비활성 플래그 소실. 스타일이 버튼 고유 크기도 변경 | 모델과 Chrome에는 disabled가 있으나 카드에서 누락. 카드 55.28×25, 정답 46.39×21. 활성 정답 대조군도 정답과 같은 크기 | 두 변수가 달라진 상태에서 960픽셀 차이 | disabled와 폰트 상속을 독립적으로 변경 |
| 웹 list.items | 스타일 → 배치. 카드가 목록 상단 마진을 초기화 | Chrome/카드 상단 마진 16/0, 왼쪽 패딩 40/40, 높이 42/42. 16px 이동하면 측정한 그림의 잔차 0 | 4,583픽셀 차이 | UA 마진 복원. 항목 추가 전후의 키는 별도 검증 |
| 웹 navigation.destination | 추출에서 물리 마진 소실. 그리기에서 href도 누락 | 두 번째 링크 영역을 12px 옮기면 차이 623픽셀 중 622픽셀이 설명됨. 두 목적지 값은 모델에 있음 | 기준을 넘는 경계 1픽셀의 원인은 미확정. 실제 이동은 별도 검증 필요 | 마진을 보존하고 격리된 대상에서 이동을 실행 |
| 웹 style.default | 추출→style. display:initial을 재생하지 못함 | 정답은 inline, 카드는 block. revert 표본은 양쪽 block | 2,352px 불일치 | initial과 revert를 별개 연산으로 보존 |
| 웹 length.resolve | 추출→layout. 루트 폰트 맥락 누락과 vw 미해결 | 390에서 4rem은 80/64px, 10vw는 39/200px. %와 em 표본은 일치 | 390/1440에서 각각 2,832/1,152px 불일치 | 루트 글자 크기와 뷰포트 단위를 각각 복원해 기여도 분리 |
| Android overlay | 의미 매핑→paint. 부모별 자식 클리핑 정책 소실 | Compose와 View의 자식 위치는 (4,2)로 동일. Compose는 720px, 기본 FrameLayout은 교차 영역 48px만 그림 | 672px 손실. 반복 편차 0 | 해당 부모의 clipChildren만 매핑하고 명시적으로 자르는 조상을 포함한 대조군으로 검증 |

Android 근거는 Robolectric native Canvas 측정이다. 이미지 디코딩 대조군은 동일 모델·자산·뷰포트에서 정책만 다르게 적용했다. [Android 위치·잉크 측정](../../experiments/wrapper-followup/android/README.md) · [이미지 대조군](../../experiments/wrapper-followup/image-recheck/results.json)

위 위치 보정과 소스·DOM 대조에는 원본 PNG를 사용했다. 해당 실행에서 손실이 있었던 웹 일곱 행은 기존 카드로 그렸다. [소스별 진단과 원본 픽셀 검산](../../experiments/style-wrapper-round2/web-ledger/README.md)

## 같은 웹 픽스처에서 원인별 개입

390과 1440에서 고정 카드의 복사본에 각 변경을 따로 적용했다. 반복 정답에서 기준을 넘은 픽셀은 0이었다. 개입 실험으로 특정 표현을 재사용 래퍼에 구현하기 전에도 오차의 원인을 검증할 수 있다.

| 변경 | 390 / 1440에서 기존 → 개입 픽셀 수 | 원인을 구별한 관측 |
|---|---|---|
| UA 문단 마진 복원 | 2,808 → 0 / 2,808 → 0 | 역개입에서 2,808로 돌아감. 문단이 16px 내려감. |
| UA 목록 마진 복원 | 4,583 → 0 / 4,583 → 0 | 역개입에서 4,583으로 돌아감. 왼쪽 패딩은 40px 유지. |
| 버튼 폰트 상속 제거 | 960 → 252 / 960 → 252 | 46.39×21로 크기가 일치. 남은 픽셀은 활성 버튼 정답 대조군과 일치. |
| 소스의 오른쪽 마진 12px 복원 | 623 → 0 / 623 → 0 | 두 번째 링크의 x가 43.78에서 55.78로 이동. href는 별도 동작 검증 필요. |
| `display:initial` 재생 | 2,352 → 0 / 2,352 → 0 | 실제 상자가 80×16 block에서 25.578×19 inline으로 바뀜. |
| 루트 글꼴 크기와 뷰포트 너비 표현 복원 | 2,832 → 0 / 1,152 → 0 | 루트 20px만 복원하면 2,576 / 896픽셀이 남음. %·em 대조군은 각각 100·80px 유지. |

[마진·버튼 폰트](../../experiments/style-wrapper-round2/web-default-interventions/evidence/results.json) · [기본값·상대 단위](../../experiments/style-wrapper-round2/web-default-units/evidence/results.json)

## Android 클리핑과 픽스처 판정

모든 클리핑 실험에서 View가 계산한 자식 좌표는 정답과 같았다. 중첩 실험에서 Compose가 그린 자식은 640픽셀이었다. 래퍼가 소유한 FrameLayout의 플래그만 바꾸면 두 너비 모두 48픽셀만 보이고 592픽셀이 달랐다. 모든 조상의 클립을 끄면 720픽셀이 보이지만 그중 80픽셀은 명시한 조상 경계 밖이었다. 부모 안에 자식이 들어가는 양성 대조군만으로 클리핑 방식을 고를 수 없다.

함께 측정한 16행 하네스는 중립 필드를 보고서에 기록했지만 그리기 함수에는 연산 이름만 전달했다. 이 픽스처는 정답 화면과 툴킷 기본값의 차이를 기록한다. 중립 필드를 바꿨을 때 View가 바뀌는지 판정하려면 필드를 실제로 읽는 재생 경로가 필요하다. SDK 33 원본 캡처는 Robolectric native Canvas를 사용했다. [클리핑·행별 근거](../../experiments/style-wrapper-round2/android/README.md) · [반복 정답·음성 PNG 검산](../../experiments/style-wrapper-round2/android-negative-results.json)

## 독립 네이티브 캡처

| 의미 | 단계와 근거 | 영향 | 수정 위치 또는 후속 검증 |
|---|---|---|---|
| Android 오버레이 | 그리기. 외부 부모가 래퍼 소유 스테이지를 그 프레임에서 자른다. 스테이지의 플래그만 바꾸면 자식 720픽셀 중 48만 보인다. | 뷰포트 크기의 호스트를 두고 경계를 선언한 소유자에게 사각 클립을 적용하면 사라진 672픽셀이 복원되고 명시한 조상 경계도 유지된다. 양쪽 구현 모두 최대 채널 차이 0. | 외부 루트 클립을 유지한다. 소유 컨테이너의 자식을 그릴 때 한 번 사각 클립을 적용할 수 있다. 자식 하나인 사례에서는 개별 자식 클립도 결과가 같다. 불투명한 도형은 미해결이다. |
| macOS 인라인·텍스트 | 텍스트 배치. LTR 글자열과 레이블은 사후에 세로로 4pt, 레이블은 가로로도 2pt 옮기면 맞는다. | 실제 LTR 글자열 381픽셀, 레이블 337 또는 498픽셀 차이. RTL은 정렬한 뒤에도 173픽셀 차이. | 줄 원점·베이스라인·글자열 방향을 분리해 측정한다. |
| macOS image.fit | 오프스크린 그리기. 수동 순회에서 뒤집지 않은 NSImageView의 위아래가 바뀐다. | 같은 이미지를 cacheDisplay로 배치하면 CGImage·URL·비트맵 표현 모두 y=16에서 고유 크기의 모든 픽셀이 일치한다. | 늘이기 샘플링에서 두 너비 모두 12픽셀 차이가 남는다. 원본 맞춤은 유지하고 캡처 좌표 변환을 고친다. |
| macOS 수식자 순서 | 스타일 → 배치. SwiftUI에서는 바깥 장식이 60×44로 커진다. AppKit은 마지막 setter를 원래 40×24 뷰에 적용한다. | padding 다음 background는 2,100픽셀, 역순은 1,080픽셀 차이. | 장식의 적용 순서와 각 장식의 경계를 함께 전달한다. |
| iOS 이미지·목록·이동 | 그리기와 네이티브 컨트롤. contain은 가장자리 24픽셀이 기준을 넘는다. 항목 삽입 전후 키 순서는 같지만 행 외관이 다르다. 이동 경로는 같지만 SwiftUI 목적지 위쪽에 흰 띠가 있다. | 390/1440에서 contain은 24/24픽셀, 이동 뒤 목적지는 46,951/216,151픽셀 차이. | 이미지 샘플링·셀 외관·막대와 배경 경계를 각각 독립적으로 변경해 검증한다. |

[Android 클리핑 대조군](../../experiments/style-wrapper-round2/android-clip-isolation/README.md) · [macOS 입력 경로·비교 PNG](../../experiments/style-wrapper-round2/macos/README.md) · [iOS 상태 추적·비교 PNG](../../experiments/style-wrapper-round2/ios/README.md)

iOS 이동 실험에서는 목적지 상태와 그리기를 분리했다. 정답의 위 여백은 상태 영역 62pt와 막대 54pt를 더한 116pt였다. 아래 여백은 390에서 4pt, 1440에서 34pt였다. 이 경계로 정답의 흰 픽셀 46,800개와 216,000개가 모두 설명됐다. 막대만 숨기면 54 × 뷰포트 너비만큼 줄었다. 목적지 배경을 안전 영역 뒤까지 그리면 전체 화면 차이는 436픽셀이었다. 목적지·인수·실제 이동 순서는 고정했다. [두 너비와 역개입](../../experiments/style-wrapper-round2/ios-navigation-cause/README.md)

[390px](../../experiments/style-wrapper-round2/web-layout-plates/evidence/plates/plate-layout.axis-390-x366.png) · [1440px](../../experiments/style-wrapper-round2/web-layout-plates/evidence/plates/plate-layout-axis-1440.png) · [JSON](../../experiments/style-wrapper-round2/web-layout-plates/evidence/results.json)

웹 아카이브 리더는 매핑할 수 없는 최종 선언·선택자·조건의 원본 스타일시트와 위치를 기록한다. 이미지의 플랫폼 전용 기하 정보로 남은 크기와 그리기 연산까지 도달하지 못한 크기도 구별한다. 기존 실측의 그리기 입력은 같다. [PostCSS](../../experiments/wrapper-followup/web/source-sheets.test.mjs)

## 독립 입력으로 확인한 Android·Apple 컨트롤

| 중립 의미 | 원인과 근거 | 실측 영향 | 수정 위치 |
|---|---|---|---|
| Android 인라인·축 배치·텍스트 | 두 그리기 경로가 선언된 텍스트 조각과 간격을 읽었다. View는 ReplacementSpan과 TextView를 쓴다. 좌표 대조군에서 줄의 라벨은 Compose 100×48, View 100×40이었고 너비 90px인 텍스트의 높이는 76·79px이었다. | 두 너비에서 전체 화면 차이는 각각 24·1,159·1,120픽셀이다. 글자 차이 전부를 단일 원인에 귀속할 근거는 아직 없다. | 인라인 자리표시자의 메트릭과 줄 상자를 검증한 뒤 글자 페인트를 조정한다. |
| Android 입력 필드·버튼 | Material TextField와 EditText는 같은 200×80 상자에 서로 다른 장식을 그렸다. 버튼은 원본을 고정하고 중립 계획의 라벨만 바꿔도 그림이 달라졌다. | 필드 15,769픽셀, 버튼 940픽셀. 중립 계획의 입력값만 바꾸면 171픽셀, 버튼 라벨만 바꾸면 160픽셀이 변했다. | 툴킷 장식·최소 크기와 값·라벨·활성화 동작을 각각 검증한다. |
| Android 수정자 순서·상속 색·길이 | 배경과 패딩의 순서를 바꾸면 Compose는 2,448픽셀이 달라졌고 View 설정 순서는 그림에 영향이 없었다. 미지정 CompositionLocal과 View 테마의 기본색이 달랐다. 길이 픽스처는 dp를 적용하기 전에 코드로 너비를 계산한다. | 기본 순서 0픽셀이지만 순서 정보 손실이 확인됐다. 기본색은 320픽셀, 고정 입력 길이는 0픽셀이며 부모 크기 변화를 따르는지는 미검증이다. | 장식 순서와 경계를 보존하고 선언된 기본값·길이의 기준을 추적한다. |
| iOS 컨트롤 외형 | 새 호스트에서는 입력값·힌트·빈 필드의 그림이 양쪽 모두 일치했다. 둘 다 글꼴 17pt와 같은 인셋을 사용했다. 비활성 UIKit 버튼을 기존 구성에서 bordered 구성으로 바꾸자 차이가 1,710→325픽셀로 줄었고, 활성 버튼은 1,879→2,509픽셀로 늘었다. | 원래 필드의 167픽셀 차이는 호스트에 따라 달랐다. XCUITest 탭에서 활성 컨트롤은 각각 1번, 비활성 컨트롤은 0번 실행됐다. | 페인트 원인은 호스트·구성으로 좁히고 활성화는 실제 입력으로 따로 검증한다. |
| macOS 버튼 | SwiftUI 41.5pt와 NSButton 42pt의 어두운 글자 픽셀 수는 각각 222개였다. AppKit의 등록 라벨만 바꿀 때 SwiftUI 그림이 유지됐다. | 각 너비에서 활성 230픽셀, 비활성 151픽셀이 달랐다. 이전 카운터 대조군에는 라벨 픽셀이 없었다. | 라벨·활성화 필드를 보존하고 베젤 크기·글자 배치를 네이티브 페인트로 기록한다. |

[Android 소스와 계획](../../experiments/style-wrapper-round2/android-field-independent/README.md) · [iOS 컨트롤](../../experiments/style-wrapper-round2/ios-control-causes/README.md) · [macOS 라벨](../../experiments/style-wrapper-round2/macos-button-label/README.md)
