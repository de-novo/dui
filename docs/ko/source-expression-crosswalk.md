# CSS·SwiftUI·Compose 표현과 dui 소스 모델

[English](../en/source-expression-crosswalk.md) | [简体中文](../zh-CN/source-expression-crosswalk.md) | [한국어](../ko/source-expression-crosswalk.md)

기준은 본선 커밋 `0234313`이다. v1은 소스의 선언과 출처를 기록한다. 아래 표는 스키마가 허용하는 표현, 본선 추출기가 실제로 쓰는 값, 렌더러가 재현한 동작을 구분한다. 연구 수치는 명시된 픽스처에서 얻었다. [JSON Schema](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/schemas/source-model.v1.schema.json) · [Rust](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/crates/dui-core/src/source_model/mod.rs) · [v1](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/docs/en/source-model.md)

**제품 결정 · 2026-11-29.** 당분간 정본과 교환 포맷은 JSON(schema v1)으로 유지한다. 현재 성능 과제는 Rust 타입 상주, 정확한 무효화와 증분 갱신, 영향받는 카드만 갱신하는 경로다. 바이너리 포맷은 v2 이후 비교 후보로 둔다. 웹·iOS·Android 프레임워크는 v2 이후 도전 과제이며 일정은 앞당겨질 수 있다. 아래 모션·상태 설계는 그때를 대비한 메모다.

- [플랫폼별 UI 매핑 규칙 설계](platform-mapping-rules.md)
- [필드·노드 전체 목록](../../experiments/schema-crosswalk/schema.ko.md)
- [CSS 추출·검증·손실](../../experiments/schema-crosswalk/css.ko.md)
- [SwiftUI·Compose 본선 경로·검증·손실](../../experiments/schema-crosswalk/native.ko.md)

## 세 렌더러가 공유할 수 있는 표현

플랫폼 열은 재생 대상의 표현 가능성을 나타낸다. ‘부분’은 플랫폼별 규칙이 필요하거나 명시된 의미가 손실됨을 뜻한다. 네이티브 예시는 별첨에서 추출 근거를 제시한 경우에만 현재 지원으로 본다.

플랫폼 열에 별도 표기가 없으면 해당 플랫폼이 명시된 기본 표현을 직접 제공한다. partial은 해당 사례에서 근사 대응만 가능하다는 뜻이다. 마지막 열은 플랫폼 사이에서 옮길 때의 손실이다.

| v1 개념 | Web / CSS | iOS / SwiftUI | Android / Compose | 한계·손실 |
|---|---|---|---|---|
| element / children / text | HTML / JSX | Text, stacks | Text, Row, Column | 선언된 자식 순서와 텍스트는 옮길 수 있다. 인라인 조각·기준선·수식자 순서·접근성 의미에는 추가 문맥이 필요하다. |
| width / height / padding / margin | CSS box | frame, padding (partial) | size, padding (partial) | 내용·테두리 박스, 제안 크기·제약, 수식자 순서가 결과에 영향을 준다. pt·dp·CSS px 단위를 보존한다. Compose sp와 글자 배율에는 별도 정책이 필요하다. |
| display / direction / gridColumnMinimum | block, inline, flex, grid (partial) | HStack, VStack, Grid (partial) | Row, Column, LazyVerticalGrid (partial) | 축과 최소 트랙 크기만으로 float·인라인 조판, 임의 트랙, 지연 생성, 고유 크기 협상을 복원할 수 없다. |
| position / order / zIndex | position, order, z-index | ZStack, offset, zIndex (partial) | Box, offset, zIndex (partial) | 시각 순서·읽기 순서·그리기 순서·적중 검사를 구분한다. sticky와 기준 블록은 배치 문맥이 필요하다. |
| overflowX / clips | overflow-x (partial) | clipped, ScrollView (partial) | clip, horizontalScroll (partial) | 클립·스크롤 가능 축·스크롤 진행도는 의미가 다르다. v1에는 범용 스크롤 진행 바인딩이 없다. |
| fontFamily / fontSize / lineHeight | font, line-height (partial) | Font, lineSpacing (partial) | TextStyle, lineHeight (partial) | 추가 줄 간격·라인 박스 높이·대체 글꼴·광학 크기를 구분한다. 기본값은 대상 환경에서 해석한다. |
| element.tag / props / children | img, select, option | Image, Picker (partial) | Image, dropdown (partial) | 선택지와 자산을 보존한다. 고유 크기는 파일·라벨·폰트·기본 컨트롤 모양으로 계산하며 플랫폼마다 조작부가 다르다. |
| slot / branch / condition / edge | state, conditional JSX, link | State, conditional view, navigation (partial) | state, conditional composable, navigation (partial) | 근거가 있는 분기와 목적지를 옮길 수 있다. 런타임 효과·바인딩·데이터 값은 불투명하게 남을 수 있다. |

## v2 이후 프레임워크 대비 메모 · 모션·상태·재생

다음 행은 제안하는 의미를 정의한다. 현재 v1은 노드·상태 조건과 지원 속성의 시각적 끝값을 지정할 수 있다. 스타일 어휘에는 변환 목록·타임라인·제스처 스트림·스크롤 구동자가 없다. 플랫폼 열은 제안된 정보로 재생할 가능성이며 세 플랫폼의 본선 구현을 뜻하지 않는다.

| 제안 선언 | Web / CSS | iOS / SwiftUI | Android / Compose | 보존할 정보와 남는 손실 |
|---|---|---|---|---|
| state change → property | transition | withAnimation (partial) | animate*AsState (partial) | 슬롯·조건 변화에 대상 노드·속성·시작값·목표값·트랜잭션 범위를 묶는다. 지연·이징·중단 정책을 보존한다. CSS 반전 시 단축, 트랜잭션 전파, 스프링 재지정 방식은 다르다. |
| grouped tracks / clock | animation / @keyframes | keyframeAnimator (partial) | Transition / keyframes (partial) | 순서 있는 오프셋·구간 이징·기간·반복·방향·채움·동시 대상을 보존한다. Compose Transition은 상태별 자식을 조율한다. CSS 키프레임 이름만으로는 그 의존 관계가 사라진다. |
| ordered transforms | transform / transform-origin | scaleEffect, rotationEffect, offset (partial) | graphicsLayer / transforms (partial) | 연산 순서·중심점·기준 박스·단위·배치 또는 페인트 효과를 보존한다. 서로 다른 변환 목록·3D 원근·행렬 분해에는 별도 지원 판정이 필요하다. |
| presence / lifetime | mount/exit via host + CSS (partial) | transition + insertion/removal | AnimatedVisibility | 진입 전·표시·퇴장 상태, 진입·퇴장 트랙, 식별자와 제거 조건을 기록한다. 웹은 퇴장 중 노드를 유지할 주체가 필요하다. 퇴장 중 공간 점유와 이벤트 대상 여부가 다를 수 있다. |
| paired geometry | View Transitions or measured endpoints (partial) | matchedGeometryEffect | shared element/bounds (partial) | 범위가 있는 키로 출발·도착 노드를 연결하고 좌표계·대상 속성·앵커·기하 공급자를 보존한다. 트리 간 스냅샷, 클리핑, 짝이 없는 경우는 대체 표현이 필요하다. |
| gesture progress | pointer/touch events (partial) | DragGesture + gesture state (partial) | pointerInput / draggable (partial) | 인식기·축·임계값·좌표계·정규화 진행도·해제와 취소 조건을 선언한다. 포인터 샘플·속도·제스처 중재는 재생에 속하며 불투명한 처리기는 복원할 수 없다. |
| scroll / view progress | scroll() / view() timelines | scroll geometry / scrollTransition (partial) | ScrollState / LazyListState (partial) | 스크롤 공급자·축·구간·인셋·좌표계와 트랙 진행도 대응을 기록한다. 지연 목록은 고정 총길이 대신 항목 인덱스를 제공할 수 있다. 알 수 없는 범위와 모션 감소 설정을 보존한다. |

플랫폼 참고 문서 · [CSS transitions](https://drafts.csswg.org/css-transitions/) · [scroll timelines](https://drafts.csswg.org/scroll-animations-1/) · [SwiftUI transactions](https://developer.apple.com/documentation/swiftui/withanimation(_:_:)) · [matched geometry](https://developer.apple.com/documentation/swiftui/view/matchedgeometryeffect(id:in:properties:anchor:issource:)) · [Compose state animation](https://developer.android.com/develop/ui/compose/animation/value-based) · [visibility](https://developer.android.com/develop/ui/compose/animation/composables-modifiers)

예를 들어 끌어서 닫는 패널에는 제스처 바인딩과 퇴장 전환이 모두 필요하다. 패널의 안정된 ID와 드래그 중 세로 이동을 연결한다. 손을 놓으면 선언된 임계값으로 표시 또는 닫힘 상태를 선택하고, 취소하면 표시 상태로 돌아간다. 렌더러는 주어진 입력 기록과 해제 속도로 재생한 뒤 퇴장 트랙이 끝날 때 패널을 제거한다. 서버 콜백이 결과를 결정하면 조건은 불투명하게 보존하고 미리보기에서 명시적으로 선택한 목 결과를 사용한다. 어떤 결과가 실제로 발생했는지는 소스 모델만으로 확정할 수 없다.

## 측정된 원인과 담당 계층

- **documentStyle / cascade** — 문서 선택자 목록에서 :host와 함께 쓰인 :root를 복원했다. 스타일 단계는 4/8→8/8, 최종 통과는 0/8이었다. 섀도 트리의 host 매칭은 미검증이다. [근거](../../experiments/root-selector-parity/README.md)
- **order / display** — 390px 홈 헤더에 불필요한 줄이 생겼다. CSS order를 안정적으로 적용하자 소개 영역 박스 최대 오차가 37.46→0.05 CSS px가 되었다. 순회용 소스 자식 순서는 보존한다. [근거](../../experiments/home-source-layout/followup/README.md)
- **image / props** — 페인트할 자산이 있었지만 예상 높이는 0이었다. 3200×2000 원본을 읽자 1440/390의 높이 652.5/201.25 CSS px를 재현했다. [근거](../../experiments/home-source-layout/followup/README.md)
- **form / lineHeight** — 가장 넓은 선택지·기본 화살표·인셋으로 모바일 선택 상자 88px를 재현했다. Linux Chrome 9/9개 대조군에서 기본 모양이 20px를 더했다. 폰트 상승·하강량으로 normal 줄 높이를 개선했다. 기존 페인트에서 크기 수정 묶음의 모바일 오차는 2.571%→1.989%였다. [근거](../../experiments/home-source-layout/controls/README.md)
- **overflow / paint** — 브라우저 모바일 대조군에서 넘침 컨테이너를 visible로 바꾸자 오차가 0.09%→1.11%가 되었다. 후속 중첩 페인터는 쌓임·컨트롤·텍스트도 바꿨다. 최종 0.654%는 클리핑 단독 효과로 해석할 수 없다. [근거](../../experiments/route-ablation/README.md)
- **font / opsz** — M1/iOS 26.5에서 포인트 크기로 광학 크기를 요청하자 두 너비 각각 전경 10,687픽셀 중 차이는 0이었다. 21 고정 시 최대 외곽 오차는 27px였다. 대상 런타임의 폰트 해석을 사용한다. 표본은 라틴 문자 두 문구·네 크기다. [근거](../../experiments/swift-opsz-followup/README.md)
- **motion / timeline** — 사이드카로 CSS 곡선·첫 반전·호환되는 순서형 변환을 샘플링했다. SwiftUI·GPUI 창은 독립 시계로 선형 트랙 하나를 재생했다. 세 플랫폼 동기화와 Compose 재생은 미검증이다. [근거](../../experiments/motion/curves/README.md)

## 확장과 호환성 판단

- 선택자 매칭·안정적 순서·아카이브 자산의 고유 크기·기본 화살표 폭·폰트 해석은 추출기 또는 렌더러에 둔다. 소스가 기본값과 구분하는 경우에만 선언된 종횡비·모양·폰트 축을 보존한다. 현재 어휘로 보존할 수 없는 선언에 한해 세로 넘침과 세부 트랙 크기를 추가한다.
- 네이티브 수식자는 평탄화로 결과가 달라질 때 연산 순서와 소스 범위를 보존한다(패딩 후 배경과 배경 후 패딩). 대상 단위·폰트 배율·환경 기본값은 서로 다른 입력이다. 플랫폼 전용 연산에는 지원 여부와 정적인 대체 표현을 명시한다.
- 모션은 선택적 영역으로 제안한다. 노드·상태 참조, 타입이 있는 변환 순서, 타임라인, 바인딩을 둔다. 바인딩은 상태 변화·등장/퇴장·제스처·스크롤 중 구동자를 고른다. 소스 위치·중단/재지정·모션 감소 대안·미지원 사유를 기록한다. 픽스처가 상태값과 시각별 입력을 공급할 수 있다. 실시간 API 응답·제스처 속도·현재 애니메이션 시계는 재생 환경에 속한다.
- 추가형 스키마 변경·Rust 검증·리더 기능 협상을 함께 검토하기 전까지 제안은 연구 사이드카에서 다룬다. 기존 문서는 계속 유효해야 하며 기존 엄격한 리더는 새 필드를 거부할 수 있다. 모션 영역 생략 시 플랫폼별 대체 표현, 안정된 ID, 동률을 포함한 오프셋 순서, 미지원 단위를 검증한다. 정본은 기존 스키마와 본선 카드 계약이다.

## 모델 효율과 저장→화면 반영 66ms 예산

**스키마 v1 JSON을 정본·교환·리뷰 포맷으로 유지하고, 실행 중에는 Rust 타입과 뷰어 그래프를 상주시켜 리비전 패치를 전달한다.** 측정한 제품은 이미 이 구조를 사용한다. 처음 접속하거나 오래된 리비전을 가진 클라이언트에는 스냅샷을, 최신 리비전을 가진 클라이언트에는 변경 엔티티와 그래프 차분을 보낸다. 서버는 차분 계산 중 변경 엔티티를 JSON 값으로 만들고 응답 전체를 한 번 인코딩한다. 클라이언트는 응답을 파싱해 변경 엔티티를 반영한다. HTML·Astro는 저장 시 소스 모델 전체를 다시 추출하고 TSX 경로는 파싱 캐시와 의존성 무효화를 사용한다. 새 CLI 매핑·전체 스냅샷 읽기·실행 중 패치의 비용은 각각 구분했다. [Rust](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/crates/dui/src/viewer/hot_reload.rs) · [TS](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/apps/canvas/src/features/model/useSourceModelHotReload.ts)

**Boat Linux x86-64의 실제 카드 저장 측정.** 파일 쓰기 완료부터 선택한 카드에 변경 표시가 보이고 두 번째 애니메이션 프레임 콜백이 실행될 때까지 쟀다. 이는 화면 반영의 대리지표다. p95를 제외한 수치는 중앙값이다. 단계별 비율은 각 저장에서 해당 단계 시간을 그 저장의 전체 시간으로 나눈 뒤 중앙값을 냈다. JSON은 서버 최종 UTF-8 인코딩과 클라이언트 JSON.parse이며 차분 중 JSON 값 구성·전송·DOM 그리기는 제외한다. 추출은 새 모델 구성까지 포함하고 아래에 명시한 어댑터에서만 전체 재추출이다. 제품 소스는 대응표와 같은 0234313에 고정했다.

| 앱 / 너비 | 측정 쌍 / 시도 | 반영 중앙 / p95 ms | 인코딩 / 파싱 ms | JSON % | 추출 ms / % |
|---|---:|---:|---:|---:|---:|
| shadcn-admin 1440 | 10/10 | 173.3 / 722.5 | 0.03 / 0.20 | 0.12% | 26.2 / 15.2% |
| shadcn-admin 390 | 10/10 | 58.0 / 272.7 | 0.02 / 0.20 | 0.28% | 22.1 / 34.6% |
| shadcn-store 1440 | 5/5 | 485.6 / 600.7 | 0.39 / 1.10 | 0.29% | 240.6 / 49.8% |
| shadcn-store 390 | 5/5 | 325.2 / 635.4 | 0.35 / 1.00 | 0.42% | 257.2 / 78.6% |
| AstroPaper 1440 | 5/5 | 1379.6 / 3133.3 | 0.07 / 0.30 | 0.03% | 501.8 / 35.4% |
| AstroPaper 390 | 5/5 | 568.2 / 604.0 | 0.10 / 0.50 | 0.10% | 483.2 / 85.0% |
| dui.sh 1440 | 10/10 | 182.2 / 888.1 | 2.28 / 1.70 | 1.96% | 24.3 / 13.8% |
| dui.sh 390 | 10/10 | 95.6 / 115.2 | 1.54 / 1.50 | 3.43% | 27.5 / 30.1% |

**66ms 판정.** 최종 실행에서 60/60건이 반영됐고 7건이 66ms 이내였다. 각 저장에서 측정한 인코딩·파싱 시간을 전부 빼는 단순 계산에서도 7/60건이다. 스케줄링 변화까지 예측하는 포맷 교체 실험은 아니다. AstroPaper와 HTML은 전체 재추출을 측정했다. TSX·Next의 추출 비율은 증분 경로에 해당한다. AstroPaper 초기 실행에서 데스크톱 1건이 기한을 넘겼으며 최종 실행과 분리해 보존했다. 각 셀의 5회 또는 10회로 계산한 최근접 순위 p95는 최댓값이다. [AstroPaper / Store](../../experiments/model-efficiency/trace/mounted-sites.md)

**전체 스냅샷 대안.** 아카이브 바이트는 편집 전 실제 모델 파일 크기다. JS 전체 페이로드는 Node 24에서 코덱별 독립 워커로 예열 후 25회 재고 중앙값을 사용했다. 같은 필드명·데이터의 왕복 동등성을 확인했다. 마지막 열은 리터럴 하나를 바꾼 별도 RFC 6902 시제품이다. 전체 문서를 스캔해 차분을 만든다. 이 패치의 크기나 적용 시간을 제품 엔티티 패치 응답에 대입할 수 없다.

| 앱 | 아카이브 B | JSON / MessagePack B | gzip JSON / MP B | 파싱 JSON / MP ms | 패치 B / 차분 ms / 적용 ms |
|---|---:|---:|---:|---:|---:|
| shadcn-admin | 3,771,971 | 1,556,814 / 1,299,151 | 163,855 / 168,715 | 10.53 / 17.72 | 241 / 5.54 / 0.040 |
| shadcn-store | 7,581,348 | 2,964,818 / 2,440,037 | 346,155 / 351,859 | 20.22 / 32.35 | 203 / 14.31 / 0.037 |
| AstroPaper | 15,642,613 | 4,860,153 / 4,018,784 | 418,375 / 422,994 | 21.44 / 39.56 | 359 / 21.42 / 0.050 |
| dui.sh | 4,246,536 | 1,153,690 / 893,748 | 76,730 / 75,494 | 8.59 / 11.02 | 296 / 5.62 / 0.052 |

필드명을 유지한 MessagePack은 압축 전에는 더 작았지만 V8에서는 네 앱 모두 디코딩이 더 느렸다. gzip 후에는 네 앱 중 세 앱에서 JSON이 더 작았다. gzip은 오프라인 크기 비교다. 실제 저장과 짝지은 추적에서 지연이 큰 전체 재생성·패치 범위·화면 반영부터 개선한다. 캐시를 도입할 때는 상주 힙·구버전 리더·스냅샷 복구를 함께 고려한다. 바이너리 인코딩만으로 소스 추출을 줄이거나 66ms 반영을 보장할 수 없다. 이 권고의 본선 추가 의존성은 0개다.

**JSON 유지 시 우선순위.** (1) AstroPaper·HTML에서 변경 파일에 연결된 화면과 스타일만 재추출하고 증분 결과를 새 전체 모델과 대조한다. (2) 현재 리비전의 Rust 모델과 뷰어 엔티티를 재사용하고 큰 컴포넌트 단위 패치의 재직렬화·복사 범위를 줄인다. 누락된 리비전은 스냅샷으로 복구한다. (3) 데스크톱은 파싱 후 DOM 반영과 프레임 대기를 따로 계측하고 변경된 카드만 갱신한다. 효과는 동일 편집의 66ms 통과율과 누락 건수로 확인한다.

- [TS·Rust·Swift·Kotlin 포맷 7종 비교](../../experiments/model-efficiency/formats.ko.md)
- [전체 스냅샷·메모리·패치 실측](../../experiments/model-efficiency/codec/README.md)
- [Rust 타입 스냅샷 실측](../../experiments/model-efficiency/rust/README.md)
- [실제 카드 단계별 짝지은 측정](../../experiments/model-efficiency/trace/README.md)

## 단일 스키마로 3플랫폼 구현 가능성

컴포넌트 식별·트리·조건부 상태·기본 배치·범위가 정해진 시간 기반 트랙에는 공통 선언 모델을 쓸 수 있다. 현재 v1의 정적 부분도 추출기별 지원 범위가 다르다. 범용 크로스플랫폼 프레임워크 가능성은 아직 미검증이다. 텍스트·컨트롤·크기 협상·모션 수명주기를 구현하는 대상별 어댑터와 명시적 대체 표현이 필요하다. 이식성을 확정하려면 같은 모델과 입력 기록을 같은 논리 뷰포트의 웹·SwiftUI·Compose에서 재생해 이벤트 순서, 수명주기, 박스 기하, 프레임별 결과를 대조해야 한다. 미지원 동작도 결과에 기록한다.
