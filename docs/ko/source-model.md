# dui 소스 모델
> 2026-12-11: 영어판이 browserless 실행 메모리 상한을 고정 checkpoint에서 강제 GC 후 측정한 V8 heap+external 바이트로 바꾸고 더 큰 RSS 안전 상한을 유지하는 규칙을 추가했다(#1023). 이 번역은 아직 반영하지 않았다.
> 2026-12-11: 영어판에 unresolved position/inset을 초기값 `static`/`auto`로 간주하지 않고, scheme이 증명되지 않으면 normal-flow 근사치로, scheme은 증명됐지만 inset이 unresolved이면 proven-scheme 근사치로 표시하며 geometry exclusion reason을 남기는 규칙 설명이 추가되었다(#1017). 이 번역은 아직 반영하지 않았다.
> 또한 가상 MessageChannel/window postMessage 작업, 결정적 requestIdleCallback, scheduler.postTask/TaskController 우선순위·abort, 그리고 누락된 참조 브라우저 전역 API의 missingBrowserApis 실행 증거 규칙(#1002)은 아직 동기화되지 않았습니다.
> 2026-12-11: 영어판에 component-state 규칙의 일반화(역할·상태·mounted-always override·modal 게이트를 rule-pack 데이터로 기술), radix dialog 규칙 두 개, 그리고 presence가 증명되지 않은 package boundary를 실선 콘텐츠로 칠하지 않는 규칙 설명이 추가되었다(#994). 이 번역은 아직 반영하지 않았다.
> 2026-12-10: 영어판에 HTML tokenizer html5lib 검증, SVG/MathML 속성 대소문자 조정, HTML tree-construction 지원 하위 집합과 `incomplete-document` 규칙 설명이 추가되었다(#879/#1013). 이 번역은 아직 반영하지 않았다.
> 또한 정의된 inset이 각 축에 있는 absolute/fixed 박스는 containing block과 자기 하위 트리에만 의존한다는 레이아웃 읽기 증명 규칙은 아직 동기화되지 않았습니다 (#958).
> 또한 Chromium 이중 font-size 상태, `fontSizeEvidence`, 입력 상태 `environment.fontMinimums` 및 해당 reader 기능 협상 규칙은 아직 동기화되지 않았습니다 (#957).
> 또한 element-attached(inline) 스타일의 캐스케이드 우선순위에 대한 설명은 아직 동기화되지 않았습니다 (#957).
> 또한 `captionSide`, `verticalAlign`, `overflowWrap` 어휘와 `display: contents` 자식 박스 끌어올림, 원자 inline 안의 좁은 float 추출, emergency wrapping 경계 설명은 아직 동기화되지 않았습니다 (#957).
> 또한 뷰포트 scroll 이벤트를 디스패치하는 동안 요청된 animation-frame 콜백을 같은 렌더링 업데이트로 보고 시간 상태로 세지 않는 규칙은 아직 동기화되지 않았습니다 (#957).
> 또한 선언된 라우트 리디렉션을 화면이 아닌 최상위 `redirectEdges`(`RedirectEdge` reader feature)로 기록하는 규칙, `stacks.toml` `[stack.route_records]` 데이터, 순수 체인 해석(`resolve_redirect`)과 대상 라우트에서 정착한 실행만 증명으로 받는 규칙(#915)은 아직 동기화되지 않았습니다.
> 또한 `@container` 크기 쿼리의 구조화된 증거와 per-element 평가, `scale`/`rotate` 독립 속성 합성, SVG transform 프레젠테이션 속성의 단위 없는 문법, document-root 증명 상속 시드, `listStyleType` 모델 속성은 아직 동기화되지 않았습니다.
> 또한 CSS multi-column (`columns`, `column-count`, `column-width`, `column-fill`, `column-span`, `break-inside`) 모델과 증명된 whole-box 균형 배치 규칙은 아직 동기화되지 않았습니다.
> 또한 `--screen` 화면 주소 확장과 viewer/card 실행이 공유 라우트 화면의 concrete route를 전달하는 규칙은 아직 동기화되지 않았습니다.
> 또한 never-settled 실행 보고서의 `settled` quiet-settle 의미, `completedWithoutFatalError` 필드, 모든 virtual timer/animation-frame mutation의 time-dependent/unverified 규칙은 아직 동기화되지 않았습니다.

> 2026-12-10: 영어판에 HTML `align` 힌트의 `-webkit-left`/`-webkit-center`/`-webkit-right` 블록 하향 정렬 모델 설명(#937)이 추가되었다. 이 번역은 아직 반영하지 않았다.
> 또한 실행기가 drain 진입, 각 timer/animation-frame callback 뒤, viewport scroll 위치 사이, snapshot/serialization 전에 host task boundary를 기다리는 단일 event-loop 규칙은 아직 동기화되지 않았습니다.
> 또한 요소 부착 declaration의 선택적 `important` 불리언, inline `!important`의 캐스케이드 순서와 unreadable stylesheet 규칙은 아직 동기화되지 않았습니다 (#934).
> 또한 실행기가 각 애플리케이션 작업 뒤 완전한 microtask checkpoint를 관찰한 다음 virtual timer를 선택하는 event-loop 순서 규칙은 아직 동기화되지 않았습니다.
> 또한 실행 시간 상태(`executedDocument.time`, `time:` provenance, 최대 8개 상태·settle 후 10000 ms 범위, zero-delay continuation 귀속, `--execute-time-ms`와 viewer `time` 선택) 규칙은 아직 동기화되지 않았습니다.
> ⚠️ 이 번역은 최신이 아닐 수 있다. [영어 원문](../en/source-model.md)을 기준으로 본다.
> 또한 browserless worker의 V8 battery-saver 모드와 machine load 아래 대형 jsdom 애플리케이션의 CPU budget 소비 측정 정책 설명은 아직 동기화되지 않았습니다 (#975).
> 2026-12-09: 영어판에 정적 원격 스타일시트 증거 설명(#969)이 추가되었다. 이 번역은 아직 반영하지 않았다.
> 또한 runtime storage/cookie read 관찰값 시딩, 3라운드 제한, 해시 라우팅 행동 증거와 `execution-routing-unresolved` 규칙은 아직 동기화되지 않았습니다.
> 또한 최상위 `fetchReads` 컴파일러 사실, 실행 요청을 먼저 관찰한 뒤 타입화된 응답을 만드는 규칙, 타입이 없는 요청을 pending/unresolved로 유지하는 규칙은 아직 동기화되지 않았습니다.
> 또한 최상위 `sessionReads` 컴파일러/구문 사실, 타입화된 세션 mock 출처, 행동 기반 인증 세션 재시도 규칙은 아직 동기화되지 않았습니다.
> 또한 `builtCssCascade.keyframes`, 키프레임 `propertiesUnknown`, 미디어 쿼리 boolean 형식 `booleanFeatures`, `builtCssCascade.unknownSheets`의 additive schema 규칙은 아직 동기화되지 않았습니다.
> 또한 실행된 폼 컨트롤 IDL 상태(`data-dui-control-*`, `markup`/`property` 출처)와 `:checked`, `:indeterminate`, `:placeholder-shown`, Chrome 감사 규칙은 아직 동기화되지 않았습니다.
> 또한 원격 스타일시트·폰트 입력(`executedDocument.remoteResources`, `environment.remoteResources`, `remote-resource-unavailable` 진단, 원격 `@import` 해석, 실행되지 않은 `onload`/`onerror` 속성 규칙, `$DUI_REMOTE_CACHE`와 `--offline`, 따옴표 없는 `url(…)`을 하나의 url 토큰으로 읽기, 스타일시트 경계를 넘는 파싱 오류가 걸친 시트를 알 수 없는 시트(`css-parse:`)로 만들기, #935)은 아직 동기화되지 않았습니다.
> 또한 런타임 공개 원격 리소스 입력과 provenance 규칙(#984: 새로운 `remoteResources` kind, 요청 적격성, `bodyBase64`, CORS/불투명/이미지 타입 규칙, 최대 3라운드, 최종 실행이 읽지 않은 fallback 응답은 모델에서 제외, 기본 `img` credentials 해석)은 아직 동기화되지 않았습니다.
> 또한 실행된 `img`의 바이트를 `executedDocument.servedRoot`에서 `data-dui-image-path`로 읽는 규칙, GIF/WebP 고유 크기, render-web이 고유 크기를 `width`/`height` 속성으로 쓰지 않는 규칙은 아직 동기화되지 않았습니다.

> 또한 화면 범위 `documentStyle.styleEvidence`, 누락된 스타일 증거의 userAgent unresolved 강등, 초기 읽을 수 없는 스타일시트의 incomplete 표시 규칙은 아직 동기화되지 않았습니다.
> 또한 스타일시트별 readableStylesheets/cascadeFile 정확 일치 규칙과, 읽은 스타일시트가 누락될 때 author winner·상속 값·user-agent 값을 모두 `style evidence missing`으로 강등하는 규칙은 아직 동기화되지 않았습니다.
> 또한 SvelteKit 생성 라우트 매니페스트와 Angular 실행 라우트 설정의 프레임워크 라우트 인벤토리 추출, `svelte` 파일 언어 값, 그리고 이 컴포넌트가 당분간 플레이스홀더로 남는다는 설명은 아직 동기화되지 않았습니다.
> 또한 정적 추출의 served content type/compat-mode 스타일시트 거부, 규칙 없는 스타일시트의 `cascadeFile` 표현, 초기 unreadable sheet의 positioned `unknownSheets` 모델은 아직 동기화되지 않았습니다.
> 또한 불완전 HTML 문서(`incomplete-document`), 미증명 첫 방문 스크립트(`unproven-script`), 비인라인 규칙 없는 클래스 속성을 `style evidence missing`으로 강등하는 규칙은 아직 동기화되지 않았습니다.
> 또한 실행기가 `rules/served-content-types.v1.json` 콘텐츠 타입과 문서 모드로 CSS가 아닌 스타일시트를 거부하는 규칙(`stylesheet-load-failed`)과 `cascadeFile`로 증명되는 스타일시트 표현 규칙은 아직 동기화되지 않았습니다.
> 또한 문서 수준 화면(`<page>.html#document`)의 문서 루트 실행 증명과 `settledUrl` 경로/해시 리다이렉트 가드 규칙은 아직 동기화되지 않았습니다.
> 또한 `--seed` 결정적 PRNG 기반 `crypto.getRandomValues()`/`crypto.randomUUID()`와 진입 마운트 증명의 `settledUrl` 일치 및 요소별 `parentInitialMarkupReplaced` 조건은 아직 동기화되지 않았습니다.
> 또한 브라우저리스 실행 환경의 기록 전용 `CanvasRenderingContext2D`/`OffscreenCanvas` 2D 컨텍스트, 미지원 컨텍스트(`webgl` 등)의 `null` 반환 및 기록, 결정적/미해결 `measureText`, 투명 `getImageData`와 결정적 빈 `toDataURL`/`toBlob`, 그리고 각 `<canvas>`의 `unrenderable (canvas drawing not rasterized)` 및 배치 크기 보고 규칙은 아직 동기화되지 않았습니다.
> 또한 레이아웃 브리지가 측정 읽기를 읽기 시점 xpath가 아닌 노드 동일성(`measurementReads.lookups`의 읽기 시점/정착 xpath)으로 응답하는 규칙과 그 고정점 조건은 아직 동기화되지 않았습니다.
> 또한 근사 렌더러가 `unrenderable` 캔버스를 자체 박스 크기의 레이블 플레이스홀더로 그리는 규칙은 아직 동기화되지 않았습니다.
> 또한 비-sRGB 보간 공간에서 계산된 입증 색상의 `StyleValue::Color.css` 정확한 CSS computed-value 직렬화와 sRGB fallback 규칙은 아직 동기화되지 않았습니다.
> 또한 스타일시트 load/error 내용 속성 핸들러 실행, 글꼴 `screenEvidence` 화면 적용 가능성 증거, 알 수 없는 글꼴에 의존하는 텍스트를 미해결로 유지하는 규칙은 아직 동기화되지 않았습니다.
> 또한 스타일시트와 인라인 `style` declaration list가 parse time에 Chromium support baseline으로 알 수 없는 비 custom property 이름을 버리는 규칙(#956)은 아직 동기화되지 않았습니다.
> 또한 확장 캡처 환경에서 CSS `env()` 길이를 평가하는 규칙, 직사각형 viewport의 safe-area inset `0px` 규칙, fallback/invalid 규칙과 선언별 `provenance: "environment"`(#955)는 아직 동기화되지 않았습니다.
[English](../en/source-model.md) | [简体中文](../zh-CN/source-model.md) | 한국어

> 이 문서는 [영어 원문](../en/source-model.md)의 한국어 번역이 및 계층 배경 채움 `fillLayers`와 유계 순수 식 `function`/`call`/`builtin`과 정적 리소스 `staticAsset`, 파일 지원 상태, 렌더 범위 객체 리터럴이다. 내용이 다르면 영어가 기준이다. 또한 정적 HTML 문서 스크립트 실행과 boot-data 면제 분류는 동기화되지 않았다.

> 참고: 이 문서에는 아직 영어판의 `dui expand --execute`, 브라우저리스 실행 샌드박스 계약, 실행 출처 신뢰 라벨, `execution-failed` 폴백 표시가 반영되어 있지 않으며 영어판의 프로덕션 글꼴 리소스 추출, 원격 글꼴 실체화, 라이선스 증거 및 문서 루트 글꼴 클래스 추가 내용과 정적 HTML 어댑터·로컬 이미지 리소스 추가 내용이 반영되어 있지 않으며 규칙 기반 기본 런타임 입력 상태, built CSS 캐스케이드 후보 표와 선언별 후보 참조 및 인스턴스별 캐스케이드 결정, 문서 루트 글꼴 크기 증명, 확장된 `rootFontSize`, 확장된 `documentStyle.colorScheme`, `colorScheme` 스타일 속성 추가 내용도 반영되어 있지 않으며, 타입 유도 mock 입력 상태와 확장된 `mockValues` 증거, 확장된 요소 `classEvidence` 삼값 클래스 증거와 호출자 클래스 출처, 레지스트리 설치 패키지의 정적 데이터/버전화된 렌더링 위임 규칙, 버전화된 레지스트리 클래스 헬퍼 평가, 프로젝트 로컬 클래스 헬퍼 조합과 `extendTailwindMerge` 테마 추출, SVG/런타임 레이아웃 규칙도 반영되어 있지 않으며 뷰포트 미디어 쿼리/크기 호스트 읽기, 확장된 `viewportValues` 증거와 외부 저장소 첫 방문 스냅샷도 반영되어 있지 않으며 zustand 버전화 첫 방문 증명, 화면별 결정적 결합 mock 상태, declared > default > mock 우선순위, 요소 측정 런타임 값의 유한 영역 제어 상태, 첫 렌더 측정 기본값과 measured 출처 표시도 반영되어 있지 않으며 구조화된 null/undefined 비교와 모듈 수준 첫 방문 함수 평가, `justifyItems`, `justifySelf`, `alignSelf`, `alignContent` 속성과 스키마 확장 규칙 및 플랫폼별 대응표, 확장 placeholder의 선택적 `subject` 짧은 라벨과 색상 scheme 인식 그리기 정책도 반영되어 있지 않으며, 뷰포트 길이의 정확한 확장 뷰포트 평가와 선언별 `provenance: "viewport"` 증거도 반영되어 있지 않으며, built CSS `@property` 등록 표와 단순 `box-shadow` 목록 정규화 및 유계 로컬 mutation `program` 문 표현도 아직 반영되어 있지 않으며 유계 정규식 `regexTest`와 `appearance` 스타일 속성, Base UI Dialog의 버전화된 컴포넌트 상태 규칙, 첫 방문 캐스케이드 증명, 형제 결합자, autofocus 초점 증명, `font` 약칭 CSS-wide 키워드 분해와 상속 텍스트 값 해석, 다중 항목 배열 mock의 항목별 구분 값 규칙도 반영되어 있지 않으며, built CSS 의사 요소 주체 후보 제외와 버전화된 Chromium `@supports` 기준 평가와 폼 컨트롤 `appearance`의 플랫폼 매핑, 그리고 미해결 텍스트 표시 위치의 플랫폼 중립 규칙과 첫 방문 언어/외부 리소스 가용성 환경 사실도 반영되어 있지 않다; 또한 일회성 정적 JSON 읽기의 settled firstVisit 데이터, 정적 meta 증거, `number.toFixed`, 순수 함수 스칼라 invoke 결과는 아직 동기화되지 않았습니다. 또한 리소스 요소 load/error Promise 체인이 콜백 prop/ref를 거쳐 부모 setState에 이르는 유계 settled firstVisit 증명은 아직 동기화되지 않았습니다. 또한 설치된 패키지 JavaScript 모듈 해석, 선택적 재수출 추적, 범용 createElement/jsx 요소 구성과 패키지 컴포넌트의 유계 확장은 아직 동기화되지 않았습니다. 또한 확장된 `executedDocument`(실행된 문서 URL과 실행기가 제공한 빌드 출력 루트)와 렌더러가 이 기록으로 동일 출처 `<link>` href를 해석하는 규칙은 아직 동기화되지 않았습니다.

> 또한 React Router 객체 라우트의 브라우저리스 실행 발견, 실제 leaf 컴포넌트와 추가 `layoutChain` 증거, `dui expand`의 `layoutChain` 레이아웃 조합 및 `--execute` 출처 증명, 지연 라우트 추적 및 unresolved 라우트 플레이스홀더 의미는 아직 동기화되지 않았습니다.

> 또한 `--execute`의 4라운드 dui-layout 측정 브리지, 알 수 없는 측정 `NaN`/unresolved 증거와 실행 라운드 증거는 아직 동기화되지 않았습니다.
> 또한 레이아웃 읽기 오염 규칙(실행이 settle 전에 비유한 레이아웃 답(`NaN`)을 앱 코드에 넘기면 `measurementReads.nonFiniteAnswers`에 세고, 화면 전체를 `unverified (layout-read-unknown)`으로 표시하며, 관찰된 스타일은 그대로 그리고 화면 전체 표시를 더하고, 감사와 지오메트리 비교에서는 그 화면의 모든 행을 제외해 `unverifiedLayoutReadUnknown`으로 따로 센다)은 아직 동기화되지 않았습니다.
> 또한 측정 브리지의 증명된 박스 규칙(#943: 페인트 전용 값이 미해결이어도 박스는 증명된 상태로 남고, 속성 표가 `scrollContainerOnly`로 표시한 속성(예: `scrollbar-width`)은 스크롤 컨테이너가 될 수 있는 요소에서만 따지고, `display: none`은 0을 답하며, `offsetLeft`/`offsetTop`은 증명된 `offsetParent` 기준으로, `scrollWidth`/`scrollHeight`는 하위 트리가 모두 증명되고 텍스트가 없을 때만 답하고, 정수 측정값은 Chrome처럼 픽셀 스냅하며, `ResizeObserver` 콘텐츠 사각형 원점은 패딩 오프셋이며, 레이아웃 범위 안의 다른 박스가 알 수 없으면 그 범위(가장 가까운 absolute/fixed 위치 지정 조상 또는 자신의 하위 트리, 없으면 문서 전체)의 모든 박스가 증명되지 않고(변환만 알 수 없는 요소는 자신의 하위 트리만, 상위 인라인 내용에 포함된 요소는 자신의 선언에 지오메트리 미해결이 있을 때만), 속성 표의 `layoutDependsOn`(`classic-scrollbars`, `text-inflation`, `font-shaping`) 조건은 브리지가 배제하므로 계산하지 않음)은 아직 동기화되지 않았습니다.

> 또한 Next.js App Router의 미리 렌더링된 빌드 HTML을 실행 셸로 사용하는 규칙, 경로별 `routeShells` 증거와 동적 경로 폴백 이유는 아직 동기화되지 않았습니다.

> 또한 글꼴 상대 길이 단위 `ch`, `ex`, `cap`, `ic`, `lh`, `rlh`와 `FontRelativeLength` 리더 기능은 아직 동기화되지 않았습니다.

> 또한 built-CSS `transform-origin`을 `transformOriginX`/`transformOriginY`로 투영하는 인스턴스별 캐스케이드와 렌더러 의미는 아직 동기화되지 않았습니다.

> 또한 TypeScript 컴파일러 의미 정보 덧대기의 1024 위치 일괄 처리, one-shot/상주 서비스 수명주기, 1024 MiB 기본 메모리 상한, 상태 검사 폴백, 타입 유도 mock 상태의 기존 리뷰 우선순위는 아직 동기화되지 않았습니다.

> 또한 `--execute`의 settled runtime stylesheet CSSOM/링크 증거, 최종 문서 순서로 재구성하는 author built-CSS cascade, 읽을 수 없는 runtime stylesheet가 cascade winner를 unresolved로 만드는 규칙은 아직 동기화되지 않았습니다.
> 또한 기본 `@namespace` 선언을 가진 스타일시트의 selector compound `namespace` 필드와, HTML·SVG user-agent 규칙을 각 네임스페이스 요소에만 적용하는 규칙은 아직 동기화되지 않았습니다.

> 또한 `--execute`가 settled 문서가 실제로 참조하는 초기·런타임 스타일시트 전체로 실행 cascade를 만들고, 참조되지 않은 lazy sheet를 제외하며, 초기 unreadable sheet도 cascade winner를 unresolved로 만들고, settled `style` 속성을 CSS declaration list로 읽는 규칙은 아직 동기화되지 않았습니다. `-webkit-appearance`를 `appearance`의 legacy alias로 처리하는 규칙도 아직 동기화되지 않았습니다.

> 또한 빌드된 CSS가 있을 때 built CSS만 캐스케이드 증거로 사용하고, 빌드가 없을 때 베어 CSS `@import`를 패키지 해석으로 찾으며 빌드 전용 CSS 구문을 `"stylesheet needs a build"`로 미해결 처리하는 규칙(#850)은 아직 동기화되지 않았습니다.

> 또한 `visibility`·`tabSize` 추가 스타일 속성과 모델 어휘 밖의 CSS 승리 선언을 `unmodeledStyle`에 기록하고 명세 근거 데이터 표(`crates/dui-css/rules/css-property-effects.v1.json`)에 따라 페인트·레이아웃 영향 속성을 `"unmodeled property <name>"`으로 강등하는 규칙(#917)은 아직 본문에 동기화되지 않았습니다.
> 또한 실행 작업 예산을 벽시계 시간이 아닌 CPU 시간으로 재는 규칙, 벽시계 백스톱, `cpuMs` 증거와 `resourceLimit` 라벨([#948](https://github.com/de-novo/dui/issues/948))은 아직 동기화되지 않았습니다.

> 상태: 스키마 버전 1, 2026-11-27 결정 ([#353](https://github.com/de-novo/dui/issues/353)). [기본 파이프라인](roadmap.md#default-pipeline)의 1단계다. 관련 문서: [아키텍처](architecture.md) · [도메인 모델](domain-model.md) · [로드맵](roadmap.md).

소스 모델은 소스 코드가 UI에 대해 선언한 내용이다. 언어 어댑터가 문법에서 모델을 쓰고, 공식 컴파일러가 이를 보강할 수 있다. 근사 렌더러, 핫 리로드, 슬롯·상태 토글, 이후의 내보내기는 이 모델만 읽는다. 그래서 새 언어에는 이 모델을 쓰는 어댑터 하나만 있으면 된다.

| 구성 | 파일 |
| --- | --- |
| JSON Schema | [`schemas/source-model.v1.schema.json`](../../schemas/source-model.v1.schema.json) |
| Rust 타입과 리더 | [`crates/dui-core/src/source_model/`](../../crates/dui-core/src/source_model/mod.rs) |
| 참조 예제 | [`fixtures/source-model/src/`](../../fixtures/source-model/src/)의 TSX 소스에 대한 [`fixtures/source-model/model.json`](../../fixtures/source-model/model.json) |
| 검사 | `npm run check:source-model` |

`dui model PROJECT ENTRY.tsx`는 TSX 진입 파일과 상대 경로로 가져온 파일을 읽어 스키마 v1 JSON을 출력한다. 예제는 `dui model fixtures/source-model src/App.tsx`로 실행한다. 이름 있는 함수·화살표 컴포넌트, 구조 분해한 props, 로컬 상태, 선언된 호출 반환 타입, JSX 분기·목록 템플릿, React Router 경로·링크, 인라인 스타일, class 증거를 읽는다. 웹 스타일 값은 compiled 또는 built CSS에서만 증명하며, 스타일링 라이브러리 소스를 빌드된 시트로 파싱하지 않는다. 런타임 class 목록과 다른 runtime-computed 값은 #762에 따라 앱의 빌드된 client JS를 실행해 얻는다. CSS Modules, 지원하지 않는 클래스, 동적 표현식은 원문을 보존한다. 프로젝트 의존성 설치, 타입 검사기, 브라우저 없이 실행할 수 있다.

리터럴 URL 쿼리 선택도 소스 증거이다. 엄격한 `URLSearchParams` 동등 비교가 하나의 컴포넌트로 해석되는 분기를 제어하면 어댑터는 `/` 또는 `/?name=value` 화면을 기록한다. 그 컴포넌트를 선택하는 리터럴 동적 import도 소스로 읽는다. `?name=value` 또는 `?` 같은 쿼리 전용 링크는 링크가 있는 화면이 루트 쿼리 화면이고 대상이 있을 때만 해석한다. 런타임 조건과 `history` 쓰기는 불투명하거나 미해결로 남는다.

React 클래스 컴포넌트에서는 인스턴스 `render()` 메서드를 읽는다. `if` 블록에서 한 번 할당되어 반환된 JSX에 사용되는 조건부 자식을 보존한다. `componentDidMount()`에서 초기화된 리터럴 `Router({...})` 표는 그 경로가 클래스 화면에서 도달 가능한 리터럴 해시 링크에도 있을 때 해시 뷰를 식별할 수 있다. 위치는 경로 키와 링크를 가리키며, 조건부 링크는 모델에서도 조건부로 남는다. 클래스 필드 하나, 또는 생성자의 무조건 대입 하나가 닫힌 리터럴 레코드이면 그것이 초기 `state`다. `render`에서 `this.state`와 그 정적 필드를 읽으면 그 레코드를 로컬 슬롯으로 쓰고, 그 읽기에 적용된 `in`도 기록한다. 다른 초기값, 생성자의 조건부 쓰기, `this.state`의 필드나 인덱스 쓰기, 그 레코드를 만드는 객체·배열 별칭을 바꿀 수 있는 수정이나 호출, prop이나 폴백, 레코드 밖의 키는 미지로 남는다. 이후 `setState`와 오류 생명주기 갱신은 실행하지 않으며, 명시적 슬롯 덮어쓰기만 그 값을 선택한다.

프로젝트 안에서 명시적으로 지정한 CSS 번들 하나를 읽으려면 `--built-css FILE`을 지정한다. 자동 추출은 `dist/`, `build/`, `.next/` 순서로 검사해 처음으로 `.css` 파일이 있는 출력 디렉터리에서 스타일시트 목록을 만든다. 정확히 이어 붙인 산출물이 있으면 문서 링크를 먼저 해석한 뒤 중복을 제거한다. 링크된 번들의 구성 스타일시트는 링크 위치에 순서대로 들어간다. 독립 링크와 입증된 의존성은 각자의 위치를 유지하며 링크되지 않은 번들이 이를 대체할 수 없다. 진입 문서가 없으면 로컬 스타일시트를 링크한 생성 문서별로 순서 근거를 수집한다. 같은 파일 집합의 순서가 다르면 동순위가 될 수 있다. 각 파일의 순위는 하나이므로 같은 구성 파일이 다른 스타일시트 앞뒤에 모두 연결되면 두 파일도 동순위가 된다. 파일 집합이 충돌하거나 로컬 링크가 모호하거나 소유 요소에 조건이 있으면 `unproven-built-css-applicability`를 기록하고 빌드 스타일시트를 선택하지 않는다. 이때도 빌드가 있으므로 원본 CSS로 대체하지 않는다. 문서나 의존성 근거가 없으면 독립 번들의 구성 스타일시트를 유지한다. 어댑터는 페이지가 적용하는 순서대로 결합한다. 먼저 빌드된 HTML에 링크된 스타일시트를 문서 순서대로 두고, 그 다음 JS chunk의 프리로드 또는 의존성 목록이 이름을 증명하는 CSS를 둔다. `.vite/manifest.json`이 있으면 그 증거도 사용한다. 파일 이름과 해시는 순서를 증명하지 않으며, 바이트가 같은 복사본은 빌드 출력이 이미 이름을 지정한 파일을 식별하는 데만 쓴다. 진단은 사용한 파일과 증명되지 않은 순서를 나열한다. 상대 순서가 증명되지 않은 파일은 같은 캐스케이드 소스 순서를 공유하므로, 다른 캐스케이드 순위가 같은 교차 파일 충돌은 승자를 지어내지 않고 미해결로 남는다. 정적 HTML 요소에서 플렉스 방향·줄바꿈·성장·정렬, 간격, 패딩과 마진, 크기와 상하한, 글자색과 배경색, 불투명도, 테두리 두께·색·반경, 글꼴 크기·줄 높이·자간을 추출한다. 지원하는 규칙은 레이어, 선택자 명시도, 선언 순서에 따라 적용하고 선택된 선언의 바이트 위치를 기록한다. 우선 적용될 수 있는 규칙의 조건이나 값을 해석할 수 없으면 미해결로 남긴다. 모델은 요소에 적용되는 선언을 기록하며, 상속값과 브라우저 기본 계산값은 이 추출 범위에서 제외한다.

같은 스타일시트 읽기는 `root`와 `body` 타이포그래피 선언을 담은 선택적 최상위 `documentStyle` 컨텍스트를 추가할 수 있다. 문서에 고정된 선택자만 참여한다: `html`, `body`, `:root`, 지원하는 복합 선택자, 그리고 `html`의 직접 자식 또는 하위 요소다. `!important`, 레이어, 명시도, 소스 순서, 제공된 루트 속성이 최종 선언을 결정한다. 선택자, at-rule 또는 캐스케이드 결과를 증명할 수 없으면 추측하지 않고 선언을 명시적으로 `unresolved`로 남긴다. 문서 고정점이 없는 단독 클래스나 ID 선택자는 참여하지 않는다.

`--viewport-width PX`를 추가하면 주어진 뷰포트에서 픽셀 단위의 단일 너비 미디어 조건을 평가한다. `min-width`, `max-width`, `(width < 768px)` 같은 비교를 지원한다. 다른 미디어 조건은 미해결로 남긴다.

두 단순 선택자를 자식 또는 자손 결합자로 연결하면 TSX 어댑터는 컴포넌트 경계까지 JSX 상위 요소를 확인한다. 모델을 보려면 `dui serve`를 실행한 후 워크스페이스 선택기에서 **소스 모델 열기**를 눌러 내보낸 JSON을 선택한다. 뷰어는 스키마 v1에서 선택한 컴포넌트를 그리고 미해결 스타일을 표시한다.

프로젝트가 루트 데이터 속성으로 테마를 선택하면 추출할 때 같은 값을 전달한다. 예를 들어 `--root-attribute data-theme=dark`를 사용하면 번들에서 해당 루트 변수 선언을 해석한다. 이 정보가 없으면 충돌하는 정의는 미해결로 남는다.

빌드 CSS에서 표시 방식, 가로 넘침, 최소 열 너비를 지정한 자동 맞춤 그리드와 단일 가변 열을 모델 속성으로 추출한다. body 루트는 문서 색상을 유지한다. 상위 요소를 확인할 수 없는 범위의 테마 재정의는 미해결로 남는다.

번들 CSS에서 행과 열의 간격을 개별적으로 추출하며 일반적인 flex 축약형을 성장 계수, 축소 계수, 기준 크기로 해석한다.

가로쓰기 레이아웃의 블록 간격을 펼치고, 해석 가능한 var() 참조를 포함한 글꼴 패밀리 대체 목록을 보존한다. 빌드 CSS의 텍스트 장식선, 간격의 뷰포트 최솟값과 ID 선택자는 미해결로 남긴다.

빌드 CSS에서 각 변의 테두리 두께·색·스타일, 표 테두리 병합, 세로 정렬과 텍스트 정렬 키워드, 대소문자와 공백 처리를 보존한다. 단일 배경 흐림과 지원하는 색상을 명시한 비율로 투명색과 혼합하는 sRGB, oklab 또는 oklch 표현을 해석한다. 다른 필터 조합과 색 보간 공간은 미해결로 남는다.

JSX 프래그먼트는 레이아웃 상자 없이 자식을 유지한다. 빌드 CSS의 위치 지정과 쌓임 순서, 물리적 오프셋, 원형 모서리 반경을 지원한다. 동일 위치에서 색이 바뀌는 점 배경과 두 축의 타일 크기는 모델의 색상과 길이로 표현한다. 완전한 CSS `box-shadow` 목록은 `boxShadow`로 표현하며, 사용자 지정 속성을 해석한 뒤의 정규 직렬화 목록이다. 지원하지 않는 문법이나 결정할 수 없는 최종 값은 그림자 레이어를 버리지 않고 미해결 상태로 유지한다.

JSX에서 이름이 있는 외부 입력이나 범위가 정해진 조건 객체를 펼치면 컴포넌트 인스턴스의 `propSources`에 순서를 기록합니다. 각 레코드, 뒤따르는 명시적 prop, 본문 자식 순으로 적용합니다. 알 수 없는 레코드는 앞선 값을 바꾸거나 선택적 prop을 제공할 수 있습니다. 조건 펼치기의 모든 가지가 범위가 정해진 객체 리터럴이면, 선택된 가지에 없는 키는 앞선 prop을 바꾸지 않습니다. 그 조건을 알 수 없으면, 한 가지에만 있거나 값이 다른 키는 미해결로 남고, 모든 가지에서 같은 증명된 값을 가진 키는 그 값을 유지하며, 어느 가지에도 없는 키는 독립적으로 증명된 채로 남습니다. 범위가 정해진 객체 리터럴이 아닌 가지는 앞선 prop을 모두 바꿀 수 있습니다. JSX에 직접 쓴 자식은 펼치기가 가진 `children` 값을 대체합니다.

모듈 범위의 `const`는 상태 문자열을 인자가 없는 함수에 대응시킬 수 있고, 그 함수가 돌려주는 객체의 필드는 표현식이다. `defaults`가 그 상수이고 `kind`가 prop이거나 리터럴이면 `const base = defaults[kind]()`는 `base`를 키 조회로 기록한다. 상수에 `as`나 `satisfies`가 있어도 같다. 키가 있으면 값이 모두 미해결이어도 남긴다. 리터럴은 리터럴이고, 닫힌 내장 요소는 `nodeValue`이다. `words["key"]()` 같은 호출은 opaque이며 `text`가 그 소스 접근자다. 없는 키는 미지 값이 아니라 부재다. 필드를 추측한 문구로 바꾸지 않는다. 이 추출기는 카탈로그 바인딩을 적용하지 않는다. 그 통합은 하류에서 이루어지며 접근자는 opaque로 남는다. 소스 키워드 `undefined`는 `undefined` 식이고, 알려진 undefined 값이다. 텍스트가 그 단어인 opaque 식은 미해결로 남는다. `title ?? base.title`은 주어진 제목을 유지하고, 없으면 조회한 필드를 쓴다. `action === undefined ? base.action : action`은 호출자가 `action`을 생략했을 때만 조회한 필드를 쓴다. 명시적 요소는 그 폴백보다 앞에 남는다. 함수 값은 `template`이며 텍스트로 그리지 않는다. 알 수 없는 키, 인자가 있는 함수, async 함수, 조건 팩토리, 모듈 상수가 아닌 사전은 외부 읽기로 남는다.

생성된 라우트 트리가 이름 있는 매개변수를 선언하고 그 값을 알 수 없으면 어댑터는 경로 패턴을 `routeTemplate`에 기록하고 마지막 화면 컴포넌트를 연결합니다. 템플릿에 구체적인 `route`는 없습니다. 탐색 결과는 템플릿과 구체적인 경로의 수를 따로 제공합니다. 세션, 로더, 매개변수 값은 입력이 주어질 때까지 미확정입니다.

TSX 추출기는 `workspace:` 프로토콜로 선언한 의존성의 설치된 패키지 링크를 따라갑니다. 선택한 프로젝트 루트 안에서 `package.json`의 명시적 문자열 export가 가리키는 `.ts`, `.tsx`, `.css` 파일을 읽습니다. 조건부 export, 와일드카드 export와 선언 전용 파일은 미해결로 표시합니다. 형제 패키지를 포함하려면 워크스페이스 루트를 선택하세요. exports 맵이 없는 패키지는 자신을 가리키는 설치 링크를 통해 자신의 소스 하위 경로를 가져올 수 있다. 선택한 패키지로 돌아오는 상위 디렉터리의 링크도 확인한다.

소스 파일에서 선택한 루트 방향으로 가장 가까운 `tsconfig.json` 또는 `jsconfig.json`에 직접 선언된 경로 별칭을 사용합니다. 하위 프로젝트는 같은 별칭을 재사용할 수 있습니다. 하위 설정을 수정하면 import 그래프를 갱신합니다. 이 구문 규칙은 설정 상속이나 컴파일러가 추론하는 프로젝트 소속을 처리하지 않습니다.

상대 경로의 `.js` 지정자는 선택한 루트 안에서 같은 이름의 `.ts`, `.tsx` 구현을 순서대로 찾습니다. 선언 파일이나 JavaScript 파일만 있으면 미해결로 표시합니다.

평면 레이아웃에서 `backface-visibility`와 `-webkit-backface-visibility`의 리터럴 값 `visible` 또는 `hidden`만으로는 상자 측정을 차단하지 않습니다. 측정 브리지는 해당 요소와 조상에 표준 또는 접두사가 붙은 `transform-style` 선언이 있는지 확인하며, 3D 문맥을 배제할 수 없으면 미확정으로 유지합니다. 페인트, 위치 지정 자손과 오프셋 부모는 별도로 검사합니다. [CSS Transforms 2 §10](https://drafts.csswg.org/css-transforms-2/#backface-visibility-property)을 참고하세요.

상속되는 `direction`과 `writing-mode`는 값을 결정하는 가장 가까운 선언이나 루트에 도달할 때까지 부모를 따라갑니다. 탐색 횟수는 요소 수로 제한하며 최종 선언이 불확실하거나 순환이 있으면 미확정으로 유지합니다.

`overflow`에서 분리한 값을 포함해 `overflow-x`와 `overflow-y`는 쓰기 방향이 미확정이어도 최종 선언을 유지할 수 있습니다. 요소의 속성 집합이 확정되고 인라인 스타일이나 읽지 못한 스타일시트가 없으며 `overflow-inline`, `overflow-block`, `all` 또는 관련 애니메이션이 경쟁할 가능성이 없을 때만 적용합니다. 쓰기 방향은 추정하지 않으며 논리 크기에는 적용하지 않습니다. [CSS Overflow 3 §3.1](https://drafts.csswg.org/css-overflow-3/#overflow-properties)을 참고하세요.

위젯의 `accent-color`는 페인트 근거로 남고 상자 크기를 바꾸지 않습니다. 측정할 수 없는 상자가 256개를 넘으면 보고서는 앱이 처음 읽은 순서대로 미확정 대상을 먼저 표시하고 남은 자리는 기존 순서대로 채웁니다. 전체 개수와 측정 입력은 그대로 유지합니다. 미확정 읽기의 비어 있지 않은 경로가 최종 컴포넌트에 없으면 해당 라운드에 `xpathAbsentFromSettledModel: true`를 기록합니다. 경로가 사라진 이유나 대체 요소는 추정하지 않습니다.

읽는 시점에 현재 문서 소유의 HTML 요소가 문서에 연결되어 있지 않고 섀도 트리 밖에 있으면 CSS 상자가 없습니다. 이때 client, offset, scroll 크기와 정수 오프셋은 0입니다. `getBoundingClientRect()`는 원점의 빈 사각형을, `getClientRects()`는 빈 목록을 반환합니다. 재생할 때 읽기 순서를 기록하며 최종 배치 정보는 사용하지 않습니다. 나중에 요소를 삽입해도 결과는 바뀌지 않습니다. 이 규칙은 관찰자 항목, SVG 측정값, 다른 문서의 기하 정보에는 적용되지 않습니다.

현재 문서 소유이며 섀도 트리 밖에 있는 분리된 트리의 DOM `Range`에서는 `getClientRects()`가 빈 목록을, `getBoundingClientRect()`가 원점의 빈 사각형을 반환합니다. 그 외의 범위는 조각별 위치와 크기를 알 수 없어 `Range.getClientRects` 또는 `Range.getBoundingClientRect`를 미확정으로 기록하고 화면에 `layout-read-unknown`을 표시합니다. 목록에는 미확정 인라인 요소처럼 유한하지 않은 값의 자리표시자 하나가 들어갑니다. 커서처럼 접힌 범위에서도 목록 길이는 실제 조각 수의 근거가 되지 않습니다.

미확정 읽기는 원래의 `xpath`를 보존합니다. 바뀐 `settledXpath`는 DOM 변경 뒤 같은 요소의 경로입니다. 명시적인 `null`은 요소가 분리되었음을 뜻합니다. 필드가 없다는 사실만으로 동일성을 증명할 수 없습니다. 정수 읽기에서 `metricUnavailable: true`는 상자는 있지만 요청한 값을 증명하지 못했다는 뜻입니다. 측정 대상이 미확정이면 `blockingBoxes`는 영향을 주는 상자를 각 상자의 첫 번째 `reason`으로 묶고 `count`와 `exampleNodeId`를 기록합니다. 대상당 최대 16개 그룹, 라운드당 최대 16384번의 의존성 검사로 제한하며 불완전한 경우 `blockersTruncated: true`를 표시합니다. 이 진단 정보로 측정값을 채우지 않습니다.

스타일시트에 [`content-visibility: auto`](https://www.w3.org/TR/css-contain-2/#content-visibility)가 있으면 위치만으로 콘텐츠가 생략됐는지 판단할 수 없습니다. 최종 마크업이 같아도 포커스, 표시 이력, [기억된 크기](https://drafts.csswg.org/css-sizing-4/#last-remembered-size)에 따라 결과가 달라집니다. 차단 항목의 선택 필드 `exampleContentVisibility`는 예시 노드에만 적용됩니다. `declared: auto`, `skipped: unverified`를 기록하며 고유 크기 대체값에 명시적으로 `auto`가 있으면 `rememberedSize: unverified`도 기록합니다. 측정 브리지는 대체값을 임의로 적용하지 않습니다. 빌드된 CSS에서 다른 크기 격리 가능성이 없고 숨김 속성과 인라인 스타일이 없으며 나머지 배치가 확정되면 스타일시트에서 선택된 `content-visibility: visible`에 따라 `contain-intrinsic-size`가 측정에 영향을 주지 않는 것으로 처리할 수 있습니다. 브라우저에서 뷰포트 변경 후 같은 마크업으로 돌아오는 사례를 검증하려면 `node scripts/check-content-visibility.mts`를 별도로 실행합니다.

크기를 증명할 수 없는 `ResizeObserver` 알림은 보류합니다. 측정 시도를 미확정으로 기록하고 `measurementReads.pendingResizes`를 늘립니다. 이후 재실행에서 크기가 증명되어야 콜백을 전달합니다. 보류한 알림은 유한하지 않은 응답 수에 포함하지 않습니다. 보류한 알림이 있으면 선택한 화면은 여전히 `unverified (layout-read-unknown)`입니다. 각 테두리 변의 길이가 조건 없이 하나씩 0으로 결정되고 레이아웃의 네 변도 모두 0이면 전체 테두리 너비의 중복된 미확정 값은 측정을 막지 않습니다.

최종 선언과 레이아웃에서 모두 현대식 flex 배치가 확인되면 기존 `-webkit-box-orient`와 `-webkit-line-clamp`는 해당 상자의 크기에 영향을 주지 않습니다. 표시 방식이 미확정이거나 기존 상자 방식이면 불확실성을 유지합니다. 화면용 확장에서는 단독으로 쓰인 `not print`, `not screen`, `not all`과 `not all and (min-width:48rem)` 또는 이에 대응하는 최대 너비 조건처럼 지원하는 단일 너비 경계의 부정을 판정합니다. 실시간 사각형 응답에는 기존 바이트 한도 안에서 측정을 예약한 경로만 담습니다. 각 응답은 현재 문서에서 증명해야 합니다.

**크기만 확인된 경우.** 레이아웃에 영향을 줄 수 있는 유일한 미확정 요인이 인라인 크기 격리라면 측정 브리지는 위치와 무관하게 `offsetWidth`, `offsetHeight`, `ResizeObserver` 크기를 제공할 수 있습니다. 플렉스 부모 안에서 늘어나거나 줄어들지 않는 빈 플렉스 상자여야 하며, 테두리 상자의 두 치수가 정수 픽셀이고 안쪽 여백이 픽셀로 고정되어야 합니다. 컴파일된 CSS에서 최종 적용된 선언과 안정화된 요소의 클래스 목록을 확인하고 모든 컨테이너 규칙이 일치할 가능성을 배제해야 합니다. 필수 클래스가 없으면 해당 선택자를 제외합니다. `:is()`와 `:where()`에서는 모든 대안을 제외할 수 있어야 합니다. 적용 가능성이 있는 쿼리, 확인할 수 없는 스타일시트, 콘텐츠에 의존하는 크기 또는 그 밖의 레이아웃 장애가 있으면 이 판정을 보류합니다. 해당 상자는 `unresolvedMeasurements`에 남고 보존된 근거에는 `sizeOnly: true`가 표시됩니다. 각 회차에서 이 수를 `knownBoxes`와 별도로 `sizeOnlyBoxes`에 기록합니다. 좌표, 클라이언트·스크롤 측정값, 교차 영역은 제공하지 않습니다.

브라우저리스 클라이언트와 웹 검증 렌더러는 요청한 너비와 높이를 CSS 픽셀 단위의 가상 화면 크기로 사용합니다. 실행한 레이아웃에서는 이 근거로 픽셀 단위의 `device-width`, `device-height`와 각각의 `min-`, `max-` 조건을 판정합니다. 실행기의 `screen.width`, `screen.height`와 단순한 `matchMedia` 비교에도 같은 크기를 사용합니다. 정적 뷰포트만으로는 기기 화면 크기를 확정할 수 없습니다. 다른 단위와 지원하지 않는 논리식은 캐스케이드에서 미확정으로 남습니다.

변수를 치환한 뒤 명시적 그리드 트랙의 `calc()`에서 같은 단위 길이의 합과 차를 계산할 수 있습니다. 단위가 섞이면 미확정으로 남습니다. `overflow: none`처럼 유효하지 않음이 확인된 리터럴은 두 축의 우선순위를 판정하기 전에 제외합니다. 치환 대기 중인 선언은 계속 경쟁합니다. 외부 SVG의 크기가 독립적으로 정해지고 양축이 잘리면 선 끝과 모서리 모양만으로 주변 레이아웃을 미확정 처리하지 않습니다. 도형의 경계와 변환 의존성은 별도 근거가 필요합니다.

`measurementReads.nonFiniteDimensions`는 사용자 정의 속성에 `NaNpx` 또는 `Infinityrem` 같은 치수를 쓴 `setProperty` 호출을 최대 32개 기록합니다. 문자열 검사에서 인용부호나 이스케이프가 있거나 너무 긴 입력은 제외하며 CSS 유효성을 판정하지 않습니다. 각 항목에는 `property`, 호출 시점까지의 읽기 횟수(`afterRead`), 직전의 유한하지 않은 응답 번호(`precedingNonFiniteRead`, 1부터 시작하며 없으면 `null`), 선택 시점에 인라인 선언과 연결할 수 있는 경우 `snapshotXpath`가 있습니다. 추가로 일치한 횟수는 `truncated`에 기록합니다. 순서만으로는 어떤 읽기가 쓰기를 유발했는지 또는 해당 값이 캐스케이드에서 이겼는지 증명할 수 없습니다. 이전 시점을 선택하면 이후의 쓰기, 관찰, 응답은 제외합니다.

4회차가 끝나도 수렴하지 않으면 `layoutBridge.stopReason`은 `round-limit`입니다. 이때만 `layoutBridge.limitEvidence`에 피드백 상자가 달라졌는지(`boxesChanged`), 보존된 입력과 출력의 조회 건수(`inputLookupCount`, `outputLookupCount`), 처음 달라진 조회 위치(`firstChangedLookup`, 1부터 시작하며 같으면 `null`)를 기록합니다. 한쪽이 다른 쪽의 앞부분과 같으면 짧은 쪽이 끝난 다음 위치를 표시합니다. 상자 조회 순번은 앱이 값을 읽은 순번과 다를 수 있습니다. 모든 응답이 유한한 값이어도 수렴이 보장되지는 않습니다.

연결된 동일 요소의 사각형을 같은 API와 경로로 다시 읽으면 이전 회차의 다음 조회 순서를 유지하면서 완전한 응답을 재사용할 수 있습니다. 보고서에는 두 읽기를 모두 남기고 `repeatOf`에 1부터 시작하는 원래 읽기 번호를 기록합니다. DOM, 스타일시트 변경 이력과 URL이 그대로이고 스크롤 이동이 없어야 하며 쓰기 전 요청과 그 이전 읽기는 제외합니다. 다음 조회 전에 변경이 발생하면 이전 순서를 이어 가지 않습니다. 크기만 확인된 상자, 숨겨진 상자와 인라인 상자는 재사용 대상에서 제외합니다. 순서가 어긋나면 거부된 반복 읽기, 분리된 요소, 소유 요소가 바뀐 경로의 응답을 경로만으로 복원하지 않습니다.

첫 실행이 끝날 때 사각형을 읽은 요소가 이동하거나 사라져 최종 상자를 확인할 수 없으면 해당 경로를 재생 중 측정 대상으로 지정합니다. 경로만으로는 값을 결정할 수 없습니다. 실행기는 `getBoundingClientRect`와 `getClientRects` 호출 시 요소가 현재 문서에 연결되어 있고 스크롤 오프셋이 없는지 확인합니다. CLI는 호출 시점의 트리, 스타일시트, URL로 레이아웃을 계산합니다. 같은 확장 작업에서 스냅샷이 동일하면 계산 결과를 재사용합니다. 상자가 완전히 확인된 응답에만 `readTime: true`를 표시합니다. 경로 변경이나 삭제는 `settledXpath`에 남습니다.

재생 한 번당 시도 128회, 요소 16,384개, HTML 코드 단위 524,288개, 요청당 1 MiB, 응답당 256 KiB로 제한합니다. 확장 작업의 4회 실행을 통틀어 읽기 시점의 서로 다른 문서 레이아웃을 최대 6개 계산합니다. 쓰기 전 문서를 수집하는 회차에서는 이후 분기를 위해 최대 4개만 요청합니다. 근거가 부족하거나 한도를 소진하면 미확정으로 남깁니다.

앱이 절대 위치의 요소 하나로 여러 문자열의 사각형을 측정하면 최종 XPath만으로 각 문자열의 너비를 알 수 없습니다. HTML body의 직계 자식(`span`, `div`, `p`)이 인라인 `position: absolute`, 픽셀 단위 왼쪽·위쪽 위치, `white-space: pre`를 사용하고 반복해서 측정되면 실행기가 최대 256개 경로와 개별 단어를 포함해 UTF-16 코드 단위 128개 이하의 한 줄 문자열 최대 256개를 예약할 수 있습니다. 관찰한 문자열과 단어를 우선하고 자리가 남으면 일반 공백과 줄바꿈 금지 공백을 추가합니다. 이후 줄바꿈 계산에서 쓸 수 있도록 현재 글꼴로 두 공백을 각각 측정합니다. 읽기 시점의 문서로 캐스케이드와 글꼴, 원점을 확인합니다. 레이아웃 측정기는 기존 사각형 측정 한도 안에서 문자열을 일괄 측정하며 가능한 경우 보관된 글꼴의 글자 너비를 사용합니다. 텍스트 변경과 같은 인라인 스타일의 재기록만 일괄 측정 결과를 유지합니다. 대상 교체, 다른 DOM 변경, CSSOM 변경, 스크롤, 탐색이 발생하면 재사용하지 않습니다. 절대 위치의 기준점이 확인되면 새로 측정할 때 현재 뷰포트의 스크롤 이동량을 한 번만 뺍니다. 이 측정에서는 요소 내부 스크롤을 지원하지 않습니다. 크기 제약이 있거나 지원하지 않는 경우 미확정으로 둡니다. 조회 기록의 `textRun`에는 수렴 확인용 문자열 순번과 사각형이 남습니다. CLI 재생 보고서에서는 임시 문자열 목록을 제거합니다.

SVG에서 `getComputedStyle(element).fontSize`와 `getPropertyValue("font-size")`는 해당 요소 또는 SVG 조상의 `font-size` 표현 속성이 0 이상의 단위 없는 수, 픽셀, `em`, `rem` 또는 백분율 값이면 이를 사용할 수 있습니다. 실행기는 각 단계에서 DOM 엔진이 일치시킨 선언부터 확인합니다. 해당 요소의 선언이 표현 속성이나 상속값보다 우선합니다. 문서를 수정하지 않고 현재 속성과 캐스케이드를 읽습니다. 그 밖의 단위, CSS 수식, 다른 속성에는 DOM 엔진의 결과를 유지합니다. 이 보정은 계산된 글자 크기를 직접 읽을 때만 적용합니다.

브라우저 없는 실행기는 유한한 `Element.animate()` 호출의 수명 주기를 추적합니다. 가상 시계가 `finished`, 종료 및 취소 이벤트를 처리하고 `getAnimations()`가 진행 중인 스크립트 효과를 반환합니다. 한 번 실행할 때 최대 512개, 생성 후 10,000 ms 이내에 끝나는 효과를 허용합니다. 종료 후에도 유지되는 효과는 취소할 때까지 목록에 남습니다. 사용자 지정 타임라인과 가상 요소는 지원하지 않습니다. 키프레임 보간이나 CSS 애니메이션 재생은 수행하지 않습니다. `scriptAnimationCount`가 양수이면 `script-animation-unverified` 진단을 추가합니다. 뷰어는 실행된 문서를 유지하고 두 비교 도구는 해당 화면의 행을 제외합니다.

브라우저 없는 실행에서 `matchMedia`는 뷰포트 확장과 같은 `hover`, `pointer`, `prefers-reduced-motion` 설정을 사용합니다. 기본값은 각각 `hover`, `fine`, `no-preference`입니다. CLI에서 `--media-env`로 값을 바꿀 수 있습니다. 값 없이 기능만 질의하면 `none` 또는 `no-preference`일 때 거짓입니다. 한 번 실행하는 동안 설정은 유지됩니다.

`ResizeObserver`의 각 등록에는 별도 식별자가 있습니다. 등록을 취소하면 같은 요소를 다시 등록해도 이전에 대기하던 알림은 전달되지 않습니다. 측정값을 반영해 다시 실행할 때 조회 순서가 어긋나면 실행기는 기존 프로세스 파이프를 통해 알림 시점의 문서 레이아웃을 한 번 요청할 수 있습니다. 앞서 알림 시점 측정에 성공한 경우에도 다시 측정합니다. 최초 실행에서는 요청하지 않습니다. 쓰기 전 문서를 수집하는 회차에서는 독립적인 사각형 측정이 예정된 경우에만 요청할 수 있습니다. 요청은 대기 중인 등록 256개, 요소 16,384개, 1 MiB까지 허용하며 응답은 256 KiB로 제한합니다. 기존 4회 실행 한도와 실행 감시를 유지합니다.

기본 전송 형식은 JSON입니다. 큰 실시간 요청은 zlib으로 무손실 압축하고 앞에 값이 0인 바이트를 붙입니다. UTF-8 HTML과 전송 요청은 각각 1 MiB, 압축 해제한 요청은 8 MiB로 제한합니다. 해시는 압축 전 근거로 계산합니다. 응답이 한도를 넘으면 요청한 대상만 반환하고 빠진 형제 요소는 미확정으로 둡니다. 한 번의 확장 작업에서 대상 목록을 포함한 요청이 완전히 같으면 직전 알림 레이아웃을 재사용할 수 있습니다. 실행기는 매번 현재 문서와 등록 대상의 동일성을 확인합니다. 알림 측정 요청을 전송하면 보고서의 `measurementReads.deliverySnapshot`에 요소 수와 압축 전 및 전송 바이트 수를 기록합니다.

전달 시점에 실행기는 관찰자 하나에 대해 크기가 증명된 항목을 등록 순서로 모아 콜백을 한 번 호출합니다. 실시간 재실행 중 그룹의 조회 하나라도 이전 순서와 어긋나면 목록 전체에 동일한 전달 시점의 스냅샷이 필요합니다. 미확정 항목은 대기 상태로 남습니다. 콜백은 이후 작업을 취소하거나 대상을 추가할 수 있지만 이미 받은 목록은 바뀌지 않습니다. 서로 다른 관찰자는 각각 콜백을 받습니다. 브리지는 최초 전달을 다루며 이후 크기 변경 주기를 임의로 만들지 않습니다.

사각형 레이아웃 6개를 모두 사용했고 크기 알림이 대기 중이면, 재생 시 앞선 사각형 읽기에서 해당 알림용 레이아웃 한 건을 미리 요청할 수 있습니다. 이전에 알림이 전달된 등록 정보는 측정할 경로를 정하는 데만 사용합니다. 콜백은 원래 시점에 실행합니다. 실행기는 직렬화된 트리, 스타일시트, URL을 다시 비교하고 요소의 동일성과 문서 순서, 등록이 여전히 유효한지 확인합니다. 측정 후 추가된 등록은 예정된 번호와 경로까지 일치해야 합니다. 근거가 달라지면 알림을 대기 상태로 유지합니다. 이후 사각형 읽기에서는 문서 상태와 요소가 같을 때만 해당 레이아웃의 완전한 상자를 사용할 수 있습니다. 4회 실행 한도와 요청 한도는 그대로 유지합니다.

CLI는 해당 문서에 빌드된 스타일과 공통 레이아웃 엔진을 적용합니다. 이 경로에서 측정을 시도하면 `deliveryTime: true`를 기록합니다. 크기가 확인되면 알림을 전달하며 동기 콜백은 같은 문서에서 확인된 다른 상자의 치수도 읽을 수 있습니다. DOM이나 스타일시트 변경, 스크롤 이동 또는 URL 변경이 발생하면 재사용을 중단합니다. 분리되거나 교체되거나 새로 등록된 요소에는 이전 알림을 사용하지 않습니다. 근거가 부족하면 알림은 대기 상태로 남습니다. 앞선 읽기에서 비유한 값이 반환된 화면은 계속 미확정입니다.

사각형을 읽을 때 최종 레이아웃 상자가 없으면 기존 4회 반복 안에서 이전 문서 하나를 요청할 수 있습니다. 기본값은 처음 기록한 비유한 값 쓰기입니다. 여러 쓰기가 남아 있으면 같은 요소의 미확정 기하 속성이 직접 참조한 쓰기를 우선할 수 있습니다. 이 선택은 측정 순서만 결정합니다. 실행기는 요소 16,384개와 직렬화한 근거 1 MiB까지만 수집합니다. 재생 시 앞선 조회 순서, 읽기 번호, API, XPath, 이전 비유한 값 쓰기와 트리·스타일시트·URL의 해시를 확인합니다. 미확정 응답 진단은 문서 해시에서 제외합니다. 뒤의 결과가 자신의 입력을 바꾸지 않도록 읽기 시점의 독립적인 근거가 없는 경우 선택한 구간 앞쪽의 미확정 사각형은 미확정으로 유지합니다. 서로 다른 경로에 대해 연이어 호출한 `getBoundingClientRect`는 각 상자가 독립적으로 증명되고 문서 해시도 같아야 합니다. 직후의 `getClientRects`는 같은 요소와 동일한 근거에서만 앞선 사각형을 공유합니다. 보고서는 이 응답에 `readTime`을 표시합니다. 클라이언트가 스타일을 다시 계산하며, 원래부터 잘못된 CSS는 그대로 둡니다.

실행한 요소에는 `data-dui-scroll-left`, `data-dui-scroll-top`, `data-dui-scroll-max-left`, `data-dui-scroll-max-top` 리터럴 속성이 있을 수 있습니다. 변환기는 앱이 직접 넣은 이 예약 속성들을 제거합니다. 선택한 상태에서 양축의 범위를 측정했고 실제로 이동한 경우에만 내부 위치를 기록합니다. 복원 후 두 축의 실제 위치를 확인합니다. 화면에는 `layout-read-unknown`이 유지되며 비교에서 제외됩니다.

일반 흐름에 있는 요소의 `height: calc(100% - 1px)` 같은 높이를 계산할 때 공통 레이아웃은 부모의 확정된 [콘텐츠 박스 높이](https://www.w3.org/TR/css-sizing-3/#box-sizing)를 사용합니다. 고정된 최소·최대 높이를 적용한 뒤 `border-box`이면 위아래 패딩과 테두리를 뺍니다. 모델에는 캐스케이드에서 선택된 선언이 남습니다. 부모 높이가 자동이거나 필요한 가장자리 크기나 제약을 알 수 없거나 하위 트리가 숨겨져 있으면 계산을 미확정으로 둡니다. 배치 과정에서 기준 높이가 바뀌면 이 계산을 끄고 해당 컴포넌트를 한 번 더 배치합니다.

공통 레이아웃은 대체 요소의 고유 너비와 높이가 모두 양수일 때만 두 값으로 비율을 계산합니다. 고유 비율이 없는 폼 컨트롤은 CSS에서 비율을 지정하지 않는 한 두 축을 독립적으로 계산합니다. 최소·최대 크기 제약은 그대로 적용합니다. 임시 크기가 원본과 일치해도 지원하지 않는 `field-sizing: content`의 측정값은 미확정으로 남습니다.

일반 흐름의 비대체 블록에 너비가 지정되어 있고 최소 너비가 자동이면, `min-height`가 `aspect-ratio`를 통해 지정된 너비를 늘리지 않습니다. 높이가 자동이면 비율로 높이를 계산할 수 있습니다. 명시적인 최소 너비와 플렉스 및 그리드 항목의 별도 크기 규칙은 그대로 적용합니다.

너비가 확정된 가로 쓰기 방식의 일반 흐름 textarea에서 최소·최대 높이가 같은 픽셀 값으로 실제 높이를 고정하면 `field-sizing: content`가 높이를 바꾸지 않습니다. 최소 높이만 있어도 관측한 마크업 값이나 자리표시자가 테두리와 안쪽 여백을 뺀 공간에 명시한 줄 높이로 한 줄에 들어가면 측정할 수 있습니다. 출력 가능한 ASCII 문자마다 근사 텍스트 모델에서 가장 넓은 글자 폭을 적용합니다. 이 경우 프로퍼티로 값을 썼거나 줄바꿈 또는 줄 높이가 불확실하면 미확정으로 둡니다.

[`contain: content`](https://www.w3.org/TR/css-contain-2/#contain-property)의 레이아웃·페인트 격리만으로 박스 크기가 정해지지는 않습니다. 오버레이 스크롤바 환경에서 일반 블록 스크롤 영역의 `border-box` 픽셀 크기가 실제 배치와 일치하고 블록 흐름에 있거나 늘거나 줄지 않는 flex 항목이며 다른 제약이 없으면 외곽 사각형과 내부 표시 영역을 측정할 수 있습니다. 내부 콘텐츠의 불확실성은 독립적인 형제 요소의 측정을 막지 않습니다. 외곽 측정만으로는 하위 요소의 위치와 크기, 전체 스크롤 범위와 이동이 미확정으로 남습니다. 너비와 높이가 모두 `100%`이고 두 축의 최소 크기가 0인 영역도 픽셀 크기가 확정된 블록 또는 높이가 확정된 세로 flex의 남은 공간을 채우면 측정할 수 있습니다. 후자는 부모 flex 항목이 넘치는 내용을 자르고 기준 크기와 최소 높이가 0이며 같은 흐름에 다른 자식이 없어야 합니다. 세로 flex의 높이가 퍼센트이면 그리드 행의 크기가 독립적으로 정해져야 합니다. 고유 크기나 형제 요소의 영향이 불확실하면 측정하지 않습니다. 영역 밖 텍스트는 여전히 근사한 글꼴 메트릭으로 측정합니다.

내용 전체가 높이가 고정된 블록이거나 고정 픽셀 높이의 행을 한 열에 줄바꿈 없이 쌓은 구조라면 측정 브리지가 내부를 별도로 검사합니다. `height: max-content`인 경우 행 위치, 간격, 안쪽 여백, 테두리와 `min-height: 100%` 하한을 실제 열 높이와 대조합니다. 영역 밖으로 드러나는 텍스트나 위치가 지정된 요소가 있거나 렌더링 생략 여부가 불확실하면 미확정으로 둡니다. 측정 대상 하위 요소에 `content-visibility: auto`가 선언되면 `contentVisibility`에 `skipped: unverified`를 기록하고 해당하는 경우 `rememberedSize: unverified`도 기록합니다.

이 구조에서는 최종 레이아웃을 바탕으로 호출 시점의 문서를 제한된 자원 안에서 다시 검사합니다. 현재 배치로 두 축의 스크롤 범위를 확인한 경우에만 이동합니다. 하위 요소의 화면 좌표에는 실제 이동량을 한 번만 반영합니다. 문서가 바뀌면 이전 이동량이 무효가 될 수 있습니다. 최종 상태에서도 범위가 같아야 이동량을 저장합니다. 검사할 수 없으면 요청한 측정값은 미확정으로 남습니다.

공통 레이아웃은 [플렉스 행의 고유 너비](https://www.w3.org/TR/css-flexbox-1/#intrinsic-item-contributions)를 측정할 때 일반 흐름에 있는 항목에 `width: 0px`와 `flex-basis: 0%`가 함께 지정되면 시작 너비를 0으로 계산합니다. 내용은 여전히 넘칠 수 있으며 최소 크기, 안쪽 여백, 플렉스 확장도 그대로 적용됩니다. `width: auto`, 백분율 너비, 열 방향 기준 크기, 대체 요소, 종횡비에는 이 규칙을 적용하지 않습니다. 모델은 원래 선언을 유지합니다.

공통 레이아웃은 표의 열 너비를 자동으로 정할 때 각 셀 안의 블록 트리에서 최소·최대 콘텐츠 너비를 측정한 뒤 모든 행에 같은 열 너비를 적용합니다. 명시된 행과 연속된 셀을 묶은 익명 행에 같은 계산을 사용합니다. 표는 지정된 최소 너비를 유지하며 열이 더 넓으면 그에 맞춰 늘어날 수 있습니다. 고유 크기를 측정해도 미확정 상태의 레이아웃 근거는 그대로 유지됩니다.

내용을 잘라 내는 단일 행 그리드에서는 한 항목 안의 레이아웃이 미확정이어도 다른 항목의 사각형을 확인할 수 있습니다. 측정 브리지는 그리드의 가용 너비, 확정된 높이, 트랙 크기, 항목의 최소 크기와 배치를 검사합니다. 한 행에 자동 배치된 항목이나 같은 행에 겹쳐 놓는 경우를 포함해 위치가 명시된 항목을 지원합니다. 콘텐츠에 따라 트랙 크기가 달라지거나 배치가 불확실한 경우, 기준선 정렬이나 스크롤바가 영향을 줄 수 있는 경우에는 의존성을 유지합니다. 이 검사로 그리드 자체나 미확정 항목과 그 내용의 불확실성을 해제하지 않습니다.

기본 `layout-boxes` 측정기와 브라우저 없는 레이아웃 피드백은 선언된 글꼴 패밀리 순서대로 지원 문자를 확인합니다. 화면에 적용되는 글꼴의 유니코드 범위에 문자가 없거나 검증된 유니코드 매핑에 글리프가 없을 때만 다음 패밀리를 사용합니다. 패밀리가 누락되었거나 화면 적용 여부가 불확실하거나 후보가 겹치거나 파일을 읽을 수 없으면 해당 문자열은 추정값을 유지합니다. 같은 글꼴을 쓰는 인접 문자는 함께 조형합니다. 모델과 같은 디렉터리에서 해시와 크기를 검증한 TTF, OTF, WOFF2 중 가로 메트릭을 사용할 수 있는 파일만 읽습니다. 제한된 범위에서 자간이 0인 정체의 인쇄 가능한 ASCII와 완성형 한글을 처리합니다.

한 번의 확장 안에서 자산 해시, 굵기, 가변 굵기 요구 조건, 문자열이 같으면 성공한 가로 진행 폭 계산을 재사용할 수 있습니다. 레이아웃 계산마다 화면 적용 여부와 현재 파일 내용, 글리프 지원을 다시 확인합니다. 실패 기록은 다음 계산으로 넘기지 않습니다. `fontAdvances`는 반복을 포함해 아카이브 기반 측정과 추정 호출을 집계합니다. `secondaryRuns`는 후순위 패밀리를 사용한 호출 수입니다. `estimatedByReason`은 원문 없이 사유별 횟수를 나타냅니다. `uniqueShapes`는 이번 계산에서 중복을 제외한 요청 수이며 `shapingAttempts`와 `reusedShapes`로 나뉩니다. `verifiedAssets`는 글꼴 파일 검증에 성공한 횟수입니다. `reusedAssets`는 파일을 검증한 뒤 디코딩 결과를 재사용한 횟수입니다. 확장마다 최대 8개 글꼴과 디코딩한 데이터 16 MiB를 캐시에 보관합니다. 외부 측정기를 명시하면 기존 동작을 유지합니다.

뒤쪽 행의 크기가 미확정이어도 앞쪽 행을 독립적으로 측정할 수 있습니다. 측정 브리지는 가용 너비와 문서 루트까지의 자동 높이 조건을 확인합니다. 줄바꿈 없는 세로 플렉스에서 남는 공간을 나눠 갖지 않는 항목과 열 너비가 독립적으로 결정되는 그리드의 자동 배치 행이 대상입니다. 암시적 단일 열에서는 뒤쪽 항목이 넘침을 잘라내고 내용에 따른 최소 너비가 없어야 합니다. 같은 행을 공유하거나 그리드 선 지정, 여러 행에 걸친 배치, 높이 제약, 불확실한 배치가 있으면 의존 관계를 유지합니다. 이 근거로 뒤쪽 표나 쿼리 컨테이너의 크기를 확정하지 않습니다.

뒤에 오는 표 때문에 조상의 전체 높이를 알 수 없어도 앞쪽 블록의 위치가 증명되면 `offsetLeft`와 `offsetTop`을 반환할 수 있습니다. 문서 루트까지 가로 쓰기 블록의 자체 레이아웃이 확인되어야 합니다. 각 블록은 정적 위치에 있어야 하며 플로트, 스크롤, 중간 컨테이닝 블록이 없어야 하고 `body`의 패딩 경계가 문서 원점과 일치해야 합니다. 이 근거로 표나 조상의 크기를 확정하지 않습니다.

실행 브리지는 `scrollWidth`와 `scrollHeight`를 독립적으로 검증한다. 자동 줄바꿈이 없는 `pre` 한 줄의 높이와 내용의 세로 범위가 확인되면 글자 너비가 근삿값이어도 세로 범위를 확정할 수 있다. 끝 여백이나 패딩의 영향이 불확실하면 해당 축을 미확정으로 유지한다. 재생이 안정되기 전에 요소가 이동해 최종 상자를 확인할 수 없으면 다음 재생에서 기존 레이아웃 계산 한도 안에서 호출 시점의 클라이언트 또는 오프셋 크기를 측정할 수 있다. 이전 경로는 측정 예약에만 쓰며 다른 요소의 크기를 가져오는 근거가 되지 않는다. 같은 업데이트로 관찰 대상이 이동하면 크기 변경 알림을 전달 시점에 측정한다. 측정하지 못한 값은 미확정으로 남긴다.

리터럴 `min-width: fit-content`는 `minWidth`의 `fit` 키워드로 보존하며 웹 뷰어에 그대로 적용합니다. 가로 플렉스 항목에서 일반 텍스트만 있는 줄바꿈 금지 레이블의 넘침이 보이고, 너비가 자동이며, 최대 너비와 종횡비 제약이 없으면 자동 최솟값으로 같은 결과를 측정할 수 있습니다. 이때 최소 콘텐츠 너비와 최대 콘텐츠 너비가 같습니다. 나머지 경우는 근사 레이아웃에서 미확정으로 유지합니다.

줄바꿈이 있는 `fit-content` 텍스트는 자연 너비를 상한으로 가용 너비를 사용합니다. 자동 크기 플렉스 열이 백분율로 최대 너비가 제한된 자식보다 낮으면 확정된 열 너비로 다시 측정할 수 있습니다. 이 근사값으로는 글꼴 로드 시점, `content-visibility: auto`로 건너뛰거나 기억한 높이, 스크롤 복원 가능 여부를 확정할 수 없습니다.

[마스크 레이어](https://www.w3.org/TR/css-masking-1/#the-mask-image-rendering-model)는 화면을 그리는 결과에 영향을 줍니다. 표준 속성과 지원하는 접두사 속성의 마스크 레이어에 대해서는 그리기 진단을 유지하면서 CSS 상자 측정을 허용합니다. 측정 브리지는 원래 선언 목록이 모델과 일치하고, 인라인 단축 선언이나 중복 선언이 없으며, 확인하지 못한 스타일시트나 활성화될 수 있는 중요 규칙이 덮어쓸 가능성이 없을 때 인라인 [`animation-name: none`](https://www.w3.org/TR/css-animations-1/#animation-name)을 측정 방해 요인에서 제외합니다. 이 판단은 위치와 크기 측정에만 적용하며 애니메이션 근거를 보존합니다.

`@keyframes`가 `--gap`을 변경할 수 있어도 이 변수와 무관한 `height: 100%`는 유지합니다. 확장 단계에서는 조상부터 사용자 정의 속성을 해석하면서 애니메이션이 값을 바꿀 가능성을 확인합니다. 바뀔 수 있는 값은 미확정이므로 `width: var(--gap, 42px)`에 대체값을 임의로 적용하지 않습니다. 다른 변수를 거치는 참조에도 같은 규칙을 적용합니다. 자식의 자체 선언은 상속값을 대체할 수 있습니다. 이 검사에서 애니메이션 이름 자체에 변수 치환이 필요하면 재귀 호출을 피하기 위해 의존 관계를 미확정으로 둡니다. 이전 모델의 `propertiesUnknown` 표시는 계속 전체 속성의 확정을 막습니다.

교차 관찰자 콜백이 대기 중이면 전달 직전의 속성으로 레이아웃을 계산합니다. 실제로 일치하는 애니메이션의 영향은 계속 미확정으로 남기며 최종 모델은 실행 종료 시점의 보수적인 판정을 유지합니다. 인라인 크기와 위치에는 증명된 상속 사용자 정의 속성의 길이를 쓸 수 있습니다. [깊이가 0인 이동](https://drafts.csswg.org/css-transforms-2/)도 컨테이닝 블록을 유지합니다. [스크롤 앵커](https://drafts.csswg.org/css-scroll-anchoring-1/)는 상자 크기를 정하지 않습니다. [스크롤 영역](https://drafts.csswg.org/css-overflow-3/#scrollable)에서 잘린 내용과 고정 위치 자손은 영향이 없음을 증명할 때만 제외합니다. 노출된 텍스트나 불확실한 [컨테이닝 블록](https://drafts.csswg.org/css-position-3/#def-cb)이 있으면 값은 미확정일 수 있습니다.

`grid-template-columns`에서 고정 횟수의 `repeat()`를 포함해 명시적 트랙 목록으로 확정된 값은 `gridTemplateColumns`만 제공한다. 대안인 `gridColumnMinimum`은 auto-fit 최솟값을 나타낸다. 컴파일된 규칙과 인라인 CSS, 해석된 스타일 객체에 같은 구분을 적용한다. 명시적 인라인 목록이 우선하면 더 낮은 순위의 auto-fit 최솟값은 적용하지 않는다. 우선하는 중요 규칙에 auto-fit 최솟값이 확정되어 있으면 그 값이 인라인 트랙을 대체한다. 미확정 값은 그대로 유지한다.

**측정이 불확실한 그리드 미리보기.** 실행 중 유한하지 않은 측정값을 받았다면 마지막 레이아웃 계산이 끝난 뒤에만 미확정 `gridTemplateColumns`의 `refinement`에 미리보기를 추가할 수 있습니다. 원문, 사유, 출처와 인라인 속성은 보존합니다. 명시된 열 목록에 변수가 하나 있고 치환된 길이가 유한하지 않으면 작성자가 선언한 단일 열 대체값을 표시합니다. 변수 때문에 계산할 수 없는 `calc()` 열 하나는 미리보기에서 `auto`로 배치합니다. 근사한 항목마다 `unverified-grid-preview` 진단을 남깁니다. 미리보기 값을 앱 측정에 사용하지 않으며 화면은 `layout-read-unknown`으로 유지해 비교에서 제외합니다.

**암시적 그리드 트랙.** `gridAutoFlow`는 항목을 행 또는 열 순서로 배치합니다. `gridAutoColumns`와 `gridAutoRows` 목록은 각 축에서 자동으로 생기는 트랙에 반복 적용됩니다. 명시적 트랙은 위치를 유지합니다. 빈칸을 다시 채우는 밀집 배치와 지원하지 않는 트랙 목록은 미확정으로 남습니다. 가로쓰기 그리드에서 지정 너비, 측정된 테두리 상자 너비, 최소·최대 너비가 모두 같은 양의 픽셀 값이면 인라인 크기 격리만으로는 인라인 크기 기여도가 바뀌지 않습니다. 쿼리 컨테이너는 해당 요소에 의존하는 쿼리가 없다는 근거도 필요합니다.

플렉스 또는 그리드 부모 안에서 자동 너비를 갖는 가로쓰기 그리드는 인라인 크기 기여도와 자식의 최종 배치를 분리해 측정할 수 있습니다. 인라인 축에서 내용을 비워도 패딩과 테두리는 보존합니다. 배정된 너비로 자식을 측정하고 블록 크기를 부모에게 전달합니다. 4회 안에 안정된 크기만 사용합니다. 중첩 격리, 미확정 축, 적용 가능한 쿼리, 지원하지 않는 위치 지정은 미확정으로 둡니다.

컴파일된 색상 선언에서 CSS 색상 이름 148개를 대소문자 구분 없이 절대 sRGB 값으로 처리합니다. 식별자가 색상인지는 사용하는 속성에 따라 결정합니다. 이름이 같아도 글꼴 이름은 유지합니다. 두 캔버스 문서는 명시된 `boxSizing`을 적용하며 값이 없으면 지정하지 않습니다.

## 1. 원칙

1. **관찰이 아니라 선언.** 모델은 코드가 말하는 것을 담는다. 핸들러를 실행하지 않고, API를 부르지 않고, 브라우저를 띄우지 않는다. 캡처 결과는 [캡처 컨텍스트](domain-model.md#2-엔티티-값-객체와-식별자)에 남는다.
2. **지어내지 않는다.** 런타임에만 알 수 있는 값은 `opaque` 표현식이다. 어댑터가 읽지 못한 타입은 `unknown`이다. 매핑하지 못한 문법은 `placeholder` 노드다. 해석하지 못한 스타일은 `unresolved` 값이나 `unresolvedStyle` 항목이다. 각각 소스 텍스트나 이유를 남긴다.
3. **모든 사실에는 위치가 있다.** 화면, 컴포넌트, 슬롯, 노드, 스타일, 토큰, 아이템 스키마, 엣지는 소스 위치를 가진다. 출처가 여러 가지일 수 있는 사실에는 `origin`이 붙는다: `syntax`, `compiler`, `inferred`. `inferred`는 AI나 휴리스틱이 채운 빈칸을 뜻한다.
4. **결정적이다.** 같은 소스는 같은 바이트를 낸다. 모델에는 타임스탬프도 절대 경로도 없다. 최상위 목록은 식별자 순으로 정렬한다. 자식은 소스 순서를 지킨다. 쓰는 쪽은 없는 선택 필드, `false` 플래그, 빈 목록과 맵을 생략한다.
5. **언어 중립.** 레이아웃, 상태, 이동, 스타일은 중립 용어를 쓴다. 각 어댑터가 자기 문법을 여기에 매핑한다.

## 2. 문서

```mermaid
flowchart LR
  F[files] -.-> L((locations))
  S[screens] --> C[components]
  C --> SL[slots]
  C --> N[node tree]
  N -->|instance| C
  N --> ST[style declarations]
  ST --> T[tokens]
  SL --> IS[itemSchemas]
  N -->|list itemType| IS
  E[edges] -->|from| N
  E -->|to| S
```

| 필드 | 내용 |
| --- | --- |
| `schemaVersion` | `1` |
| `extractor` | 모델을 쓴 어댑터의 `name`과 `version` |
| `files` | 프로젝트 기준 `path`(`/` 구분자), `language`(`typescript`, `vue`, `swift`, `kotlin`, `dart`, `css`), 읽은 바이트의 `sha256`, 이 파일이 `imports`하는 프로젝트 파일. 핫 리로드가 다이제스트와 import 그래프를 쓴다 |
| `screens` | `id`, `name`, 라우터가 선언하면 `route`, 루트 `component`, `origin`, `location` |
| `components` | `id`, `name`, `location`, `slots`, 루트 노드 하나 `root` |
| `itemSchemas` | 컬렉션 아이템의 모양: `id`, `name`, `fields`(`name`, `type`, `optional`), `origin`, `location` |
| `tokens` | 디자인 토큰: `id`, 쓰인 그대로의 `name`, `group`, `value`, 선택 `modes`, `syntax`, 그리고 `location` 또는 `package` |
| `motion` | 선택 모션 항목 목록. 각 항목은 `id`, 대상 노드 `target`, 스타일 `property` 하나, `trigger`, 끝값 `from`과 `to`, `durationMs`, `easing`, 선택 `delayMs`·`iterations`·`reducedMotion`, `location`을 가진다 |
| `edges` | 이동: `id`, 트리거 노드 `from`, `kind`, `to`, `origin`, `location` |
| `diagnostics` | 어댑터가 보고할 그 밖의 내용: `code`, `message`, 선택 `location` |

**위치**는 `file`, 1부터 세는 `line`과 `column`(column은 유니코드 스칼라 값 단위), 0부터 세는 UTF-8 바이트 오프셋 `start`와 `end`(`end`는 포함하지 않음)다.

## 3. 식별자

식별자는 불투명한 문자열이다. 어댑터만 식별자를 만들고, 선언의 파일·이름·트리 속 위치가 그대로면 식별자도 그대로여야 한다. 그래야 핫 리로드가 바뀐 것만 고칠 수 있다. 참조 예제는 아래 패턴을 쓴다. 다른 어댑터도 따른다.

| 엔티티 | 패턴 | 예 |
| --- | --- | --- |
| Component | `<file>#<name>` | `src/Orders.tsx#Orders` |
| Slot | `<component>.<name>` | `src/Orders.tsx#Orders.filter` |
| Node | `<component>@<path>`: 루트부터의 자식 인덱스, 분기 arm은 한 단계로 센다 | `src/Orders.tsx#Orders@0.2.1.0` |
| Screen | `route:<path>`, 루트 뷰는 컴포넌트 ID | `route:/settings` |
| Item schema, token | `<file>#<name>`, 프레임워크 기본값은 `<package>#<name>` | `tailwindcss#--text-2xl` |
| Edge | `<trigger node>:<kind>` | `src/Orders.tsx#Orders@0.3:link` |

`route`가 있는 화면은 경로를 통해 캡처 컨텍스트의 `ScreenId`와 연결된다. 그래서 선택적 캡처 근거를 모델 옆에 보여 줄 수 있다.

## 4. 슬롯과 표현식

**슬롯**은 컴포넌트가 읽고 리뷰어가 값을 정할 수 있는 값이다: `prop`, 선언된 `local` 상태, 또는 `store`, `context`, `route`, `query`, 기타 `external` 호출에서 오는 데이터. 용어집의 [상태 슬롯](../i18n.md#glossary)이다. 슬롯은 `type`, 선택 `initial` 값(local 상태의 초깃값이나 prop의 기본값), prop의 `optional`, local이 아닌 데이터의 읽기 `source` 텍스트를 가진다.

`{ title: heading = "Untitled" }`처럼 구조 분해한 매개변수에서 공개 prop 슬롯의 이름은 `title`이다. 뒤에 오는 매개변수의 기본값을 포함해 지역 변수 `heading`을 읽는 표현식은 같은 슬롯을 참조한다.

TypeScript 어댑터는 쿼리 슬롯을 결정적인 데이터 샘플로 초기화할 수 있다. 리터럴 쿼리 픽스처와 리터럴 리소스 키에 연결된 로컬 컬렉션 팩터리를 값 문법에서 읽는다. 레코드를 배열에 추가하는 생성기는 레코드 식에서 최대 세 개의 샘플을 만든다. 근거가 부족한 동적 필드는 생략한다. 슬롯은 `origin: inferred`를 가지며 `static-query-sample` 진단에 리소스, 픽스처 위치, 생략한 필드를 기록한다. 미리보기 값을 만들 때 생성기 실행, 네트워크 요청, 타입 오라클 호출은 없다. 명시한 소스 입력을 우선한다.

| 타입 `kind` | 뜻 |
| --- | --- |
| `boolean`, `string`, `number` | 원시 값 |
| `enum` | 리터럴 `values`의 닫힌 집합 |
| `array` | `item`의 목록 |
| `object` | 아이템 스키마 `schema`가 설명하는 객체 |
| `node` | 전달된 UI 내용(children, `ReactNode`, `@ViewBuilder`) |
| `function` | 콜백 |
| `unknown` | 읽을 수 없음. 선택 소스 `text` |

**표현식**은 값이 어디서 오는지 말한다.

| 표현식 `kind` | 뜻 |
| --- | --- |
| `array` | 모델 값의 순서 있는 배열. |
| `template` | 선언 위치의 슬롯·목록 항목·매개변수를 캡처하는 렌더 함수 노드. `invoke`를 통해서만 그린다. |
| `nodeValue` | 식을 읽는 위치에서 그리는 UI 노드. 렌더 함수는 노드 값이 아니다. |
| `project` | 하나의 지역 매개변수로 유한 배열의 각 항목을 변환한다. |
| `entries` | 키·값 쌍의 배열로 만든 문자열 키 조회표. |
| `literal` | 소스에 쓰인 JSON `value` |
| `undefined` | 소스 키워드 `undefined`. 알려진 undefined 값이다. opaque 식은 이 값이 아니다. |
| `slot` | 같은 컴포넌트의 슬롯 읽기, `["length"]` 같은 선택 필드 `path` |
| `item` | 둘러싼 `list` 노드의 현재 아이템 읽기와 필드 `path`. 이것이 필드-UI 바인딩이다 |
| `object` | 정적으로 보이는 키를 가진 제한된 객체 리터럴 |
| `index` | 제한된 키 조회. 키가 없거나 입력을 알 수 없으면 다른 항목으로 되돌아가지 않고 미해석 상태로 남는다 |
| `optionalIndex` | 수신 값이 null 또는 undefined이면 undefined로 평가한다. 수신 값이 미확정이면 미해석 상태를 유지한다. |
| `conditional` | 조건값이 확인되면 조건식에서 선택된 값만 해석한다. |
| `unary` | 하나의 표현식에 대한 결정적 `!` 연산 |
| `binary` | 두 표현식에 대한 결정적 `&&`, `||`, `??`, `in`, 동등성 또는 숫자 비교 연산. `in`은 알려진 객체의 자체 키에 대해 참이다. 객체가 프로토타입 없는 소스 증명 닫힌 레코드이고 키가 없을 때만 거짓이다. 상속된 이름, 부분 레코드, null, 객체가 아닌 값은 미해석으로 남는다 |
| `opaque` | 모델이 평가하지 않는 코드: 그 `text`와 안에 있는 슬롯·아이템 `reads` |

호출이 순수한 카탈로그 조회이고, 로케일, 네임스페이스, 키, 그리고 그 인덱스가 고르는 프로젝트 안의 JSON 모듈이 모두 소스의 닫힌 상수일 때 그 호출은 리터럴이 된다. 로케일과 네임스페이스는 그 모듈의 정적 속성 이름 또는 정적 인덱스다. 없는 키, 동적 import, 매개변수, 세션이나 요청의 로케일, 보간 인자는 `opaque` 표현식으로 남는다. 어댑터는 대체 문구를 만들지 않는다.

**읽기 전용 메시지 미리보기([#1048](https://github.com/de-novo/dui/issues/1048), 2026-12-12 결정).** 저장한 TSX 소스 모델과 텍스트 노드 ID로 `dui message-source PROJECT MODEL NODE --locale LOCALE [--preview TEXT]`를 실행한다. `labels["shelf.closed"]()` 같은 직접 JSX 호출만 지원한다. 선언된 네임스페이스, 리터럴 키, 명시한 로케일, 하나로 확정된 일반 JSON 문자열이 매핑된 표현식 및 파일 해시와 일치해야 한다. 호출에 로케일을 지정했다면 요청과 같아야 한다. 키 누락이나 중복, 문자열 보간, 가려졌거나 증명할 수 없는 바인딩, 오래된 근거, 추론한 로케일은 사유와 함께 `unresolved`로 표시한다. 이때 미리보기와 영향 범위를 표시하지 않으며 다른 로케일로 대체하지 않는다. 이름을 지정한 가져오기는 상대 경로나 같은 워크스페이스의 자체 패키지를 통해 네임스페이스를 한 번 다시 내보낸 경우까지 추적한다. 현재 대상은 저장된 모델에서 해당 호출 파일이 가져온 파일과 일치해야 한다. 패키지를 가져올 때는 일치하는 경로 별칭이 없고 워크스페이스 안에서 대상이 하나로 확정되어야 한다.

증명이 끝나면 `call`과 `catalog`에 각각 경로, SHA-256 해시, 시작을 포함하고 끝을 제외하는 UTF-8 바이트 범위를 표시한다. 카탈로그 범위에는 JSON 따옴표가 포함된다. `--preview`는 디코딩한 값과 제안한 일반 텍스트를 나란히 보여 준다. `impact.knownUseSites`는 선택한 호출을 포함해 매핑된 TypeScript 파일에서 증명된 호출을 나열한다. 한 호출이 여러 화면에 나타날 수 있다. 한 곳에서만 관찰됐다고 해서 전체 작업 공간에서 유일한 사용처임을 증명할 수는 없다. 여러 화면이 공유하거나 사용처가 불확실하면 적용을 차단한다. 여기서는 조사 범위가 항상 `incomplete`이므로 `application`은 항상 `blocked`이며, 호출이 여러 곳이면 사유에 `known-reuse`를 추가한다. 이 명령은 적용 토큰을 발급하지 않으며 카탈로그, JSX, 소스 모델, 라이브 저장 기능을 변경하지 않는다.

### 상태 후보와 구체적인 경로

지도를 만들 때 `screenDiscovery.compilerStateDomains`에 프로젝트의 공식 TypeScript 컴파일러가 확인한 TSX 슬롯의 유한한 선택지를 기록한다. 각 행에는 슬롯 ID, 소스 범위, 컴파일러, 타입과 값이 담긴다. 불리언, 스칼라 리터럴, 리터럴로만 닫힌 유니온에서 후보를 얻는다. 열린 유니온, 모호한 응답, 소스 범위가 일치하지 않는 응답은 제외한다. 타입이 허용하는 값만으로는 실제로 도달 가능한 상태인지 알 수 없다.

빌드 결과로 경로 전체를 별도로 확인할 수 있다. `screenDiscovery.routeStates.rows`의 각 행은 템플릿, 구체적인 경로와 매개변수를 함께 보존한다. 예를 들어 `/en/products/tea`와 `/ko/products/rice`만으로 `/ko/products/tea`가 존재한다고 볼 수 없다. 탐색 메타데이터는 지도 보고서와 그래프에 저장한다. 모델은 구체적인 화면에 `route`를 쓰고, 확인되지 않은 동적 선언은 `routeTemplate`으로 유지한다. [경로 계획](web-viewer.md)을 참고한다.

### 명시적 런타임 입력 상태

경로가 빌드된 서버 핸들러를 사용하면 서버와 클라이언트 워커가 진입 모듈을 불러오기 전에 같은 고정 `Date`를 설정합니다. 기본 시각은 `2025-01-01T00:00:00Z`입니다. 날짜 인수를 명시하면 원래 의미를 유지합니다. CPU 사용량 측정과 가상 작업 예약에는 각각 별도의 시계를 사용합니다.

화면이 안정된 뒤 10000 ms를 넘어서도 콜백이 계속 작업을 예약할 수 있습니다. 이 범위를 벗어난 콜백이 10000 ms보다 긴 지연을 추가할 때마다 해당 호출 경로의 깊이가 늘어납니다. 메시지와 마이크로태스크는 깊이를 이어받습니다. 깊이가 512에 도달하면 워커는 다음 처리 단계에서도 해당 작업을 대기 상태로 유지하고 `beyondHorizon`을 기록합니다. 이후 작업은 앞선 작업을 추월할 수 없습니다. 독립적인 일회성 작업은 깊이를 따로 계산합니다.

소스 모델은 계속 소스 코드 사실만 기록합니다. 런타임 픽스처 값은 신뢰하는 로컬 프로젝트 설정에서 별도로 제공합니다. `dui.json`의 `sourceInputs`를 이 객체로 설정하거나, 이 객체를 담은 프로젝트 상대 JSON 파일 경로로 설정합니다.

```json
{
  "defaultState": "populated",
  "states": {
    "populated": {
      "slots": {
        "src/Orders.tsx#Orders.orders": [
          { "id": "o1", "title": "Fixture order", "status": "open" }
        ]
      },
      "expressions": {
        "formatCurrency(order.total)": "$42.00"
      }
    },
    "empty": {
      "slots": {
        "src/Orders.tsx#Orders.orders": []
      }
    }
  }
}
```

슬롯 키는 추출된 모델의 정확하고 안정적인 슬롯 id이고, 표현식 키는 불투명 표현식의 정확한 `text`입니다. `dui map PROJECT --entry ENTRY.tsx`는 제공된 모든 키를 추출 결과와 대조해 검증하며, 알 수 없는 키를 추측하거나 무시하지 않고 실패합니다. 유효한 값은 불변 실행 아카이브의 `source-inputs.json`에 그대로 복사되고, 뷰어 그래프는 이를 `sourceInputs`로 참조합니다. 아카이브 값은 명시적 검토 증거이며 비밀 값을 넣어서는 안 됩니다.

뷰어에서 명시적 `state` URL 매개변수는 그 상태를 정확히 선택합니다. 상태를 선택하지 않으면 `defaultState`가 적용됩니다. 알 수 없는 명시 상태는 아무 값도 선택하지 않습니다. 렌더러는 선택된 상태의 슬롯 및 표현식 맵만 받고, 제공되지 않은 슬롯은 소스 모델의 초기값 또는 플레이스홀더를 유지합니다. 핫 리로드는 소스 사실만 패치하고 모든 패치 후 같은 불변 입력 상태를 다시 적용합니다. 이 경로에는 애플리케이션 코드 실행, 브라우저 경로 가로채기, 네트워크 페이로드 주입이 없습니다.

프래그먼트의 `provides`는 하위 트리에 값을 제공한다. `context` 표현식은 전달된 자식에서도 가장 가까운 선언의 값을 읽는다. `record`는 초기 스토어에서 확인 가능한 필드를 보존한다. 초기 상태에서는 지연 초기화 함수, 수화가 연기된 스토어, 로컬 래퍼를 거친 필드 선택자를 추적할 수 있다. 저장된 상태나 목 상태는 소스 입력으로 제공할 수 있다. 확인할 수 없는 필드, 선택자, 효과는 미확정으로 남는다.

## 5. 노드

| 노드 `kind` | 필드 | 뜻 |
| --- | --- | --- |
| `element` | `tag`, `module`, 선택 `role`, 선택 `roleProvenance`, `props`, `style`, `unresolvedStyle`, `children` | 플랫폼 요소, 또는 모델이 설명하지 않는 패키지(`module`)의 컴포넌트. 스타일이 된 속성은 `props`에 다시 쓰지 않는다 |
| `layer` | `style`, `from`, `children` | 자식 하나를 감싸는 상자. 바깥 layer가 안쪽 layer보다 먼저 적용되어 padding 다음 background와 background 다음 padding 같은 modifier 순서를 보존한다 |
| `instance` | `component`, `props`, `children` | 모델 컴포넌트의 사용. prop 이름은 대상의 `prop` 슬롯과 같다 |
| `text` | `parts` | 리터럴과 바인딩 조각으로 된 텍스트 |
| `branch` | `on`, `arms` | 값에 따라 달라지는 UI: `if`, `&&`, 삼항, `switch`. 각 arm에는 `when`과 `children`이 있다 |
| `list` | `source`, `item`, `itemType`, `key`, `children` | 아이템마다 반복되는 UI. `children`은 아이템별 템플릿이다 |
| `outlet` | `slot` | `node` 슬롯이 담은 UI 내용을 그린다 |
| `placeholder` | `reason` | 어댑터가 매핑하지 못한 소스 |

요소 `role`은 `tag`의 소스 철자와 무관한 플랫폼 중립 종류다: `container`, `text`, `image`, `button`, `textField`, `list`, `listItem`, `scroll`, `link`, `routeOutlet`. 선택 필드이며 없으면 role이 선언되지 않았다는 뜻이다. 선택 `roleProvenance`는 어댑터가 해당 role을 어떻게 증명했는지(`origin`과 선택적 `rule`, `module`, `symbol` 식별자)를 기록하며 `role`이 있을 때만 유효하다. `routeOutlet` 요소는 확장 엔진을 특정 라우터 패키지나 컴포넌트 이름에 결합하지 않고 `layoutChain` 조합에서 하위 라우트가 삽입될 위치를 표시한다.

모든 노드에는 `id`와 `location`이 있다. 분기 arm의 `when`은 `{"equals": <value>}`, `{"truthy": true|false}`, `"otherwise"` 중 하나다. `otherwise`는 마지막에 온다. 리뷰어가 `on`의 값이나 arm을 직접 고를 수 있으므로, `isOpen`이나 목록 개수를 바꾸면 코드를 실행하지 않고도 그림이 바뀐다.

## 6. 스타일

확장 단계에서 컴파일된 `text-wrap`과 `text-wrap-mode`의 줄바꿈 모드를 `white-space`와 함께 결정한 뒤 자식에게 상속한다. 기존 `whiteSpace` 값에 두 효과를 담는다. 예를 들어 `nowrap`은 공백 처리 방식을 유지하면서 `normal`을 `nowrap`으로, `pre-wrap`을 `pre`로 바꾼다. `text-wrap: balance`와 `text-wrap: pretty` 단축 선언이 이기면 모드가 `wrap`으로 재설정된다. 텍스트만 있는 말단 요소에서 줄바꿈이 금지된 경우를 제외하고 줄 나누기 방식은 미모델링 근거로 남긴다. 이 단축 선언이 이긴 일반 가로 블록에서 리터럴 텍스트 전체가 넘치지 않고 한 줄에 놓이면 DOM 측정 시 줄을 나눌 위치를 선택할 필요가 없다. 이 판정에는 레이아웃 엔진이 근사한 글자 폭을 사용한다. 여러 줄이거나 중첩된 콘텐츠는 미확정으로 유지한다. `white-space-collapse`가 경합하거나 `pre-line`과 `nowrap`처럼 하나의 키워드로 표현할 수 없는 조합이면 미모델링 근거를 남긴다.

공유 레이아웃은 줄바꿈이 가능한 인라인 텍스트의 인접한 ASCII 영문자와 숫자 사이에서 `word-break: break-all`(CSS Text 3 §5.1)을 적용한다. 현재 줄의 남은 공간을 채울 수 있고 최소 콘텐츠 너비가 줄어들 수 있다. 자식의 `normal`은 기본 동작을 복원한다. `white-space: pre`와 `nowrap`에서는 이 규칙으로 줄을 나누지 않는다. 문장부호는 기존 규칙을 따른다. 비ASCII 문자의 `break-all` 줄바꿈과 나머지 `word-break` 값은 미확정으로 남긴다. 글자별 측정은 커닝과 합자에 영향을 줄 수 있다. 웹 렌더러와 캔버스는 모델의 키워드를 CSS로 전달해 렌더링 엔진이 글꼴을 측정하고 줄을 나누게 한다. 이 결과는 공유 레이아웃의 추정과 구분한다.

모델의 `gap`은 한 값이다. CSS와 인라인 TSX에서 `1.5rem 1.5rem`은 같은 간격으로 기록한다. 두 값이 다르거나 `row-gap` 또는 `column-gap`만 선언하면 원문을 미해결로 보존한다.

요소의 `style`은 선언 목록이다. 각 선언은 `property`, `value`, 선택 `when` 조건, 그리고 선언의 출처 `from`을 가진다. `from`은 `syntax`(`class`, `inline`, `modifier`, `stylesheet`, `theme`), 그 `text`(클래스 하나, 인라인 항목 하나, modifier 하나), `location`이다. 선언은 순서대로 적용된다. 조건을 만족하는 선언 중 뒤의 것이 이긴다.

| 그룹 | 속성 | 값 |
| --- | --- | --- |
| Layout | `direction` | `row`, `column`, `row-reverse`, `column-reverse`, `overlay` |
| | `alignItems` | `start`, `center`, `end`, `stretch`, `baseline` |
| | `justifyContent` | `start`, `center`, `end`, `spaceBetween`, `spaceAround`, `spaceEvenly` |
| | `wrap` | `wrap`, `nowrap` |
| | `grow` | number |
| Spacing | `gap`, `paddingTop`, `paddingBottom`, `paddingStart`, `paddingEnd` | length |
| | `marginTop`, `marginBottom`, `marginStart`, `marginEnd` | length, `auto` |
| Size | `width`, `height`, `minWidth`, `maxWidth`, `minHeight`, `maxHeight` | length, `auto`, `fill`, `fit`; `none`은 `maxWidth`와 `maxHeight`에만 |
| Color | `color`, `background`, `borderColor` | color |
| | `opacity` | number |
| Typography | `fontFamily` | 아무 keyword |
| | `fontSize`, `letterSpacing` | length |
| | `fontWeight` | number |
| | `fontStyle` | `normal`, `italic` |
| | `lineHeight` | length 또는 number |
| | `textAlign` | `start`, `center`, `end`, `justify` |
| Radius and border | `borderRadius`, `borderWidth` | length |

추가 v1 스타일 어휘는 다음 속성을 더한다. 기존 어휘와 같이 모든 속성이 `unresolved`를 받고 `inherit`은 공통 keyword다. 속성이 없으면 "명시 없음"이며 새 기본값은 없다.

| 속성 | 허용 값 | 뜻 |
| --- | --- | --- |
| `overflowY` | keyword: `auto`, `scroll`, `hidden`, `clip`, `visible` | 세로로 넘친 내용을 보이거나 자르거나 스크롤하는 방법 |
| `writingDirection` | keyword: `ltr`, `rtl` | 이 요소와 자손이 시작·끝을 왼쪽에서 오른쪽 또는 오른쪽에서 왼쪽 글쓰기로 볼 방향. 없으면 부모를 따르고 루트에도 없으면 명시 없음 |
| `boxSizing` | keyword: `content-box`, `border-box` | 너비·높이와 크기 한계를 내용 상자 또는 테두리 상자 기준으로 재는 방법 |
| `aspectRatio` | 양수 또는 키워드 `auto` | 한 축이 자동 크기일 때 사용하는 기본 가로-세로 비율. `auto`는 대체 요소의 고유 비율을 따른다 |
| `gridTemplateColumns`, `gridTemplateRows` | `tracks` | 열 또는 행 트랙의 순서 있는 목록 |
| `gridAutoFlow` | `keyword` | `row` 또는 `column` 순서의 희소 배치 |
| `gridAutoColumns`, `gridAutoRows` | `tracks` | 자동 생성된 열 또는 행에 반복 적용할 크기 |
| `gridColumnStart`, `gridRowStart` | 1 이상의 정수 number 또는 keyword `auto` 또는 양의 정수 `N`을 쓴 `span N` | 자식이 놓이는 첫 그리드 줄 또는 그 가장자리가 제공하는 span 증거 |
| `gridColumnEnd`, `gridRowEnd` | 0이 아닌 정수 number 또는 keyword `auto` 또는 양의 정수 `N`을 쓴 `span N` | 자식이 끝나는 그리드 줄. 음수는 명시적 그리드 끝 가장자리에서 거꾸로 센다. `span N`은 그 가장자리가 제공하는 span 증거다 |
| `gridColumnSpan`, `gridRowSpan` | 1 이상의 정수 number | 자식이 차지하는 그리드 트랙 수 |
| `transform` | `transforms` | 순서 있는 페인트 시점 이동·크기·회전 연산. 레이아웃 상자는 움직이지 않는다 |
| `transformOriginX`, `transformOriginY` | length 또는 clamp | transform의 기준점. 없으면 요소 가운데 |
| `isolation` | keyword: `auto`, `isolate` | `isolate`이면 이 요소가 새 쌓임 그룹을 시작해 자손 `zIndex`가 그룹 밖과 섞이지 않는다 |
| `fontOpticalSize` | length 또는 clamp, 또는 keyword `auto` | 글꼴 광학 크기 축. `auto`는 글자 크기를 따른다 |
| `lineSpacing` | length 또는 clamp | `lineHeight`의 줄 상자 높이와 분리해 줄 사이에 더하는 추가 간격 |

`direction`은 레이아웃 축(`row`, `column`, `row-reverse`, `column-reverse`, `overlay`)으로 남고 쓰기 방향을 담지 않는다. `fontFamily`는 소스의 대체 목록 텍스트를 유지한다. 앞의 글꼴부터 시도하고 일반 이름은 플랫폼 기본 글꼴을 쓰며 없는 글꼴은 스키마 타입 변경이 아니라 진단 증거다. `order`는 보이는 배치 순서만 바꾸고 읽기 순서는 바꾸지 않는다. `boxShadow`가 있으면 그것이 이기고, 다섯 개의 `shadow*` 속성은 `boxShadow`가 없을 때 한 겹의 그림자를 뜻한다.

`row-reverse`와 `column-reverse`는 `row`, `column`의 주축을 유지하면서 주축 시작과 끝을 바꾼다. 플랫폼 매핑은 다음과 같다. Web/CSS는 `flex-direction: row-reverse` 또는 `column-reverse`를 쓰고, GPUI/Taffy와 공유 dui-layout은 해당 reverse flex-direction을 쓴다. SwiftUI/AppKit, Compose, GTK, WinUI는 레이아웃 경로가 표현할 수 있으면 뒤집힌 자식 순서와 뒤집힌 start/end 배치를 조합하고, 그렇지 않으면 플랫폼 unrenderable 표시로 `direction`을 보고한다. 렌더러는 반대 방향을 조용히 `row`나 `column`으로 취급해서는 안 된다.

`Start`와 `end`는 글 쓰는 방향의 앞쪽과 뒤쪽이다.

| 값 `kind` | 필드 |
| --- | --- |
| `length` | `value`와 `unit`: `px`, `rem`, `em`, `percent`, `pt`, `dp`, `sp`, `vw`, `vh`, `svw`, `svh`, `lvw`, `lvh`, `dvw`, `dvh`, `vmin`, `vmax` |
| `clamp` | 리터럴 길이 피연산자 `min`, `preferred`, `max` |
| `color` | `value`: 소문자 sRGB `#rrggbb` 또는 `#rrggbbaa` |
| `number` | `value` |
| `keyword` | 속성 목록에 있는 `value` |
| `tracks` | 비어 있지 않은 순서 있는 `tracks`. 각 트랙은 length, `{fr: number}`, keyword `auto`·`min-content`·`max-content`, 또는 트랙 두 개의 `{min, max}` 쌍이다 |
| `transforms` | 비어 있지 않은 순서 있는 `operations`: `{translate: {x, y: length}}`, `{scale: {x, y: number}}`, `{rotate: {degrees: number}}` |
| `token` | `token` ID, 해석했다면 최종 값 `resolved` |
| `unresolved` | 소스 `text`와 `reason`, 그리고 선택적 타입화된 `refinement`. 모든 속성에 허용된다 |

`sp`는 논리 픽셀 길이에 렌더 환경의 글자 배율을 곱한 길이다. 글자 배율은 fixture나 리뷰 환경이 주는 런타임 입력이며 없으면 1이다. 3차원 transform, 행렬, 더 풍부한 transform 문법은 `unresolved`로 남는다.

뷰포트 길이와 경계가 있는 리터럴 `clamp()` 표현은 기존 `unresolved` 봉투 안에 타입화된 숫자 `refinement`와 함께 출력되므로, refinement를 모르는 v1 소비자도 기존 fallback을 유지한다. 임의 calc 표현, 경계가 없거나 리터럴이 아닌 clamp, 지원하지 않는 단위는 refinement 없이 미해결로 남는다.

조건은 모든 필드가 성립할 때 성립한다: `minWidth`와 `maxWidth`(length), `interaction`(`hover`, `focus`, `pressed`, `disabled`), `colorScheme`(`light`, `dark`), 그리고 참이어야 하는 표현식 `expr`. 어댑터가 봤지만 속성에 매핑하지 못한 스타일(예: CSS Module 클래스)은 `syntax`, `text`, `reason`, `location`과 함께 `unresolvedStyle`에 들어간다. 브라우저가 이를 채우는 일은 없다.

참조 예제는 class 증거, 인라인 스타일, 증명된 CSS declaration을 기록한다. 웹에서 spacing과 다른 값은 compiled stylesheet가 증명할 때만 해석되며 class token 자체에는 의미가 없다. 다른 문법([스타일과 디자인 토큰](roadmap.md#default-pipeline))도 어댑터가 생기면 같은 선언을 쓴다.

`.module.css`의 기본 가져오기에서 `className={styles.card}`는 일치하는 `.card` 및 `tag.card` 규칙을 읽는다. 선택자 명시도와 소스 순서에 따라 선언을 정렬하고 인라인 스타일을 마지막에 적용하며 단순한 `min-width` 또는 `max-width` 미디어 조건을 기록한다. 각 선언은 CSS 원본 위치를 가리킨다. 지원하지 않는 값과 속성은 원문을 보존한다. 지원 범위 밖의 선택자나 at-rule, 클래스 합성 또는 `!important`가 있는 모듈은 클래스 참조를 미해결 상태로 남긴다.

스타일시트의 `padding-inline-start: 12px`와 인라인의 `paddingInlineStart: 12`는 모두 `paddingStart`에 길이 `12px`를 기록한다. 쓰기 방향에 관계없이 논리적 시작과 끝을 보존한다. 마진에는 음수 길이와 `auto`도 사용할 수 있다.

예를 들어 `padding-inline: 2px 5%`와 `paddingInline: "2px 5%"`는 `paddingStart`에 `2px`, `paddingEnd`에 `5%`를 기록한다.

## 7. 토큰

토큰은 소스가 쓰는 이름(`--color-brand`, `--text-2xl`)을 그대로 남겨 나중에 디자인 변수가 될 수 있게 한다. `group`은 `color`, `spacing`, `typography`, `radius`, `size`, `other` 중 하나다. `value`는 최종 값이거나, 다른 토큰을 가리키는 `token` 값(별칭)이다. 별칭은 순환하면 안 된다. `modes`는 `dark` 같은 모드별 값을 담는다. 프로젝트 토큰은 `location`을 가진다. 프레임워크 기본값은 `package`(`tailwindcss`)를 가지고 위치는 없다.

가져온 테마 스타일시트 안에서 색상·반경 토큰은 `var(--name)`으로 같은 그룹의 다른 토큰을 참조할 수 있다. 모델은 직접 참조한 토큰과 최종 값을 보존한다. 순환 참조, 누락된 정의, 대체값이 있는 표현식은 미해결 값으로 원문을 보존한다.

## 8. 엣지

`kind`는 `link`(`<Link>`, `NavigationLink` 같은 선언적 링크), `navigate`(명령형 호출), `present`(현재 화면 위의 시트나 대화상자) 중 하나다. `to`는 `screen`, 모델의 어떤 화면에도 맞지 않는 `route` 경로, 또는 `opaque` 표현식이다. 엣지는 자신을 트리거하는 노드에서 시작한다. 엣지의 화면은 그 노드를 그리는 화면에서 정해지며, 컴포넌트 인스턴스를 거친 경우도 포함한다(`SourceModel::screen_edges`).

## 9. 모션

`motion`은 선택 최상위 목록이며 다른 목록처럼 `id`로 정렬한다. 한 항목은 기존 대상 노드 하나의 스타일 속성 하나를 설명한다. `from`, `to`, 대체 `reducedMotion.value`는 그 속성이 받는 값이어야 한다. `durationMs`는 유한하고 음수가 아니며, `delayMs`는 유한하고, `iterations`이 있으면 유한한 양수다.

| 필드 | 모양 |
| --- | --- |
| `trigger` | `{"kind":"state","condition":<condition>}`, `{"kind":"presence","phase":"enter"|"exit"}`, `{"kind":"gesture"}`, `{"kind":"scroll"}` |
| `easing` | `{"kind":"linear"}`, `{"kind":"ease"}`, `{"kind":"ease-in"}`, `{"kind":"ease-out"}`, `{"kind":"ease-in-out"}`, `{"kind":"cubicBezier","points":[number,number,number,number]}` |
| `reducedMotion` | `{"kind":"none"}` 또는 `{"kind":"replacement","value":<style value>}` |

state 트리거는 스타일 선언과 같은 condition 모양을 쓴다. 제스처 속도, 스크롤 진행도, 애니메이션 시계는 소스 사실이 아니라 재생 입력이다. reduced-motion 대체는 선언 데이터이며 적용 여부는 런타임이 정한다.

## 10. 검증과 버전

JSON Schema는 모양, enum, 패턴, 필수 필드를 검사한다. Rust 리더(`SourceModel::from_json`)는 스키마로 표현할 수 없는 규칙도 검사한다:

- 정렬되고 중복 없는 식별자, 컴포넌트 안에서 중복 없는 슬롯 이름;
- 모든 위치와 import가 목록에 있는 파일을 가리킨다;
- 모든 참조가 풀린다: 화면과 인스턴스의 컴포넌트, 인스턴스 prop, 같은 컴포넌트 안의 슬롯 읽기, 목록 안의 아이템 읽기, 아이템 스키마, 토큰, 엣지의 노드와 화면, 모션 대상;
- `layer`는 자식 하나만 감싸고, 그리드 시작과 span은 1 이상의 정수이며, 모션 시간 값은 유한하고 범위 안에 있다;
- 스타일 값이 속성에 맞고, 토큰 별칭이 순환하지 않고, `otherwise` arm이 마지막에 온다.

`npm run check:source-model`은 참조 예제를 스키마로 검증하고, 잘못된 모양이 거부되는지 확인하고, 리더 테스트를 실행한다. 이 테스트는 참조 예제의 모든 위치가 fixture 소스를 가리키는지와 파일 다이제스트가 맞는지도 확인한다.

리더 기능 협상은 `dui-core`에 명시되어 있다. `SourceModel::from_json`은 `ReaderCapabilities::current()`를 쓰는 `from_json_with_capabilities`와 같다. 리더는 `ReaderCapabilities`에 추가 기능을 선언한다. `ReaderCapabilities::base()`는 아무 추가 기능도 선언하지 않으며, 검증은 필드를 조용히 무시하지 않고 `unsupported additive feature` 오류를 보고한다. `SourceModel::required_features()`는 문서가 쓰는 추가 기능을 보고한다. 이것은 리더 협상일 뿐이다. 플랫폼 능력과 손실 데이터는 스키마 밖에 있고, v1 필드 경로를 가리키는 공유 rule-pack JSON 레코드에 둔다.

버전 1은 추가로만 바뀐다. 이전 리더가 무시할 수 있는 새 선택 필드, 새 스타일 속성, 새 enum 값, 새 노드 종류는 버전 1에 남는다. 필드·enum 값·종류를 지우거나 이름을 바꾸거나, 선택 필드를 필수로 바꾸거나, 기존 값의 의미를 바꾸면 새 스키마 파일과 함께 `schemaVersion` 2가 되고, 그때부터 버전 1 파일과 리더는 바뀌지 않는다. `npm run check:source-model-additive`가 버전 1 스키마를 PR의 기준 브랜치와 비교해 삭제나 이름 변경이 있으면 실패한다. 리더는 모르는 버전을 거부한다.

## 11. 모델 그리기

렌더러는 `dui-core`의 `SourceModel`을 읽는다. `dui-core`는 I/O가 없고 `wasm32-unknown-unknown`으로 빌드되므로 데스크톱 뷰어와 웹 캔버스가 리더 하나를 함께 쓴다. 모든 속성은 flexbox 엔진에 매핑된다. 참조 대상인 [GPUI](roadmap.md#default-pipeline)는 아래와 같이 매핑한다. 이렇게 그린 카드에는 근사 표시가 붙는다.

| 모델 | GPUI |
| --- | --- |
| `direction` `row`, `column`, `row-reverse`, `column-reverse` | `flex_row`, `flex_col` 및 해당하는 Taffy reverse direction |
| `direction` `overlay` | 자식을 `absolute`로 겹쳐 배치한다 |
| `alignItems`, `justifyContent`, `wrap`, `grow` | 같은 이름의 Taffy flexbox 값 |
| Spacing과 size 속성 | 같은 이름의 padding, margin, gap, size. GPUI는 왼쪽에서 오른쪽으로 배치하므로 `start`와 `end`는 left와 right가 된다 |
| `fill`, `fit`, `auto` | `relative(1.)`, 내용 크기, `auto` |
| `px`, `rem`, `percent` | `px`, `rems`, `relative` |
| `pt`, `dp` | `px`. 셋 다 논리 픽셀이다 |
| `em` | 요소의 글자 크기를 곱한 `px` |
| `color` | `rgba` |
| `lineHeight` number | `line_height(relative(n))` |
| `textAlign` `justify` | `start`. GPUI에는 left, center, right만 있다 |
| `minWidth`나 `maxWidth`가 있는 `when` | 상대 단위는 모델화된 루트 글꼴과 부모 글꼴과 무관하게 논리 뷰포트의 초기 사용자 에이전트 글꼴 크기를 사용한 뒤, 레이아웃 전에 칸 너비로 판정한다 |
| `interaction`, `colorScheme`, `expr`가 있는 `when` | 리뷰어가 그 상태를 고르면 적용한다 |
| `token` | `resolved` 값. 값이 없는 토큰은 `unresolved`처럼 그린다 |
| `unresolved`, `unresolvedStyle`, `placeholder`, `opaque` 텍스트 | 라벨이 붙은 placeholder. 브라우저로 채우지 않는다 |

웹 캔버스의 TypeScript/DOM 모델 미리보기에서는 `documentStyle`의 루트 타이포그래피가 격리된 모델 문서나 shadow host에 적용되고, body 타이포그래피는 body나 document-body 래퍼에 적용된다. 일반 `em`은 CSS 길이로 유지되어 속성 컨텍스트에서 계산된다. shadow-root 카드에서는 `rem`이 모델화된 루트 글꼴에 맞춰 계산되고 뷰포트 길이는 논리 카드 뷰포트에 맞춰 계산된다. 둘 다 픽셀로 출력되므로 뷰어 문서나 바깥 뷰포트를 사용하지 않는다. 타입화된 clamp는 각 피연산자에 같은 기준 계산을 적용하면서 경계가 있는 CSS clamp로 유지된다.

빌드된 스타일시트의 단일 클래스 display 선언은 원래 순서대로 `documentStyle.displayClasses`에 담는다. 컴포넌트 ID는 생성된 라우트 HTML이 연결한 스타일시트를 선택하고, `*`는 명시적으로 제공된 공통 번들을 가리킨다. 렌더러는 카드의 논리적 뷰포트에서 너비 조건을 계산한다. 전달된 클래스 이름과 지원하는 클래스 결합 함수는 소스 입력을 유지한다. 클라이언트 스냅샷이 `matchMedia`의 결과를 반환하면 리터럴 너비 쿼리를 `viewportMatches`로 표현한다. 지원하지 않는 쿼리와 확인할 수 없는 입력은 미확정으로 남긴다.

소스에서 증명된 비활성 속성은 모델 props에서만 그린다. 미리보기는 지원하는 시각 속성과 `aria-busy`, 그리고 이름이 소문자 토큰인 `data-*` 상태 속성을 전달한다. 뷰어가 예약한 `data-model-*`와 `data-dui-*`는 뷰어가 유지한다. 불리언 `aria-busy`는 문자열 `true` 또는 `false`다. 데이터 속성의 불리언 `true`는 문자열 `true`이고, 불리언 `false`, null, 미확정 값은 빠진다. 문자열과 숫자는 DOM 속성 API로 기록하므로 직렬화된 마크업에서 이스케이프된다. 이벤트 핸들러와 지원하지 않는 속성은 요소 밖에 남긴다. shadow host는 inert로 남는다.

Lingo i18n.json에 JSON 카탈로그 경로 패턴 하나가 선언된 프로젝트에서는 리터럴 i18next 키를 미리 볼 수 있습니다. 추론된 $previewLocale 컨텍스트 슬롯은 locale.source를 정적 미리보기 기본값으로 사용합니다. 확인한 요청 언어는 sourceInputs 슬롯에 지정할 수 있습니다. 누락된 키, 보간 및 동적 키는 카드 진단에 표시됩니다.
