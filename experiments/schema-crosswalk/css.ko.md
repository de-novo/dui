## 웹 CSS와 브라우저 기본 요소

프로덕션 범위는 커밋 `0234313`의 소스 모델 v1과 HTML·TSX 어댑터다. 각 행은 표현 방식, 소비자가 처리해야 하는 부분, 기존 구현 또는 검사를 명시한다. 연구 링크는 별도로 실측한 픽스처다. 이 목록을 위해 프로덕션 검사를 재실행하지는 않았다.

| CSS 항목 | v1 및 추출기 상태 | 추출 또는 렌더링에서 남는 손실 | 근거 |
|---|---|---|---|
| 박스 모델과 간격 | 변과 한계를 타입으로 표현한다. 너비·높이와 min/max, 논리 방향 padding·margin, 물리 방향 테두리가 있다. TSX는 입증 가능한 축약형을 풀며 음수 margin, auto와 % padding도 표현한다. | 요소별 content-box와 border-box를 구분하는 boxSizing 필드가 없다. 쓰기 방향, 비대칭 물리 방향의 논리 방향 변환, 내재 크기는 별도 근거가 필요하다. | [spacing][spacing] · [sizes][sizes] · [HTML][HTML] · [V1][V1] |
| 길이와 뷰포트 | px, rem, em, %를 길이로 보존하고 문서 루트·body 스타일로 글꼴 문맥을 전달한다. 뷰포트 단위와 리터럴 clamp는 unresolved 값에 타입이 있는 refinement를 붙여 전달할 수 있다. | %의 기준은 속성과 포함 블록에 따라 다르다. 임의 calc와 수식의 일반 평가 트리는 없다. 너비 조건 추출에는 대응하는 뷰포트가 필요하다. | [sizes][sizes] · [grid][grid] · [root][root] · [units][units] |
| block·inline·inline-block | display 키워드와 의미 요소 트리를 보존한다. TSX 빌드 CSS 리더는 세 값을 명시적으로 허용하며 웹 뷰어는 실제 요소에 display를 적용한다. | 인라인 조각 박스, 기준선, 축약 공백과 줄바꿈은 배치 결과다. Taffy 연구 구현은 익명 줄과 근사 단어 폭을 사용한다. | [display][display] · [DOM][DOM] · [home][home] |
| flex와 order | direction(flex-direction), alignItems, justifyContent, wrap, grow, shrink, flexBasis, 간격, order를 타입으로 표현한다. 빌드 CSS 리더는 지원하는 flex 축약형을 분해한다. | 입력 경로별로 범위가 다르다. 인라인·Modules 픽스처는 row-reverse와 safe center를 unresolved로 남긴다. 네이티브 어댑터는 요소 식별용 소스 순서를 유지하면서 시각적 order를 적용해야 한다. | [flex][flex] · [grid][grid] · [home][home] |
| grid 트랙과 배치 | 부분 지원. display:grid와 gridColumnMinimum으로 유연한 단일 열 또는 최소 너비가 있는 auto-fit 열을 표현한다. 뷰어가 이 두 CSS 형태를 복원한다. | 일반 행·열 트랙 목록, 이름 붙인 영역, 시작·끝·span 필드가 없다. 원시 grid-template-columns를 쓴 Taffy 픽스처에서 v1의 repeat(2,…) 보존 여부를 추론할 수 없다. | [grid][grid] · [HTML][HTML] · [DOM][DOM] · [home][home] |
| position·위치·쌓임 순서 | position, 물리적 top/right/bottom/left, zIndex가 있다. 빌드 CSS 검사는 relative, sticky, inset 확장을 다룬다. | 고정 기준, 쌓임 문맥, 클리핑, 스크롤 오프셋은 배치·그리기에서 결정된다. 선언만으로 평탄화한 트리의 최종 그리기 순서는 정해지지 않는다. | [edges][edges] · [DOM][DOM] · [controls][controls] |
| overflow와 스크롤 영역 | 부분 지원. 중립 속성은 overflowX다. 정적 HTML은 overflow-x 및 overflow 축약형을 overflowX에 대응시킨다. TSX 픽스처는 overflow-x:auto를 확인한다. | 별도 overflowY 필드가 없다. 축약형을 한 축에만 전달하면 세로 동작이 소실된다. 중첩 스크롤 위치와 둥근 클립 형상도 이 필드에 기록되지 않는다. | [HTML][HTML] · [grid][grid] · [controls][controls] |
| 글꼴·줄 높이·줄바꿈 | family, size, weight, style, lineHeight, letterSpacing, textAlign, whiteSpace가 있다. documentStyle.fontFaces로 보관된 폰트 파일을 참조할 수 있다. CSS·인라인 검사는 숫자 및 길이 단위 줄 높이를 다룬다. | 인라인·Modules 검사는 명시적 normal을 unresolved로 남긴다. 실제 대체 서체, 글리프 런, 광학 크기, 상승·하강량과 줄 박스는 렌더러가 결정한다. 연구 구현은 normal에 실측 글꼴 메트릭을 사용한다. | [line][line] · [fonts][fonts] · [controls][controls] |
| 루트·호스트·변수·캐스케이드 | 부분 지원. 빌드 CSS는 출처가 있는 승리 선언을 기록하며 지원 범위의 중요도·레이어·명시도·순서와 루트·테마 정보가 반영된다. TSX에는 :root와 단독 :host의 목록을 위한 루트 변수 처리가 있다. | 모든 DOM·섀도 트리 선택자를 처리하지는 않는다. 승자를 확정할 수 없으면 unresolved로 남을 수 있다. 독립 선택자 실험은 일반 문서 목록 두 개를 복원했으며 섀도 호스트 매칭이나 경계를 넘는 네이티브 상속은 검증하지 않았다. | [cascade][cascade] · [root][root] · [host][host] · [selector][selector] |
| 이미지와 종횡비 | 부분 지원. HTML img, 작성된 width·height와 소스는 요소·prop 정보다. 제한 조건을 충족하는 로컬 파일에는 assetSrc가 생기며 아카이브 검사에서 이 참조를 확인한다. 웹 뷰어는 해당 이미지 파일을 읽을 수 있다. | 타입화된 내재 래스터 크기나 aspectRatio 스타일 속성이 없다. 네이티브 배치는 로컬 바이트를 별도로 해석할 수 있다. 연구 구현은 PNG에서 3200×2000을 읽어 Taffy에 종횡비를 전달했다. | [asset][asset] · [props][props] · [home][home] |
| 폼 컨트롤 내재 크기 | 의미 요소와 prop으로 표현한다. DOM 뷰어는 button, select, option, input, textarea를 허용하고 selected, multiple, value, rows, cols 등을 적용한다. 텍스트와 선택지는 자식·소스 정보다. | 플랫폼 공통 드롭다운 표시기 너비나 버튼 기준선 필드는 없다. 9개 연구 사례는 Linux Chrome 151에서 20 CSS px를 측정했다. 플랫폼과 외형은 렌더링 환경에 속한다. 이 표에서는 프로덕션 내재 크기 픽셀 검증을 확인하지 않았다. | [props][props] · [controls][controls] |
| 색·테두리·배경 흐림·그림자 | 전경·배경색, 불투명도, 변별 너비·색·스타일, 모서리별 반지름, backdropBlur가 있다. boxShadow로 정규화한 CSS 레이어 목록을 전달할 수 있다. 빌드 픽스처에는 반복 점무늬가 있다. | 점무늬 필드는 특정 패턴 하나를 나타낸다. 임의 필터·그라데이션이나 레이어 합성에는 일반 중립 표현이 없다. CSS 그림자 문자열도 해석 가능한 소비자가 필요하다. | [grid][grid] · [edges][edges] · [shadow][shadow] |
| 변환과 애니메이션 | 타입화된 스타일 속성 목록 밖이다. 빌드 CSS 회귀 픽스처에는 transform이 포함된다. 지원하지 않는 선언은 원문 근거로 남을 수 있다. | StyleDeclaration에 일반 변환 목록, 변환 기준점, 타이밍 함수, animation·keyframe·transition 모델이 없다. 화면 간 이동과 속성 전환은 의미가 다르다. | [V1][V1] · [transform][transform] |

[V1]: https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/crates/dui-core/src/source_model/mod.rs#L582
[HTML]: https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/crates/dui-lang-html/src/css.rs#L884
[display]: https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/crates/dui-lang-typescript/src/style/built.rs#L2330
[DOM]: https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/apps/canvas/src/features/model/modelDocument.ts#L1123
[props]: https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/apps/canvas/src/features/model/modelDocument.ts#L1230
[fonts]: https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/docs/en/source-model.md#L30
[spacing]: https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/scripts/check-tsx-model.mts#L402
[sizes]: https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/scripts/check-tsx-model.mts#L261
[flex]: https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/scripts/check-tsx-model.mts#L520
[grid]: https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/scripts/check-tsx-model.mts#L855
[edges]: https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/scripts/check-tsx-model.mts#L1008
[line]: https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/scripts/check-tsx-model.mts#L486
[root]: https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/scripts/check-tsx-model.mts#L944
[host]: https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/crates/dui-lang-typescript/src/style/built.rs#L1542
[asset]: https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/scripts/check-html-model.mts#L23
[units]: https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/docs/en/source-model.md#L225
[cascade]: https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/scripts/check-tsx-model.mts#L655
[transform]: https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/scripts/check-tsx-model.mts#L791
[shadow]: https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/docs/en/source-model.md#L50
[home]: ../home-source-layout/followup/README.md
[controls]: ../home-source-layout/controls/README.md
[selector]: ../root-selector-parity/README.md
