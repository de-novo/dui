# 공유 레이아웃 엔진
> 2026-12-23: 영어판 §5에 `safeAreaInsets`로 상자를 안전 영역 밖으로 넓히는 설명이 추가되었다. 이 번역은 아직 반영하지 않았다.
> 2026-12-23: 영어판에서 이전 GPUI 레이아웃 경로(`--layout-mode legacy`)가 제거되었다는 내용이 반영되었다. shared layout이 실패하면 창이 이유를 보여 주고 보고서가 `layout`으로 기록한다. 이 번역은 아직 동기화되지 않았다.
> 2026-12-23: 영어판 §5에 `placementVisibility`로 고정 배치 상자를 숨기는 설명이 추가되었다. 이 번역은 아직 반영하지 않았다.
> 2026-12-23: 영어판 §5에 `marginTrim`의 배치 설명이 추가되었다. 이 번역은 아직 반영하지 않았다.
> 2026-12-23: 영어판 §5에 크기 포함(`containment: size`, `inline-size`)의 배치 설명이 추가되었다. 이 번역은 아직 반영하지 않았다.
> 2026-12-23: 영어판 §5의 sticky 상자 설명(스크롤 컨테이너의 안쪽 여백, 중첩 sticky, 표 부분)과 뷰어 가로 스크롤이 초기 위치에서 시작한다는 설명이 바뀌었다. 이 번역은 아직 반영하지 않았다.
> 2026-12-22: 영어판 §5에 최상위 레이어(`topLayer`)의 배치와 그리기 순서 설명이 추가되었다. 이 번역은 아직 반영하지 않았다.
> 2026-12-22: 영어판 §5에 앵커 배치(`anchor()`, `anchor-size()`, `placementArea`, `anchorCenter`, `placementFallbacks`) 설명이 추가되었다. 이 번역은 아직 반영하지 않았다.
> 2026-12-22: 영어판 §5에 정지 화면의 초기 스크롤 위치(`scrollOffset`, `scrollShift`)와 그 위치에서의 sticky 상자 설명이 추가되었다. 이 번역은 아직 반영하지 않았다.
> 2026-12-22: 영어판 §5에 위치 지정 상자의 포함 블록을 정하는 공용 함수(`containsPositioned`)와 조상 안에 놓이는 `fixed` 상자 설명이 추가되었다. 이 번역은 아직 반영하지 않았다.
> 2026-12-23: 영어판에서 줄 수 제한의 말줄임표가 `textLines` 조각으로 나오는 것, 블록을 감싼 인라인 상자의 조각(`inlineFragments`), 버튼 내용의 세로 가운데 맞춤, 인라인 표의 기준선, 루트 상자의 방향과 여백 병합, `verticalAlign`에 따른 줄 배치 설명이 바뀌었다. 이 번역은 아직 반영하지 않았다.
> 2026-12-22: 영어판 §5의 표 설명이 새로 쓰였다. 칸 병합, 간격, 열 너비 분배, 행 높이, 세로 정렬, 합쳐진 테두리(`collapsedBorders`), 캡션(`decorationArea`), 빠진 표 상자의 보충을 설명한다. 이 번역은 아직 반영하지 않았다.
> 2026-12-22: 영어판 §5에 테두리 폭 반올림, 최소·최대 크기의 `min-content`·`max-content`·`fit` 측정, `overlay` 자식의 공유 칸, `flexBasis: content`, `gridColumnMinimum`의 모든 길이 형식, display 값이 없는 표 태그의 기본값 설명이 추가되었다. 이 번역은 아직 반영하지 않았다.
> 2026-12-22: 영어판에 그리드 컨테이너의 간격 영역 `gaps` 출력이 추가되었다. 이 번역은 아직 동기화되지 않았다.
> 2026-12-22: 영어판에 줄 안 상자의 줄별 영역인 `inlineFragments`, 줄 안 상자의 여백·테두리 배치, 줄 안 콘텐츠 속 absolute 상자 규칙이 추가되었다. 이 번역은 아직 반영하지 않았다.
> 2026-12-21: 영어판 §5에 CSS Grid 1 §7.3·§8.3 `gridTemplateAreas`와 이름 `gridLine` 배치 규칙이 추가되었다. 검증된 직사각형 `gridAreas` 행렬이 `grid`/`inline-grid` 컨테이너의 Taffy `grid_template_areas`로 전달되고 이름 영역·암묵적 `<name>-start`/`<name>-end` 줄·이름 span이 추측 없이 해석되며, 비직사각형 행렬이나 무효 줄 이름은 활성 값을 비우고 정확한 사유로 미해결 기록을 남긴다(#1019). 이 번역은 아직 반영하지 않았다.
> 2026-12-21: 영어판 §11에 SVG 내부 `getBoundingClientRect()` 기하 증명 범위(단일 합성 CTM 회전·기울이기 변환, 타원 호, 중첩 `<svg>` 뷰포트 및 퍼센트 길이, `ellipse` `auto` 반지름, 0크기 비렌더링 도형, 비렌더링 요소 전체 및 미증명 사유)가 갱신되었다(#980). 이 번역은 아직 반영하지 않았다.
> 2026-12-20: 영어판에 다중 루트(fragment, skip-link + `<header>` + `<main>` + `<footer>`, 혼합 텍스트/요소 루트) 레이아웃 규칙이 추가되었다. 단일 요소 루트는 기존 동작을 유지하고, 여러 최상위 항목은 문서 순서의 normal-flow 뷰포트 블록 컨테이너 안에서 모두 유한 기하를 받는다(#1611, #1494). 이 번역은 아직 반영하지 않았다.
> 또한 `inlineTruncation`의 줄 안 overflow ellipsis 레이아웃 규칙과 박스 트리에 추가된 `inlineEllipses` 출력은 아직 동기화되지 않았습니다(#1582).
> 2026-12-20: 영어판에 document ancestry projection의 레이아웃 입력 규칙이 추가되었다. 증명된 inert 외부 컴포넌트 경계는 상자·선택자 조상·위치 의존성을 만들지 않고 `omittedComponentAncestors`는 출처 증거일 뿐 절대 상자로 구체화하지 않는다(#1035). 이 번역은 아직 반영하지 않았다.
> 2026-12-20: 영어판에 텍스트 장식의 paint-only 기하 규칙(장식 잉크는 크기·위치·줄바꿈·baseline·scrollable overflow에 영향을 주지 않고, propagation은 일반 상속이 아님)이 추가되었다(#1580). 이 번역은 아직 반영하지 않았다.
> 2026-12-20: 영어판 §5에 스크롤바 공간 규칙이 추가되었다. 예약은 증명된 환경 사실(overlay/classic과 두께)을 따르고 gutter는 inline 가장자리에만 적용되며, 콘텐츠 overflow에 따라 달라지는 presence는 추측하지 않고 정확한 사유의 unknown으로 남는다(#1585). 이 번역은 아직 반영하지 않았다.
> 2026-12-19: 영어판에 `TextFont::features`/`TextFont::variation_axes` 측정 입력(CSS Fonts 4 §6–7의 해석된 union map)과 아카이브 측정기의 셰이핑 적용 규칙, 그리고 외부 JSON-lines 측정 프로토콜이 두 필드를 싣는다는 규칙이 추가되었다(#1583). 이 번역은 아직 반영하지 않았다.
> 2026-12-19: 영어판 업데이트: CSS 수학 함수 `calc()`/`min()`/`max()`/`clamp()`(임의 중첩)가 소스 모델의 타입화된 `lengthExpression` 트리로 레이아웃에 도달하며 텍스트를 다시 파싱하지 않고 뷰포트, 폰트 메트릭, 컨테이너 쿼리와 퍼센트 기준으로 평가된다(#1565). 이 번역은 아직 반영하지 않았다.
> 2026-12-19: 영어판에 컨테이너 쿼리 width 조건의 expand→layout bounded fixed point, layout이 증명한 content-box inline size 입력, 그리고 measurement-read guard를 미결정 규칙으로 좁히는 규칙이 추가되었다(#1519). 이 번역은 아직 반영하지 않았다.
> 줄 안 원자 루트의 퍼센트 높이에 적용되는 바깥 containing-block 규칙(stretch/flex/grid 영역의 확정 기준, `auto`/zero/`none` 대체 결과와 미증명 기준)도 아직 동기화되지 않았습니다(#1533).
> 줄 안 원자 컨테이너(`inline-block`/`inline-flex`/`inline-grid`)의 독립 서브트리 레이아웃, shrink-to-fit 크기, 퍼센트 padding과 `inline-table` 미해석 증거 규칙도 아직 동기화되지 않았습니다(#1532).
> 2026-12-19: 영어판에 애니메이션 선언의 layout-read guard 범위 규칙(키프레임 효과 분류, 치환된 `var()` 이름, 정숙 창 안의 종료 증명)이 추가되었다(#1526). 이 번역은 아직 반영하지 않았다.
> 첫 줄 들여쓰기(`textIndent`), 줄바꿈 전략(`lineBreakStrategy`의 `balance`/`pretty`)과 폼 컨트롤 콘텐츠 크기(`fieldSizing: content`)의 레이아웃 규칙 설명도 아직 동기화되지 않았습니다(#1523).
> spec-inert unmodeled 선언의 layout-read guard 해제 규칙(페인트 전용, 초기 리터럴 값, display 적용 범위와 상속 보호)도 아직 동기화되지 않았습니다.
> 네이티브 텍스트 컨트롤 intrinsic 크기의 축별 규칙(너비 미증명, 높이 rows/line-height 증명)은 아직 동기화되지 않았습니다.
> 컨테이너 쿼리 길이 단위 `cqw`/`cqh`/`cqi`/`cqb`/`cqmin`/`cqmax`의 레이아웃 해석(축별 가장 가까운 적격 쿼리 컨테이너의 content box, 없으면 small-viewport 대체)은 아직 동기화되지 않았습니다.
> 또한 박스 트리에 추가된 `border`/`padding` 가장자리 크기 출력은 아직 동기화되지 않았습니다.
> 또한 퍼센트 `calc()` 크기의 기준(블록·flex 항목, 줄 안 원자 상자의 직접 원자 자식, 절대 위치 상자)과 해석되지 않은 채 남는 경우는 아직 동기화되지 않았습니다.
> 또한 줄 제한 컨테이너(`maxLines`)의 레이아웃 규칙과 박스 트리에 추가된 `blockEllipsis` 출력은 아직 동기화되지 않았습니다.
> 또한 아카이브된 글꼴의 `line-height: normal` 메트릭 규칙(hhea/OS·2 출처 순서, 독립 반올림, 첫 번째 사용 가능 글꼴)과 비치환 인라인 상자의 콘텐츠 영역 직사각형 규칙(CSS2 §10.6.1)은 아직 동기화되지 않았습니다.

[English](../en/layout.md) | [简体中文](../zh-CN/layout.md) | 한국어

> **오래된 번역 자리 표시**: 이 문서는 아직 번역되지 않았다. [영어 원문](../en/layout.md)이 기준이다.

가로 Flex에서 기본 크기가 0이고 너비와 높이가 자동인 항목이 늘어날 때, 명시된 `aspect-ratio`가 있어도 높이가 0이 되면 배분된 너비로 한 번 더 계산할 수 있습니다. 자식의 백분율 높이에는 최소·최대 제약을 적용한 높이를 사용합니다. 교차축으로 늘어나는 항목은 제외하며 너비가 달라지면 재계산 결과를 버립니다.
