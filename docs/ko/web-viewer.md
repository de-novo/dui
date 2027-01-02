[English](../en/web-viewer.md) | [简体中文](../zh-CN/web-viewer.md) | 한국어

> ⚠️ 이 번역은 최신이 아닐 수 있다. [영어 원문](../en/web-viewer.md)을 기준으로 본다.

# 웹 뷰어 아키텍처

## 1. 범위와 진입점

jsdom 호스트는 지원하지 않는 호출을 실행 보고서에 기록합니다. 예를 들어 페이지가 양식을 제출하면 카드에 `Not supported here: HTMLFormElement.submit`이 표시될 수 있습니다. 기능 확인이나 창의 스크롤, 초점 이동, 위치 이동, 크기 변경만으로는 고정 뷰포트 카드를 미완료로 표시하지 않습니다. Rust DOM은 아직 이 호출을 보고하지 않습니다.

경로마다 새로 실행한 모형 하나씩을 `cargo run -p dui-check --example browser-api-marks -- MODEL.json ...`에 전달한다. 같은 동작은 경로마다 한 번 세며 표시가 하나라도 있으면 실패한다.

`dui expand`는 시점 정보가 있으면 `execution.evidence.timing`에 기록한다. 최종 화면을 판단할 때 `selectedMs`와 `settleMs`를 비교하고 `pendingRequests`, `scriptAnimations`, `drain`을 확인한다. 예약된 작업이 관측 시간 안에 모두 끝나면 선택 가능한 8개 시점에 마지막 실행 시각을 포함한다. 개수 제한 때문에 중간 상태가 생략될 수 있다. 응답이 없는 리소스와 검증되지 않은 애니메이션 표본은 미해결로 남는다.

저장된 실행에 아카이브 그래프만 있으면 데스크톱 뷰어가 기록된 화면 연결을 복원한다. 모델 카드는 390×844와 1440×920 뷰어 프리셋을 사용한다. 같은 이미지 요청을 사용하던 마지막 이미지가 소스를 바꾸면 해당 요청을 대기 목록에서 제외한다. 선택한 상태에 응답 결과가 없으면 요청은 계속 대기한다. 스크립트가 계산된 불투명도를 읽을 때 양 끝값이 명시된 선형 대체 애니메이션을 계산할 수 있다. 활성화된 애니메이션 중 마지막 값이 적용된다. 지연된 애니메이션이 값을 적용하는 구간 밖에 있으면 먼저 활성화된 값이 유지된다. 유효 숫자 여섯 자리와 키프레임 경계값은 Chromium의 동작을 따른다. 엔진별 차이와 처리하지 못한 효과에는 `script-animation-unverified`를 유지한다.

제한된 실행 워커는 불투명도 계산, 시점 선택, Canvas 인수 검사에 [Rust 규칙](../../adapters/browserless-execute/rules/lib.rs)을 사용한다. Node 호스트는 실행 중인 CSSOM과 시계, 객체 식별 정보를 TypeScript를 통해 전달한다. 내장 모듈은 별도 프로세스나 실행 중 다운로드가 필요 없다. 규칙을 수정할 때는 아래 버전의 컴파일러를 설치하고 모듈을 다시 생성한다. CI에서 Rust 소스로 만든 바이트와 일치하는지 검사한다.

요소가 `animationend` 리스너를 등록하면 워커는 등록 시점, 속성 변경 후, 이벤트 전달 직전에 계산된 CSS를 읽는다. [시간 규칙](../../adapters/browserless-execute/rules/css_animation.rs)은 각 애니메이션 이름에 지속 시간, 지연 시간과 반복 횟수를 대응시킨다. 일치하는 키프레임이 있고 실행 중인 유한 애니메이션은 페이지 시계의 10000 ms 범위에서 버블링하는 `animationend`를 보낼 수 있다. 문서에서 분리되거나 `display: none`으로 숨은 요소, 시간 정보를 읽을 수 없는 경우에는 이벤트를 보내지 않는다. 워커는 종료만 알리며 CSS 키프레임을 보간하지 않는다.

[URL 매개변수 규칙](../../adapters/browserless-execute/rules/params.rs)은 `new URLSearchParams(input)`의 [Web IDL 변환](https://webidl.spec.whatwg.org/#create-sequence-from-iterable) 순서를 정한다. 모든 항목을 변환한 뒤 [각 쌍의 길이](https://url.spec.whatwg.org/#urlsearchparams-initialize)를 검사한다. [Window 바인딩](../../adapters/browserless-execute/host/parameters.mts)은 이터레이터와 접근자, 예외 객체를 JavaScript에 유지한다. 각 Window에서 생성한 오류는 해당 Window 고유의 `TypeError`를 사용한다. 앱이 던진 값은 그대로 전달한다.

호스트는 변환한 문자열과 순서쌍을 기존 `whatwg-url` 바인딩에 한 번만 전달한다. 접근자가 `window.String`을 바꿔도 이미 변환한 값은 유지된다. Rust 규칙은 이터레이터 결과의 `done`을 확인한 뒤 필요한 경우에만 `value`를 읽는다. 마지막 항목의 접근자를 검사했을 때 WebKit과 Firefox는 이 순서를 따랐고 Chromium은 `value`를 먼저 읽었다.

특수한 `newTarget`의 프로토타입이 원시값이면 현재 호스트와 Chromium은 해당 Window의 `Object.prototype`을 사용한다. [Web IDL](https://webidl.spec.whatwg.org/#internally-create-a-new-object-implementing-the-interface), WebKit과 Firefox는 해당 Window의 인터페이스 프로토타입을 사용한다. 이 차이는 아직 해결되지 않았다.

[회귀 테스트](../../crates/dui-render-browserless/tests/url_parameters.rs)를 실행하고 [`params.pair-realm`](platform-inventory.md#web-api)을 독립적으로 비교한다. 바인딩은 Chromium과 Firefox에서 관측한 대로 인수 변환 전에 사용자 정의 생성자의 프로토타입을 한 번 읽는다. WebKit은 더 늦게 읽기도 한다. 이터레이터 메서드가 null인 경우와 변환 실패 후 정리 동작도 브라우저마다 다르다. Window 결과만으로 전용 워커나 다른 API의 동작을 확인할 수 없다.

각 Window에서 HTML 요소의 [`hidden`](https://html.spec.whatwg.org/multipage/interaction.html#dom-hidden)은 속성이 없으면 `false`를 반환한다. 값이 ASCII 대소문자를 구분하지 않고 키워드 전체와 일치하면 `"until-found"`를 반환한다. 빈 속성을 포함해 그 밖의 값이 있으면 `true`를 반환한다. 프로퍼티에 빈 문자열을 대입하면 속성을 제거한다. [`inert`](https://html.spec.whatwg.org/multipage/interaction.html#the-inert-attribute)는 해당 요소 자체의 속성만 반영한다. 예를 들어 `inert`에 `"false"`를 대입하면 문자열이 비어 있지 않으므로 값이 빈 속성이 설정된다. [Rust 규칙](../../adapters/browserless-execute/rules/reflection.rs)이 변환 방식과 속성 변경을 결정한다. 호스트는 호출 대상을 확인하고 실제 예외, 문자열 변환, 사용자 정의 요소의 반응을 처리한다.

[`html.hidden-until-found`와 `html.inert-reflection`](../../fixtures/web-api/cases.json)을 비교하고 [Window 테스트](../../crates/dui-render-browserless/tests/html_reflection.rs)를 실행한다. 이 관측만으로는 조상에 따른 비활성화, 포커스, 적중 검사, 접근성, 페이지 내 검색, 조상 요소 표시, 그리기 동작을 확인할 수 없다. 해당 효과는 [#2047](https://github.com/de-novo/dui/issues/2047)에서 별도로 추적한다.

`--execute-site-prefix`로 문서를 실행할 때는 원본 요소의 `hidden`, `inert`, `aria-hidden` 상태를 실행 전후에 각각 비교한다. `hidden`을 지우고 `inert`로 바꾸면 다른 상태가 그대로여도 [문서 연결 검사](../../crates/dui/tests/browserless_expand_cli/served_documents.rs)를 통과하지 못한다.

소스나 미디어 제공자가 없고 초기 상태가 확인된 오디오 또는 비디오에서 `buffered`, `played`, `seekable`을 읽을 때마다 새로 비어 있는 [TimeRanges](https://html.spec.whatwg.org/multipage/media.html#time-ranges) 스냅샷을 만든다. 예를 들어 `video.buffered.start(0)`은 `IndexSizeError`를 던진다. [Rust 규칙](../../adapters/browserless-execute/rules/media.rs)은 미디어 상태를 확인하고 숫자 인덱스를 unsigned long으로 변환한 뒤 각 구간의 범위를 검사한다. [Window 테스트](../../crates/dui-render-browserless/tests/media_ranges.rs)에서 인자 변환과 다른 창의 메서드 호출을 확인한다. 페이지에는 코드 네 개가 있는 `MediaError`도 있다. 플레이어가 모듈을 불러올 때 이 코드를 읽을 수 있기 때문이다. dui는 미디어를 재생하지 않으므로 이 오류를 가진 요소는 없다.

시간 범위를 알 수 없다면 `missingBrowserApis`에서 해당 `HTMLMediaElement` 접근자를 확인한다. 이 스냅샷의 길이나 양 끝점을 읽으면 `NotSupportedError`가 발생한다. 이전에 얻은 빈 스냅샷은 그대로 비어 있다. [`media.empty-buffered-start`](../../fixtures/web-api/cases.json)와 [CLI 예제](../../crates/dui/tests/browserless_expand_cli/media_ranges.rs)를 비교한다. 디코딩, 재생, 비어 있지 않은 구간을 검증하려면 실행 증거가 더 필요하다.

[IntersectionObserver 생성자](https://w3c.github.io/IntersectionObserver/#initialize-new-intersection-observer)는 대상을 등록하기 전에 옵션을 검사한다. 예를 들어 `rootMargin: '1em'`은 `SyntaxError`를 일으키고, `'10% 2px'`는 `10% 2px 10% 2px`로 펼쳐진다. [Rust 규칙](../../adapters/browserless-execute/rules/intersection.rs)은 중복 임계값을 유지한 채 정렬하고 측정한 루트 너비를 기준으로 백분율을 계산한다. 스크롤 가능한 루트에는 `rootMargin`과 `scrollMargin`을 함께 적용할 수 있다. 클리핑 영역이나 상자를 측정하지 못했거나 양수인 `delay` 또는 `trackVisibility`를 요청했다면 해당 검사는 미확인으로 남는다. [예제](../../crates/dui-render-browserless/tests/intersection_options.rs)에서 변환, 취소, 임계값 통과를 확인할 수 있다. 반복 레이아웃과 시간에 따른 가시성은 [#1203](https://github.com/de-novo/dui/issues/1203)에서 추적한다.

[DOM 노드](https://dom.spec.whatwg.org/#node)가 자체 `nodeType`을 정의하면 페이지는 계속 그 값을 읽는다. 워커가 마운트된 문서를 비교하고 경로를 기록하고 콘텐츠를 측정하고 트리를 직렬화할 때, 호스트가 실제 노드 종류를 읽어 [Rust](../../adapters/browserless-execute/rules/document.rs)에 전달한다. 예를 들어 접근자가 `"panel"`을 반환해도 요소는 요소로 처리된다. 콜백이 빌드에 포함된 콘텐츠를 숨겼으나 새 마운트가 확인되지 않으면 뷰어는 정적 결과라는 표시를 유지한다. [빌드한 페이지 테스트](../../crates/dui/tests/browserless_expand_cli/dom_node_identity.rs)는 실행 중 문서, 직렬화된 노드, 변환된 모델을 각각 대조한다. [워커 테스트](../../crates/dui-render-browserless/tests/dom_node_identity.rs)는 복제, 섀도 트리, 측정, 효과를 확인한다. 이름으로 폼 속성에 직접 접근하는 동작은 별도 검증이 필요하다.

네이티브 테스트와 워커의 WebAssembly가 [같은 Rust 규칙](../../adapters/browserless-execute/rules/document)을 사용한다. 원본 노드 순서와 텍스트, 표시 상태를 비교하고 형제 순번과 변경 횟수를 계산하며 페이지가 경로를 선택한 방식을 판정한다. 예를 들어 링크를 확인할 때는 저장된 주소를 사용해 `addressReads.pathname`을 바꾸지 않는다. 페이지가 직접 읽은 경우에만 기록한다. [생성기](../../tools/check/examples/worker-rules.rs)는 모듈과 TypeScript 타입 선언을 함께 만든다. 빌드된 앱 실행과 실제 객체 관리는 아직 Node와 jsdom이 담당한다. 이 의존성을 제거하는 작업은 [#2037](https://github.com/de-novo/dui/issues/2037)에서 추적한다.

[Rust 이미지 규칙](../../adapters/browserless-execute/rules/image.rs)은 관측한 뷰포트, 픽셀 밀도와 `sizes`를 바탕으로 `srcset` 후보를 선택한다. 호스트는 실행 중인 요소와 응답 바이트를 보관한다. [CLI 예제](../../crates/dui/tests/browserless_expand_cli/image_selection.rs)는 선택한 URL, 로드와 오류 이벤트, 확장 결과의 이미지 파일과 밀도를 보정한 크기를 확인한다. 원본 크기를 결정할 수 없거나 프레임 안에 너비 후보가 있거나 앞선 `picture`의 소스에 `srcset`이 있으면 `srcset-selection-unknown` 상태를 유지한다. 이때는 어떤 후보도 요청하지 않는다.

`network.answered`에 기록된 응답에서도 이미지 오류가 발생할 수 있다. Rust가 PNG, JPEG, GIF, WebP 헤더와 한정된 범위의 SVG 루트 속성을 읽는다. 래스터 이미지 헤더가 손상되면 `decode()`가 `EncodingError`로 거부될 수 있다. 헤더를 읽을 수 있어도 픽셀 디코딩 성공 여부는 별도로 확인해야 한다. [반응형 이미지](https://html.spec.whatwg.org/multipage/images.html#selecting-an-image-source) 검사에서 Chromium이 Firefox, WebKit, dui와 다른 데이터 URL을 고른 사례가 있었다. `currentSrc`를 `naturalWidth`, `naturalHeight`와 따로 확인한다. 선택한 이미지의 바이트를 복사할 때 모델은 측정한 CSS 크기를 유지한다. 37×23 이미지를 2배율로 선택하면 dui, Chromium, WebKit은 18×11을 보고했고 Firefox는 19×12를 보고했다.

SVG 이미지에서는 절대 길이에 후보 배율을 먼저 적용한 뒤 `viewBox` 비율로 누락된 변의 길이를 구한다. 비율만 있으면 300×150 CSS 픽셀 안에 맞춘다. `viewBox="0 0 48 32"`에서 dui, Chromium, WebKit은 225×150을, Firefox는 300×200을 반환했다. 글꼴 크기를 알 수 없는 `em` 길이는 `loaded-dimensions-unknown`으로 남긴다. 반올림과 `preserveAspectRatio="none"` 처리는 엔진마다 다를 수 있다.

[월 입력](https://html.spec.whatwg.org/multipage/input.html#month-state-(type=month))은 1970년 1월을 기준값 0으로 삼는다. [Rust](../../adapters/browserless-execute/rules/month.rs)가 연도 경계를 넘는 양수와 음수의 월 오프셋을 변환한다. `valueAsNumber`에 `-1`을 쓰면 `1969-12`가 선택된다. 이후의 단계 변경과 제출값도 같은 달을 기준으로 해야 한다. 390×844와 1440×920에서 [창과 프레임 테스트](../../crates/dui-render-browserless/tests/month_value.rs)와 [빌드한 폼](../../crates/dui/tests/browserless_expand_cli/month_value.rs)을 비교한다. 소수 오프셋과 연도 한계는 정수 오프셋과 별도로 확인한다.

[HTML 이메일 입력](https://html.spec.whatwg.org/multipage/input.html#email-state-(type%3Demail))은 UTF-16 값을 Rust로 보내 줄바꿈을 제거하고, 양 끝의 ASCII 공백을 다듬고, 주소를 검증한다. `multiple`이 있으면 [Rust 규칙](../../adapters/browserless-execute/rules/email_input.rs)은 마지막 쉼표를 유지하고 뒤의 주소가 비어 있으면 `typeMismatch`를 표시한다. Chromium, Firefox, WebKit에서 관측한 동작을 따른다. [Infra의 쉼표 분리 알고리즘](https://infra.spec.whatwg.org/#split-on-commas)은 해당 구분자 뒤에 마지막 항목을 추가하지 않고 끝난다. 값 전체가 비어 있을 때는 `required`가 필수 여부를 결정한다.

`multiple`을 바꾸면 현재 값을 다시 정리하되 스크립트로 값을 편집한 것으로 처리하지 않는다. 마크업의 `type`, `value`, `multiple` 순서에 관계없이 이후 `defaultValue` 쓰기는 편집하지 않은 컨트롤과 편집하지 않은 복제본에 반영된다. 이는 [HTML 입력 속성 변경 절차](https://html.spec.whatwg.org/multipage/input.html#the-input-element)와 Firefox 관측 결과를 따른다. Chromium과 WebKit은 같은 여섯 가지 순서에서 이전 값을 유지했다.

390×844와 1440×920에서 [`input.email-trailing-comma`](../../fixtures/web-api/cases.json), [실제 컨트롤 테스트](../../crates/dui-render-browserless/tests/email_input.rs), [실행한 폼](../../crates/dui/tests/browserless_expand_cli/email_input.rs)을 비교한다. 저장한 값, 동일한 `ValidityState` 객체, 폼의 유효성, 항목 목록을 확인한다. 신뢰된 편집 이벤트와 탐색은 별도로 검증해야 한다.

`new FormData(form, submitter)`에서 [Rust 생성 규칙](../../adapters/browserless-execute/rules/form_data.rs)은 제출 버튼을 확인하고 같은 폼에서 생성 절차에 다시 진입하는 것을 막는다. 버블링하는 `formdata` 이벤트는 현재 항목 목록을 노출한다. 리스너가 수정한 내용은 반환된 목록에 반영된다. 반환 후에는 두 목록 중 하나를 바꿔도 다른 목록에 영향을 주지 않는다. 객체 생성만으로 폼을 제출하지 않는다. [속성 처리 규칙](../../adapters/browserless-execute/rules/document/handlers.rs)은 `onformdata`를 네이티브 이벤트 핸들러에 맡긴다. 폼을 삽입하거나 합성 이벤트를 전달할 때 이후에 교체하거나 제거한 핸들러가 원래대로 돌아가면 안 된다.

[`formdata.construct-event`](../../fixtures/web-api/cases.json), [Window와 프레임 사례](../../crates/dui-render-browserless/tests/form_data.rs), [실행한 컴포넌트](../../crates/dui/tests/browserless_expand_cli/form_data.rs)를 비교한다. 390×844와 1440×920에서 중복 필드, 선택한 버튼, 항목 순서와 네트워크 보고서를 확인한다. 실제 제출과 탐색은 별도로 검증해야 한다.

[Rust 범위 규칙](../../adapters/browserless-execute/rules/range_input.rs)은 최솟값과 최댓값, 간격과 기준점을 사용해 현재 값을 선택한다. [`input.range-step`](../../fixtures/web-api/cases.json)에서 `min=0`, `max=10`, `step=2`, `value=3`이면 `4`를 선택한다. 거리가 같으면 더 큰 값을 고른다. `value` 속성에는 `3`이 남는다. 스크립트가 프로퍼티에 값을 쓴 뒤에는 폼을 초기화할 때까지 현재 값을 기준으로 바뀐 제약을 적용한다.

390×844와 1440×920에서 [Window 사례](../../crates/dui-render-browserless/tests/range_input.rs)와 [펼친 모델](../../crates/dui/tests/browserless_expand_cli/range_input.rs)을 비교한다. `data-dui-control-value`와 `data-dui-control-value-source`를 `valueAsNumber`, 유효성, 폼 제출 값과 함께 확인한다. `step=any`에서 스크립트로 `stepUp()`과 `stepDown()`을 호출하면 `InvalidStateError`가 발생한다. 실제 방향키와 포인터 입력은 별도로 검증해야 한다.

[변경 알림](https://dom.spec.whatwg.org/#queue-a-mutation-record)은 페이지가 등록한 관찰자를 기준으로 처리한다. 등록 대상이나 필터에 맞지 않는 쓰기는 다음 Promise 콜백의 순서를 바꾸지 않는다. [Rust 규칙](../../adapters/browserless-execute/rules/observers.rs)이 조상 노드를 확인하고, 하위 트리 제거 후에도 임시 관찰을 유지하며, 이전 값 요청을 합쳐 관찰자 생성 순서대로 알림을 처리한다. 호스트는 실행 기록을 별도로 수집한다. [CLI 예제](../../crates/dui/tests/browserless_expand_cli/observer_delivery.rs)는 모델의 `before/first/after/nested`를 확인한다. [런타임 테스트](../../crates/dui-render-browserless/tests/observer_order.rs)는 프레임, 대기 중인 알림, 슬롯과 알림 중 쓰기를 다룬다. [콜백 테스트](../../crates/dui-render-browserless/tests/observer_order/realms.rs)는 함수의 프로토타입을 바꾼 후 어느 창이 오류를 받는지 확인한다. 창을 넘나드는 프록시와 프로토타입을 변경한 생성 불가능한 콜백에는 아직 차이가 있다.

`cargo test --locked -p dui --test browserless_expand_cli request_recovery:: -- --nocapture`를 실행하면 390×844와 1440×920에서 [같은 빌드 화면](../../crates/dui/tests/browserless_expand_cli/request_recovery.rs)을 재현한다. `written-empty`와 `default@empty`는 모두 `Empty`를 표시한다. `mockValues`에서 전자는 입력으로 받은 응답을 기록하고, 후자는 [목록을 비운 규칙](../../crates/dui-core/src/page_requests/empty.rs)과 원래 출처를 기록한다. 같은 클라이언트에서 로딩, 요청 실패, `503` 응답과 자동 재시도 결과인 `Plum`도 확인한다. 직접 지정한 `fixture-user` 상태를 거친 뒤 다시 실행하면 `Guest`가 표시된다. [자동 생성한 세션](../../crates/dui/tests/browserless_expand_cli/session_samples.rs)은 `cargo test --locked -p dui --test browserless_expand_cli session_samples::generated_session_and_empty_orders_keep_their_separate_origins`로 확인한다. `default@session@empty`에서도 계정에는 예시 세션 표시가, 주문에는 `catalog schema` 출처가 남는다. 각 응답에 적은 출처가 `provenance.execution.resources`보다 우선한다. 이 사례는 실행 결과의 텍스트와 요청 기록을 검사한다. 클릭 재현과 뷰어 그리기는 따로 검증해야 한다.

<a id="replay-example"></a>
**다음 동작 재현하기**

`cargo test --locked -p dui --test browserless_expand_cli action_replay:: -- --nocapture`를 실행하면 390×844와 1440×920에서 [빌드한 재시도 화면](../../crates/dui/tests/browserless_expand_cli/action_replay.rs)을 검사합니다. `dui expand --execute`에서 같은 순서를 실행하려면 선택한 입력 파일의 `states.<name>.execution.replay`에 아래 객체를 넣습니다. 페이지가 값을 표시하거나 저장하거나 요청에 포함할 수 있으므로 가상의 예제만 사용합니다.

```json
{
  "id": "find-orders",
  "steps": [
    { "kind": "click", "targetId": "retry" },
    { "kind": "focus", "targetId": "query" },
    { "kind": "input", "targetId": "query", "sampleId": "fruit", "value": "pear" },
    { "kind": "click", "targetId": "retry" },
    { "kind": "click", "targetId": "retry" }
  ]
}
```

첫 클릭 때 버튼은 비활성 상태입니다. 검색란에 포커스를 주고 문구를 바꾸면 재시도할 수 있습니다. 미리 지정한 503 응답을 받은 두 상태는 다음 클릭까지 모두 `Busy`를 표시합니다. 마지막 클릭에서 `member`만 `/items?retry=1`을 요청하고 `Plum`을 표시합니다. `guest`는 계속 `Busy`를 표시합니다. [순서대로 기록한 관찰 결과](source-model.md#action-replay)를 실행 보고서의 요청 기록과 대조합니다. 마크업이 같아도 두 상태를 구별합니다.

각 단계에서 문서 ID를 그대로 다시 찾고 같은 실행 한도 안에서 페이지가 안정되기를 기다립니다. 문구를 바꿀 때는 플랫폼의 값 설정 함수를 호출한 뒤 `input`과 `change` 이벤트를 보냅니다. 예제는 DOM의 `focus()`와 `click()`을 사용합니다. 포인터 적중 검사, 신뢰된 키보드 이벤트, 섀도 트리, 뷰어 그리기, 저장 후 변화는 별도로 확인해야 합니다. [매트릭스](support-matrix.md)에 해당 비교 결과가 자동 생성되기 전까지 상호작용 범위는 미검증으로 남습니다.

예제 세션을 자동으로 고르면 `initialState`에 해당 세션을 표시하며, 응답 변형을 명시한 경우 그 이름도 보존합니다. 앞선 동작들은 다음 동작을 시작할 수 있는 시점까지 관찰하고 마지막 동작은 보고서에서 선택한 시점에 비교합니다. 예를 들어 `--execute-time-ms settle`을 선택하면 1000 ms 뒤에 보낼 요청이 아직 시작되지 않아 `Busy`가 보일 수 있습니다. 서버에서 수정된 사례는 다시 실행합니다. 이벤트 처리 함수만 바뀔 수 있으므로 화면 변화가 없는 메시지도 실행 한도 안에서 다시 확인합니다. [서버 시험](../../crates/dui/tests/followed_page/action_replay.rs)은 실행 폴더에 준비한 `source-inputs.json`을 읽습니다.

대상이 없거나 비활성 상태여도 각 시도는 현재 가상 시각부터 화면이 안정될 때까지의 시간을 다시 잽니다. 첫 클릭 1000 ms 뒤에 내부 값이 바뀌고 다음 클릭이 그 값을 읽으면 두 번째 클릭이 안정되는 시각은 아무리 빨라도 1500 ms입니다. 전체 순서에 대해 500 ms를 요청하면 `time-before-settle`을 반환합니다. 앞선 단계를 확인할 때는 해당 단계에서 끝나는 계획을 사용합니다. 반복 실행 시 동작 결과, URL, 문서 트리와 함께 기록된 요청 이력과 선택한 시각도 비교합니다.

[Rust 글꼴 규칙](../../adapters/browserless-execute/rules/font.rs)은 요청한 패밀리마다 너비, 스타일, 굵기로 후보를 선택한 뒤 표본 문자열과 대조한다. `FontFaceSet.check()`는 요청을 시작하지 않고 로드 상태를 확인한다. `load()`는 실제 객체를 반환한다. [CLI 예제](../../crates/dui/tests/browserless_expand_cli/font_selection.rs)는 요청 사이에 서술자를 바꾸고 글꼴 하나를 제거한다. 호스트가 CSS 문법을 읽고 DOM 객체의 동일성을 유지한다. 워커와 레이아웃은 [서술자 매칭 규칙](../../crates/dui-core/src/font_matching.rs)과 [유니코드 범위 파서](../../crates/dui-core/src/font_unicode.rs)를 공유한다. oblique 각도를 생략하면 `14deg`를 사용한다. 워커는 패밀리 이름을 정규화하지 않고 [기본 대소문자 접기](https://drafts.csswg.org/css-fonts-4/#localized-name-matching)로 비교한다. `Straße`와 `STRASSE`는 일치한다.

Rust [글꼴 로딩 규칙](../../adapters/browserless-execute/rules/font/loading.rs)은 글꼴과 집합의 상태 전환 순서를 정하고 격리된 파일이나 기록된 응답에서 소스를 선택하며 증빙 크기를 제한한다. [바이너리 판독기](../../adapters/browserless-execute/rules/font/binary.rs)는 SFNT, WOFF, WOFF2 디렉터리와 디코딩된 메트릭을 검사한다. 호스트는 CSS 문법, 바이트 코덱, 실제 객체, Promise와 이벤트를 연결한다. 기록된 응답을 기다리는 동안 다음 소스를 시도하지 않는다. [워커 테스트](../../crates/dui-render-browserless/src/tests/fonts.rs)는 실패 증빙과 압축 소스를 확인한다.

[팝오버 규칙](../../adapters/browserless-execute/rules/popover.rs)은 문서별 최상위 레이어를 관리하고 표시·숨김 요청을 검증하며 포커스, 선택자 탐색 및 대기 중인 토글 전이를 결정한다. 호스트는 실제 노드 핸들을 찾고 일반 조건은 해당 실행 환경의 선택자 매처로 검사하며 이벤트를 전달한 뒤 콜백 후 문서를 다시 확인한다. [번들 워커 테스트](../../crates/dui-render-browserless/src/tests/popover.rs)는 선택자와 스타일 변화, 직렬화된 표시 상태, 중첩 힌트, 취소, 포커스 복원 및 이벤트 순서를 검증한다.

[진단 예제](../../crates/dui-render-browserless/examples/execute-browserless/runner.rs)는 독립 실험 스크립트를 대체한다. `cargo run --locked -p dui-render-browserless --example execute-browserless -- --html dist/index.html --root dist --out report.json`을 실행한다. 번들 워커와 해당 프로세스 한도를 사용한다. 선택 입력은 `--module`, `--state-json`, `--bootstrap-js`, `--base-url`, `--width`, `--height`, `--fixed-now`, `--seed`이다. 예제는 관측된 트리에서 `elements`를 만들고 제공된 `debugY`를 유지하며 워커의 안정 상태를 `workerSettled`로 보고한다. 모듈 실패 시 `settled`는 거짓이다. 요청에는 해석된 URL과 근거가 포함된다. [회귀 사례](../../crates/dui-render-browserless/tests/experimental_runner.rs)는 입력, 콜백 순서, 오류 및 응답 부재를 검사한다.

[창 규칙](../../adapters/browserless-execute/rules/document/window.rs)은 프레임이 상속할 전역 값과 실행 환경을 해제하거나 연결할 시점을 결정한다. 매핑된 대화상자는 소스 해시가 일치하고 제어 요소와 대상이 각각 하나이며 모달 열기가 관측되어야 한다. 호스트는 이벤트를 전달하고 콜백 후 실제 노드를 다시 읽는다. [워커 테스트](../../crates/dui-render-browserless/src/tests/windows.rs)는 프레임 격리, 취소, 포커스 복원과 오래된 바인딩을 검사한다. 전체 포커스 탐색과 합성은 아직 검증되지 않았다.

[렌더링 텍스트 규칙](../../adapters/browserless-execute/rules/document/rendered_text.rs)은 `innerText`와 `outerText`의 UTF-16 입력을 분리하며 짝이 없는 서로게이트를 유지한다. CR, LF, CRLF는 각각 줄바꿈 하나가 된다. 자식이 있는 요소는 문서와 연결되지 않았거나 문서에 창이 없거나 측정 결과가 숨김일 때만 하위 텍스트를 반환할 수 있다. [워커 테스트](../../crates/dui-render-browserless/src/tests/rendered_text.rs)는 노드 순서와 미해결 읽기를 확인한다.

워커는 누락된 쓰기를 관측하기 전에 [가장 가까운 실제 속성 설명자를 검사한다](../../adapters/browserless-execute/rules/document/accessors.rs). 실제 설정자나 데이터 속성이 우선한다. [기록된 응답 규칙](../../adapters/browserless-execute/rules/document/remote.rs)은 입력 부재, 불투명 응답, 거부와 유형이 입증되지 않은 스타일시트를 구분한다. 호스트는 기록된 바이트를 디코딩하고 실제 객체를 제공한다. [본문 테스트](../../crates/dui-render-browserless/src/tests/bodies.rs)는 스트리밍, 멀티파트 경계와 문서 내 객체 동일성을 검사한다.

`u+4?, U+0041`을 지정하면 페이지에서는 `U+40-4F, U+41`을 읽고 실행 보고서는 입력 표기를 보존한다. 설정에 실패하면 이전 값이 유지된다. 글꼴 생성에 실패하면 선택 후보에서 빠진다. 생성 후 디코딩에 실패한 글꼴은 집합에 남는다. 이 글꼴의 문자 범위에 해당하는 텍스트에서는 `check()`가 `false`를 반환하고 `load()`가 거부된다. [글꼴 선택 절차](https://drafts.csswg.org/css-font-loading/#find-the-matching-font-faces)는 패밀리 순서에 영향을 받는다. 반환된 객체와 순서를 따로 비교한다. 패밀리 중복, 기울임 스타일, 비ASCII 문자가 포함된 패밀리 이름, 생성 실패 처리에서 참조 엔진 간 차이가 있었다. WebKit은 반복 실행 시에도 순서가 달라졌다. 이 차이는 미해결로 남긴다.

페이지는 선택한 빌드의 동일 출처 JavaScript 파일로 [전용 워커](https://html.spec.whatwg.org/multipage/workers.html#dedicated-workers-and-the-worker-interface)를 시작할 수 있다. 클래식 스크립트는 `importScripts`를 호출할 수 있고 모듈 스크립트는 별도의 모듈 맵을 사용한다. 워커마다 자체 전역 객체가 있으며 문서는 없다. 호스트는 같은 실행 한도 안에서 고정 시각과 시드 기반 난수, 가상 작업 큐로 앱을 실행한다. 실시간 요청이나 브라우저, 별도 프로세스가 필요 없다. [Rust 생명 주기 규칙](../../adapters/browserless-execute/rules/dedicated.rs)은 실행당 워커를 최대 32개까지 허용하고, 일찍 도착한 메시지를 큐에 보관하며, `close()`와 `terminate()`를 구분한다. [메시지 규칙](../../adapters/browserless-execute/rules/messages.rs)은 변환 방법과 전송 검사를 결정한다. 바인딩은 실행 중인 VM, DOM 객체, 콜백과 버퍼를 보관한다.

실행 보고서의 `network.workers`에서 각 스크립트의 URL, 상태, 메시지 전달 횟수를 확인한다. 준비된 스크립트에 회신이 없으면 응답 근거도 없다. 스크립트와 가져온 파일의 해시로 로컬 바이트를 확인한다. 파일이 없으면 불러오기 오류를 보고한다. 제공되지 않은 출처는 미해결로 남긴다. 중첩 워커와 `SharedWorker`, 제한 없는 네트워크 접근은 여기서 사용할 수 없다. [CLI 회귀 테스트](../../crates/dui/tests/browserless_expand_cli/dedicated_workers.rs)는 가져온 파일 하나만 변경하고 모델에서 새 값을 확인한다. [워커 테스트](platform-inventory.md#web-api)는 별도로 비교한다.

[객체 URL](https://w3c.github.io/FileAPI/#url)은 한 번의 제한된 실행에서만 유효하다. [Rust 등록부](../../adapters/browserless-execute/rules/blob_urls.rs)는 생성자의 저장소 키, 바이트 한도와 단일 범위를 확인한다. 호스트는 실제 Blob 바이트와 Request 핸들을 보관한다. `URL.revokeObjectURL()` 전에 항목을 확보한 요청은 완료할 수 있다. 새 조회는 실패한다. 프레임이나 워커를 닫으면 그 환경에서 만든 유효한 이름을 제거한다. [CLI 예제](../../crates/dui/tests/browserless_expand_cli/blob_urls.rs)는 모델과 보고서의 바이트, 미디어 유형, 실패 결과를 검증한다. [워커 테스트](../../crates/dui-render-browserless/tests/blob_urls/workers.rs)는 클래식 스크립트와 모듈 스크립트를 다룬다. 객체 URL을 사용하는 문서 스크립트, 이미지, XMLHttpRequest와 무결성 검사는 미해결로 남는다. 항목을 찾지 못하면 파일, 사전 제공 응답이나 네트워크로 대체하지 않는다.

`new Request(url, { method: "POST", body: form })`과 `new Response(form)`에 쓰이는 [Rust 멀티파트 인코더](../../adapters/browserless-execute/rules/multipart.rs)는 같은 이름의 항목과 파일 바이트를 보존하고 텍스트의 줄바꿈을 정규화한다. 각 부분에 나타나지 않는 경계 문자열을 결정론적으로 고른다. [요청 테스트](../../crates/dui-render-browserless/tests/blob_urls/requests.rs)는 상대 경로로 지정한 리퍼러, 프레임 간 메서드 호출, 복제 후 응답 헤더의 변경 차단도 확인한다. 본문이 있는 Request를 생성해도 객체 URL에 대한 POST 요청은 허용되지 않는다.

클래식 스크립트를 불러오거나 파싱하지 못하면 대기 중인 메시지를 받을 핸들러가 없다. 핸들러를 등록한 뒤 예외를 던진 스크립트는 여전히 응답할 수 있다. `status`, `errors`, `sent`와 페이지 출력을 함께 확인한다. 복제에 실패하면 전송할 버퍼가 원본에 연결된 채로 남는다. 프레임을 제거하면 해당 프레임과 모든 하위 프레임의 워커가 종료된다. [Promise 거부 테스트](../../crates/dui-render-browserless/tests/worker_rejections.rs)는 핸들러가 등록되는 시점과 마이크로태스크 사이에 실행되는 리스너를 확인한다. 메시지 순서가 같아도 예외 문구와 위치, 이벤트 취소 가능 여부와 신뢰 여부는 엔진별로 다를 수 있으므로 따로 비교한다.

```sh
cargo test --locked -p dui-render-browserless --test dedicated_workers --test worker_graph --test worker_rejections
cargo test --locked -p dui --test browserless_expand_cli dedicated_workers::
```

```sh
rustup toolchain install 1.100.1 --profile minimal --target wasm32-unknown-unknown
cargo run --locked -p dui-check --example worker-rules -- --write
cargo run --locked -p dui-check --example worker-rules
cargo test --locked -p dui-render-browserless --test url_parameters
cargo test --locked -p dui-render-browserless
```

웹 프로젝트에 `viewportModels`가 있으면 뷰어는 너비가 760 CSS 픽셀 미만일 때 390×844 모델을, 그 외에는 1440×920 모델을 먼저 요청합니다. 프로젝트를 전환해도 선택한 뷰포트를 유지합니다. 다른 모델은 필요할 때 불러오며 프로젝트가 캐시된 동안 재사용합니다. 늦게 도착한 응답은 새 선택을 덮어쓰지 않습니다.

웹 프로젝트의 각 뷰포트는 `state`, `screenId`, `expandedModel`, `sha256`으로 구성된 `stateModels` 항목을 선언할 수 있습니다. 기본값이 아닌 선언된 상태를 선택하면 해당 화면의 모델을 불러옵니다. 뷰어는 파일 해시와 DOM 실행 증거, 화면 ID, 경로, 컴포넌트를 검증한 후 해당 카드만 바꿉니다. 기본 상태로 돌아가면 원래 확장 모델을 사용합니다. 뷰포트를 바꾸면 해당 카드의 상태가 기본값으로 초기화됩니다.

데스크톱과 WebAssembly에서 [GPUI 뷰어](../en/render-gpui.md#one-card-for-every-viewer)는 버전이 명시된 모델을 `dui-layout`이 계산한 위치에 그린다. 캡처한 PNG는 선택적 검증 자료로 사용한다.

<a id="github-pages-demo"></a>
### GitHub Pages 데모

사이트는 `site/`에 있는 [Astro](https://astro.build) 프로젝트다. 랜딩 페이지는 `site/src/`에 있다. 문구는 `components/`, 공통 정보와 메타데이터는 `site.ts`, 스크롤 연출은 `landing/`에 두며 진행 속도는 `timeline.ts`에서 정한다. 나머지 페이지는 `site/public/`의 정적 파일이고 주소는 그대로다. `npm run build:site`는 `site/dist/`를 만들고, `npm run dev --prefix site`는 편집하면서 볼 수 있게 페이지를 띄운다.

정적 랜딩 페이지(`site/src/pages/index.astro`)는 실제 GPUI 캡처를 표시하며 `./demo/`로 [GPUI 데모](https://dui.sh/demo/)에 연결된다. 데모는 단일 스레드 GPUI WebAssembly 뷰어(`adapters/render-gpui`)를 실행하고 `./archive/runs.json`을 읽어 Workspace로 시작한다. `?project=dispatch` 또는 기존 `?run=dispatch` 링크로 프로젝트 키를 선택한다. `?view=compare`(예: `?run=workspace&view=compare`)를 붙이면 첫 화면을 Diff 탭으로 연다. 데모는 읽기 전용이다. `/api` 요청을 보내지 않으며 폴링도 하지 않는다([딥 링크](render-gpui.md#deep-links-and-live-comments)). 프로젝트 목록이 길면 프로젝트 막대가 Previous와 Next로 전환된다. `P`로 프로젝트를 순환하고, `/`로 검색하며, 방향키로 화면을 선택하고, `1`, `2`, `3`으로 화면·diff·코멘트를 검사한다.

[Pages 빌드](../../tools/check/examples/showcase/pages/build.rs)는 TSX Workspace, HTML Dispatch, 고정된 웹 쇼케이스 저장소와 사이트 소스를 매핑한다. 두 모델 파일(`source-model.json`, `expanded-model.json`)과 그래프를 모두 내보낸다. Workspace는 선언된 입력도 함께 담는다. 두 예제는 검토된 diff·코멘트 픽스처를 사용한다. 브라우저 근거도 함께 캡처하는 실행은 독립된 캡처 ID를 `capture.json`에, 모델 그래프를 `graph.json`에 남긴다. 사이트 diff는 캡처에서 계산한다. 비교 전용 팩(`comparisonOnly: true`)과 v1 소스 모델이 없는 캡처 전용 아카이브(`captureOnly: true`)는 정적 갤러리용 아카이브 파일을 유지한 채 GPUI 프로젝트 전환기에서 건너뛴다. 활성 상태가 아닌 매니페스트 프로젝트는 선택 시 지연 로드된다. 일치하는 모델이 없는 화면은 `unverified · not-rendered`를 표시한다. 캡처 PNG는 GPUI 카드에 쓰이지 않는다. [아카이브 선택 및 빌드 명령](render-gpui.md#pages-and-local-archives)을 본다.

<a id="local-viewer"></a>
### 로컬 뷰어

`dui open [RUN_DIR...]`은 저장된 실행을 루프백 HTTP로 제공한다. 경로를 생략하면 로컬 아카이브 목록을 표시한다. 브라우저를 열지 않고 URL만 출력하려면 `--no-browser`(또는 `--no-open`)나 `dui serve`를 사용한다. 서버는 렌더러를 시작하지 않는다. 뷰어는 URL을 연 브라우저 안에서 실행된다.

`--viewer gpui`를 사용한다. 이 플래그는 `DUI_VIEWER`보다 우선한다. GPUI 선택은 `DUI_GPUI_WEB_DIR`, 실행 파일 옆의 `gpui-web`, 체크아웃의 `target/<profile>` 아래 바이너리의 경우 `adapters/render-gpui/target/web`, 마지막으로 내장 GPUI 번들 순으로 확인한다. 런타임 번들에는 `index.html`과 최상위 `.wasm` 파일이 필요하다. 스크립트가 로컬 뷰어 API에 접근하므로 신뢰할 수 있는 빌드 디렉터리를 사용해야 한다. 서버는 해당 디렉터리 밖으로 벗어나는 경로 탐색과 심볼릭 링크를 거부한다. HTML은 `Cache-Control: no-store`로, WebAssembly는 `application/wasm`으로 제공한다. 릴리스 빌드(`DUI_EMBED_GPUI_WASM=1`)는 GPUI WebAssembly 뷰어를 내장한다. `apps/canvas`는 삭제되었으므로 어떤 빌드도 Canvas 뷰어를 내장하지 않는다. `--viewer canvas`는 오류를 반환하고, 내장되거나 발견된 GPUI 번들이 없는 빌드는 `DUI_GPUI_WEB_DIR`이 빌드된 번들을 가리킬 때까지 사용할 수 있는 뷰어 자산이 없다고 알린다. [GPUI 빌드 안내](render-gpui.md#serve-a-saved-run)를 본다.

데스크톱에서는 `dui desktop`(`apps/desktop`)이 공유 `dui-layout` 다중 루트 기하와 GPUI 페인터로 `expanded-model.json`을 렌더링하며, 확장 모델이 없으면 `source-model.json`으로 폴백한다. 창 안의 카드만 만든다. 창은 저장된 맵을 읽기 전에 먼저 열린다. 맵은 다른 스레드에서 읽고, 카드는 선택한 카드부터 맵의 순서대로 하나씩 짧은 단계로 나누어 그린다. 그때까지 카드는 회색이며 저장된 맵을 읽는 중인지 그릴 차례를 기다리는 중인지 표시한다. 글자가 들어가지 않을 만큼 작은 카드가 많으므로 창 위쪽의 한 줄이 모든 카드에 대해 같은 내용을 알린다. `--snapshot-out`은 창 안의 모든 카드를 기다리며, 2분 안에 그려지지 않은 카드가 있으면 그 화면의 이름을 담은 오류로 끝난다. 캡처 PNG는 선택적 검증 증거로만 남는다.

**로컬 Web 빌드 열기.** 앱을 빌드한 뒤 `dui map "$PROJECT"`를 실행한다. `dui serve "$RUN_DIR"` 또는 `dui open "$RUN_DIR"`로 저장한 실행을 연다. 데스크톱에서 같은 실행을 열려면 `dui desktop --run "$RUN_ID"`를 사용한다. 먼저 저장된 미리보기가 나타난다. `--server`를 쓸 때도 0.25초 뒤까지 미리보기가 남아 있는 카드는 페이지의 첫 화면이 그려질 때까지 “저장된 미리보기”라고 표시한다. 비어 있을 카드에는 그릴 차례를 기다린다고 표시한다. 이 말이 들어가지 않을 만큼 좁은 카드에는 더 짧은 말로 표시한다. dui가 이미 `current`로 세는 페이지도 마찬가지다. 원래 로컬 HTML 또는 TypeScript 프로젝트에 연결된 경우 뷰어가 선택한 화면을 현재 크기로 요청한다. 실행 서비스는 개발 서버를 시작하지 않고 빌드된 클라이언트를 오프라인으로 실행한다. WebAssembly 뷰어에서는 실행 입력만 있는 상태도 선택할 수 있다. 데스크톱은 저장된 기본 상태를 요청한다. GPUI는 공유 레이아웃이 계산한 위치에 결과 모델을 그린다.

로컬 매니페스트는 연결된 실행에 `builtExecution`을 설정한다. `/api/live`는 로딩, 실패, 오래된 빌드 또는 번호가 있는 결과를 알려 준다. `/api/live/model`은 결과가 현재 세대에 속하고 입력과 빌드 파일이 그대로인지 검사한다. 상태나 뷰포트를 바꾸거나 캐시에 있는 프로젝트를 다시 열면 저장된 미리보기에서 시작한다. 슬롯이나 목록 값을 직접 수정하면 그 미리보기를 유지한다. Git 작업 트리가 여러 개이면 실행 기록을 만든 작업 트리에서 빌드를 읽는다. 실행에 실패하거나 빌드가 오래되거나 작업 폴더와의 연결이 끊기면 두 뷰어 모두 저장된 미리보기와 사유를 표시하고 이전 실행 번호를 지운다. 입력이 다시 유효해지면 다음 결과를 표시할 수 있다. 새로 빌드한 뒤에는 `dui map`을 다시 실행한다. 원래 프로젝트와 분리된 복사본은 로컬 실행을 시작할 수 없다. 세 뷰어 명령에서 `--no-execute`를 사용하면 정적 미리보기만 표시한다. `--server`와 함께 사용하면 종료 코드 2를 반환한다.

**연속 저장.** `--server`로 연 페이지는 서버 메시지를 도착 순서대로 처리한다. dui가 화면을 내보내기 전에 새 메시지가 도착하면 그 화면을 보류한다. 다음 변경이 보류한 화면을 대체한다. 같은 페이지에서 다음 메시지가 화면을 바꾸지 않았다면 보류한 화면을 확정할 수 있다. 페이지를 다시 열면 이전 확인 이력을 버린다. dui가 그리는 속도보다 저장이 빠르게 이어져도 화면을 끝없이 보류하지는 않는다. 결과를 3초 동안 보류했으면 완성된 것 중 가장 새로운 화면을 이전 화면이라는 표시와 함께 보여 준다. 시간은 처음 보류한 결과부터 재며 새로 저장해도 다시 시작하지 않는다. 화면의 `times`에 있는 `updates`는 그 화면이 보여 주는 마지막 서버 메시지와 그 뒤에 온 메시지 수를 알려 준다. 메시지 번호는 페이지를 연 뒤부터 센다. dui는 이런 화면을 만든 입력을 받아들이지 않으므로, 그 화면 때문에 무엇도 최신으로 표시되지 않는다. 서버가 파일을 거부한 페이지는 두 저장이 섞일 수 있어 이렇게 보여 주지 않는다. 여는 동안 2초 넘게 계산하는 페이지는 새 저장이 오면 끝낸다. 몇 초마다 저장해도 페이지마다 그리기 전에 끝나지 않도록, 그다음 페이지는 끝까지 진행한다. 그 화면은 이전 화면으로 표시해 보여 주며, 모든 파일이 한 번의 저장에서 나왔을 수 있을 때만 그렇게 한다. dui는 페이지가 불러온 내용을 페이지를 열기 전과 그린 뒤에 서버가 답한 내용과 비교한다. 파일을 불러온 뒤 페이지가 서버의 메시지를 받기 전에 저장이 있을 수도 있고, 페이지는 이 저장을 전달받지 못한다. 이때 페이지는 이전 화면이라는 표시와 함께 열린 채로 있다가, 그런 파일을 모두 다른 버전으로 읽으면 최신이 된다. 이름을 적은 스크립트와 스타일시트의 버전만 다른 파일이나 문서는 여기에 들지 않는다. 2초 동안 아무것도 오지 않으면 dui가 새 페이지를 연다. 갱신이 실패하면 마지막으로 성공한 화면을 유지한다. 데스크톱 뷰어는 GPUI가 현재 실행과 뷰포트에서 선택한 카드를 그렸을 때만 그리기 시점을 기록한다.

**같은 말을 되풀이하는 서버.** 서버 메시지 하나가 다른 화면도 바꾸는지 알기 위해 dui는 그 화면들이 불러온 파일을 서버에 요청한다. 많은 서버는 이런 요청이 있을 때마다 열려 있는 모든 페이지에 메시지를 보낸다. `next dev`는 방금 렌더링한 문서를 알리고, Vite는 컴파일되지 않는 파일의 오류를 다시 보낸다. 같은 열린 페이지가 이미 받은 값만 담고(묶음과 순서는 달라도 된다) 페이지도 바꾸지 않는 메시지는 바로 새 확인을 시작하지 않으며 다른 화면을 기다리게 하지도 않는다. 서버가 저장을 같은 말로 알릴 수도 있으므로 dui는 약 5초 안에 모든 화면을 한 번 더 확인한다. 페이지가 처음 받는 값이 든 메시지는 바로 확인을 시작한다. 연결되지 않는 WebSocket은 환경의 상태이며 페이지의 오류가 아니다. 페이지는 연결이 실패했다는 것을 전달받는다. 그 뒤 페이지가 같은 주소에 다시 연결하면 dui는 1초를 기다리고, 실패할 때마다 두 배씩 늘려 최대 4초까지 기다린다. 나중에 시작한 백엔드도 그 시간 안에 찾는다. 그동안 그 연결은 아직 연결 중인 것으로 본다. 페이지는 쉬는 상태가 되고 다른 화면은 계속 불러온다.

**서버가 처음 보내는 메시지.** 페이지는 프레임워크가 시작되기 전에 서버를 기다릴 수 있다. 예를 들어 `next dev`는 페이지에 필요한 데이터의 마지막 부분을 업데이트용 연결로 보낸다. 그래서 서버에 연결하는 페이지는 dui가 그리거나 클릭하기 전에 첫 메시지들을 처리한다. 서버가 50 ms 동안 아무것도 보내지 않으면 끝난다. 메시지를 끝없이 보내는 서버도 있으므로 모두 합쳐 최대 1 s만 기다리고, 메시지 묶음을 최대 8개까지 처리한다. 그 뒤에 오는 메시지는 열린 페이지가 받는다. 연결이 없는 페이지는 기다리지 않는다. 페이지가 직접 보내는 요청에는 여전히 서버의 응답이 오지 않는다.

**요청마다 서버가 새로 쓰는 문서**(예: id나 시각이 든 문서). dui는 바뀐 문서를 두 번 요청한다. 두 답의 형태가 같으면 서로 다른 단어는 요청에 속한 것이다. 나머지 단어는 화면이 불러온 문서와 비교한다. 저장 뒤에 그런 단어가 하나라도 다르면, 열려 있지 않은 그 화면을 다시 그린다. 같은 저장으로 스타일시트도 바뀌었다면, 이전 문서에 새 스타일을 입힌 그림만으로는 카드가 `current`가 되지 않는다. 먼저 페이지를 다시 불러온다. 두 답의 형태가 다르거나 요청이 바꾸는 자리에 다른 종류의 단어가 있으면 카드에 `Maybe old: source is newer`와 이유가 나오고, 화면을 한 번 다시 그린다. dui가 저장을 보지 못했다면 git이 무시하는 파일이 바뀌었거나 페이지의 시계가 움직인 것일 수 있다. 이때 dui는 첫 답을 받고 1초가 넘게 지난 뒤 그 문서를 한 번 더 요청한다. 그사이에 달라진 단어도 요청에 속한다. 그래도 다른 단어가 있으면 화면을 한 번 다시 그린다. dui가 다음 저장을 보기 전에 같은 일이 또 생기면 그림은 그대로 두고, 카드에 `Maybe old: source is newer`와 함께 파일이 바뀌었는지 알 수 없다는 이유를 표시한다. 파일에서 온 글이 서버가 요청마다 새로 쓰는 자리에 있거나 답의 형태가 서로 다르면, git이 무시하는 파일의 변경은 알아낼 수 없다. 인라인 스크립트에서 요청에 속한 단어 옆의 숫자가 커졌고 그런 모든 문서에서 이름과 값이 같으면, 그것은 서버가 세는 값이며 변경이 아니다. `next dev`가 저장을 이렇게 센다. 알아낼 수 없는 경우가 두 가지 있다. 서버가 요청마다 자기 단어를 쓰는 바로 그 자리에서 소스의 단어가 같은 종류의 단어로 바뀐 경우와, 커진 소스의 숫자가 모든 페이지의 인라인 스크립트에만 있는 경우다. 클라이언트 컴포넌트가 클릭한 뒤에야 보여 주는 값이 그런 예다. dui는 프로젝트의 git 저장소에 있는 파일로 저장을 알아내므로, 저장소가 없는 프로젝트에서는 모든 저장을 dui가 보지 못한 저장으로 다룬다.

**서버 메시지를 받은 뒤 저장된 클릭을 확인하는 방법.** dui는 저장된 동작을 한 번 다시 실행하고 입력, 단계별 결과와 마지막 화면을 확인한다. 연결 ID만 달라진 것으로 보이면 한 번 더 실행한다. 첫 번째나 두 번째 재실행 직전에 서버가 새 변경을 알리면 dui는 대조를 한 번 미룰 수 있다. 그 뒤에는 알림이 더 와도 다음 대조를 끝까지 진행한다. ID는 요청마다 달라야 하고, 문서에 한 번만 나타나야 하며, 갱신 연결에 쓰인 ID와 같아야 한다. 주소가 바뀌지 않는 두 클릭 사이에도 ID가 든 스크립트는 계속 숨겨져 있어야 한다. 이 조건을 충족하고 나머지 근거가 모두 일치하면 카드는 같은 그림을 유지하며 `current`로 남는다. 클릭 처리기가 바뀌어 결과가 달라지거나 비교 결과를 확인할 수 없으면 페이지를 다시 연다.

재생을 마친 뒤 서버 메시지가 오면 dui는 문서를 다시 스크롤하지 않고 페이지가 메시지를 처리하도록 한다. 페이지 자체의 스크롤은 계속 동작한다. 새로 재생할 때는 뷰포트 검사까지 전체 절차를 거친다.

한 번 클릭한 뒤 같은 화면에 머무르면 첫 그림을 그린 후 페이지를 계속 열어 두는 단계에서도 같은 검사를 한다. dui는 문서 해시를 대조할 때까지 원래 응답을 보관한다. 연결 ID만 바뀐 경우에는 기록한 동작이 일치하고 서로 다른 ID로 세 번 불러온 페이지의 나머지 내용이 같아야 첫 그림을 유지한다. 페이지가 결과를 알리기 전에 변경을 되돌리면 입력과 최종 화면이 같은지 확인한 뒤 동작을 다시 실행한다. 시간 초과와 오류는 계속 뷰어에 전달한다.

**페이지가 열리는 중에 파일이 바뀔 때.** dui가 파일 변경을 감지하기 전에 페이지에 새로 빌드한 글꼴이 보일 수 있다. 프로젝트 폴더를 감시할 때는 페이지가 열린 뒤 시작되는 다음 정기 파일 검사가 끝날 때까지 다른 화면의 대조를 미룰 수 있다. 그림은 계속 보이며 파일 검사 횟수는 늘지 않는다. 새 요청은 먼저 처리할 수 있다. 대조 중이나 그 뒤에 저장했을 가능성이 있으면 다시 대조한다. 앞서 받은 서버 알림만으로는 이후에 저장한 내용까지 확인할 수 없다. 대조 중에 화면을 전환하면 이전 대조에서 늦게 온 응답은 버리고, 새 페이지의 첫 알림을 다음 대조에 함께 반영할 수 있다. 파일을 감시할 때는 새 페이지가 알림 수신을 시작하거나 종료할 때까지 최대 10초 기다린다. 로드 중인 다른 화면은 먼저 처리할 수 있다.

**바뀐 것이 없을 때.** 모든 카드가 멈춘 뒤에는 서버가 메시지를 보내거나, 소스 파일이 저장되거나, 사용자가 "Try again"을 선택할 때까지 dui는 서버에 아무 요청도 보내지 않는다. 예외가 하나 있다. 열린 페이지가 끝났고 유지할 수 없었다면 dui는 서버에 다른 버전이 있는지 1초마다 묻는다. 서버가 페이지를 거부한 카드에도 이 규칙이 적용된다. 메시지나 저장이 있을 때마다 그 카드를 다시 시도한다. 서버가 페이지의 연결을 거부한 것은 메시지가 아니다. 요청마다 같은 메시지를 되풀이하는 서버도 있다. git 저장소에서는 dui가 파일 저장을 직접 확인하므로, dui가 요청하는 동안이나 그 뒤 1초 안에 온 메시지는 답으로 본다. 첫 답이 온 뒤 5초 이상 지나고 그림을 기다리는 다른 화면이 없을 때, 그런 답 전체에 대해 화면을 한 번만 더 확인한다. 다른 화면이 아직 기다리고 있으면 30초 뒤에 확인한다. 생성된 파일처럼 git이 무시하는 파일의 변경은 그런 답에 가려질 수 있다. 그러면 해당 카드는 그 확인 때까지 이전 그림과 함께 `current`로 남는다. 그 확인은 서버가 요청마다 새로 쓰는 문서의 변경도 찾아낸다. 다만 위에서 말한, 변경을 알아낼 수 없는 자리는 예외다. 그런 경우 카드는 계속 `current`로 남는다. 확인할 때마다 새 내용이 담긴 메시지가 오면 그다음 확인은 10초, 20초처럼 점점 늦어지며, 최대 약 10분이다. 시계가 있는 페이지처럼 열린 페이지가 메시지 없이 다시 그려질 때도 같다. dui는 매번 더 오래 기다린 뒤에 다시 확인한다. 예를 들어 `next dev`는 맵이 채워지는 동안 처음 열린 페이지마다 그 이름을 알린다. 파일이 저장된 뒤 10초 안에 새 내용이 담긴 메시지가 오면 그 파일에 관한 것일 수 있으므로 바로 확인한다. 그 밖의 프로젝트에서는 어떤 메시지든 저장일 수 있으므로 화면을 다시 확인한다.

**서버가 거부한 열린 페이지.** 서버가 열린 화면의 문서에 오류로 답하면, dui는 이유가 있을 때만 그 문서를 다시 요청한다. 파일이 저장되거나 서버가 메시지를 보내면 바로 요청하고, 서버가 아직 빌드 중일 수 있으므로 약 10초 안에 최대 세 번 더 요청한다. 그 뒤에는 쉰다. 서버가 다시 시작되는 것을 알아내기 위해 dui는 서버의 포트에 연결했다가 요청 없이 닫는다. 이 확인은 많아야 5초마다 한 번이다. 닫혀 있던 포트가 다시 열리면 dui가 페이지를 요청한다. 두 확인 사이에 끝난 재시작은 알아내지 못한다. 데이터베이스가 다시 실행되는 것처럼 저장된 파일이 없는 수리는 화면의 상세 정보에서 `Try again`을 누르거나 다른 화면을 열었다가 돌아온 뒤에 보인다. git 저장소 밖에서는 dui가 파일 저장을 보지 못한다. 그때는 1초, 2초, 4초, 8초, 16초 뒤에 요청하고 쉬며, 카드가 이 사실을 알린다. `/api/live`는 이런 화면을 `refused`로 표시한다.

**컴파일 오류를 고쳤을 때.** 스타일시트가 갱신되면 열린 페이지가 이전 스크립트를 계속 실행하는데도 오류 표시가 사라질 수 있다. dui는 다음 그림을 채택하기 전에 오류에 나온 스크립트 중 페이지가 읽은 것을 서버와 대조한다. 빠진 변경이 확인되면 페이지를 다시 열고 새 그림이 도착할 때까지 이전 그림이 오래되었다고 표시한다.

**업데이트를 잠깐만 보관하는 서버.** `ng serve`는 저장한 컴포넌트의 새 템플릿을 누군가 문서를 요청할 때까지만 보관하고, 그 뒤에는 빈 응답을 보낸다. 그러면 개발자의 브라우저도 그 저장을 놓친다. 그래서 프로젝트 폴더나 그 상위 폴더에 `angular.json`이 있거나 페이지가 `/@ng/component` 주소를 불러온 적이 있으면 dui는 서버가 1초 동안 조용할 때까지 문서를 요청하지 않는다. 소스 파일을 저장한 뒤 서버의 다음 메시지가 올 때까지도 요청하지 않는다. 이 대기는 최대 10초이므로 그보다 긴 빌드는 보호되지 않는다. 이때 페이지 프로세스는 문서를 직접 요청하지 않고 dui가 방금 읽은 문서를 받는다. 그동안 다른 화면은 `loading`으로 표시되고 그 뒤에 갱신된다. 저장을 알리는 메시지가 왔는데 열린 페이지가 그대로라면 업데이트가 이미 사라졌을 수 있다. 이때 화면은 `loading`으로 표시되고, dui는 페이지를 한 번 더 열어 서버의 현재 내용을 확인한다.

**시간 제한을 넘은 화면.** 따라가는 화면의 페이지는 프로세서 시간을 10초까지 쓸 수 있다. 느리거나 바쁜 컴퓨터에서는 시간이 더 필요할 수 있고, 끝나지 않는 스크립트는 항상 제한을 넘는다. dui는 둘을 구별할 수 없다. 이때 카드에 `Over time limit: try again`과 두 가지 원인이 함께 나온다. 마지막 그림이나 저장된 미리보기가 남으며, 이유의 첫 줄이 둘 중 무엇인지 알린다. `Old picture, from an earlier run.` 또는 `Saved preview, not the running page.`이다. 모든 크기가 반영되지 않은 그림만 있었다면 그 줄은 `Not final: a part is missing.`이다. 크기가 서로 맞지 않은 완성된 그림이면 `Not final: sizes disagree.`이다. 화면의 상세 정보에 있는 `Try again` 버튼은 같은 제한으로 페이지를 한 번 더 연다. 제한에 도달한 다른 화면을 선택해도 그 화면을 다시 연다. `/api/live`는 실패한 화면이 도달한 제한을 `timeLimitMs`로 알려 준다. 쿼리의 `tries=N`을 전보다 하나 늘리면 다시 시도한다. 저장이 없으면 dui는 이런 페이지를 스스로 다시 열지 않으며, 메모리 한도를 넘은 페이지도 마찬가지다. 프로젝트의 파일이 저장되거나 페이지가 불러온 스크립트나 스타일시트의 다른 버전이 서버에 있으면 다시 연다. 문서의 글만 달라진 것은 이유가 되지 않는다. 많은 개발 서버가 문서마다 새로운 값을 써넣기 때문이다.

**측정한 크기가 일치하지 않을 때.** 완성된 그림이라도 페이지의 스크립트가 물은 크기가 실행마다 끝까지 맞지 않은 것일 수 있습니다. 이 그림은 이전 그림을 대신하지만, 크기가 맞는 그림이 나올 때까지 카드에 그 이유와 함께 `Not final: sizes disagree`를 표시합니다. 좁은 카드에는 앞부분만 보이므로 이유는 짧은 두 줄, `Its scripts read other sizes.`와 `It stays until the next save.`로 시작합니다. 오류를 기록하고 고쳐질 때까지 열려 있는 페이지도 마찬가지입니다. 이 그림의 `times`에는 `partial: true`가 기록되며 상태는 `current`가 되지 않습니다.

**열린 채로 둘 수 없는 페이지.** 열린 페이지는 서버 메시지 하나에 허용된 것보다 많은 레이아웃을 요구하거나, 전달받은 크기와 맞지 않는 내용을 그릴 수 있다. 그러면 dui는 페이지를 새로 연다. 새 페이지가 같은 이유로 끝나고 서버의 파일도 그대로이면 dui는 세 번째 페이지를 열지 않는다. 카드는 마지막으로 완성된 그림을 이전 그림으로 표시해 유지하고 이유를 알려 준다: "the page cannot be kept open: …; it is opened again after a change". 새 id가 들어간 문서처럼 서버가 응답할 때마다 달라지는 텍스트는 다른 파일로 보지 않는다. 그 뒤로 dui는 서버에 아무것도 요청하지 않는다. 일부 서버는 요청이 올 때마다 개발자가 열어 둔 페이지에 알리기 때문이다. 서버에 없는 페이지만은 예외로, 다른 없는 페이지처럼 약 1분간 간격을 늘려 가며 다시 요청한다. 프로젝트의 파일이 저장되거나, 다른 창에 열린 페이지가 서버에서 새로운 소식을 들으면 페이지를 다시 연다. dui가 서버에 요청하는 동안 들은 소식은 dui에 대한 응답일 수도 있다. 그때 dui는 페이지의 파일을 다시 확인하고, 바뀐 파일이 있으면 페이지를 연다. 확인할 때마다 서버가 새로운 소식을 전하면 다음 확인까지의 간격은 1초에서 두 배씩 늘어나 최대 16초가 된다. git 저장소 밖에서는 dui가 저장된 파일을 볼 수 없다. 그때는 페이지의 스크립트와 스타일시트만 점점 드물게 요청하고, 문서는 요청하지 않는다. 저장소 안에서도 무시되는 생성 파일처럼 git이 보여 주지 않는 변경은, 다른 창에 열린 페이지가 그 소식을 들을 때만 페이지를 다시 연다.

**주소에 매개변수가 있는 화면.** `--server`를 쓰면 dui는 선택한 상태가 정한 주소로 이런 화면을 연다. 정한 주소가 없으면 같은 서버에서 이미 읽은 문서를 지도 순서로 살핀다. 문서 순서상 처음 일치하는 링크에서 쿼리와 프래그먼트를 뺀 경로를 쓰고 검사 패널에 출처 페이지를 표시한다. 여러 선택적 나머지 경로 패턴이 한 디렉터리를 공유하면 지도에서 첫 번째 패턴만 디렉터리 자체의 링크를 쓴다. 나머지는 값이 있는 링크를 쓴다. 패턴마다 카드 한 장을 유지하며 링크를 찾기 위한 요청은 보내지 않는다. 일치하는 링크가 없으면 각 매개변수를 `mock`으로 채운다. `/tag/:tag`는 `/tag/mock`으로 열린다. 이때 브라우저 뷰어의 캡션에 `mock data`가 표시되고 Inspect 탭에 그 주소가 나온다. `dui desktop`에서는 카드의 배지에 `목 데이터`가 표시된다. 뒤에 오는 세그먼트 수가 정해지지 않은 주소에 세그먼트가 하나 이상 필요하면 `mock` 세그먼트 하나를 넣는다. `/docs` 아래의 Next.js 페이지 `[...slug]`는 `/docs/mock`으로 열린다. 그 부분이 비어 있어도 되면 dui는 그 부분을 빼고 열며, 이때는 목 데이터가 아니다. 다만 그 짧은 주소가 다른 화면의 주소이면 `mock`을 넣는다.

**서버에 없는 페이지.** 서버가 상태 코드 404와 HTML 페이지로 답하면 dui는 브라우저처럼 그 페이지를 그린다. 이때 브라우저 뷰어의 캡션에 `not found`가, `dui desktop`의 배지에 `찾을 수 없음`이 표시되고, 두 뷰어의 인스펙터에 주소와 상태 코드가 나온다. 앱 자체의 `/404` 화면이나 `/dashboard/*not-found` 같은 라우트에서는 이 페이지가 맞는 화면이다. `/tag/:tag` 같은 콘텐츠 라우트에서는 그 라우트의 화면이 아니다. dui는 이 페이지를 보여 주는 동안 약 1분간 간격을 늘려 가며 서버에 페이지를 다시 요청하고, 서버에 페이지가 생기면 바로 실제 페이지를 연다. 그 뒤에는 파일을 저장하거나 서버가 메시지를 보내거나 화면을 다시 선택했을 때만 다시 요청한다. dui가 페이지를 요청하는 동안이나 그 뒤 1초 안에 온 메시지는 dui에 대한 답으로 보며, 이 때문에 1분간의 요청을 다시 시작하지 않는다. HTML 페이지가 없는 404와 500 같은 다른 오류 상태 코드에서는 여전히 그림이 나오지 않는다. 서버가 "찾을 수 없음" 페이지를 상태 코드 200으로 보낼 수도 있다. dui는 그런 페이지를 다른 페이지와 구별할 수 없으므로 카드에 `not found`가 표시되지 않는다.

**dui가 따라갈 수 없는 서버.** dui는 프로젝트의 어떤 파일이 화면으로 이어지는지 알아야 한다. 프로젝트에서 진입 파일을 찾지 못하거나 프로젝트 폴더가 없으면 두 뷰어 모두 저장된 미리보기를 유지하고, 모든 카드 위에 이유를 표시하며, 현재 페이지를 요청하지 않는다. 다른 알림처럼, 글자를 넣기에 너무 작은 카드는 확대하면 이유를 보여 준다. `dui serve`의 실행 목록에서 이런 실행은 `cannotFollow`에 이유가 있고 `liveAvailable`은 `false`이며 `followsServer`는 없다. Angular 프로젝트의 지도에는 라우트가 있고 진입 파일은 없다. 이때 dui는 저장할 때마다 라우트를 다시 읽고 각 라우트를 서버에서 연다. 그래서 새 라우트에도 카드가 생긴다.

**추적 중인 페이지가 직접 보내는 요청.** 애플리케이션이 `fetch`나 `XMLHttpRequest`로 보내는 요청은 실행 중인 서버로 가지 않는다. 그 서버가 요청을 실제 백엔드로 넘길 수 있기 때문이다. 서버의 변경 알림을 적용하는 동안 페이지가 요청하는 것만 서버로 간다. 번역 파일처럼 애플리케이션의 `public` 폴더에 있는 파일을 `GET`으로 요청하면 디스크의 그 파일로 답한다. 그 밖의 요청은 모두 대기하므로 화면에는 백엔드를 기다리는 동안 그리는 모습이 나온다. 이름이 다른 공개 폴더와 기본 경로 아래에 있는 애플리케이션은 아직 인식하지 못하며, 그 요청도 대기한다.

**시간대.** `--server`를 쓰면 페이지는 서버와 브라우저처럼 컴퓨터의 시간대를 쓰며, 결과에 그 시간대를 기록한다. 열린 페이지는 시작할 때의 시간대를 유지한다. 컴퓨터의 시간대를 바꾼 뒤에는 `dui`를 다시 시작한다. `--server`가 없으면 페이지는 UTC로 실행된다.

**시각.** `--server`를 쓰면 페이지의 시계는 문서를 가져온 응답의 `Date`에 멈춰 있으며, 결과에 그 시각을 기록한다. 그래서 페이지와 서버가 같은 날짜를 쓴다. 응답에 읽을 수 있는 `Date`가 없으면 dui가 응답을 받은 시각을 쓴다. 페이지가 쉬는 동안 시계는 가지 않는다. 타이머와 애니메이션은 이 시각에서 시작한다. dui가 보여 주는 화면은 언제나 자기 문서의 시각을 쓴다. 서버가 메시지를 보낸 뒤 표시된 그림이 아직 맞는지 확인하는 실행은 그 그림의 시각을 쓰며, 그 결과를 화면에 보여 주지 않는다. 예외가 하나 있다. 열어 둘 페이지의 크기가 그림과 다르면 dui는 그 그림의 시각으로 페이지를 한 번 더 연다. 그러지 않으면 초가 들어간 글의 크기를 재는 페이지는 문서마다 시각이 늦어지므로 끝내 안정되지 않는다. 이런 시도는 그림 하나에 한 번뿐이다. 이번에도 크기가 다르거나 그림에 없던 오류가 나면 그림은 그대로 두고 카드에 이유를 표시한다. 저장한 뒤에는 다시 페이지 자기 문서의 시각을 쓴다. 같은 문서가 바뀌지 않은 채 다시 오면 처음 시각을 유지하므로, dui가 다시 불러왔다는 이유만으로 다른 그림이 되지 않는다. 한 번의 탐색(`--explore`)에 속한 실행은 모두 첫 실행의 시각을 쓴다. 저장한 뒤 일부 경로를 그대로 두고 이어 갈 때도 같으므로, 서버가 쓴 글이 시계보다 몇 초 늦을 수 있다. 저장된 경로를 재생할 때는 기록된 시각을 쓰지만 문서는 서버에 새로 요청한다. 서버가 문서에 시각을 쓰면 나중에 재생할 때 둘이 서로 맞지 않는다([#3362](https://github.com/de-novo/dui/issues/3362)). `--server`가 없으면 시계는 2025-01-01T00:00:00Z에 멈춰 있다.

**빌드가 없는 Next.js.** `--server`를 쓰면 모든 페이지를 실행 중인 서버에서만 받으므로 프로덕션 빌드가 필요 없다. `next dev`만 실행한 Next.js 앱도 화면을 표시하고, 오래된 빌드가 있는 앱은 서버가 현재 보내는 화면을 표시한다. `--server`가 없으면 `next build`가 만든 결과를 그린다.

**`dui map` 뒤에 빌드된 글꼴.** 개발 서버는 누군가 페이지를 요청할 때에야 앱의 글꼴 파일을 쓰기도 한다. 그러면 저장된 실행에는 그 파일의 사본이 없고 모델에 글꼴 이름이 없을 수도 있다. `--server`를 쓰면 페이지의 글꼴은 그 페이지가 불러온 빌드된 스타일시트에서 나온다. dui는 빌드 폴더에서 이 스타일시트를 SHA-256으로 찾으므로 이전 빌드가 남긴 파일은 쓰지 않는다. 글꼴은 스타일시트에 적힌 경로로 프로젝트에서 읽고 크기와 SHA-256을 확인한다. 이 글꼴로 페이지의 글자를 재고 두 뷰어에 파일을 제공한다. 저장된 실행은 바뀌지 않는다. 프로젝트의 파일에는 없고 서버에만 있는 글꼴은 읽지 않는다. dui가 열어 두는 페이지가 서버의 알림을 받기 시작하면, dui는 프로젝트에 그림에 쓰인 것과 다른 글꼴이 생겼는지 디스크에서 한 번 확인하고, 생겼으면 페이지를 다시 연다. 이 확인을 위해 서버에 요청하지는 않는다.

두 뷰어는 추적 중인 화면마다 `paintSequence`를 기록한다. 처음으로 완전히 그린 화면을 1로 세고, 이후 다른 번호의 화면을 완전히 그릴 때마다 1씩 늘린다. 이전 번호로 돌아갈 때도 센다. 창에서 사라졌다가 같은 번호를 다시 그리면 값이 유지된다. 화면의 실시간 기록을 지우면 값이 초기화된다. 이 값을 `painted` 및 해당 번호의 모델과 대조해 관측 사이에 다른 화면이 표시됐는지 확인한다.

실행을 추적하는 동안 `dui desktop --snapshot-out`은 `pictures`의 각 항목에 `liveCard`를 기록한다. 해당 프레임에서 그린 선택 카드의 정보다. `screen`, `number`, `condition`, `paintSequence`를 `live` 행과 대조하고 `painted`와 `number`가 같은지 확인한다. 갱신이 실패하면 이전 카드가 계속 보일 수 있다. 그 카드의 `viewport`, `model`, `report`, `unverified`로 그리기 결과를 확인한다. 미리보기이거나 카드가 가려지거나 교체된 경우, 또는 보고서가 없으면 `liveCard: null`로 기록한다. 이 값으로는 그리기에 문제가 없다고 판단할 수 없다. `summary.modelCards`는 계속 저장된 모델을 집계한다.

오프라인 검증에는 `dui desktop --draw-cards LIST`를 사용한다. 각 줄은 실제 탭으로 구분한 `MODEL<TAB>OUT.png<TAB>WIDTH<TAB>HEIGHT` 형식이다. 전체 모델을 먼저 검증하고 첫 번째 컴포넌트를 참조하는 첫 화면으로 해당 컴포넌트를 그린다. 참조하는 화면이 없으면 모델을 그대로 두고 데스크톱에서 임시 조회 항목을 사용한다. 명령이 성공해도 각 `OUT.png.json`에 `error`가 있는지 확인한다. 그리기에 성공하면 데스크톱 카드 경로가 검증된다. 저장된 실행과 WebAssembly 뷰어는 각각 별도로 검증한다.

<a id="plain-archive-memory"></a>

**일반 아카이브의 메모리 관리.** 뷰어는 이미지와 글꼴을 읽은 뒤 아카이브의 레이아웃을 계산하기 전에 메모리 사용량을 확인한다. 사용량이 1 GiB 한도의 절반을 넘으면 각 뷰포트의 컴포넌트를 개별 압축한다. 검증한 문서 메타데이터와 소스 링크, 조작 항목은 유지한다. 화면을 선택하면 해당 뷰포트의 컴포넌트만 다시 열고 기존 그림보다 먼저 그린다. 압축에 실패하면 원본 컴포넌트를 메모리에 남긴다. 누락된 컴포넌트는 누락 상태로 둔다. 스타일을 공유하는 아카이브는 기존처럼 압축한 문서를 보관한다.

뷰포트를 바꿀 때 새 그림을 그리는 동안 이전 그림이 보일 수 있다. 데모 검사는 `selection.waiting`이 `false`가 되어야 선택한 화면을 집계한다. [메모리 테스트](../../adapters/render-gpui/tests/plain_memory.rs)는 다시 연 각 화면의 레이아웃을 처음부터 읽어 그린 결과와 비교한다.

로컬 뷰어는 본문을 읽기 전에 모든 요청을 검사한다. `Host`가 없거나 서버 수신 주소 또는 같은 포트의 `localhost`와 일치하지 않으면 HTTP 403을 반환한다. 네이티브 클라이언트는 브라우저 메타데이터를 생략할 수 있다. `Sec-Fetch-Site: cross-site` 요청도 HTTP 403을 반환한다. 단, `GET /`으로 최상위 문서를 열거나 `/archive/` 아래 내용 해시로 식별하는 스냅샷 이미지나 글꼴을 GET으로 가져올 때는 허용한다. 이 자산은 샌드박스 스냅샷을 위해 `Access-Control-Allow-Origin: *`를 유지한다.

GPUI 클라이언트는 `/archive/runs.json` 배열을 읽는다. 각 항목은 안정적인 실행 키, 프로젝트, 버전, 상대 `archive` 경로(`<key>/graph.json`)를 갖는다. 그래프의 `expandedModel`, `sourceModel`, 선택적 `sourceInputs`는 `/archive/<key>/` 아래에서 해석된다. 기존 `?run=<key>`와 `/archive/r/<key>/` 아카이브 경로도 계속 사용할 수 있다.

실행은 모든 화면의 확장 모델을 하나의 `expanded-model.json`에 보관한다. dui 서버가 보내는 그래프에서는 각 화면 노드가 대신 자기 모델 `screen-model-<n>.json`을 가리킨다. 서버는 저장된 파일을 한 번 읽어 각 컴포넌트가 시작하는 위치를 찾는다. 요청을 받으면 그 화면의 컴포넌트만 읽고, 스타일시트의 규칙과 그 규칙을 가리키는 참조는 빼며, 반복되는 스타일 선언은 한 번만 쓴다. 소스의 같은 위치에 작성된 다른 페이지의 링크는 남긴다. 디스크의 파일은 바뀌지 않으며 `expanded-model.json` 전체도 계속 제공한다. 뷰어는 보이는 화면을 먼저 요청하고 그다음 가까운 화면을 요청한다. 그때까지 카드에는 `Waiting for its saved page`라고 표시된다. 화면의 모델을 읽을 수 없으면 `source-model.json`을 시도한다. 두 경우에는 여전히 파일 전체를 읽는다. dui 서버가 없는 정적 호스트와 `viewportModels`를 지정한 실행이다([#3129](https://github.com/de-novo/dui/issues/3129)).

초기 아카이브 로드를 작게 유지하기 위해 `dui open`은 제공하는 `graph.json`의 `cells[]`에서 큰 인라인 `renderTree` 배열을 생략하고, 링크 앵커 기하(`href`와 `rect`)는 `linkAnchors`에 인라인으로 유지하며, 렌더 트리가 있는 각 셀에 `renderTreePath`(`render-trees/<index>.json`)와 `renderTreeCount`를 기록한다. 서버는 `/archive/<key>/render-trees/<index>.json`, `/archive/r/<key>/render-trees/<index>.json`, `/archive/render-trees/<index>.json` 경로에서 각 트리를 제공한다. 실행 키를 명시하면 불변 캐시를 사용할 수 있다. 기본 실행은 바뀔 수 있으므로 별칭에는 `Cache-Control: no-store`를 사용한다. GPUI는 아직 이 트리를 가져오지 않는다. 첫 카드 표시 시간은 아직 측정하지 않았다. 클라이언트가 `Accept-Encoding`에 `gzip`을 포함하고(`q=0`으로 거부하지 않을 때), 뷰어는 512바이트 이상의 JSON·HTML·JavaScript·CSS·WebAssembly·SVG 응답을 `Content-Encoding: gzip` 및 `Vary: Accept-Encoding` 헤더와 함께 압축한다. 인라인 `renderTree`를 유지하는 정적 Pages 아카이브는 계속 호환된다.

저장된 프로젝트에서는 매니페스트의 `comments` 필드가 `<key>/comments.json`으로 해석된다. 타임스탬프 보고서가 같은 프로젝트를 공유하면 `diffWith`가 직전 보고서의 키를 가리킨다. 서버는 이 상대 리뷰 멤버를 `/api/comments?run=<key>`와 `/api/diff?before=<before>&after=<key>&pixels=0`으로 리디렉션한다. 인스펙터는 둘 다 선택적 근거로 읽는다. 정적 Pages는 내보낸 파일을 읽으며 루프백 API가 필요 없다. 같은 항목에는 `"writableComments": true`가 붙는다. 해당 실행에 한해 GPUI Comments 탭은 `POST /api/comments`를 통한 네이티브 코멘트 입력란과 해결·재개 컨트롤을 추가한다. 뷰어는 탭이 보이는 동안 `/archive/runs.json`과 활성 실행의 코멘트를 폴링하며, 실행 목록이 바뀌면 `Archive updated · Reload`를 표시한다. `?compare=<beforeKey>`는 `/api/diff?before=<beforeKey>&after=<activeKey>&pixels=0`을 가져와 Diff 탭을 연다([계약](render-gpui.md#deep-links-and-live-comments)).

### 공통 화면 지도

**지도는 기본으로 브라우저를 띄우지 않는다 (2026-11-27 결정, 앞선 기본 캡처 결정을 대체. [절대 금지](../../AGENTS.md#never) 참고).** `dui map`은 화면·상태·폭을 캡처 없이 계획한다. 각 셀은 사유 `not-rendered`인 `unverified`로 남고 커버리지에 캡처로 세지 않는다. 리포트는 `planned`, `captured`, `verified` 개수를 제공한다. 검증 커버리지는 캡처된 렌더 가능 칸인 `capturedRenderable`을 분모로 한다. `renderable`은 계획한 모든 렌더 가능 칸을 세는 기존 호환 값이고, `attempted`는 `captured`의 기존 별칭이다. CLI 요약, 감사 출력, 뷰어는 이 분모를 캡처된 렌더 가능 칸으로 표시한다. 뷰어는 카드와 칸 상태에서 **캡처되지 않음**과 **캡처 후 미검증**을 구분한다. 링크 탐색은 도달한 페이지마다 앱 서버가 보내는 HTML을 스크립트 실행 없이 한 번 읽는다. 정적 산출물은 dui의 임시 프로세스 내 루프백 파일 서버가 제공하고 `--url`의 앱은 이미 실행 중이어야 한다. 기본 지도는 애플리케이션 명령이나 dev 서버를 시작하지 않는다. 그래서 스크립트만 추가하는 링크는 빠지고, `screenDiscovery.limitations`가 이를 알린다. Vite 앱의 화면은 라우터에서 온다. `--no-capture`는 기본값을 명시한다. `dui map . --capture`는 픽셀 검증을 위해 계획한 모든 셀을 캡처하므로, 뷰어는 저장된 PNG와 HTML 스냅샷을 보는 사람의 브라우저로 그리고 실행 중인 앱이 필요 없다. 실행 중인 앱에서 소스로 렌더링하는 일은 요청할 때만 한다. 캡처가 없는 카드는 **소스에서 렌더링**을 제공하고, 폭 미리보기와 반응형 미리보기는 열려 있는 동안 렌더링한다. 렌더 소유 프로세스는 마지막 세션 뒤 20초간 남는다. `dui run`과 `capture: true`를 명시한 MCP map 호출은 계획한 모든 셀을 캡처하며, 캡처 캐시 덕분에 바뀌지 않은 셀은 비용이 없다.

`dui map . --entry src/App.tsx`는 TSX 소스 모델에서 화면과 이동 관계를 추출한다. 아카이브에는 `source-model.json`, 뷰어 그래프, 소스 위치와 미해결 이동 정보가 저장된다. 서버, 앱 빌드, 브라우저 없이 실행된다. `dui.json`이 없으면 `src/App.tsx` 또는 `App.tsx` 중 유일한 후보를 자동 선택한다. 해당 후보가 없으면 프로젝트 루트와 `src/` 바로 아래의 TSX 모듈이 하나일 때 이를 선택한다. 픽셀 증거는 실행 가능한 앱에서 `dui map . --capture`로 수집한다. `source-model.json`, `source-inputs.json`, `graph.json`, `report.json`은 compact JSON이다. `dui show RUN_DIR FILE`로 그중 아무 파일이나 사람이 읽기 쉬운 형태로 출력할 수 있다.

라우트 탐색을 재현하려면 `npm ci --prefix fixtures/large-router`와 `dui map fixtures/large-router`를 차례로 실행한다. `screenDiscovery.routeExecution`, `source-model.json`의 소스 위치, `source-inputs.json`의 입력을 확인한다. 빌드 도구가 없거나 빌드가 중단되면 정적 결과와 사유가 남는다. 빌드 성공만으로는 픽셀 증거를 얻을 수 없다. 화면이 없는 맵은 뷰어에 이 사유를 표시한다. 주소는 있지만 컴포넌트를 찾지 못한 화면은 카드에 그 사유를 표시한다. 새로 복제한 저장소처럼 생성 파일 `routeTree.gen.ts`가 없는 TanStack Router 앱에는 화면이 나오지 않는다. dui는 라우트를 이 파일에서 읽고 프로젝트에는 아무것도 쓰지 않는다. 프로젝트의 빌드나 개발 서버를 한 번 실행한 뒤 다시 맵을 만든다.

Rust가 진입점과 라우터 연결을 계획한다. 같은 Vite 인스턴스에서 두 차례 빌드하는 사이에 동일한 `dui` 바이너리의 보조 프로세스가 첫 번째 빌드의 `.js.map` 파일을 하위 디렉터리 4단계까지 읽는다. 실제 경로가 프로젝트 안에 있고 `node_modules` 밖에 있는 모듈을 고른다. 같은 컴포넌트가 여러 모듈에 있으면 등록 순서를 보존한다. Rust WebAssembly 모듈은 프로젝트에 설치된 Vite를 호출하고 호스트 로캘에 따라 이름을 정렬한다. 같은 컴포넌트 객체와 지연 로더, 등록 내역, 탐색, 실패를 추적한다. 생성된 ECMAScript 모듈은 가져온 객체와 JavaScript 호출 스택을 전달해 소스 위치가 프로젝트를 가리키도록 한다. 이 빌드 경로는 아직 기존 TypeScript 패키지 탐색기에 의존한다. 격리된 워커는 두 번째 빌드가 완료된 번들만 실행한다. 두 빌드와 탐색이 CPU 시간 120초와 경과 시간 180초 한도를 공유한다. 플러그인에 컴파일러가 있으면 그 대부분을 쓴다. 코어가 8개인 서버에서 memos의 두 빌드는 두 번의 실행에서 CPU 시간 74초와 84초, 경과 시간 37초와 40초가 걸렸고, frigate의 두 빌드는 50초와 17초가 걸렸다. 여유 코어가 하나뿐인 컴퓨터에서는 CPU 시간만큼 걸리므로 경과 시간 한도가 CPU 한도보다 크다. 두 한도는 화면을 찾는 데만 쓴다. 화면 하나의 실행은 기존대로 CPU 시간 10초, 전체 60초 한도를 따른다. 탐색 한도는 맵당 32 MiB, 전체 128 MiB, 디렉터리 항목 100,000개, 소스 100,000개, 등록 목록 8 MiB다. 한도를 넘으면 계획 전체를 폐기한다.

라우트 검사, 프레임워크 목록 수집, GraphQL 응답 구조 검사에 같은 프로세스 실행기를 사용한다. 실행기는 두 출력 파이프가 닫히거나 실행 시간이 끝날 때까지 읽는다. 표준 출력이 64 MiB를 넘으면 `output-size-cap-exceeded`로 결과를 거부한다. 표준 오류가 1 MiB를 넘으면 마지막 빌드 오류를 확인할 수 있도록 처음과 끝의 512 KiB씩을 남기고 그 사이에 생략 표시를 넣는다.

라우트 검사는 `vite build`처럼 프로젝트 폴더에서 빌드한다. Tailwind CSS 3 같은 플러그인이 작업 디렉터리에서 설정을 찾기 때문이다. 빌드는 프로젝트에 아무것도 남기지 않는다. 플러그인이 `node:fs`로 쓰는 파일은 자식 Node 프로세스나 워커에서 쓰더라도 검사의 임시 폴더로 가고, 이후 같은 경로를 읽으면 그 파일이 나온다. 빌드만 생성하는 소스를 가져오는 import도 그 파일을 찾는다. 남은 한계는 다음과 같다. 플러그인이 시작한 네이티브 프로그램에는 적용되지 않는다. `import.meta.glob`은 빌드만 생성하는 소스를 찾지 못한다. 소스의 정적 분석도 그 파일을 보지 못하므로, 생성된 라우트 트리가 프로젝트에 없으면 지도에 라우트가 없다. 이때 지도는 그 파일의 이름을 알리고 프로젝트의 빌드나 개발 서버를 한 번 실행하라고 안내한다. Vite 자체는 번들한 설정을 `node_modules/.vite-temp`에 넣었다가 지운다.

내장 경로 탐색 모듈을 검증하려면 Rust `1.100.1`, `wasm32-unknown-unknown` 대상, `wasm-bindgen-cli 0.2.130`, Node `26`을 준비한다. `cargo run --locked -p dui-check --example route-bridge`로 생성한 바인딩과 모듈을 바이트 단위로 비교한다. `-- --test`를 붙이면 Rust 사례를 각각 새 Node 프로세스에서 실행한다. 모듈을 바꾼 뒤 생성 파일을 갱신할 때만 `-- --write`를 사용한다.

정적 HTML 사이트에서 `dui map .`은 먼저 문서에 명시된 링크를 따라갑니다. 루트 `index.html`의 canonical 링크 또는 `og:url`이 해당 사이트의 공개 루트 URL을 가리키면 링크가 없는 하위 디렉터리의 인덱스도 검사합니다. 문서 head의 직계 자식인 모든 URL 선언이 같은 HTTP(S) 출처를 가리키고 마지막 슬래시를 제외한 경로가 파일의 디렉터리와 일치해야 합니다. 정적 문서만 추가하며 이동 관계, 실제 배포 여부와 픽셀 일치는 추정하지 않습니다. 프레임워크가 명시한 진입점 목록의 범위는 유지합니다. 브라우저 없이 실행할 때 디렉터리 경로가 해당 `index.html`과 유일하게 일치하면 마지막 슬래시를 유지해 그 디렉터리를 기준으로 상대경로 에셋을 찾습니다.

추가 탐색에서는 숨김 디렉터리, 의존성 디렉터리, 심볼릭 링크와 ASCII 영문자, 숫자, 마침표, 하이픈, 밑줄 이외의 문자가 있는 경로를 건너뜁니다. 1 MiB를 넘는 후보 파일도 건너뜁니다. 디렉터리 항목이 16,384개를 넘거나 후보 HTML을 16 MiB 넘게 읽으면 기존 링크 탐색 결과를 유지하고 `static-page-inventory-limit`을 보고합니다.

자동 탐색은 루트의 로컬 `sitemap.xml` URL 목록을 1 MiB, XML 노드 65,536개까지 읽습니다. 목록에 루트가 있어야 하고 진입 문서가 밝힌 출처와 일치해야 합니다. dui는 URL을 요청하거나 사이트맵 색인을 따라가지 않습니다. DTD 처리를 끄고 경로가 모호하거나 대표 URL이 충돌하거나 새로고침으로 리디렉션하는 문서는 제외합니다. 목록의 `/a/`는 `a/index.html`에, `/a.html`은 `a.html`에 대응할 수 있습니다. `/a`는 `a`에 파일, 디렉터리, 링크가 없을 때만 `a.html`에 대응할 수 있습니다. 공통 루트 `og:url`만으로는 페이지를 식별할 수 없습니다. `static-sitemap-documents` 진단은 추가한 문서 수를 표시합니다. 경로는 로컬 파일을 따르며 공개 URL 별칭이나 탐색 연결을 추가하지 않습니다.

생략된 HTML 요소의 바이트 위치가 겹치면 중복 식별자에 일정한 규칙으로 접미사를 붙입니다. 원문 위치는 그대로 유지하고 링크는 해당 요소의 식별자를 참조합니다.

빌드된 클라이언트 모듈에는 `import.meta.url`로 웹 URL을 제공합니다. 인라인 모듈은 문서 기준 주소를 사용합니다. 같은 출처의 청크를 동적으로 가져올 때는 빌드 루트 안에 있는 로컬 파일을 사용할 수 있습니다. 네트워크 요청은 보내지 않습니다. CSS 이미지 URL은 파일명의 대소문자를 보존합니다. `file:` URL 등 지원하지 않는 이미지 참조는 해당 선언에서만 미확정으로 남기고 화면 모델은 유지합니다.

`--server`의 서버 주소는 출처를 지정합니다. 중첩 경로에서 문서의 진입 모듈을 불러오지 못하면 dui는 해시 경로로 다시 열어 결과 화면을 확인할 수 있습니다. 의존 모듈만 누락된 경우에는 이 재시도를 하지 않습니다.

이전 실행에서 해시 경로를 자동 선택했다면 리소스 입력이 바뀐 다음 실행은 처음 요청한 경로에서 시작합니다. 새 입력에 따라 결과가 달라질 수 있습니다. 리소스 확인 단계마다 `automaticHashRoute`와 `observedRoutingMode`를 별도로 기록합니다. 앞선 단계의 관측만으로 최종 도착 경로를 검증하지 않습니다. 직접 지정한 기준 URL이나 라우팅 방식은 계속 우선합니다.

SvelteKit의 서비스용 매니페스트는 정적 HTML로 생성한 페이지를 생략할 수 있습니다. 격리된 워커는 `prerendered_routes`에 있는 경로에 대해 같은 디렉터리의 `manifest-full.js`도 읽습니다. 두 매니페스트의 클라이언트 `start`와 `app` 항목이 모두 일치해야 합니다. 리프 인덱스가 있는 정적 페이지가 하나로 확정될 때만 목록에 추가합니다. 기존 서버 페이지가 우선합니다. 엔드포인트, 중복 후보, 매개변수 경로는 미확정으로 남습니다. `screenDiscovery.prerendered`에 근거와 추가 및 미확정 경로를 기록합니다. 화면이 실제로 보이는지는 별도로 검증합니다.

복원된 정적 경로는 빌드가 지정한 페이지 디렉터리 안에서 유일한 HTML 파일을 찾아 지도에 보관합니다. 루트는 `index.html`을 사용하고 다른 경로는 `path.html`과 `path/index.html` 중 하나만 존재해야 합니다. 문서당 8 MiB, 지도당 64 MiB로 제한합니다. `documentSha256`으로 경로와 보관된 바이트를 연결합니다. 문서가 누락되거나 중복되거나 한도를 넘거나 심볼릭 링크이거나 변경되면 실행을 미확정으로 남깁니다. 기본 재생에서는 해당 경로를 홈페이지나 서버 응답으로 대체하지 않습니다.

진입점을 명시하지 않으면 보관한 HTML이 클라이언트 스크립트를 결정합니다. 공용 매니페스트나 디렉터리에 하나뿐인 자바스크립트 파일로 덮어쓰지 않습니다. 해시를 확인한 문서가 인라인 일반 스크립트로 앱을 시작하면 해당 스크립트 실행 전부터 관찰합니다. 스크립트만 있던 컨테이너에 추가된 콘텐츠 요소는 같은 부모 아래에 남아 있어야 합니다. 앱이 경로 기반 방문 기록을 사용하고 정확히 같은 URL을 유지하며 프래그먼트 변경이나 해시 경로 기록 호출이 관찰되지 않으면 프래그먼트 이벤트 구독만으로 경로를 바꾸지 않습니다. 실제 리디렉션과 컴포넌트 표시가 충돌하는 경우는 여전히 검증에 실패합니다. 별도 모듈 진입점보다 먼저 실행되는 준비용 인라인 스크립트는 앱이 열린 근거로 사용하지 않습니다.

같은 워커에서 겹치는 모듈 그래프는 순서대로 연결합니다. 모듈 실행은 별도로 처리하므로 실행 중에 다른 모듈을 가져와 기다릴 수 있습니다. SVG 루트는 2D 좌표 계산용 점과 행렬을 독립적으로 생성할 수 있습니다. 이 연산은 문서를 측정하거나 픽셀 위치를 검증하지 않습니다.

최초 문서의 인라인 `@font-face`는 변경되지 않은 문서와 유일한 스타일 블록을 통해 소속을 확인할 수 있습니다. 문서 해시, 규칙의 정확한 바이트 범위, 기술자와 순서대로 나열한 로컬 글꼴 해시가 일치해야 합니다. 상대 URL은 변경되지 않은 문서 URL을, 루트 상대 URL은 빌드 결과를 제공하는 디렉터리를 기준으로 해석합니다. 기준 URL이 변경되었거나 파일이 없거나 해당 디렉터리를 벗어나는 경로는 근거로 사용하지 않습니다. 실행 후에도 해당 스타일시트가 요청한 뷰포트에서 화면에 적용되어야 합니다.

`--server`를 사용하고 자산 경로 접두사가 없으면 최초 응답의 `<style>`도 루트 기준 글꼴 URL 하나를 지정할 수 있습니다. 텍스트와 바이트 범위가 파서 입력과 같고, 문서의 기준 URL이 바뀌지 않았으며, 시트가 현재 뷰포트에 적용되어야 합니다. dui는 앱의 `public/` 아래에서 경로가 정확히 일치하는 파일만 확인합니다. `src/`를 검색하거나 서버에 글꼴을 요청하지 않습니다. 연결된 글꼴과 인라인 글꼴은 불러온 시트 순서를 따릅니다. 보관할 때 공유 파일은 한 번만 세고 교체된 글꼴은 12 MiB 한도에서 제외합니다. 이 확인만으로 개발 서버가 다시 쓴 URL에 어떤 바이트를 보내는지는 알 수 없습니다.

지도에서 빠진 원격 `@font-face`를 실행 화면에서 복원할 수 있습니다. 읽을 수 있는 활성 링크이거나, 활성 스타일시트 앞부분에서 절대 HTTPS URL로 조건 없이 불러온 `@import`여야 합니다. 셸은 스타일시트 해시를 확인하고 최종 스타일시트 URL을 기준으로 단일 글꼴 경로를 해석합니다. 기록된 HTTPS 응답이 익명 교차 출처 접근을 허용하고 지원하는 미디어 유형과 글꼴 형식 서명이 일치해야 합니다. 로컬 파일을 제공하기 전에 내용 해시를 검증합니다. 비활성 스타일시트, 조건부 가져오기, 출처가 모호한 목록은 근거로 쓰지 않습니다. 추가 네트워크 요청은 없습니다. 파일 형식을 확인해도 모든 글자 지원이나 정확한 글자 크기까지 보장하지는 않습니다.

캡처마다 썸네일 `thumb-IMAGE`도 생긴다. 폭 200 px짜리 사본으로, 캡처가 끝난 뒤에 쓰고 없어지면 다시 쓴다. 지도 카드가 화면에서 200 기기 픽셀 이하로 그려지면 썸네일을, 그보다 넓으면 PNG를 그린다. 그래서 화면 수백 개를 축소해 본 지도도 원본 크기 캡처를 모두 불러오지 않는다. 카드는 뷰포트 가까이에 올 때만 이미지를 불러온다. 검증 근거는 계속 PNG다.

실행 중인 로컬 웹 앱은 `dui map . --url http://localhost:4200/`로 지도화한다. dui는 지정한 주소에서 시작해 서버가 보내는 HTML의 같은 출처 링크를 따라간다. `--capture`를 주면 페이지마다 Chromium에서 렌더링해 렌더링된 페이지의 링크를 따라가고 레이아웃 검사를 수행한다. Angular를 포함한 웹 프레임워크가 이 경로를 공유한다. Vite 프로젝트에서는 라우터도 먼저 읽는다. 그래서 링크로 닿지 않는 라우트도 지도에 넣고, `screenDiscovery.mode`는 `router+links`가 된다. `configureServer` 미들웨어나 `server.proxy`처럼 dev 서버가 필요한 앱에 이 방법을 쓴다. 내장 호스트에서 이런 앱이 빈 화면으로 렌더링되면 리포트의 `screenDiscovery.devServerHint`가 그 사실을 알려 준다. 라우트, 가드, 컴포넌트 입력과 상태를 소스에서 찾으려면 프로젝트의 컴파일러와 라우터에 맞는 규칙이 필요하다.

정적 배포 파일을 빌드한 뒤 `dui map . --build-dir dist`를 실행한다. dui가 해당 디렉터리를 임시 로컬 포트로 제공하고, 링크로 도달한 페이지를 기본 375 px와 1280 px로 지도화하고, `--capture`를 주면 캡처한다. 시작 HTML이 다르면 `dui.json`에 `path`를 지정한다. 히스토리 라우터가 `index.html`로 요청을 처리하면 `spaFallback: true`를 지정한다. Vue Router, adapter-static을 사용하는 SvelteKit, Astro 정적 빌드, preact-iso를 사용하는 Preact가 이 경로를 공유한다. 실행 중인 앱 서버가 필요한 배포에는 `--url`을 사용한다. 로그인하거나 별도 링크로 들어가야 하는 페이지에는 프로젝트의 진입 경로나 세션 데이터가 필요하다.

React Navigation, Expo Router, Flutter 앱의 패키지에서 `dui map PATH`를 실행하면 기기 없이 라우트 선언을 지도에서 볼 수 있다. React Navigation과 Expo Router는 프로젝트에 설치된 TypeScript를 사용한다. Flutter는 Dart SDK를 사용하며 첫 실행 시 dui가 고정 버전 분석기를 자체 캐시에 준비한다. 모노레포에서는 앱 패키지 경로를 전달하거나 `dui.json`에 `appRoot`를 지정한다.

`dui open`으로 결과를 연다. 소스 카드에는 선언 이름과 파일, 줄 번호가 표시된다. 이름으로 등록한 화면에는 내비게이션 키가 표시될 수 있다. 조건부 경로는 조건식을, 매개변수 경로는 패턴을 유지한다. 해석할 수 없었던 선언은 탐색 한계에 표시된다. 소스 전용 지도는 계획한 칸, 캡처한 칸, 캡처 시도가 모두 0건이다. 네이티브 외형과 전환, 런타임 검증률은 실제 캡처 근거가 필요하다.

레코더가 네이티브 라우트를 열면 PNG와 아래 형식의 JSON을 같은 디렉터리에 저장한다. 녹화한 빌드에 해당하는 소스 지도의 스냅샷 ID와 해당 선언 ID를 사용한다. 레코더는 실제로 열린 경로와 논리적 화면 폭을 기록한다. `runtime` 값은 `android`, `ios`, `web`, `desktop` 중 하나다.

```json
{
  "sourceSnapshot": "<snapshot.id>",
  "captures": [{
    "screenId": "<graph.nodes[].id>",
    "runtime": "android",
    "observedPath": "/settings",
    "width": 393,
    "image": "settings.png"
  }]
}
```

로컬에 저장된 원본 소스 지도로 `dui map attach SOURCE_RUN recordings.json`을 실행한 뒤 새 결과를 `dui open`으로 연다. 이미지가 연결된 카드는 소스 위치와 함께 캡처를 보여 준다. 아카이브에는 PNG 크기, 실행 환경, 실제 경로가 남는다. 화면과 이미지의 관계는 레코더가 관찰했으므로 가져온 이미지는 `unverified`로 표시한다. 자동 검증 집계는 0으로 유지한다. 한 파일에서 선언·실행 환경·화면 폭이 같은 조합에는 캡처 하나를 사용한다.

iOS 증거를 수집할 때는 iPhone 시뮬레이터에 앱의 시뮬레이터 빌드를 설치하고, 라우트의 예상 콘텐츠가 보이면 캡처한다. 논리적 화면 폭, PNG 크기, 실제 경로와 앱의 리비전을 기록한다. 시뮬레이터 검사는 공개 샘플 데이터를 사용한다. 기본 실행은 러너에서 이미지를 검증한다. 명시적으로 요청한 경우 PNG만 내보내며 보관 기간은 하루다.

### 카드 안의 링크 따라가기

선택한 카드의 링크는 지도에서 연결된 화면으로 이동합니다. 브라우저 뷰어와 `dui desktop`은 [규칙](../../adapters/render-gpui/src/viewer/links.rs)을 공유하고 조작은 각각 구현합니다([브라우저](../../adapters/render-gpui/src/viewer/travel.rs), [데스크톱](../../apps/desktop/src/view/travel.rs)).

| 입력 | 결과 |
|---|---|
| 카드를 처음 클릭하거나 탭 | 카드를 선택합니다 |
| 선택한 카드의 링크를 클릭하거나 탭 | 해당 화면으로 이동해 선택합니다 |
| 링크를 Alt+클릭 | 링크를 검사합니다 |
| 막대의 **Click: go** 또는 **Tap: go** | **inspect**로 바꿔 클릭이나 탭으로 검사합니다. 휴대폰에서는 Alt 키가 필요 없습니다 |
| `L`, `Shift+L` | 다음 또는 이전 링크를 고르고 보이는 위치로 옮깁니다 |
| `Enter`, **Go** | 고른 링크를 따라갑니다 |
| `Backspace`, **Back** | 이전 화면으로 돌아가 상태, 고른 요소와 지도 위치를 복원합니다 |
| `Shift+Backspace`, **Forward** | Back으로 취소한 이동을 다시 합니다. 새로 이동하면 이 기록은 지워집니다 |

텍스트 입력란에 포커스가 있으면 이 키들은 특별한 동작을 하지 않습니다. 드래그하면 그대로 지도가 움직입니다. 기록은 100단계까지 유지하고 사라진 화면은 건너뜁니다. 클릭은 페이지를 그리는 순서에서 가장 앞에 있는 상자가 받습니다. 모델에는 아직 `pointer-events`가 없으므로, 실제 페이지에서 클릭을 통과시키는 상자도 여기서는 클릭을 받습니다.

선택한 카드 아래의 막대는 포인터가 가리키는 링크(가는 윤곽선)나 고른 링크(굵은 윤곽선)를 설명합니다.

| 문구 | 의미 |
|---|---|
| `<route> · Discovered` | 모델이 선언한 링크입니다. 지도의 연결선은 점선입니다 |
| `<route> · Observed` | 실행에서 관측한 전환입니다. 연결선은 실선입니다 |
| `Stays on this screen` | 카드 자신의 경로입니다. 쿼리나 프래그먼트만 다른 주소도 포함합니다 |
| `Unresolved, no screen · <address>` | 지도에 이 주소의 화면이 없습니다 |
| `Unresolved, several screens match · <address>` | 재생이 이 주소에 도달했고 여러 화면이 일치합니다 |
| `Unresolved · address computed at run time` | 모델에 리터럴 주소가 없습니다 |
| `External, not opened · <address>` | 뷰어는 이 주소를 열거나 요청하지 않습니다 |

주소는 지도의 경로와 일치해야 합니다. 상대 주소는 카드의 경로를 기준으로 해석합니다. 전체 주소를 먼저 비교하고 프래그먼트를 뺀 주소, 쿼리도 뺀 주소 순으로 비교합니다. 끝의 슬래시는 무시하고 대소문자는 구분합니다. 기본 경로는 주소의 일부로 남기고 `<base href>`는 읽지 않으며 모든 절대 URL은 외부 주소로 봅니다. 뷰어는 경로 패턴을 맞춰 보지 않습니다. 지도에 `/orders/:id`만 있으면 `/orders/1` 링크는 미확정으로 남습니다. 같은 주소의 화면이 여럿이면 지도 순서의 첫 화면을 쓰고 막대에 `first of <N> screens`를 표시합니다. 모델의 연결과 요소의 주소가 다르면 연결을 따르고 **Inspect**에 둘 다 표시합니다.

**카드의 안내.** 그림이 이전 것이거나 아직 계산 중이거나 없으면 카드 위에 그 사실과 이유를 최대 여덟 줄까지 표시합니다. 안내는 카드 맨 위에 놓입니다. 그 자리에서 내용을 가리는데 아래쪽의 같은 공간이 비어 있으면 아래에 놓이므로 짧은 페이지도 계속 보입니다. 작은 카드에서 일부 줄만 페이지 옆에 들어가면 그만큼만 표시합니다. 선택한 링크는 항상 보입니다. 전체 이유는 **Inspect** 탭과 `dui desktop`의 패널에 줄임 없이 표시합니다. 좁은 창의 웹 뷰어에서는 카드를 탭한 다음 **Inspect**를 탭하거나 Enter와 `i`를 누릅니다. `Current page not drawn`은 서버의 현재 페이지를 그린 그림이 없다는 뜻이며, 원인은 이유에 있습니다. 차트처럼 아직 모르는 크기를 스크립트가 묻는 페이지는 그 크기가 정해지면 다시 실행됩니다. 처음 열 때는 그 전의 페이지를 `Not final, still measuring`과 함께 보여 줍니다. 최종 그림은 자동으로 그 자리를 대신합니다. 최종 그림이 나오지 않으면 안내가 `Not final: a part is missing`으로 바뀌고 이유를 표시합니다. 두 안내가 들어가지 않는 좁은 카드에는 더 작은 글자로 `Not final`만 표시하고, 그 자리도 없으면 안내의 색 줄만 남깁니다. 저장한 뒤에는 다음 완성된 그림이 나올 때까지 마지막 완성된 그림이 남습니다. 열려 있는 페이지가 다시 그려지면서 크기에 대한 답을 받지 못한 때에도 오래된 것으로 표시된 채 남고, 새 페이지가 열립니다. 이런 그림의 `times`에는 `partial: true`가 있고, 상태는 `current`가 되지 않습니다. 계산이 오래 걸리는 경우처럼 페이지에 다른 알림이 있어도 카드에는 `Not final`이 나옵니다. `Incomplete: not all is drawn`은 dui가 일부 요소의 내용을 그리지 않았다는 뜻이며, 이유에 그 요소들의 이름이 나옵니다. 안내에는 dui가 섀도 트리를 그릴 수 없는 요소가 나옵니다. dui는 `<relative-time>`의 날짜처럼 일반 텍스트와 이를 감싸는 스타일 없는 `<span>` 요소만 있는 열린 섀도 트리를 그릴 수 있습니다. 트리 전체가 기록되어 있어야 하며 슬롯이나 자체 스타일시트가 없어야 합니다. 페이지 실행 후에는 화면에 표시되는 인라인 SVG 그림(`<svg>`) 중 dui가 전체 또는 일부를 그릴 수 없는 그림도 알립니다. 페이지가 숨긴 그림은 제외합니다. Astro 개발 서버가 모든 페이지에 넣는 도구 모음(`astro-dev-toolbar`)은 앱의 일부가 아니므로 dui가 빼고 그리며 이 이유에 세지 않습니다. `next dev`의 표시기(`nextjs-portal`)도 같습니다. Next.js는 오류 메시지도 이 요소에 넣습니다. 페이지에서 오류가 발생했거나 페이지를 덮은 텍스트가 그런 메시지일 수 있으면 dui가 이 요소를 남기고 이유에 이름을 적으므로, 이런 페이지는 `current`가 되지 않습니다. 페이지의 나머지는 그대로 보입니다. 이런 그림의 상태는 `incomplete`이고 `current`가 되지 않습니다. 너무 좁은 카드에는 `Incomplete`만 표시하며, 카드에 다른 안내가 있으면 그 끝에 같은 요소들을 적습니다. 텍스트나 이미지를 가리는 블러나 마스크를 그릴 수 없을 때도 카드에 같은 제목이 나옵니다: `A blur or mask is not drawn: covered content is readable`. 그 아래에 텍스트나 이미지가 없으면 문구는 `not drawn`에서 끝납니다. 패널 뒤의 블러가 빠진 것은 그 패널 뒤에 텍스트나 이미지가 있을 때만 알립니다. 뷰어는 카드를 그릴 때 이를 알게 되므로 서버가 알려 주는 상태는 그대로입니다.

재생에서 [화면을 떠난 단계](state-machine.md#replay-departure)는 모델의 연결과 요소의 주소보다 우선하며, 카드가 보여 주는 상태에서 보았다면 관측된 것으로 표시합니다. 뷰어는 그 화면의 실행된 모델이나, 모든 화면을 담은 저장된 지도의 [`departures`](state-machine.md#saved-departures)에서 이를 읽습니다. 다른 상태에서 본 단계는 링크를 그대로 두고 상세 정보에 그 상태의 이름을 표시합니다. 이 목록이 생기기 전에 저장된 지도에는 진단만 있으므로 그 링크는 `Discovered`입니다. 대상이 트리 주소(`scoped`)인 단계는 어떤 요소에도 연결하지 않습니다. 좁은 `dui desktop` 창에서는 링크를 고르거나 따라갈 때까지 인스펙터가 지도를 가립니다. 카드에서 링크가 아닌 곳을 탭하면 인스펙터가 다시 열립니다. 스크린 리더는 막대의 문구를 읽지 않습니다.

### 읽기 전용 뷰어 검증

이미 빌드한 프로젝트를 사용하고 다음 내용을 검사 대상 프로젝트 바깥에 `viewer.json`으로 저장합니다. 저장소 루트에 명세와 보고서를 두고 아래 명령을 실행하거나 경로를 조정합니다. 지도 생성에 사용한 실행 파일을 `DUI_BIN`으로 지정합니다(기본값 `target/debug/dui`). 재생할 때만 빌드된 클라이언트를 실행합니다. 실행마다 별도 임시 홈과 `DUI_OFFLINE=1`을 사용합니다. 원본 파일과 아카이브는 그대로 유지됩니다.

```json
{
  "viewports": [[390, 844], [1440, 920]],
  "apps": [{
    "id": "products",
    "map": "products-map.json",
    "language": "en",
    "expect": {
      "/en/products/tea": {"locale": "en", "heading": "Green tea", "links": ["/ko/products/rice"]},
      "/ko/products/rice": {"locale": "ko", "heading": "이천 쌀", "links": ["/en/products/tea"]}
    }
  }]
}
```

```sh
dui map examples/locale-products > products-map.json
npm run --silent check:viewer-coverage -- viewer.json > coverage.json
npm run --silent check:viewer-coverage -- viewer.json --app=products --route=/ko/products/rice > one.json
npm run --silent check:viewer-coverage -- viewer.json --jobs=2 --reuse=coverage.json > next.json
npm run --silent check:viewer-coverage -- --summary coverage.json
```

메모리에 여유가 있을 때만 `--jobs=2` 또는 `--jobs=3`을 사용합니다. 기본값은 작업 하나입니다. 각 작업은 모델 사본과 임시 홈에서 오프라인으로 실행하며 앱 인증 환경 변수를 상속하지 않습니다. 앱에 경로 없는 HTTP(S) `origin`과 명세 기준의 로컬 `inputs` 파일을 지정하면 선택한 환경을 재생합니다. 민감한 정보를 제거한 신뢰할 수 있는 입력만 사용합니다. 실행기는 매핑한 경로를 붙이고 시작 URL을 확인하며 설정의 해시를 기록합니다.

반복 분석에는 신뢰할 수 있는 로컬 보고서를 `--reuse=coverage.json`으로 지정합니다. 일치하는 실행 사례의 기존 진단과 소요 시간을 유지합니다. 차단된 사례는 가능한 경우 다시 실행합니다. 필터에서 제외한 사례는 이전 결과로 채우지 않습니다. 도구, 빌드, 모델, 보관한 자산, 선택한 입력, 경로 목록, 기대값을 비교합니다. 이전 TypeScript 도구를 포함해 다른 빌드의 도구가 작성한 보고서는 재사용하지 않습니다. 체크섬으로 우발적인 변경을 감지합니다. 출시 검증 시 또는 외부 조건이 바뀌면 재사용 없이 새로 실행합니다. 셸 출력으로 입력 보고서를 덮어쓰지 마세요.

`summary.projects`는 경로와 사례를 구분합니다. `missingScreenChecks`는 제목, 컨트롤, 링크를 검사하지 못한 사례 수로 원본만 검사한 경우도 포함합니다. `matchedScreenChecks`는 화면을 검사하고 선언한 모든 기대값과 일치한 사례 수입니다. 남은 문제는 `withBlockers`로 따로 확인합니다. `freshElapsedMs`는 새 실행 시간의 합으로 병렬 작업의 시간은 겹칠 수 있습니다.

차단된 재생 결과에는 `executionCause`가 포함될 수 있습니다. 요약은 기존 실패 사유를 보존하고 `execution:`으로 시작하는 항목에 원인을 집계합니다. 불완전한 HTML 분석, 스크립트 출처, 파일 가용성, 실행 순서, 가져오기 맵, 스크립트 실행, 초기 구동 데이터, 문서 변경, 컴포넌트 출처를 구분합니다. 메시지 맨 앞의 진단이 인식될 때만 분류합니다. 분류에는 스크립트 URL이나 경로가 들어가지 않으며 실행 성공으로 집계하지 않습니다.

정적 문서에서 거부된 일반 스크립트와 가져오기 맵에 대해 CLI는 정해진 분류만 담은 `scriptBlockers` 집합도 제공합니다. 유효한 근거가 있는 경우에만 분류 조합을 정렬해 `scriptGroups`에 한 번 집계합니다. 집합이 없으면 조합은 미확정입니다. 주원인과 점수는 바뀌지 않습니다.

실행이 `unproven-document-mutation`으로 차단되면 `mutationPattern`은 선택한 스냅샷과 변경 이력에서 함께 관측한 구조를 나타냅니다. `mutationGroups`는 정렬한 조합을 사례당 한 번 집계합니다. 준비도 보고서는 계획과 일치하는 사례만 집계합니다. 스크립트, 스타일, 링크, 컨트롤, 그래픽, 대체 마크업, 기타 요소, 복제, 조각 삽입, 분리, 제거, 재삽입, 섀도 호스트를 구별합니다. 앱 문구, URL, 경로와 사용자 지정 이름은 포함하지 않습니다. 이 분류로 인과관계를 확정하거나 실행 결과를 바꾸지 않습니다. 이전 보고서, 불완전한 트리, 개수가 일치하지 않는 경우와 노드가 250,000개를 초과하는 트리는 집계에서 제외합니다. 이 진단 한도는 실행이나 렌더링에 적용되지 않습니다.

`script-execution`으로 차단된 사례는 `rectangleGroups`에 실시간 조회 실패가 한 번 이상 발생한 유형을 정렬해 사례당 한 번 집계한다. 유형은 `layoutLimit`, `missingBox`, `noReply`다. 반복 호출로 사례 수가 늘어나지 않는다. 배포 준비 보고서에는 계획과 일치하는 사례만 포함한다. 집계값이 없거나 유효하지 않거나 모두 0이면 제외한다. 스냅샷과 호출의 차이는 [실시간 레이아웃 근거](source-model.md)를 참고한다.

실행마다 `timeEvidence`에 안정 시각, 워커 한도(상태 8개, 안정 후 10000 ms), 두 가지 잘림 여부를 기록한다. `offeredTimes`의 첫 항목은 안정 시각과 같아야 하며 이후 시각은 한도 안에서 엄격히 증가해야 한다. 선택한 시각은 목록에 있어야 한다. 커버리지와 준비도 보고서의 `timeGroups`는 해당 실행을 `count`, `horizon`, `count+horizon`, `missing` 중 한 곳에만 집계한다. 준비도는 계획과 일치하는 새 실행만 집계한다. 잘림 여부가 없는 이전 보고서처럼 근거가 누락되거나 모순되면 `time-evidence-missing`을 추가하고 검증 통과를 보류한다. 한도 초과가 확인되면 기존대로 `truncated-states`를 추가한다.

로컬 모듈 로더가 파일 누락을 확인하면 `missing-module-entry`는 클라이언트 시작 파일, `missing-module-dependency`는 동적 가져오기를 포함한 의존 모듈을 가리킵니다. 시작 파일이 누락됐다면 해당 빌드의 출력 디렉터리를 선택합니다. 의존 모듈이 누락됐다면 전체 빌드가 복사됐는지 확인합니다. 앱 오류 문구, 접근할 수 없는 경로, 로더 근거가 없는 이전 보고서만으로는 두 원인을 판정할 수 없습니다. 기존 실패 상태와 정적 대체 결과 표시는 유지됩니다.

**마크업 없이 배포된 페이지.** 본문에 요소가 없는 페이지도 스크립트가 실행되면 페이지를 실행합니다. `head`에 있는 스크립트도 해당합니다. 마크업도 스크립트도 없으면 아무것도 실행하지 않고 카드에 `execution-input-missing`을 표시합니다.

**아무것도 그리지 않는 페이지.** 페이지를 실행한 뒤 본문에 보이는 것이 없으면 카드에 `execution-mount-unproven`과 아무것도 그리지 않는다는 이유를 표시합니다. 빌드의 페이지와 실행 중인 서버의 페이지가 같습니다. 카드는 표시가 붙은 정적 미리보기를 유지하며, 여기에는 스크립트가 지운 텍스트가 보일 수 있습니다. 빌드에 대한 `dui expand --execute`는 그림이 아니라 측정한 모델을 반환하므로 상태가 `executed`로 남고, 같은 이유를 `execution.evidence.drawsNothing`에 기록합니다. 프레임 안의 빈 페이지는 바깥 그림의 일부입니다. [아무것도 없다고 보는 기준](../en/source-model.md#shown-state)을 참고합니다.

필수 `h1` 하나는 `heading`으로 지정합니다. 전체를 검사하려면 `headings`에 문서 순서대로 `h1` 문구를 하나 이상 지정합니다. 목록은 중복된 제목도 유지하고 인라인 텍스트를 이어 붙인 뒤 공백을 정규화합니다. 제목이 빠지거나 추가되거나 순서가 바뀌면 검사에 실패합니다. 두 방식 모두 동일한 콘텐츠 필터로 숨겨진 하위 트리를 제외합니다. 실제 픽셀에 보이는지는 별도로 확인합니다.

반응형 컨트롤을 검사하려면 경로별 예상값에 `"controlsByViewport": {"390x844": ["contenteditable"], "1440x920": ["textarea"]}`를 추가한다. 각 크기는 커버리지 명세와 정확하게 일치해야 한다. 모든 선택 시점에 해당 크기의 항목과 공통 `controls`를 함께 요구한다. 나머지 크기에는 공통 검사만 적용한다. `contenteditable` 표시는 필터를 통과한 기본 컨트롤 이외의 요소에 빈 값, `true`, `plaintext-only` 중 하나가 명시된 경우만 인정한다. 역할만으로는 인정하지 않는다. 마크업만 확인하며 편집 동작과 실제 표시 여부는 검증하지 않는다.

각 앱은 `dui map`의 JSON 출력을 사용합니다. 경로는 명세 파일을 기준으로 합니다. 별도 정적 빌드는 서비스 디렉터리를 `root`로 지정합니다. 기본값은 아카이브의 `browserless-next`입니다. 보고서는 모델과 빌드의 SHA-256 해시를 기록합니다. 같은 빌드를 요구하려면 기록된 빌드 해시를 `build`로 지정합니다. `times: [500]`을 추가하면 통합 상태와 함께 제공된 시점(밀리초)을 재생합니다. 매핑한 셀의 언어가 `language`보다 우선합니다. 예상 원본 파일(`source`)과 필수 요소 이름(`controls`)도 지정할 수 있습니다.

셀이 없는 다국어 아카이브는 검증할 앱의 `routeLocales`에 `{"/ko/": "ko-KR"}`처럼 입력 언어를 지정합니다. 로컬 경로가 끝의 슬래시까지 일치해야 합니다. 이 설정으로 경로를 추가하지 않습니다. 매핑한 언어와 충돌하거나 여러 언어가 매핑되면 `ambiguous-locale`로 재생을 차단합니다. 지정한 언어와 매핑한 언어가 모두 없으면 `language`를 사용합니다. `expect`의 `locale`은 관측한 문서 언어를 대조할 때만 씁니다.

보고서에서 화면과 컴포넌트 목록, 로컬 슬롯, 안정화된 문구나 컨트롤, 매핑된 경로로 연결되는 링크, 언어, 시점 선택, 누락된 리소스와 레이아웃 측정을 구분합니다. 링크만으로 클릭 성공을 판단하지 않습니다. 픽셀, 인증, 상호작용은 미검사로 유지합니다. 콘텐츠 해시로 공통 틀만 반복되는 후보를 찾을 수 있지만 가시성이나 렌더링 정확도는 증명할 수 없습니다. 측정과 유한하지 않은 값의 쓰기 기록은 순서만 나타냅니다. 장애 요인별 집계는 중복될 수 있습니다. 필터에서 제외된 실행 가능 사례는 미검사로 남습니다. 저장한 보고서에 `--summary`를 사용하면 다시 실행하지 않고 분석합니다. 보고서에는 프로젝트 경로와 진단 근거가 있으므로 로컬에 보관합니다.

`layout.intersections`는 표본 한도를 넘는 검사를 포함해 선택한 시점의 관찰 통계를 보존합니다. 집계가 없으면 `null`로 둡니다. 미확정 검사가 있으면 해당 사례에 `intersection-unknown`을 기록합니다. 레이아웃 수나 시도 횟수 한도로 응답을 얻지 못했으면 각각 `intersection-layout-limit`, `intersection-attempt-limit`도 기록합니다. 제목이 일치해도 알림이 전달되지 않으면 콘텐츠가 숨겨진 채로 남을 수 있습니다. 이 항목은 실행 상태, 기대값 일치 여부, 수치 측정 진단을 변경하지 않습니다.

`layout.pendingResizeGroups`는 마지막 회차에서 크기를 증명하지 못한 첫 사유별로 대기 중인 등록 건수를 집계합니다. 미확정 스타일과 크기 격리도 포함합니다. 대상이 사라진 경우, 콜백 이후 측정 시점의 정보가 무효화되거나 등록이 교체된 경우(`delivery-invalidated`), 그 밖의 실시간 측정 미확정, 기록 한도 초과는 구분합니다. 요약에서는 사유별로 각 사례를 한 번만 셉니다. 이 집계로 관찰자가 숫자 쓰기를 일으켰다고 판단하지 않습니다.

실시간 크기 측정용 스냅샷이 한도를 넘으면 `pendingReason`과 `layout.pendingResizeGroups`에 처음 초과한 한도를 표시합니다. 한도는 대기 중인 등록 256건(`delivery-registration-limit`), 문서 요소 16,384개(`delivery-element-limit`), HTML 코드 단위 524,288개(`delivery-html-limit`), UTF-8 HTML과 전송 요청 각각 1 MiB, 압축 해제한 요청 8 MiB(`delivery-byte-limit`)입니다. 요약에서는 대상 누락을 우선합니다. 구체적인 사유를 알 수 없는 실시간 측정은 계속 `delivery-unproven`으로 표시합니다.

브라우저 없이 레이아웃을 측정할 때 명세상 레이아웃에 영향이 없는 미모델링 선언은 그 자체로 측정을 막지 않습니다. 클린룸 효과 표는 속성이 페인트만 변경함을 증명하거나, 최종 적용된 스타일시트 선언 하나가 명세 초깃값 리터럴과 정확히 같음을 증명하거나(리터럴 0 길이는 길이 단위가 달라도 같으며 CSS가 길이를 허용하면 단위 없는 0도 포함), 속성의 display 적용 범위가 요소의 증명된 display 유형을 제외함을 증명할 수 있습니다. 원래 스타일 진단은 모델에 남습니다. 초깃값이 아닌 값, `var()` 또는 치환된 텍스트, CSS-wide 키워드, 여러 토큰으로 된 값, 중복되거나 모호한 최종 선언, 경쟁 관계를 재구성할 수 없는 요소 부착 선언, 결정되지 않은 display 유형, 다른 레이아웃 불확실성, 그리고 요소 자손이 있는 조상의 상속되는 비초깃값은 해당 측정을 계속 막습니다.

애니메이션 선언은 해당 키프레임이 가질 수 있는 효과로 범위가 정해집니다([layout](layout.md)). 페인트 전용 애니메이션은 측정을 절대 막지 않습니다. transform 계열 애니메이션은 박스 레이아웃을 바꾸지 않으므로 요소의 변환되지 않은 지표와 형제·조상의 지오메트리를 계속 증명할 수 있지만, 요소의 변환된 시각 사각형과 영향받는 스크롤 크기는 알 수 없는 상태로 남습니다. 브리지는 워커가 그 상자의 시각 사각형을 계속 측정할 때만(측정 프로토콜의 `visualRectRequired`) 변환되지 않은 지표를 응답합니다. 측정된 상태 이전의 정숙 창 안에서 끝났음이 증명되고 채우기가 남지 않은 애니메이션은 효과가 없습니다. 레이아웃에 영향을 주거나 알 수 없는 키프레임, 무한하거나 일시 중지된 애니메이션, 해석되지 않은 `var()` 이름, 모호한 인라인 애니메이션 근거는 넓은 가드를 유지합니다.

브라우저 없이 레이아웃을 측정할 때, 확장이 넘침이 잘린 세로 방향 `display: -webkit-box` 줄 제한을 `maxLines`로 매핑하면([소스 모델](source-model.md)) `dui-layout`으로 답합니다. 텍스트가 들어맞는 경우뿐 아니라 잘리는 경우도 포함합니다. 줄 수에는 인라인 객체와 `<br>` 등의 강제 줄바꿈이 포함됩니다. Chrome은 숨겨진 줄을 `scrollHeight`에 넣지만 명세는 넣지 않으므로 줄 제한 상자의 스크롤 크기는 알 수 없음으로 남습니다. 블록 자식에 걸친 제한, 인라인 수준 제한, 블록 축 overflow가 visible인 경우와 그 밖의 모든 기존 상자는 미확정으로 남습니다.

### 읽기 전용 뷰어 출시 기준

탐색 전에 원본 프로젝트에서 예상 경로, 언어, 상태와 화면 ID를 확인하고 지도와 독립적으로 고정합니다. 같은 화면의 변형은 ID를 공유합니다. 390×844, 768×1024, 1440×920에서 뷰어 검증을 새로 실행하고 보고서는 로컬에 보관합니다. 목록 파일에는 이 파일 기준의 보고서 경로, 실행한 dui 바이너리의 SHA-256, 원본 커밋, 빌드와 모델의 해시를 기록합니다. 사용한 경우 `inputsHash`와 `originHash`를 포함합니다. 재사용한 행이나 실행 파일을 식별할 수 없는 이전 보고서는 출시 근거로 인정하지 않습니다.

세션을 사용해 재시도한 경우 커버리지 행의 `sessionEvidence`에는 출처 분류와 모의 데이터 여부만 남깁니다. `stateMatch`는 `unverified`이며 `mocked-session` 또는 `session-unverified`를 기록합니다. 재시도 성공은 예제 입력으로 실행됐음을 보여줍니다. 기본 상태와 실제 인증은 검증되지 않습니다.

커버리지는 응답을 받은 요청과 선택한 스타일시트에서 `mockedResources`를 기록합니다. 이미지와 스타일시트를 포함해 미리 지정한 응답을 사용하면 `mocked-resource`를 추가하고 `stateMatch`를 미확인으로 남깁니다. 이 기록의 응답 본문, 요청 URL, 헤더는 커버리지에 복사하지 않습니다. 이전 보고서 등에서 근거가 누락되면 `resource-evidence-missing`으로 표시해 정상 재생 집계에서 제외합니다. 배포 평가에는 새로 측정한 커버리지를 사용합니다.

`dui expand --out` 요약과 실행된 커버리지 행의 `unknownSheetCount`는 선택한 화면에 적용될 수 있는 스타일시트 중 읽지 못했거나 가져오기가 불완전한 항목의 수입니다. 미디어 조건이 거짓으로 확인된 항목은 제외합니다. 양수이면 `unreadable-stylesheet`, 이전 보고서처럼 수치가 없거나 유효하지 않으면 `stylesheet-evidence-missing`을 기록합니다. 두 경우 모두 실행은 성공할 수 있지만 진단 없는 재생으로 인정하지 않습니다. 커버리지에는 URL과 CSS 원문을 기록하지 않습니다.

커버리지 보고서는 기본적으로 `inputEvidenceVersion: 1`을 사용합니다. 직접 지정한 입력 파일의 SHA-256을 `inputsHash`로 고정합니다. 파일을 지정하지 않으면 모델과 같은 폴더의 `source-inputs.json`을 사용합니다. 외부 파일을 참조하는 에셋은 중복을 제거한 `[relativeFile, sha256]` 쌍을 JavaScript 문자열 순서로 파일명에 따라 정렬하고 JSON으로 인코딩한 뒤 SHA-256을 `inputAssetsHash`로 고정합니다. `npm run --silent digest:viewer -- inputs FILE`로 검토한 파일에서 두 해시를 계산할 수 있습니다. 대응하는 입력이 없을 때만 해시를 생략합니다. 이전 보고서는 입력 없음과 자동 선택을 구별할 수 없어 새로 실행해야 합니다.

오프라인 검증에서는 `dui expand --execute --out FILE --omit-expansion-report --omit-static-fallback`을 사용합니다. 모델과 실행 보고서에는 별도 경로를 사용합니다. 마지막 옵션은 `--cascade-report`와 함께 쓸 수 없습니다. 실행 실패 시 JSON 요약에 `status: "execution-failed"`, `output: null`, `execution.fallback: "omitted"`를 표시합니다. 실행 진단은 유지하고 대체 모델은 쓰지 않습니다. 기존 출력 파일을 읽기 전에 상태를 확인합니다. 일반 확장과 뷰어에서는 표시가 있는 정적 대체 화면을 유지합니다.

원격 리소스를 오프라인으로 재생하려면 프로젝트의 `stylesheetCache`에 커버리지 명세 파일 기준의 전용 디렉터리 경로를 지정합니다. v1 원격 캐시의 `entries/`와 `blobs/`만 사용하고, 항목은 하나 이상이며 항목당 메타데이터는 최대 64 KiB입니다. 각 항목은 세 종류 중 하나입니다.

- **스타일시트:** `200` `text/css` 응답. 최대 32개, 각 1 MiB.
- **글꼴:** 글꼴 콘텐츠 유형과 일치하는 시그니처를 가진 `200` 응답. 리디렉션 없이 `Access-Control-Allow-Origin: *`로 응답한 직접 HTTPS URL이어야 합니다. 최대 96개, 각 4 MiB, 합계 24 MiB.
- **런타임 리소스:** 실행이 읽은 그 밖의 모든 `2xx` 응답(이미지, SVG, 스크립트 읽기). CLI 런타임 로더 예산을 따릅니다. 최대 96개, 각 8 MiB, 합계 32 MiB.

URL이 같은 blob을 공유해도 URL마다 예산을 차지합니다. 모든 blob은 해시와 기록된 크기가 맞아야 하고, 참조되지 않은 blob이 있으면 안 됩니다. 관련 없는 파일과 심볼릭 링크는 거부합니다. `npm run --silent digest:viewer -- stylesheets FOLDER`로 독립 검증 목록의 `stylesheetCacheHash`를 고정합니다. 보고서는 `inputEvidenceVersion: 2`와 해시를 기록합니다. 각 작업은 별도 복사본을 사용합니다. 바이트가 바뀌면 이전 결과를 재사용하지 않습니다. 옵션을 생략하면 캐시는 비어 있습니다. 빠진 글꼴과 측정하지 않은 픽셀은 미검증 상태로 남습니다.

같은 캐시에 CSS와 함께 폰트 응답을 최대 96개까지 넣을 수 있습니다. 각 요청은 인증 정보, 프래그먼트, 리디렉션이 없는 직접 HTTPS URL을 사용해야 합니다. 응답 상태는 200이어야 하며 `Access-Control-Allow-Origin: *`로 익명 교차 출처 접근을 허용해야 합니다. 기록한 `font/woff`, `font/woff2`, `font/ttf` 또는 `font/otf` 응답의 바이트 수, SHA-256, 형식 시그니처가 일치해야 합니다. 폰트당 최대 4 MiB, 전체 최대 24 MiB이며 동일한 파일도 URL마다 계산합니다. 스냅샷 해시에는 모든 항목과 파일 본문이 포함됩니다. 시그니처만으로는 글꼴 디코딩이나 실제 글리프 사용을 확인할 수 없습니다.

빌드의 공개 자산이 하위 경로에 있으면 빌드 루트를 선택하고 `dui expand --execute --execute-asset-prefix /site/v1/`를 실행합니다. `/site/v1/assets/page.js`는 해당 루트 아래의 `assets/page.js`에 대응합니다. 페이지 URL, 경로와 컴포넌트 증명 조건은 그대로 유지합니다. 이스케이프하지 않은 ASCII 경로 조각으로 이루어지고 슬래시로 끝나는 절대 디렉터리 하나를 지정합니다. 스크립트는 문서가 직접 지정해야 합니다. 빌드 내부에 같은 접두어의 디렉터리가 따로 있거나 실행할 모듈을 별도로 지정하면 실행을 차단합니다. 같은 출처에서 접두어 아래에 있는 파일만 로컬 모듈, 스타일시트와 이미지에 사용합니다. 이 모드에서는 원격 자원을 가져오지 않습니다. 대응이 확인되지 않으면 미검증으로 유지합니다. 정적 탐색은 그대로입니다.

커버리지 프로젝트에 `assetPrefix`를 설정하고 정확한 UTF-8 값의 SHA-256을 독립 목록의 `assetPrefixHash`로 고정합니다. 루트 배포에서는 둘 다 생략합니다. 커버리지 검사는 실행기의 접두어를 대조하고 접두어별로 캐시를 분리합니다. 경로 대응이 다르거나 누락되면 배포 근거로 인정하지 않습니다.

같은 디렉터리에서 HTML과 자산을 제공하면 `--execute-site-prefix /site/v1/`를 사용합니다. 뷰어는 로컬 파일을 검사하기 전에 배포된 페이지 URL을 기준으로 상대 스크립트 경로를 해석합니다. 화면과 경로가 하나씩 연결되고 HTML 해시가 유일하며 매핑한 빌드 루트에서 파일 내용이 일치해야 합니다. 복사한 루트나 같은 파일의 다른 경로는 근거로 사용할 수 없습니다.

`sitePrefix`를 사용하면 검사 도구가 모델 옆의 `snapshot.json`에서 `projectRoot`와 `app`을 읽습니다. 사전 검사, 결과 재사용 또는 실행을 시작하기 전과 끝낸 후에 선택한 빌드의 실제 경로가 해당 앱 디렉터리와 일치해야 합니다. 바이트가 같은 복사본도 해당 위치에서 지도를 다시 만들어야 합니다. 자산에만 적용하는 `assetPrefix`는 HTML 디렉터리의 소유 관계를 요구하지 않습니다.

`guide/index.html`에 연결된 정적 경로 `/guide/`는 `/site/v1/guide/`에서 실행합니다. 선택한 시점의 본문은 원래 요소와 텍스트 노드의 순서, 부모, 문구, 숨김 상태와 inert 및 접근성 숨김 상태를 유지해야 합니다. 속성 변경에는 기존 변경 및 스타일 검사가 적용됩니다. `/guide/page.html` 같은 클라이언트 모듈 페이지는 하이드레이션 성공 후에도 원래 `main` 요소와 제목, 해당 문구가 남아야 합니다. `h1`이 여러 개라면 중첩된 `article` 밖의 제목은 정확히 하나여야 합니다. 각 제목은 같은 요소와 문구, 순서를 유지해야 하며 기사 안의 제목은 원래의 `article`에 속해야 합니다. 비어 있거나 명시적으로 숨긴 제목은 근거로 쓸 수 없습니다. 디렉터리 인덱스로는 모듈 실행을 증명할 수 없습니다. 프래그먼트 리스너만으로 연결이 무효화되지는 않습니다. 프래그먼트 변경, 방문 기록 쓰기, 본문 교체 또는 다른 문서로 이동하면 연결이 무효화됩니다. 컴포넌트, 리소스, 레이아웃 검사도 그대로 적용합니다. 커버리지는 `sitePrefix`만 사용하고 SHA-256을 `sitePrefixHash`로 고정합니다. 사이트와 자산 연결의 근거는 구분합니다.

선택한 상태에서 같은 출처의 경로나 해시가 바뀌고 실행이 안정되면 차단된 커버리지 행에 `observedNavigation`이 포함될 수 있다. 도착 주소를 프로젝트의 `expect` 키와 대조해 `exact`, `trailing-slash-difference`, `unlisted` 중 하나로 표시하고 확인할 수 있으면 문서 언어도 기록한다. 검토한 경로만 표시하며 쿼리가 있는 도착 주소는 제외한다. 이 관찰은 해당 실행에만 유효하다. 경로 등록, 별칭, 무조건 리디렉션, 인증된 세션, 화면 검증의 근거로 사용할 수 없다. 실패 판정과 독립적으로 작성한 목록은 그대로 유지한다.

보고서를 수집하기 전에 독립적으로 작성한 목록에 `--preflight`를 실행할 수 있습니다. 보고서와 측정값은 읽지 않습니다. `probes` 또는 `dynamic`이 누락된 경로와 로케일을 나열하고 시간과 화면 크기별로 영향을 받는 사례를 셉니다. 프로젝트 30개, 기본 언어 2개, 상호작용별로 적용 가능한 사례가 하나 이상 있는지 검사합니다. `dynamic: []`는 해당 화면에 적용할 상호작용이 없음을 뜻합니다. 종료 코드 1은 누락이 있음을, 0은 검사 범위가 완전함을 뜻합니다. 배포 가능 여부는 아래 별도 평가에서만 판단합니다.

재생 전에 실제 로컬 입력을 확인하려면 `--preflight` 뒤에 커버리지 명세마다 `--coverage=SPEC.json`을 하나씩 추가한다. `DUI_BIN`으로 검사할 CLI를 지정한다. 앱이나 CLI를 실행하지 않고 지도를 읽고 산출물의 해시를 계산한다. 최종 평가와 같은 기준으로 프로젝트를 식별하고 계획된 각 조건의 경로, 언어, 상태, 화면 크기를 확인한다. 불일치가 있으면 `inputsMatch: false`를 반환하고 종료 코드 1로 끝난다. 산출물이 유효하지 않거나 검사 중 바뀌면 오류가 발생할 수 있다. 입력이 일치해도 차단되거나 누락된 화면이 있을 수 있다. 이 검사는 실행이나 배포 승인 근거를 생성하지 않는다.

```sh
npm run --silent check:viewer-readiness -- inventory.json --preflight > scope.json
```

독립적으로 계획한 조합만 실행하려면 `--collect`를 사용한다. `DUI_BIN`은 고정된 CLI로 지정한다. 모든 커버리지 명세를 파일마다 `--coverage` 하나씩 함께 전달한다. 실행 전과 결과 보고서에서 입력과 조합 식별자가 모두 일치해야 한다. 화면 탐색과 링크 검사에는 매핑된 경로를 모두 사용한다. 계획 밖의 실행 가능한 조합은 미검사로, 누락된 경로는 차단으로 남는다. 별도 평가를 수행할 때 목록의 `reports`에 통합 보고서를 지정한다.

```sh
npm run --silent check:viewer-readiness -- inventory.json --collect --coverage=spec.json --jobs=2 > coverage.json
```

```sh
npm run --silent check:viewer-readiness -- inventory.json > assessment.json
npm run --silent check:viewer-readiness -- inventory.json --proof=proof.json > decision.json
```

여러 `--proof` 파일을 지정하면 별도로 측정한 자료를 편집하지 않고 합칠 수 있습니다. 모든 파일의 `campaign`이 같아야 합니다. 각 파일에는 같은 `evidenceKey`가 한 번만 나와야 하며, 해당 키의 각 필드와 상호작용은 전체 파일에서 한 번씩만 보고할 수 있습니다. `probes`와 `geometryErrorsPx`는 같은 파일에 둡니다. 벤치마크는 한 파일에서만 받으며 부하 검사 기록이 있다면 `workload.binaryHash`가 실행 파일과 일치해야 합니다. 관측하지 않은 항목은 미측정으로 남습니다. 픽셀 비교만으로는 예상한 내용이 표시되었는지 확인할 수 없습니다.

```sh
npm run --silent check:viewer-readiness -- inventory.json --proof=load.json --proof=pixels.json --proof=observations.json > decision.json
```

첫 명령은 목록과 보고서로 `campaign` 해시를 만듭니다. 두 번째 명령에는 같은 실행에서 별도로 측정한 결과를 입력합니다. 종료 코드 1은 미달 또는 미측정 항목이 있음을 뜻합니다. 잘못된 자료는 오류를 발생시킵니다. 모든 기준을 충족해야 0으로 종료합니다. 신뢰하는 로컬 측정 자료를 사용하세요. 해시는 자료 불일치를 감지하며 작성자 신원은 인증하지 않습니다. 다음은 형식 예시입니다.

```json
{
  "version": 1,
  "binaryHash": "<sha256>",
  "reports": ["coverage.json"],
  "projects": [{
    "app": "shop",
    "repository": "owner/repository",
    "revision": "<commit>",
    "build": "<sha256>",
    "modelHash": "<sha256>",
    "screens": [{"id": "checkout", "route": "/en/checkout", "locale": "en", "times": [500], "probes": ["title", "toolbar", "total"], "dynamic": ["lazyLoad", "scroll", "stateChange"]}]
  }]
}
```

```json
{
  "version": 1,
  "campaign": "<assessment.campaign>",
  "cases": [{
    "evidenceKey": "<assessment.cases[i].evidenceKey>",
    "rendered": true,
    "ssim": 0.96,
    "probes": ["title", "toolbar", "total"],
    "geometryErrorsPx": [1, 3, null],
    "criticalMissing": 0,
    "falseVerified": 0,
    "localeMatched": true,
    "dynamic": {"lazyLoad": true, "scroll": true, "stateChange": true}
  }],
  "benchmark": {"machine": "<machine>", "platform": "<platform>"}
}
```

측정 전에 각 화면의 `probes` 순서와 해당하는 `dynamic` 검사를 목록에 지정합니다. 해당하는 상호작용이 없으면 `[]`를 씁니다. 필수 상호작용은 계획한 모든 조합에서 진단 문제 없이 재생되고 성공이 관측되어야 합니다. 범위가 빠지거나 해당 사례가 전혀 없는 기능은 미측정으로 남습니다. 미리 지정하지 않은 요소는 점수에 포함하지 않습니다. `null` 요소는 실패입니다. 필수 두 언어는 각각 언어 일치율 99%를 충족해야 합니다. 계획에만 있는 언어는 인정하지 않습니다. 측정 요소는 양쪽 화면 모두에서 뷰포트에 일부라도 보여야 합니다. 완전히 밖에 있으면 누락으로 처리합니다.

각 사례에서 렌더링, 언어, 주요 콘텐츠와 검증 판정을 독립적으로 확인합니다. 미리 지정한 주요 요소마다 x, y, 너비, 높이의 절대 오차 중 최댓값을 기록합니다. 측정하지 못한 요소는 `null`로 둡니다. 같은 조건의 원본과 뷰어 이미지를 정렬해 SSIM을 측정합니다. 화면 단위 기준은 필수 변형이 모두 통과해야 충족됩니다. 차단된 사례도 분모에 남습니다. 실행 성공과 제목 일치만으로는 가시성을 증명할 수 없습니다.

픽셀과 위치를 오프라인으로 비교하려면 평가 전에 대상 화면의 목록에 `"probes": ["title", "toolbar"]`처럼 순서가 정해진 측정 항목을 추가합니다. 같은 경로, 상태, 언어, 시점, 뷰포트에서 CSS 픽셀당 한 픽셀로 양쪽 화면을 각각 캡처합니다. 비교 파일이 있는 디렉터리 안에 각각 16 MiB 이하인 불투명 8비트 RGB 또는 RGBA PNG를 두고 뷰포트 기준의 상자를 CSS 픽셀 단위로 기록합니다.

```sh
npm run --silent measure:viewer -- assessment.json pairs.json > pixels.json
```

```json
{
  "version": 1,
  "campaign": "<assessment.campaign>",
  "cases": [{
    "evidenceKey": "<assessment.cases[i].evidenceKey>",
    "reference": {
      "image": "reference.png", "sha256": "<reference SHA-256>",
      "boxes": [{"id": "title", "x": 32, "y": 20, "width": 240, "height": 48}]
    },
    "viewer": {
      "image": "viewer.png", "sha256": "<viewer SHA-256>",
      "boxes": [{"id": "title", "x": 33, "y": 22, "width": 240, "height": 48}]
    }
  }]
}
```

도구는 이미지 해시와 크기를 확인하고 단색 이미지를 거부합니다. 브라우저를 실행하지 않습니다. 유효한 11×11 가우스 창(σ = 1.5, RGB 가중치 0.299/0.587/0.114, 모집단 모멘트, 상수 2.55² 및 7.65²)에서 휘도 SSIM을 평균하고 결과를 [0, 1]로 제한합니다. 일부 색상 차이는 감지하지 못합니다. 상자가 없거나 모호하거나 유효하지 않으면 목록 순서에 따라 `null`을 기록합니다. 출력 필드를 `evidenceKey`로 해당 증거 사례에 병합합니다. `rendered` 등 독립적으로 관찰할 값은 별도로 제공합니다. 캡처 출처와 상태, 의미상 대응은 도구가 확인할 수 없습니다.

최소 화면 수 기준은 없습니다. `replay.screens`는 고유 화면 수를 보여 줍니다. 계획한 모든 화면을 품질 지표에 반영합니다. `replay.impact`는 영향을 받은 저장소 수, 고유 화면 수, 재생 건수 순으로 문제를 정렬합니다. 실행이 차단된 원인을 알면 이 순위에 구체적인 원인을 표시합니다. 기존 `replay.causes` 집계는 유지합니다. 한 건에 문제가 여러 개 있을 수 있습니다. 저장소별 실행 결과는 `replay.byProject`에서 확인합니다. `observations`에는 독립적으로 측정한 결과만 집계합니다. 실행이 차단되면 배포가 보류될 수 있지만 그 자체로 화면이나 언어 불일치가 확인되지는 않습니다.

독립적인 오픈소스 저장소 30개 이상, 언어 두 가지 이상에서 탐색률 99%, 렌더링 성공률 99%, 언어 대응률 99%를 요구합니다. 위치와 크기 측정의 98%가 4 px 이내이고 화면의 95%에서 SSIM ≥ 0.95여야 합니다. 주요 항목 누락과 잘못된 검증 판정은 모두 0건이어야 하며 지연 로딩, 스크롤, 상태 전환이 통과해야 합니다.

`benchmark`에 첫 지도, 화면 100개 분석, 전환, 새로고침 시간을 밀리초 배열로 기록합니다. `firstMapMs`, `hundredScreensMs`, `switchMs`의 최댓값은 각각 3,000, 30,000, 100 이하여야 합니다. `reloadMs`의 최근접 순위 p95는 500 이하여야 하고 `missedUpdates`는 0이어야 합니다. `panZoomFps` ≥ 60, 십진 단위로 `normalPeakBytes` ≤ 1 GB, `largePeakBytes` ≤ 3 GB를 요구합니다. `largeProjectScreens` ≥ 1,000, `elementsOnScreen` ≥ 10,000, `runs` ≥ 1,000이어야 합니다. `crashes`, `sourceWrites`, `unauthorizedRequests`, `sensitiveDataLeaks`, `defaultBrowserLaunches`는 각각 0이어야 합니다. 실제로 확인한 값만 기록하고 측정하지 않은 값은 생략합니다.

선택 사항인 CLI 및 서버 부하 검사는 보고서를 만든 실행 파일로 수행합니다. 검토한 프로젝트를 변경하지 않고 이번 측정에 해당하는 부분 증거를 출력합니다. 생성한 HTML 페이지 10개와 복사한 TSX 예제의 첫 지도, 페이지 100개와 1,000개, 한 페이지에 있는 목록 항목 10,000개의 순서를 검사합니다. 예제 저장 30회 각각에 대해 쓰기 완료부터 서버가 새 문구를 포함한 패치를 반환할 때까지 측정합니다. 안정성은 두 페이지의 지도를 만드는 별도 프로세스 1,000개로 검사하며 매번 다른 제목이 모델에 있는지 확인합니다. 충돌, 변경 누락, 오래된 출력 또는 실행 파일 불일치가 발생하면 수집을 중단합니다. 브라우저 그리기, 전환, 프레임 속도, 최대 메모리, 안전성 모니터링과 독립적인 사례 관측은 미측정으로 남습니다. 기존 측정 자료는 별도 파일로 보존합니다.

```sh
npm run --silent measure:viewer-load -- inventory.json /path/to/dui > load.json
npm run --silent check:viewer-readiness -- inventory.json --proof=load.json > load-decision.json
```

부하 검사 시작 전 보고서와 검증 목록이 다르면 중단합니다. 지도 생성 전후에 파일 내용과 메타데이터를 비교하고 새로고침 중에는 복사한 프로젝트에서 의도한 테스트 파일 변경만 허용합니다. 비교 시간은 지연 시간에서 제외되지만 파일 시스템 캐시가 미리 채워질 수 있습니다. `workload.checkedMaps`는 완료한 지도 비교 횟수입니다. 일시적인 쓰기까지 배제할 수 없어 `sourceWrites`는 미측정으로 둡니다.

실행 파일 경로 뒤에 `--observe-inputs`를 추가하면 지도 생성과 새로고침 중에 생성한 입력 디렉터리와 하위 경로를 감시합니다. Linux에서는 inotify를, macOS에서는 kqueue를 사용합니다. 각 구간의 시작과 끝에 인접 디렉터리에서 만들고 바로 삭제한 파일을 감지해야 합니다. 감시 오류, 예상 밖의 경로, 확인용 파일이나 예정된 수정의 감지 누락이 발생하면 수집을 중단합니다. 반복 측정과 새로고침 구간에서만 각각 지정한 페이지와 소스 파일의 테스트 수정을 허용합니다. 기존 파일 비교도 유지합니다. `workload.inputWatch`에 `observedWindows`와 `transientProbes`를 기록합니다. 파일 시스템 알림은 늦게 도착하거나 합쳐지거나 누락될 수 있고 작성자를 식별할 수 없습니다. 별도 근거가 없으면 `sourceWrites`는 미측정으로 둡니다.

실행 파일 경로 뒤에 `--map-rss`를 추가하면 새 입력으로 지도를 네 번 더 생성합니다. `workload.mapRssBytes`에 10, 100, 1,000페이지와 항목 10,000개인 한 페이지의 최대 상주 메모리를 바이트로 기록합니다. macOS에서는 `/usr/bin/time`, Linux에서는 GNU time을 사용합니다. 측정값이 없거나 잘못되면 중단합니다. 각 지도 생성 명령만 측정하므로 열려 있는 뷰어는 제외됩니다. 이 값으로 `normalPeakBytes`나 `largePeakBytes`를 판정하지 않습니다.

카드 전환, 프레임 속도, 열려 있는 뷰어의 메모리를 측정하는 도구는 현재 없습니다. 이전 `--viewer-session` 옵션은 2026-12-21에 제거한 React 뷰어를 조작했습니다. GPUI 뷰어 검사가 값을 제공할 때까지 `switchMs`, `panZoomFps`, `normalPeakBytes`, `largePeakBytes`를 생략합니다. 배포 판정에는 각각 미측정으로 표시됩니다. 캠페인마다 벤치마크 파일을 하나만 사용합니다.

### 경로별 언어 계획

웹 매니페스트(`dui.json`) 최상위의 `routeLocales`는 정확히 일치하는 경로마다 언어 하나를 선택한다. 새 경로를 만들지 않는다. 쿼리 문자열과 프래그먼트는 연결에 영향을 주지 않는다. 값은 언어 태그여야 하며 `locales` 목록이 비어 있지 않으면 그 목록에 있어야 한다. 연결하지 않은 경로는 기존 언어 선택지를 유지한다.

```json
{
  "path": "/en/products/tea",
  "scenarios": [{ "path": "/ko/products/rice" }],
  "locales": ["en", "ko"],
  "routeLocales": { "/en/products/tea": "en", "/ko/products/rice": "ko" }
}
```

Next.js App Router 자동 탐색은 선택한 앱의 `.next/app-path-routes-manifest.json`, 버전 4 `.next/prerender-manifest.json`과 `.next/server/app` 아래의 대응하는 비어 있지 않은 HTML을 확인한다. 소유 페이지가 유일하고 이스케이프 없는 ASCII 값 하나가 한 경로 구간을 차지하는 매개변수만 지원한다. 매니페스트는 각각 8 MiB까지 읽는다. 자동 확장은 확인된 경로 최대 4,096개와 인코딩된 경로 레코드 합계 8 MiB까지 허용한다. 어느 한도든 넘으면 템플릿을 유지하고 경로 상태 진단을 기록하며 일부 목록만 공개하지 않는다. 계획 단계에서는 여러 사례가 경로와 언어 표를 공유한다. 기존 실행 아카이브의 바이트 한도는 그대로 적용한다. `maxRoutes`를 적용할 때 정적 경로가 우선한다. `path`나 `scenarios`를 명시하면 동적 템플릿에서 경로를 자동 추가하지 않는다.

`locale` 또는 `lang` 매개변수가 하나이고 값이 `locales` 또는 앱의 `locales/`, `messages/` 아래 카탈로그 이름과 일치하면 해당 경로에 언어를 연결할 수 있다. `localesDir`로 디렉터리를 지정할 수 있다. 자동 탐색은 2 MiB 이하의 JSON 객체를 읽는다. 명시한 연결이 우선한다. 계획한 언어만으로는 번역, 쿠키, 서버 응답을 검증할 수 없다. 선택한 문서는 브라우저 없는 실행 결과로 확인한다. [상태 후보](source-model.md)를 참고한다.

[한·영 예제](../../examples/locale-products)를 로컬에서 실행해 두 경로를 확인할 수 있다. 사전 렌더링한 각 화면의 카드 제목은 실제 경로다. 공개 데모에는 이 회귀 테스트 예제를 포함하지 않는다.

### HTML 카드

소스 모델 미리보기에서는 선택한 컴포넌트의 루트 `html`에서 확인한 `lang`과 `dir`을 격리된 문서 또는 해당 카드 안의 본문 래퍼에 적용한다. 하위 요소는 값을 재정의할 수 있다. 모델에 있는 SVG 그래픽의 직접 자식인 `title`과 `desc`에서는 일반 텍스트를 메타데이터로 유지한다. 렌더러는 이 안에서 지원하지 않는 마크업을 생략하고 불확실성을 기록한다. 이 속성들만으로 번역이 정확한지는 확인할 수 없다.

웹 캡처는 PNG 옆에 `HASH-WIDTH.html`을 저장하고 `observation.htmlSnapshot`에 기록한다. 항목은 `file`, `bytes`, `fidelity`(스냅샷을 캡처 폭으로 다시 렌더링했을 때 달라진 픽셀 비율. 캡처가 끝난 뒤 캡처 브라우저에서 측정하고, 스냅샷과 PNG가 그대로면 다시 쓴다), `omitted`(교차 출처 이미지나 브라우저가 읽기를 거부한 캔버스처럼 파일에 넣지 못한 리소스), `assets`다. 8 KiB 이상인 폰트와 이미지는 실행마다 한 번만 스냅샷 옆에 `asset-SHA256.EXT`로 저장하고 스냅샷은 그 이름으로 참조한다. 그래서 같은 폰트를 쓰는 화면이 각자 사본을 갖지 않는다. `assets`는 스냅샷이 쓰는 이름 목록이다. 스냅샷에는 스크립트가 없다. 입력 값과 열린 다이얼로그는 그대로이고, 애니메이션은 PNG를 찍은 순간의 상태로 보인다.

지도는 카드가 화면에서 폭 320 CSS px 이상이고 `fidelity`가 0.5 % 이하이면 스냅샷으로 카드를 그린다. 아니면 PNG를 그린다. 스냅샷 프레임은 한 번에 최대 12개까지 올리고, 화면 밖으로 나간 카드는 PNG로 돌아간다. 프레임은 스크립트와 같은 출처 접근을 막은 샌드박스이고, 뷰어는 인라인 스타일과, `data:` 또는 뷰어에 있는 그 실행의 공유 에셋에서 온 이미지·폰트만 허용하는 콘텐츠 보안 정책으로 스냅샷을 제공한다. 스냅샷에는 `/archive/r/RUN/` 아래를 가리키는 `<base>`를 붙여 제공하므로 에셋 이름은 그 실행 안에서 해석된다. 검증 근거는 계속 PNG이며, 인스펙터는 카드가 둘 중 무엇을 보여 주는지 표시한다.


### 폭 미리보기

인스펙터의 **폭 미리보기**는 선택한 화면을 320 CSS px 이상 아무 폭으로나 보여 준다.

프로젝트를 실행할 수 있으면(**반응형 미리보기**와 같은 조건) 실행 중인 앱에서 라이브 세션으로 소스를 그 폭으로 렌더링하며, 스크립트도 포함된다. 폭을 바꾸면 프레임이 따라 바뀐다. 캡처로 기록되지 않으며 커버리지에도 세지 않는다.

그렇지 않으면(예: 프로젝트가 없는 곳에서 연 기록) 캡처의 HTML 스냅샷을 그 폭으로 다시 배치해 보여 준다. 고른 폭에 가장 가까운 캡처 폭에서 시작한다. 스냅샷은 미디어 쿼리가 든 스타일시트를 가지지만, 다른 폭에서 스크립트가 고르는 레이아웃(예: 특정 폭 아래에서 다른 메뉴를 렌더링하는 컴포넌트)은 없다. 캡처한 폭은 캡처했다고 표시하고, 그 밖의 폭은 미검증 CSS 재배치 미리보기로 표시한다. 라이브 세션을 열지 못하면 대화상자가 이유를 알리고 스냅샷을 보여 준다.

스냅샷을 다른 폭에서 얼마나 믿을 수 있는지 알리기 위해, 매니페스트에 `"htmlReflow": true`가 있는 실행은 각 화면의 스냅샷을 그 화면의 다른 캡처 폭(같은 상태·시나리오·로캘)으로 다시 그려 그 폭에서 찍은 PNG와 비교한다. `report.json`은 각 쌍을 `htmlReflow.pairs`에 `path`, `from`, `to`, `mismatch`로 기록하고 `measured`, `reused`, `ms`도 기록한다. 스냅샷과 PNG 이름은 내용의 해시이므로, 같은 dui·Chromium 빌드로 이미 잰 쌍은 다시 그리지 않고 `~/.dui/reflow`에서 읽는다. 모든 캡처가 캐시에서 온 실행은 아무것도 재지 않는다. 스냅샷 미리보기는 이 결과를 보여 주고, 그 화면의 어느 쌍이라도 0.5 %를 넘게 다르면 스크립트도 레이아웃을 바꾼다고 경고한다.

### Canvas 검증

[로컬 번들](render-gpui.md#serve-a-saved-run)로 [GPUI 뷰어 검사](../../.github/workflows/gpui-viewer.yml)를 실행한다.

npmgraph 기록에서 화면 노드 2개, 출처와 선택자 근거가 붙은 발견 링크 1개(재생 미검증 표시), 375px·1280px 캡처 총 4장을 확인했다. Chrome에서 상태와 폭 펼치기, 선택한 화면에서 라이브 세션 열기, 두 개 조작 요소 픽스처의 `boolean`·`enum` 값 편집 및 검증된 버전 저장, 선택한 화면을 유지한 채 전체 지도로 복귀, 키보드 포커스 복귀, 새로고침, 뒤로 가기를 검증했다. 설치된 CLI는 기존 독립 갤러리를 연다.

새 지도에서는 캡처한 화면의 DOM에서 다른 캡처 주소를 가리키는 같은 출처 링크를 찾으면 방향이 있는 선을 그린다. 같은 링크가 반복돼도 한 선으로 표시하며, 해당 링크를 관측한 폭에서만 보여준다. 선은 이동할 수 있는 링크가 있었다는 근거다. 실제 이동 성공은 재생으로 확인한다.

링크 선은 카드 테두리가 아니라 카드에 그려진 캡처에서 대상으로 가는 링크 요소에서 시작한다. 뷰어는 캡처에 기록된 요소 트리에서 그 요소를 찾는다. `href`가 대상 경로로 해석되고 사각형이 비어 있지 않은 `a` 요소다. 같은 화면으로 가는 요소가 여러 개이면 문서 순서상 첫 요소에서 시작하고, 카드를 선택하면 나머지 요소도 테두리로 표시한다. 선은 카드의 위아래 테두리 중 가까운 쪽으로 곧게 빠져나가고, 한 카드에서 나가는 선들은 서로 겹치거나 교차하지 않도록 높이를 달리한다. 시작점은 캡처 자체의 좌표로 정하므로 PNG와 HTML 스냅샷에서 같다. 다이얼로그 선이나 접힌 메뉴 안의 링크처럼 보이는 폭에서 그런 요소가 없는 선은 카드 테두리에서 시작한다. 여러 줄로 줄바꿈된 링크는 조각들을 감싼 사각형 하나로 기록되므로, 선은 글자 위가 아니라 그 사각형의 위나 아래 가운데에서 시작한다. 비교하려면 **Map options** › **연결선 시작점**을 **카드 테두리**로 바꾼다(URL 키 `edges=card`). 그러면 모든 선이 예전처럼 카드 테두리에서 시작하고, **링크 요소**를 고르면 다시 링크 요소에서 시작한다.

프리뷰는 실행 폴더를 하나 이상 받는다. 인자가 없으면 `~/.dui/projects`에서 저장된 화면 지도를 찾는다. **Select workspace**에서 프로젝트·기록된 브랜치·버전을 선택한다. 레일에는 작업 선택, 테마, 접기만 이 순서로 둔다. 화면 찾기·연결 방식·연결선 시작점·캡처 폭은 **Map options**에 둔다. 카드를 선택하면 해당 화면의 상태·폭·검증 결과·누락 이미지 사유·관측된 링크 근거와 **Open live session** 동작을 보여준다. 전체 지도로 돌아와도 선택한 화면이 유지된다. 카드에는 기록된 상태와 폭 전체에서 캡처되지 않은 칸, 캡처 후 미검증 칸, 렌더 불가 칸 수를 각각 표시한다. 보관된 입력 상태가 있는 소스 모델 카드에는 검색 가능한 **State** 컨트롤이 있고 화면 상세에도 같은 컨트롤이 표시된다. 선언된 기본값을 먼저, 다른 선언 상태를 다음에 보여 주고 타입에서 유도한 mock 상태를 그 화면에서 도달 가능한 입력별로 묶는다. URL `state` 매개변수가 딥링크의 기준이며, mock 상태를 선택하면 카드에 작은 `mock` 표시와 타입·소스 위치 출처가 나타난다. **Map options → All map cards**의 **미해결 표시 숨기기**로 되돌릴 수 있는 무표시 비교를 할 수 있다. 소스 모델 카드의 미해결 개수 표시를 숨기되 카드와 모델 기하 배치는 유지하고, 원래 미해결 사실은 아카이브에 그대로 남는다.

네이티브 데스크톱 개요는 서로 연결된 화면 그룹마다 모든 화면을 잇는 최소한의 연결선을 그린다. 화면을 선택하면 생략됐던 연결선을 포함해 해당 화면으로 들어오거나 나가는 모든 링크를 강조한다. 화살표는 기록된 방향과 근거 유형을 유지한다. 선택한 화면이 없으면 마우스를 올린 화면의 연결선을 미리 볼 수 있다.

같은 프로젝트 ID는 모든 브랜치·워크트리·버전에서 같은 이름을 쓴다. 첫 캡처를 저장할 때 기본 프로젝트의 `package.json` 이름을 기록하고, 이름이 없으면 루트 폴더명을 쓴다. 기존 로컬 기록은 `dui history`가 이름을 등록한다.

**화면 찾기** 또는 `Cmd+K` / `Ctrl+K`로 캡처된 경로를 검색한다. 방향키로 결과를 이동하고 Enter로 선택한 화면을 연다. 네이티브 데스크톱 지도에서도 경로와 표시 이름으로 검색할 수 있다. Esc를 누르면 화면 찾기 버튼으로 키보드 포커스가 돌아간다. 데스크톱 지도에서는 미니맵을 켜고 끌 수 있다. `/`에서 정상 응답을 받은 문서가 마운트 중 동일 출처의 다른 경로로 이동하면 상세 패널에 요청 경로와 관측된 목적지가 표시된다.

새 Chromium 캡처는 CLI·MCP의 `inspect`와 웹·데스크톱 검사기에 `screenEvidence`를 제공합니다. 캡처 상태는 캡처 검사의 결과입니다. 화면 검증에는 성공한 문서 응답, 요청 경로 도달(또는 허용된 시작 경로 리디렉션), 페이지 안정화, 프로젝트의 `readySelector`와 일치하는 보이는 요소가 필요합니다. 기본 준비 조건만 사용하면 화면은 미검증으로 남습니다. 같은 출처의 canonical 링크가 하나이면 선언한 주소와 실제 도착 경로를 자동 비교합니다. 검사기에서 실제 페이지 제목을 확인할 수 있습니다. `mock`, `hybrid`, `live` 모드에서 추적된 런타임 API 호출은 `observation.apiResponses`에 `status`, `provenance`와 함께 응답 본문을 관측할 수 있을 때만 선택적 `sha256`(정확한 응답 본문 바이트의 소문자 16진수 SHA-256)과 `bytes`(바이트 길이)를 기록합니다. 본문을 얻을 수 없으면 `sha256`과 `bytes`를 생략하며 원문 본문은 절대 저장하지 않습니다. 기존 아카이브는 당시 기록한 근거를 유지합니다.

웹 뷰어의 **요소 인스펙터**에서 **요소 프레임**을 켜면 캡처에 기록된 요소의 경계가 보입니다. **정렬 가이드**를 켜면 선택한 요소의 가장자리나 두 컨트롤 사이의 정렬 차이를 볼 수 있습니다. 두 기능은 각각 켜고 끌 수 있으며 기본값은 꺼짐입니다. 뷰어는 같은 화면·시나리오·상태·언어에서 식별할 수 있는 형제 컨트롤을 가장 가까운 좁은 폭과 넓은 폭의 캡처와 비교합니다. 양쪽에서 가장자리나 중심선이 1 CSS 픽셀 이내로 맞았는데 선택한 폭에서 그 정렬이 모두 깨지면 해당 컨트롤 쌍, 차이, 비교한 폭을 표시합니다. 의도한 반응형 배치 변화도 표시될 수 있습니다. 비교 근거가 부족해도 기록된 요소 경계는 직접 확인할 수 있습니다. Chromium에서 긴 페이지를 촬영할 때는 세로 스크롤바가 차지하던 공간을 유지합니다. 이전 아카이브에는 브라우저가 촬영 시 배치를 바꾸기 전에 측정한 좌표가 있을 수 있습니다. PNG와 프레임이 일치하지 않으면 해당 페이지를 다시 캡처하세요.

**지도 옵션 → 지도 전체 카드**에서 **요소 프레임**과 **정렬 가이드**를 각각 켜거나 끌 수 있습니다. 각 카드는 표시 중인 이미지에 기록된 좌표를 사용합니다. 정렬 변화가 감지되면 가이드가 그중 가장 큰 차이와 측정값을 표시합니다. 비교할 변화가 없으면 캡처에서 겹치지 않는 형제 컨트롤이 가장 많이 공유하는 행과 열을 표시합니다. 캡처 근거가 없거나 어느 이미지의 좌표인지 불분명하면 오버레이를 생략합니다.

프로젝트 디렉터리에서 `dui recheck RUN`을 실행하면 캡처가 미검증·렌더링 불가였거나 기록된 화면 검증에 실패한 항목만 다시 확인합니다. 현재 프로젝트에서 이전 경로·상태 입력값·너비·로캘로 새로 렌더링합니다. 별도 매니페스트를 쓰려면 `dui recheck RUN PROJECT MANIFEST`를 실행합니다. MCP 도구 `recheck`는 `run`, `project`, 선택적 `manifest`를 받습니다. 새 아카이브에는 선택한 항목만 담기며, `recheck.source`에 원본 경로를, `selected`, `skipped`, `resolved`, `remaining`에 대상·건너뜀·해결·미해결 수를 기록합니다. 검증 근거가 부족한 항목이 남으면 CLI 종료 코드는 `5`입니다. 원본 항목이 모두 통과했으면 렌더러 실행과 아카이브 생성 없이 `0`으로 종료합니다.

PR 검토 시 두 브랜치를 캡처하고 `dui diff --base main --regressions-only --markdown`을 실행합니다. 각 브랜치에서 해당 앱의 최신 캡처를 사용하며, 선택적 재검증과 라이브 편집 기록은 건너뜁니다. 비교할 실행을 직접 지정하려면 `dui diff BEFORE AFTER --regressions-only`를 사용합니다. 경로·시나리오·상태·너비·로캘이 같은 항목의 캡처 검증과 화면 검증을 각각 비교합니다. 기준 브랜치에서 통과한 검사가 변경 브랜치에서 실패한 것으로 기록됐을 때만 회귀로 판정합니다. JSON의 `verification.regressions`에서 해당 항목을 확인할 수 있으며, 비교한 검사 수와 짝을 찾지 못한 항목 수도 함께 제공합니다. 근거가 없는 검사는 미상으로 남습니다. 비교가 완료되면 회귀가 있을 때 CLI 종료 코드는 `5`, 없을 때는 `0`입니다. 비교할 검사가 하나도 없으면 판정은 `inconclusive`이며 회귀 전용 CLI의 종료 코드는 `2`입니다. MCP `diff`에 `regressionsOnly: true`를 전달하면 같은 판정을 데이터로 받습니다.

GitHub의 **Compare base and head captures** 검사는 PR이 열리거나 갱신되면 실행됩니다. 이벤트에 기록된 두 커밋 SHA를 체크아웃하고 기준 커밋에서 빌드한 dui 하나로 양쪽에 있는 각 웹 프로젝트를 새 아카이브에 캡처합니다. Git이 추적하는 `index.html` 또는 `package.json` 옆의 `dui.json`에서 프로젝트를 찾습니다. 중첩된 정적 페이지는 상위 프로젝트에 포함되며 npm 앱은 잠금 파일로 의존성을 설치합니다. 선택한 프로필이 URL 없이 로컬 명령을 지정하고 npm 빌드 스크립트가 있으면 각 체크아웃에서 경로 탐색 전에 빌드합니다. 빌드가 실패하면 비교 결과는 판단 불가입니다. 실행 가능한 캡처 호스트가 기본 소스 맵 탐색과 다르면 선택적 `dui.capture.json`을 둘 수 있습니다. 프로젝트의 캡처 호스트를 시작할 수 없으면 비교 결과는 판단 불가가 되며, 검사는 다른 호스트로 대체하지 않습니다. 경로·상태 입력값·너비·로캘·준비 조건은 각 커밋의 프로젝트 설정과 dui의 자동 탐색에서 가져옵니다. 작업 요약에는 두 SHA, 한쪽에서만 발견된 프로젝트나 짝을 찾지 못한 항목, 새 실패의 관측 근거가 표시됩니다. 회귀가 있거나 판정할 수 없으면 검사가 실패합니다. 수정 커밋을 푸시하면 다시 캡처합니다. PR 편집(기준 브랜치 변경 포함)도 이 검사를 다시 실행합니다. 불필요한 재시작을 줄이는 안전한 편집 절차는 [작업 흐름 §7](workflow.md#7-pr)을 참고하세요.

지도는 먼저 캡처 정보로 프레임 크기를 추정한다. 렌더링 후에는 캡션을 포함한 카드의 실측 높이로 행 위치와 연결선 여백을 계산한다. 이미지가 로드되거나 카드 크기가 바뀌면 배치를 갱신한다.

`chrome-oracle geometry` 보고서는 렌더러가 위치를 검증하지 못한 각 모델 요소를 노드 ID를 키로 삼아 `positioningSources`에 한 번씩 저장한다. 각 기록에는 `reason`, `approximation`, `properties`, `parentSourceNodeId`가 들어 있다. `positioningExclusions` 또는 `rows[].positionUncertainty`의 `sourceNodeId`에서 시작해 `null`이 나올 때까지 `parentSourceNodeId`를 따라가면 위치가 불확실한 요소를 가까운 순서대로 확인할 수 있다. 해당 요소 자체의 위치가 불확실하면 그 요소부터 시작하며 Chrome에서 짝을 찾지 못한 조상도 포함한다. `relativeRows`와 `relativeExclusions`의 `rootNodeId`도 같은 최인접 요소를 가리킨다.

가장 가까운 요소별로 행을 집계하면 각 요소를 가리키는 행 수를 알 수 있다. 경로에 위치가 불확실한 다른 요소가 남아 있으면 가장 가까운 요소의 불확실성만 해소해도 그 행은 여전히 페이지 좌표 측정에서 제외된다. 마지막 불확실성까지 해소해도 상자의 위치와 크기가 정확하다고 단정할 수 없다. 비교를 다시 실행해 측정해야 한다.

스타일시트를 읽지 못하면 모든 요소의 `display`가 미확정으로 남을 수 있다. 이때 레이아웃은 `head`, `style`, `script`, `title`, `template`처럼 HTML이 숨기는 요소에 [HTML 표준 §15.3.1](https://html.spec.whatwg.org/multipage/rendering.html#hidden-elements)의 기본값을 쓰므로 그 원본 텍스트를 그리지 않는다. 이것은 증명이 아니다. 값은 미확정으로 남고, 스타일시트는 계속 보고되며, 원본 텍스트도 모델에 남는다. `style { display: block }`처럼 증명된 `display`가 있으면 요소를 그대로 표시한다. HTML이 숨기지 않는 요소는 상자를 유지한다.

### 참조 비교의 출처 근거

`chrome-oracle audit` 또는 `chrome-oracle geometry`의 결과를 회귀 근거로 쓰기 전에 보고서의 `provenance`를 확인한다. 두 도구는 같은 선택 입력을 받으며 점수나 제외 규칙을 바꾸지 않는다. 스타일 감사는 다음과 같이 실행한다.

```sh
cargo run --locked -p dui-check --example chrome-oracle -- audit \
  --model expanded.json --component COMPONENT --chrome chrome.json \
  --out report.json --fail-on-wrong
```

다음 명령으로 상자를 같은 참조 데이터와 비교한다. `--boxes`는 필수다.

```sh
cargo run --locked -p dui-check --example chrome-oracle -- geometry \
  --model expanded.json --component COMPONENT --chrome chrome.json \
  --boxes boxes.json --out geometry.json
```

`dui layout-boxes`는 브라우저 없이 이 상자를 만든다. 참조 데이터의 뷰포트와 `scroll` 위치를 전달한다.

```sh
dui layout-boxes expanded.json --component COMPONENT --width PX --height PX \
  --scroll-x PX --scroll-y PX --tree-out tree.json --out boxes.json
```

`--scroll-x`나 `--scroll-y`를 주면 `--out`의 상자는 스크롤한 페이지에 보이는 자리에 놓인다. 변형까지 적용한 값이며 `getBoundingClientRect()`의 결과와 같다. 이 옵션이 없으면 레이아웃 좌표를 유지한다. 고정 상자는 제자리에 있고, sticky 상자는 화면 안에 머물며, 위치는 콘텐츠 끝에서 멈춘다. 이 옵션은 이 비교에만 쓴다. 뷰어는 페이지를 직접 움직인다.

이 상자에 없는 정보는 모델에서 읽는다. 불확실한 위치, 적용 여부를 모르는 글꼴, 자리표시자가 여기에 속한다. 배경은 모델에 확정된 단색이 있을 때만 비교한다. 이미지, 그라데이션, 미해결 값, 컨트롤에 브라우저가 주는 배경은 보고서에 비교할 수 없는 항목과 이유로 남는다. 남은 제한은 다음과 같다.

- 인라인 수준 상자 안의 스크롤 컨테이너가 가린 콘텐츠도 페이지 길이에 들어간다.
- 따로 배치되는 인라인 수준 상자 안의 고정 상자나 sticky 상자는 그 상자와 함께 움직인다.
- 뷰포트의 스크롤바는 공간을 차지하지 않으며, 오른쪽에서 왼쪽으로 쓰는 페이지는 음수 위치로 스크롤하지 않는다.
- 변형이 미해결인 상자는 자리가 없다. 보고서는 이 상자를 미검증으로 남긴다.
- `system-ui`처럼 페이지가 직접 제공하지 않는 글꼴의 글은 dui 뷰어가 그리는 대로 뷰어의 글꼴로 측정한다. Chrome은 컴퓨터에 설치된 글꼴을 쓴다. 해당 행도 비교에 포함되며, 이런 차이는 레이아웃이 아니라 글꼴에서 올 수 있으므로 보고서의 `machineFonts`에 글꼴 이름을 적는다.

참조 캡처를 명시적으로 실행하려면 다음 명령을 사용한다. 로컬 빌드에서는 `--url URL`을 `--html dist/index.html --root dist`로 바꾼다. 진입 파일과 리소스는 제공 루트 안에 둔다. 도구는 실행 중인 브라우저 버전과 UA 기준 자료 버전을 표준 오류에 구분해 출력한다. 글꼴 최솟값 두 개를 직접 지정하지 않으면 기준 자료를 사용한다. `npm run test:oracle-alignment`로 `en-US`와 `ko-KR`에서 워커와 Chrome을 비교한다. 브라우저 검사를 건너뛰면 동등성은 미검증 상태다.

```sh
cargo run --locked -p dui-check --example capture-chrome-reference -- --capture \
  --url "http://127.0.0.1:PORT/route" \
  --width 1440 --height 920 \
  --locale en-US --timezone UTC \
  --out reference.json
```

1. 확장에 쓴 프로덕션 빌드 산출물 전체와 참조를 캡처할 때 제공한 산출물 전체를 보존한다. 수집 시점에 각 불변 아카이브의 SHA-256을 기록하고 `--model-build-sha256 HEX --chrome-build-sha256 HEX`로 두 해시를 전달한다. 도구는 이 기록을 신뢰한다. 모르는 해시는 생략한다. 소스 리비전이나 스타일시트 해시, 같은 디렉터리 이름만으로 두 빌드를 식별할 수 없다.
2. 기록한 확장 크기를 `--model-width PX --model-height PX`로 전달한다. `--boxes`의 박스가 같은 확장과 뷰포트에서 나왔는지 확인한다. Chrome 덤프는 `viewport`와 최종 `url`을 제공한다. 최종 경로를 `executedDocument.url` 또는 컴포넌트의 유일한 화면 경로와 대조한다. 쿼리와 프래그먼트 차이도 반영한다.
3. 같은 단계를 비교한다. 참조가 `settle.settled: true`이면 `dui expand --execute --execute-time-ms settle`로 안정된 상태를 선택하고 `executedDocument.time.selection`을 확인한다. 초기 HTML 문서에는 스크립트 효과가 아직 반영되지 않았다. 통합 실행 결과로는 정확한 단계를 입증할 수 없다.

`matched`일 때만 이 필드들의 일치가 확인된다. 행의 변화를 회귀로 판단하기 전에 참조 유효성과 기존 검증 제외 항목을 확인한다. `inconsistent` 또는 `insufficient`이면 원본 행은 탐색에만 쓴다. `conflicts`와 `missing`을 확인하고 조건이 맞는 근거를 다시 수집한다. `provenance`가 없는 이전 보고서도 탐색에만 쓴다.

선택적으로 Chrome 위치 측정 자료를 수집할 때는 페이지가 안정된 뒤 측정 직전에 CSS 애니메이션을 멈춘다. 실행 중인 유한 CSS 애니메이션과 전환은 끝내고 무한 CSS 애니메이션은 시간 0에 고정한다. 스크롤 타임라인과 스크립트 애니메이션은 그대로 둔다. `dump.settle.styleAnimations`에 `mode` `finish-finite-hold-infinite-at-zero`와 `finishedTransitions`, `finishedAnimations`, `heldAtStart`, `failed`, `running`의 수를 기록한다. 참조 모드에서는 소유 요소에 속성을 추가하지 않는다.

두 보고서는 `provenance.chrome.styleAnimations`에 모드와 집계를 담는다. `failed`와 `running`이 모두 0인지 확인한다. 고정된 반복 애니메이션에는 안정된 종료 상태가 없다. 배율이 0이면 보이는 상자가 없을 수 있으므로 오차 개수와 비교 대상 수를 함께 확인한다. 이전 자료에는 이 근거가 없다. 애니메이션 시점 정보는 출처 판정, 제외 규칙이나 채점 방식을 바꾸지 않는다.

### 뷰어 디자인 시스템

뷰어는 첫 화면을 그리기 전에 저장된 테마를 적용한다. 시스템 설정을 선택하면 아카이브를 불러오는 동안에도 기기의 테마 변경을 반영한다.

[공통 색상표](../../apps/desktop/src/tokens.rs)와 GPUI 컨트롤을 사용한다. 아이콘 버튼에 접근 가능한 이름을 지정하고 상세 화면을 닫을 때 키보드 포커스를 복원한다. 두 테마 모두 390×844와 1440×920에서 탐색과 화면 간 연결을 확인한다. 레이블을 읽을 수 있고 조작 요소가 가려지지 않아야 한다.

<a id="document-preview-scheme"></a>

### 화면을 다시 열 때의 문서 색상

각 카드는 `documentStyle.colorScheme`에 저장된 [문서 색상 모드](source-model.md)를 따른다. 색상 모드가 확인되지 않으면 밝은 색상으로 표시하고 `colorScheme`을 미확정 항목으로 보고한다. 뷰어의 초기 테마만으로 문서의 색상 모드를 판단하지 않는다. WebAssembly 뷰어에서 테마를 선택하면 뷰어를 닫을 때까지 미리보기에 그 선택을 적용한다. 밝은 테마를 다시 선택해도 명시적으로 선택한 설정이 유지된다. 저장된 모델은 바뀌지 않는다.

`npm ci`를 실행한 뒤 `DUI_GPUI_WEB_DIR`에 빌드된 뷰어 경로를 지정한다. [검색 예제](state-machine.md)에 색상 모드를 지정하지 않는 [컴파일된 규칙](../../fixtures/state-replay/scheme.built.css)을 추가한다.

```sh
cargo build --locked -p dui
app=$(mktemp -d)
cp fixtures/state-replay/index.html "$app/"
cat fixtures/state-replay/catalog.built.css fixtures/state-replay/scheme.built.css > "$app/catalog.built.css"
node_modules/.bin/tsc --ignoreConfig --target es2022 --module esnext --skipLibCheck --outDir "$app" fixtures/state-replay/client.ts
home=$(mktemp -d)
run=$(HOME="$home" target/debug/dui --offline map "$app" | jq -r .output)
HOME="$home" target/debug/dui --offline expand "$run/source-model.json" --component 'index.html#document' \
  --inputs fixtures/state-replay/inputs.json --execute --width 390 --height 844 --out "$run/expanded-model.json"
jq '.documentStyle | {rootFontSize, colorScheme}' "$run/expanded-model.json"
cp "$run/expanded-model.json" "$home/before.json"
HOME="$home" target/debug/dui --offline serve "$run" --port 0 --viewer gpui --no-execute
```

출력된 주소에 `?reports=all`을 붙여 연다. 390×844에서 확인한 뒤 1440×920에서 반복한다. 두 뷰어 모두 컴파일된 검색 예제에서 `rootFontSize`가 16px임을 확인할 수 있다. 미확정 항목은 `colorScheme`뿐이다. 웹 뷰어의 테마 버튼에 포커스를 두고 Enter 키를 누른 다음 버튼을 클릭한다. 두 번 모두 미확정 항목은 0개다. 서버를 중지한 뒤 `cmp "$home/before.json" "$run/expanded-model.json"`을 실행해 모델이 그대로인지 확인한다.

대조군에는 `catalog.built.css`만 사용한다. 밝은 모드가 명시되어 있어 두 뷰어 모두 처음부터 미확정 항목이 0개다. 이전 기록에는 루트 글꼴 크기가 빠져 있을 수 있다. [두 뷰어의 보고서](https://github.com/de-novo/dui/issues/2320)에서 `colorScheme`을 다른 미확정 항목과 구분해 비교한다.

위의 0개는 `unresolved` 항목 수다. 이 카탈로그에서 GPUI Web은 `system-ui` 대체 사실을 `unrenderable`에 별도로 기록한다. [줄바꿈](#system-ui-line-break)과 이 항목을 함께 확인한다.

<a id="system-ui-line-break"></a>

### 시스템 글꼴에 따른 줄바꿈 확인

[위의 카탈로그](#document-preview-scheme)를 사용한다. 클라이언트를 컴파일한 뒤 매핑하기 전에 스타일시트를 [폭이 좁은 예제](../../fixtures/state-replay/narrow.built.css)로 교체한다. 390×844와 1440×920에서 각각 매핑하고 확장한다. 저장한 모델을 두 뷰어에서 열고 같은 기기의 브라우저에서 같은 빌드를 실행해 **Search**와 **Retry**가 어느 줄에 놓이는지 비교한다.

```sh
f=fixtures/state-replay
cat "$f/catalog.built.css" "$f/narrow.built.css" > "$app/catalog.built.css"
cargo test --locked --manifest-path adapters/render-gpui/Cargo.toml --lib shared::system_ui::
```

버튼에 [페이지 글꼴](../../fixtures/state-replay/page-face.built.css)을 적용해 반복한다. 뷰어가 이미 버전을 고정한 글꼴의 보통 굵기를 사용한다.

```sh
manifest=$(cargo metadata --locked --manifest-path adapters/render-gpui/Cargo.toml --format-version 1 |
  jq -r '.packages[] | select(.name == "damascene-fonts-roboto") | .manifest_path')
cp "$(dirname "$manifest")/fonts/Roboto-Regular.ttf" "$app/control.ttf"
cat "$f/page-face.built.css" >> "$app/catalog.built.css"
```

[macOS 비교 결과](https://github.com/de-novo/dui/issues/2371)에서 폭이 167px일 때 `system-ui`를 쓰면 **Retry**가 다음 줄로 넘어간다. 페이지 글꼴을 쓰면 두 버튼이 한 줄에 들어간다. 운영체제에 따라 글꼴 치수가 다를 수 있다.

따옴표 없는 `system-ui`에 내장 Roboto가 선택되면 GPUI Web은 글리프 경계를 확인할 수 있는 일반 텍스트 구간에 호스트가 측정한 폭을 사용한다. 페이지 글꼴이 제공한 글리프는 그대로 유지한다. 윤곽과 세로 치수에는 여전히 Roboto를 사용하므로 Web 보고서에 `fontFamily`가 `unrenderable`로 표시된다. 호스트가 측정할 수 없거나 스타일에 가변 글꼴 축이 명시된 경우처럼 내장 글꼴의 폭을 유지해야 할 때도 이유를 표시한다. 버튼에 페이지 글꼴을 적용해도 제목이나 입력란에는 여전히 시스템 글꼴이 지정될 수 있다. macOS 시스템 글꼴은 크기마다 자간이 다르다. 그래서 확대하거나 축소한 카드에서 두 뷰어는 페이지 크기에서의 글자 위치를 구한 뒤 그 위치에 배율을 곱한다. 카드에서 텍스트가 차지하는 비율은 그대로 유지된다. 데스크톱 뷰어는 기존 방식으로 글꼴을 선택한다. 이 비교로 [지원 매트릭스](support-matrix.md)의 판정은 바뀌지 않는다.

측정한 구간 안에서는 해당 폭에 맞춰 글리프 묶음 단위로 위치를 조정한다. 기본 글자에 붙은 결합 부호는 함께 움직인다. 경계를 안전하게 판단할 수 없으면 내장 글꼴의 폭을 유지한다.

<a id="portable-source-map"></a>

### 지도에서 컴포넌트 소스 미리보기

신뢰하는 로컬 프로젝트의 `dui.json`에 독립적으로 컴파일할 수 있는 SwiftUI·Compose 소스와 진입점을 선언한다. 경로는 이 파일 기준이다.

```json
{
  "sourcePreviews": [
    { "source": "ios/Settings.swift", "entry": "Settings" },
    { "source": "android/Settings.kt", "entry": "example.Settings" }
  ]
}
```

`dui map .`과 `dui open`을 차례로 실행한다. 카드에는 소스 선언을 표시하며 미검증 상태로 둔다. `dui map`은 컴포넌트를 컴파일해 레이아웃 요소와 관찰된 전이를 소스 SHA-256과 함께 저장한다. 뷰어는 아직 이 미리보기와 스위치를 보여 주지 않는다([#2781](https://github.com/de-novo/dui/issues/2781)). 지도 생성에는 Swift 6 또는 Kotlin 2/JDK가 필요하다. 저장한 지도를 열 때는 뷰어만 있으면 된다. 저장한 미리보기는 실제 iOS·Android 화면이 아니다. 카드에 실제 화면을 보이려면 시뮬레이터나 기기 녹화를 `dui map attach`로 연결한다.

카드의 식별자는 프로젝트, 소스 파일, 정규화된 진입점 이름으로 결정된다. 파일이 없거나 지원하지 않는 호출이 있으면 아카이브에 이유를 저장하며, 뷰어는 이 이유도 아직 보여 주지 않는다. 해당 로컬 프로젝트에서 보관된 지도를 열면 현재 선언과 소스 해시도 확인한다. 변경 후에는 `dui map .`을 다시 실행한다. 소스 미리보기의 네이티브 캡처 시도와 검증 횟수는 모두 0이다. 네이티브 캡처는 정확한 스냅샷 ID와 화면 ID를 지정해 `dui map attach`로 연결한다. 선택한 폭에 캡처가 없는 네이티브 소스 카드는 녹화 자체의 폭으로 녹화를 보여 준다. 저장소 픽스처가 그 예다. **Source preview native captures** 워크플로는 `fixtures/source-preview/Settings.swift`를 SwiftUI로, `Settings.kt`를 Jetpack Compose로 수정 없이 빌드한다. 이를 iPhone 시뮬레이터와 Android 에뮬레이터에서 캡처한다. 각 이미지는 소스·호스트·이미지 SHA-256, 기기, OS, 워크플로 실행과 함께 `fixtures/source-preview-native/recordings/`에 저장된다. Pages 데모는 이를 연결하며, 캡처 이후 소스가 바뀌면 실패한다.

## 2. 모듈과 의존 방향

웹 뷰어는 GPUI WebAssembly 번들을 불러오고 데스크톱은 네이티브 GPUI 진입점을 사용한다. 양쪽 모두 `dui-layout`이 계산한 모델 좌표를 사용한다. 각 경로를 따로 검증한다. [실행 계약](roadmap.md)을 참고한다.

## 3. 데이터와 탐색

`packages/schemas`의 공개 JSON Schema를 통신 계약으로 삼는다. Rust 출력을 스키마와 대조하고 TypeScript 전송 타입은 스키마에서 생성한다. 외부 JSON은 한 곳에서 뷰어 모델로 변환한다. 추가 필드는 허용한다. 현재의 버전 없는 기록은 이전 형식 디코더로 읽고 새 기록에는 스키마 버전을 남긴다. 지원하지 않는 버전이나 잘못된 필수 필드는 해당 실행의 데이터 오류로 표시한다. 다른 실행 기록은 계속 열 수 있다.

저장한 실행 기록은 불변이다. 식별자와 Git 정보는 `snapshot.json`, 칸의 근거는 `report.json`, 연결 구조는 `graph.json`에서 읽는다. ID의 내부 형식을 해석하지 않고 선택한 실행 안에서 조회한다. 브랜치와 워크트리는 기록 필터로 사용한다. 라우트는 `/projects/$project/runs/$run`이고 검색 키는 `screen`, `state`, `width`, `view`다. 키를 생략하면 개요를 열 수 있다. 목록·지도·상세 보기는 같은 선택을 사용한다. 뒤로 가기·새로고침·키보드 복귀 후 선택을 복원한다. 사라진 칸은 누락으로 표시한다.

Rust 서버는 루프백에 바인딩한다. `/api/runs/$project/$run`에서 저장이 끝난 실행을 제공하고, 이미지는 해당 실행 기록에 있는 참조로 조회한다. 뷰어 탐색에는 정적 진입 페이지를 반환한다. 없는 API 기록과 리소스에는 각각 오류를 반환한다. 라이브 변경 권한은 해당 로컬 세션으로 제한한다. 탐색 URL에 제어 자격 증명이나 파일 경로를 넣지 않는다.

### 캡처된 상태 조회

실행 결과의 `report.json`에서 한 칸의 `state`와 `width`를 선택한다.

```sh
dui inspect RUN_DIRECTORY '{"state":"STATE_ID","width":768}'
```

MCP 도구 `inspect`에는 `directory`와 같은 `selection` 객체를 전달한다. 각 항목에는 소스 위치, 소유 함수, 인스턴스, 컴파일러 타입, 관찰된 값이 들어간다. 인스턴스 ID는 해당 칸에서만 유효하다. `slot`과 `instance`를 추가해 하나를 선택하고 `value`로 불리언이나 열거형 후보 값을 검증한다. 이 작업은 값을 변경하지 않는다. `editable`은 캡처 시점에 setter와 지원 타입이 있었는지를 나타낸다. 인스턴스 기록이 없는 이전 캡처는 `instance-evidence-unavailable`을 반환한다.

## 4. 라이브 편집과 실패 처리

알 수 없는 상태, 잘못된 아카이브 입력 또는 대기 중 입력 변경이 있으면 정적 화면을 유지합니다. CLI와 뷰어는 이름이 있는 상태를 같은 방식으로 해석합니다. 뷰어는 선택 항목과 리비전 외에 복원된 입력과 운영체제 언어로도 작업을 구분합니다. 성공 시 `execution.origin`은 디스크 캐시 사용(`cache`)과 새 실행(`run`)을 구분합니다. `execution.mocked`는 모델에 모의 값이 있는지 나타냅니다.

지도와 덱은 카드 미리보기를 그릴 때 작업대용 문서를 추가로 만들지 않습니다. 고정 크기의 미리보기가 한꺼번에 들어오면 프레임마다 최대 16개씩 표시합니다. 지도를 움직이거나 카드를 선택하는 동안에는 대기 중인 미리보기를 프레임마다 하나씩 그립니다. 입력이 100 ms 동안 없으면 원래 처리량으로 돌아갑니다. 큰 지도의 전체 보기는 0.25%까지 축소할 수 있습니다. 휴대전화에서는 캡처된 셀이 없어도 모델 미리보기의 논리 너비를 표시합니다. 선택한 카드, 이미 표시한 내용의 변경, 탐색 링크의 시작점과 기록된 스크롤 위치는 즉시 처리합니다. 대기 중인 미리보기에는 말줄임표를 표시합니다. 축소된 타일의 강조 효과는 애니메이션 없이 적용합니다.

뷰어는 아카이브 모델의 리비전 0부터 변경 사항을 구독합니다. 패치는 명시된 기준 리비전에만 적용합니다. 중간 변경을 놓치면 전체 모델과 그래프를 함께 교체합니다.

지도와 모바일 덱은 뷰어 탭마다 카드 요청을 최대 4개까지 함께 처리합니다. 백그라운드 카드가 최대 3자리를 사용하고 선택한 카드에 1자리를 남깁니다. 반복 요청 사이에도 자리를 유지합니다. 대기 중인 카드를 선택하면 즉시 대기열을 확인합니다. 서버에 이미 등록된 작업은 다음 전경 요청에서 다시 시작하지 않고 우선순위만 높입니다. 백그라운드 요청의 `background=1`은 실행 식별자나 결과에 영향을 주지 않습니다. 서버 세션당 최대 2개를 동시에 실행하며 이 중 백그라운드 실행은 최대 1개입니다. 작업 프로세스의 최대 메모리 사용량이 줄지만 모든 미리보기가 준비되기까지 더 걸릴 수 있습니다. 대기 중인 카드는 정적 내용을 유지합니다. 취소한 요청은 대기열에서 빠지고 통신이 실패하면 자리를 반납한 뒤 재시도합니다.

데스크톱과 모바일 카드는 디스크 캐시 사용 여부와 모의 데이터 사용 여부를 구분해 표시하고 검증 경고도 함께 보여 줍니다. 현재 모델 리비전의 대기 중 응답에만 반복 요청을 보냅니다. 응답이 오래됐거나 리비전이 일치하지 않으면 선택이나 현재 리비전이 바뀔 때까지 정적 카드를 유지합니다.

파일 감시 대상에는 JavaScript 청크와 프로덕션 빌드 산출물도 포함됩니다. 감시 중인 소스를 수정하면 뷰어는 실행에 사용된 빌드 파일 중 수정 시점보다 새로운 파일이 있어야 실행 결과를 표시합니다. 이 검사는 오래된 산출물을 감지하지만 빌드의 원본 소스까지 증명하지는 못합니다. 디스크 캐시는 실행 전후에 알려진 의존 파일의 해시를 비교하고 나중에 발견한 의존 파일은 수정 시각을 확인합니다. 선택된 정적 문서에 열린 또는 닫힌 Shadow DOM이 있으면 일반 DOM에 해당 내용이 빠지므로 정적 대체 화면을 유지합니다.

변경을 감지하면 모델을 갱신하기 전에 20ms 간격으로 파일 크기와 수정 시각을 다시 확인합니다. 연속으로 같은 결과가 나오거나 세 번 더 검사하면 멈춥니다. 이렇게 하면 잠시 파일을 비웠다가 다시 쓰는 과정을 한 번의 갱신으로 묶고, 빌드가 계속될 때 대기 시간을 제한합니다. 쓰는 도중 더 길게 멈추면 별도 변경으로 나타날 수 있습니다.

**분석보다 화면이 먼저입니다.** dui가 실행 중인 로컬 서버를 따라가는 동안에는 저장으로 무엇이 바뀌는지 그 서버가 먼저 알려 줍니다. 그래서 소스 분석은 화면 갱신에 자리를 내줍니다. 파일은 1초에 한 번 훑습니다. 만들고 있는 화면이 없고 마지막 저장 뒤 2초가 지나면 저장된 내용을 분석하며, 늦어도 첫 저장 뒤 6초에는 시작합니다. 서버가 사라지거나 어떤 화면에 그림이 없어지기 시작하면 바로 분석합니다. 그때까지 `/api/source-model`은 `watch.status`를 `stale`로, 이유를 `saved-sources-not-analysed-yet`로 답합니다. `/api/live`는 각 화면의 소스 위치 `place`를 가장 새로운 분석에 따라 `file:line:column`으로 주고, 그 파일이 더 늦게 저장된 동안에는 파일 이름만 줍니다. 시작할 때의 첫 분석은 기다리지 않습니다.

**실시간 지도 동기화.** `dui open --server`로 연 GPUI 웹 뷰어는 가장 최근의 유효한 라우트 분석 결과를 따릅니다. 파일이 생기거나 사라지면 2초 안에 분석을 예약합니다. 분석 중에는 새 경로를 위해 백그라운드 로더 한 개를 비워 둘 수 있습니다. 분석에 실패해도 기존 지도를 다시 불러오기 시작합니다. 각 경로는 해당 페이지를 직접 실행합니다. 백그라운드 로더는 내용이 같고 전체를 읽었으며 가져오는 파일이 없는 스타일시트의 분석 결과를 공유할 수 있습니다. 상대 경로 `@import`는 현재 기록된 응답을 사용해 페이지나 스타일시트 URL 기준으로 다시 확인합니다. 새 화면은 첫 빈자리나 맨 뒤에 링크와 함께 나타납니다. 대기 중인 카드보다 새 화면을 먼저 그립니다. 처음 불러오는 동안에도 다른 파일을 계속 저장할 수 있습니다. 아직 그림이 한 번도 없었던 화면도 같습니다. 저장해도 첫 로딩이 끊기지 않으며, 저장으로 바뀐 화면과 번갈아 불러옵니다. 선택한 화면의 저장이 10초 동안 쉬지 않고 이어지면 그림이 없는 화면 하나를 함께 불러옵니다. 창 크기를 바꾼 뒤 이전 크기를 쓰는 창이 없으면 해당 크기의 백그라운드 로딩을 멈추고 기존 보관 시간 동안 그림을 유지합니다. 그사이 서버 응답이 달라지면 입력을 확인하거나 새 그림을 받을 때까지 불러오는 중으로 표시합니다. 삭제한 화면은 빈자리를 남깁니다. 선택한 화면을 삭제해도 선택을 닫을 때까지 그 자리를 유지합니다. 카드 안에는 삭제 안내를 표시하고 하단에는 기존 경로를 남깁니다. 나머지 카드는 행과 열을 유지합니다. 직접 조정한 확대율과 이동 위치도 유지합니다. 맞춤(Fit)을 누르면 빈자리를 채웁니다. 새로운 구문 오류나 가져오기 경로 오류가 있으면 이전 지도를 유지합니다. 실행 중인 라우터에서만 발견한 화면도 남습니다. `/api/live`는 `map`에 현재 `nodes`와 `edges`를 담고 처음 소스에서 찾은 화면 중 사라진 화면만 `gone`에 기록합니다. 나중에 추가한 화면은 현재 스냅샷에서 빠지면 사라집니다. 경로를 삭제하면 일시 중지한 크기를 포함한 모든 크기에서 해당 페이지의 실행을 취소합니다. 같은 주소를 다시 사용하면 새 페이지를 엽니다. 이전에 요청한 모델이 늦게 도착해도 삭제 안내는 유지됩니다. 마지막 화면이 사라진 뒤에도 뷰어는 변경을 계속 받습니다.

**라우터만 아는 라우트.** `dui map`이 프로젝트의 라우터를 실행했다면, 그 기록을 열었을 때 라우터가 찾은 화면을 유지합니다. 소스 분석만으로는 이런 화면을 놓칠 수 있습니다. 페이지를 저장하면 그 화면은 바로 갱신됩니다. 라우터 빌드가 어떤 파일을 읽는지 증명할 수 없으므로, 뷰어는 기록을 연 뒤와 라우트에 영향을 줄 수 있는 변경이 생길 때마다 라우터를 백그라운드에서 다시 실행합니다. `dui map`과 같은 코드와 제한을 사용하며 브라우저는 시작하지 않습니다. 실행이 성공한 뒤에는 JSX 태그 사이의 글, `className` 안의 문자열, 스타일시트의 규칙만 달라진 저장으로 라우터를 실행하지 않습니다. `@import`처럼 파일을 가리키는 규칙이 바뀌면 실행합니다. CSS 모듈, 라우터를 언급하는 파일, 새 파일이나 삭제된 파일, 실행 중의 모든 저장도 마찬가지입니다. `t("orders")`처럼 표현식 안에 있는 글도 문자열이 경로일 수 있으므로 라우터를 실행하며, 언어 파일을 저장할 때도 실행합니다. 마지막 저장 후 0.5초가 지나고 만들고 있는 화면이 없을 때 실행합니다. 저장이 계속되더라도 첫 저장 후 10초가 지나면 시작합니다. Linux에서는 가장 낮은 우선순위로 실행합니다. 화면 목록은 실행이 성공한 뒤에만 바뀝니다. 그 전까지는 펼친 레일에 라우트가 저장된 지도에서 온 것인지, 오래되었을 수 있는지를 지도 전체에 대해 한 번 표시합니다. 실행이 실패하면 알려진 화면을 유지하고 레일에 사유를 표시합니다. 다음 실행은 종류와 관계없이 다음 저장 때 이루어집니다. 한도에 걸려 끝난 실행은 다릅니다. 같은 라우터는 저장할 때마다 다시 한도에 걸릴 뿐입니다. 라우터가 있는 파일, 앱의 모듈과 스타일시트가 아닌 파일(`package.json`, 잠금 파일, Vite 설정, `.env` 등), 새 파일이나 삭제된 파일이 바뀌거나 뷰어를 다시 열 때 다시 실행합니다. 레일에도 이 내용을 표시합니다. `/api/live`는 같은 내용을 `routes`의 `status`(`unconfirmed`, `old`, `failed`, `limited`)와 `reason`으로 알립니다. `--no-execute`를 사용하면 라우터를 실행하지 않고 저장된 라우트의 표시를 유지합니다. `dui desktop`은 저장된 기록의 화면을 나열하며 이 표시를 보여 주지 않습니다.

저장과 로딩이 겹치면 일부 서버 응답만으로 새로 발견한 입력을 확인할 수 없습니다. 서로 다른 쿼리 매개변수는 구분합니다. 스크립트의 쿼리가 숫자로 된 `t` 또는 `v` 버전 하나뿐이면 페이지가 두 버전을 모두 읽은 뒤 한 번의 서버 검사에서 이전 주소에서도 새 버전과 같은 바이트를 제공한다고 확인할 때 이전 주소를 추적 대상에서 뺄 수 있습니다. 처음에 버전 없이 요청한 주소에도 같은 규칙을 적용합니다.

`?reports=all`을 사용하면 GPUI 보고서의 `mapPlaces`에 카드 위치와 경계, `mapLinks`에 연결의 양 끝, `mapFrames`에 실제 레이아웃 크기, `times.viewport`에 모델 요청 크기, `selectedLines`에 선택한 화면의 텍스트를 최대 2048자까지 기록합니다.

브라우저리스 워커는 여러 실행 단계에서 HTML, 스크립트, 지연 로딩 모듈, 로컬 응답, 연결된 스타일과 에셋을 읽을 때 실제 바이트의 해시를 계산합니다. 읽은 내용이 서로 다르거나 파일이 바뀌거나 경로가 유효하지 않으면 정적 대체 화면을 유지합니다. 디스크와 뷰어 캐시는 파일 크기와 수정 시각이 같아도 해시를 다시 확인합니다. 로컬 파일 식별 정보는 내부에서만 사용하고 실행 요약에는 `evidence.buildEvidence.runtimeFiles`와 `producerBound`만 제공합니다.

빌드 생성 도구는 아카이브의 `snapshot.json`에 `buildProof`를 포함할 수 있습니다. 버전 `1`은 비어 있지 않은 `{path, sha256}` 레코드 배열 두 개를 요구합니다. `sources`는 프로젝트 루트 기준으로 모델의 모든 파일 및 현재 바이트와 일치해야 합니다. `artifacts`는 선택한 빌드 루트 기준으로 워커가 사용한 모든 로컬 파일을 포함해야 합니다. 심볼릭 링크 없이 슬래시로 구분한 고유 상대 경로와 소문자 16진수 SHA-256을 사용합니다. 합계 한도는 8,192개와 256 MiB입니다. 소스 입력이 있으면 파일 참조를 값으로 채운 입력 객체를 dui가 객체 키 순서로 정렬해 공백 없이 직렬화한 UTF-8 JSON의 `inputsSha256`을 제공합니다. 입력이 없으면 생략합니다.

빌드 생성 도구는 같은 빌드에서 소스와 산출물을 연결해야 합니다. 이 검사는 제공된 선언의 일관성을 확인합니다. 생성 도구의 신뢰성이나 누락된 응답을 증명할 수는 없습니다. 유효하지 않은 선언은 실행 성공으로 인정하지 않습니다. 선언이 없으면 `producerBound`는 거짓이며 실시간 수정 시각 검사가 계속 적용됩니다. 빌드가 일치해도 픽셀 검증이나 배포 승인을 뜻하지 않습니다.

[2026-12-12 · #1036](https://github.com/de-novo/dui/issues/1036) 라이브 `set`과 `reset`은 세션 상태를 바꾼다. 두 `save` 경로 모두 이미지와 보고서를 포함하는 실행 기록을 게시하며 프로젝트 소스는 그대로 둔다.

Unix에서 `dui source-edit REQUEST_JSON`과 MCP 도구 `source_edit`은 같은 요청을 받는다. 미리보기는 프로젝트 상대 경로로 지정한 TSX 진입 파일에서 정확히 일치하는 JSX 텍스트 노드 하나를 찾는다. 요소의 유일한 자식이어야 하고 소스 모델의 같은 바이트 범위에 있는 리터럴과 일치해야 한다. 문자, 숫자, 중간 공백, 일반적인 문장부호와 `<`, `>`, `&`, `{`, `}`를 제외한 ASCII 문장부호를 쓸 수 있다. 원본과 변경안을 각각 파싱했을 때 선택한 위치의 텍스트 전체가 하나의 자식이어야 한다. 표현식, 엔티티, 일괄 수정, 임의 패치는 지원하지 않는다.

문구가 반복되면 `dui map . --entry src/App.tsx`를 실행하고 아카이브의 `source-model.json`에서 텍스트 노드를 선택한다. `location.file`이 `entry`와 같은지 확인한다. 두 요청 모두에 선택 항목인 `target` 객체를 넣는다. 해당 파일의 `files[]` 항목에서 `sha256`을, 노드의 `location`에서 `start`와 `end`를 복사한다. 단위는 UTF-8 바이트이며 끝 위치는 제외한다. 해시가 오래됐거나 범위가 정확하지 않으면 다른 위치를 찾지 않고 실패한다. 대상이 없으면 진입 파일에서 문구가 유일해야 한다. 같은 리터럴을 렌더링하는 모든 인스턴스에 변경이 반영된다.

미리보기는 매핑 후 소스를 다시 확인한다. 소유자, 그룹, 권한이 바뀌면 토큰이 무효화된다. 적용할 때도 이 속성이 달라지는 파일 교체는 거부한다.

수정 전후 파일은 각각 2 MiB 이하여야 한다. 임시 프로젝트에서 검증을 재현하는 명령은 다음과 같다. `cargo test -p dui --test source_edit --locked -- --nocapture` 미리보기와 적용 모두 읽기 전용 파일을 거부한다. macOS와 Linux에서는 파일을 교체할 때 메타데이터를 잃지 않도록 확장 속성이 있는 파일도 거부한다. macOS가 직접 관리하는 출처 속성만 예외다.

`{"op":"preview","project":".","entry":"src/App.tsx","before":"Ready","after":"Complete"}`

미리보기는 파일을 쓰지 않고 변경 전후 텍스트, 끝을 제외한 UTF-8 바이트 범위와 `token`을 반환한다. 검토한 뒤 `"op":"apply"`로 바꾸고 받은 `token`을 넣어 다시 요청한다. 파일이나 요청이 바뀌었거나 대상이 모호하거나 경로에 링크가 있으면 교체 전에 거부한다. 적용할 때는 파일을 잠그고 다시 확인한 뒤 원자적으로 교체한다. 권고 잠금이므로 다른 편집기의 쓰기를 멈춘다. 디스크에서 브라우저 없이 다시 만든 소스 모델로 파일 해시, 범위, 새 리터럴을 확인한다. 교체 후 검증에 실패하면 `written: true`를 반환한다. 재시도 전에 파일을 확인한다. 별도로 `dui map . --entry src/App.tsx`를 실행해 새 아카이브와 변경되지 않은 대조 항목을 확인한다.

로컬 dui 프로세스 하나가 라이브 세션의 호스트와 렌더러를 소유한다. CLI와 MCP는 세션 ID로 그 프로세스에 요청한다. 뷰어는 루프백을 통해 같은 세션의 변경 번호와 최근 관측 화면을 읽는다. 저장 이미지는 기록으로 표시한다. 라이브 상세 보기에는 실행 중인 대상에서 마지막으로 관측한 프레임과 편집 상태를 표시한다. 변경 번호가 바뀌면 새로 읽고 뒤늦은 이전 응답은 버린다.

코어의 Decider(명령 → 사건·효과)와 셸의 자원 정리 가드를 사용한다. 작업은 `open → inspect → set/reset → save → close`이며 조회·편집·저장은 반복할 수 있다. 조회 결과에 소유자, 인스턴스, 소스, 타입, 현재 값, 편집 가능 여부를 담는다. 편집 요청에는 세션·칸·인스턴스·예상 변경 번호·요청 ID를 담는다. 같은 세션의 편집은 순서대로 처리한다. 타입 오류, 모호한 인스턴스, 오래된 변경 번호는 변경 전에 거절한다. 같은 요청을 재시도하면 기록한 결과를 반환하고, 같은 ID로 다른 내용을 보내면 거절한다.

변경 후 값을 다시 읽고 DOM 또는 접근성 트리에서 실제 변화도 확인한다. 쓰기 후 검증이 실패하면 관측한 값과 이유를 반환하고 변경 번호를 올려 미검증으로 남긴다. 렌더러 연결이 끊기면 세션을 무효화하고 저장된 칸에서 다시 열 수 있게 한다. 저장은 새 실행 기록을 원자적으로 게시한다. 닫기는 소유한 렌더러와 호스트를 정리한다. 다른 칸으로 이동해도 처리 중인 편집의 대상은 바뀌지 않는다.

첫 클라이언트가 같은 바이너리의 백그라운드 인스턴스를 시작한다. `~/.dui`의 사용자 전용 잠금으로 시작을 조율하고 바인딩에 성공한 루프백 주소를 기록한다. 이후 클라이언트는 기존 인스턴스를 사용한다. 세션 ID가 만료되면 칸을 다시 연다. 뷰어는 같은 출처에서 JSON을 읽고 CLI와 MCP는 인증된 로컬 명령을 보낸다. 상세 보기를 연 동안 세션의 변경 번호를 폴링하고 닫으면 중단한다.

```text
open(project, run, cell, requestId) -> session, revision
inspect(session, cell) -> revision, controls[], observation
set(session, cell, instance, slot, value, expectedRevision, requestId) -> editResult
reset(session, cell, instance, slot, expectedRevision, requestId) -> editResult
save(session, cell, expectedRevision, requestId) -> project, run, cell
close(session) -> closed
editResult = {session, cell, instance, slot, revision, observedValue, status, reason?, evidence}
```

초기화하면 선택한 조작 요소를 세션 시작 시의 값으로 되돌린다. 저장 시 최근 관측한 변경 번호와 검증 판정을 함께 기록한다. 요청 ID를 예상 변경 번호보다 먼저 검사하므로 응답 유실 후 재시도해도 첫 결과를 받을 수 있다. 요청 결과는 세션을 닫을 때까지 유지한다. 소유 프로세스 재시작 시 기존 세션은 만료된다. 대상 앱의 리비전이 기록과 다르면 라이브 실행의 출처를 별도로 표시한다.

### CLI·MCP에서 라이브 세션 사용

`dui live '{…}'`에 JSON 객체를 전달한다. MCP에서는 도구 `live`의 인자로 같은 객체를 전달한다. 저장된 실행 디렉터리와 보고서의 칸을 선택한 뒤 아래 예시에 응답으로 받은 세션·인스턴스·슬롯 ID를 넣는다. `dui map`으로 만든 실행은 `manifest`를 생략하면 프로젝트를 다시 분석한다.

```jsonl
{"op":"open","project":"PROJECT","manifest":"MANIFEST","run":"RUN_DIRECTORY","cell":{"state":"STATE_ID","width":768},"requestId":"open-1"}
{"op":"inspect","session":"SESSION","cell":{"state":"STATE_ID","width":768}}
{"op":"set","session":"SESSION","cell":{"state":"STATE_ID","width":768},"instance":"INSTANCE","slot":"SLOT","value":true,"expectedRevision":0,"requestId":"edit-1","expect":{"selector":"#menu-toggle","text":"Close"}}
{"op":"reset","session":"SESSION","cell":{"state":"STATE_ID","width":768},"instance":"INSTANCE","slot":"SLOT","expectedRevision":1,"requestId":"reset-1","expect":{"selector":"#menu-toggle","text":"Open"}}
{"op":"save","session":"SESSION","cell":{"state":"STATE_ID","width":768},"expectedRevision":2,"requestId":"save-1"}
{"op":"close","session":"SESSION"}
```

편집마다 고유한 요청 ID를 쓰고 응답을 잃으면 같은 요청을 재전송한다. set과 reset에서 `expect.selector`는 표시된 HTML 요소 하나와 일치해야 하며, 양끝 공백을 뺀 텍스트가 `expect.text`와 같아야 한다. 쓰기 후 검증에 실패해도 리비전은 증가하고 관찰값·텍스트와 함께 `unverified`를 반환한다. reset은 세션을 열었을 때의 값으로 복원한다. close는 브라우저와 호스트를 종료한다. 유휴 세션은 30분 후 만료된다. save는 `~/.dui` 아래 새 실행 경로를 반환한다. `dui open`(또는 `dui open RUN_DIRECTORY`)으로 내장 뷰어를 열거나, 저장된 디렉터리와 칸을 `dui inspect`에 전달한다. PNG와 SHA-256 해시, 관찰된 상태값과 텍스트 단언, 편집 순서와 Git 출처가 함께 저장된다. 다시 라이브로 편집할 때는 원본 칸을 연다.

### 편집 지연 시간 기준값

고정된 React inspect 픽스처에서 메뉴를 30번 번갈아 열고 닫았다. 소유 프로세스가 요청을 받은 때부터 값과 화면 문구를 검증할 때까지 **p50 111.4 ms**, **p95 112.9 ms**였다. Apple M1 Pro, Darwin 25.5.0, Node 26.13.0, TypeScript 7.0.2, Chrome 157.0.8103.79에서 새 세션을 여는 데 **1.72 s**가 걸렸다. 최초 호스트 빌드와 브라우저 실행은 각각 1회, 편집 중에는 모두 0회였다. `npm ci`, `npm ci --prefix fixtures/replay`, `npm run check:inspect` 순서로 재현한다. 실행마다 측정 환경과 픽스처 해시를 출력한다.

### 실행 중인 웹 화면의 크기 조절

의존성을 설치한 로컬 Vite 프로젝트에서 `dui map .`을 실행한 뒤 같은 디렉터리에서 `dui open`을 실행한다. 지도 카드를 선택해 **반응형 미리보기**를 연다. CSS 픽셀 단위로 폭이나 높이를 바꾸고 **적용**을 누른다. CSS 쿼리 컨테이너를 고르면 해당 컨테이너의 크기만 바꿀 수 있다. 표시된 텍스트 입력란과 단일 선택 메뉴로 실행 중인 페이지의 값을 변경한다. 각 프레임은 Chromium이 배치를 계산한 뒤 촬영한다. 대화상자를 닫으면 세션이 종료된다. 같은 프로젝트·실행·소스 상태의 세션들은 빌드한 호스트와 브라우저 하나를 함께 쓰고 각자 자기 브라우저 컨텍스트를 가지므로, 첫 세션만 빌드하고 브라우저를 띄운다. 이 공유 프로세스는 마지막 세션이 닫힌 뒤 2분간 남고, 소스가 바뀌면 새 프로세스가 시작된다. 보관된 카드에는 기록된 크기와 출처가 유지된다. 네이티브 어댑터는 이 웹 기능을 제공하지 않는다.

CLI와 MCP 라이브 세션에서도 같은 값을 측정할 수 있다. 열린 세션과 원래 칸을 지정해 `layout`을 보내면 화면 크기, 스크롤 범위, 컨테이너 ID와 관찰된 요소 트리를 얻는다. `resize`에는 한 축 또는 두 축과 선택 사항인 `container` ID를 지정한다. `sample`에는 `axis`, 정수 `min`·`max`(1–4096 CSS 픽셀), 관찰 횟수 `budget`(2–32)을 지정한다. 변경 요청은 현재 `expectedRevision`과 새로운 `requestId`를 사용한다. 샘플링은 원래 크기 제약을 복원하고 측정한 좌표, 요소 표시·줄바꿈·형제 요소 정렬의 변화, 측정하지 않은 구간을 반환한다. 검증 근거의 범위는 측정한 프레임과 렌더러가 반환한 요소다. 원본 아카이브와 검증 커버리지는 유지된다.

## 5. 패턴과 완료 조건

| 패턴 | 확인할 결과 |
|---|---|
| 경계 디코더와 순수 변환 | 이전 기록과 현재 기록을 읽어 지도와 목록이 같은 칸을 가리키는지 확인한다. 알 수 없는 상태는 데이터 오류로 표시한다. 세 가지 판정과 그 이유는 Rust에서 받는다. |
| 기능별 임시 상태와 공통 선택 | 키보드만으로 화면에서 상세 보기로 이동한다. 뒤로 가면 포커스와 선택이 돌아오고 새로고침해도 선택한 폭이 유지된다. |
| 접근 가능한 조작 요소의 조합 | 검증됨·미검증·렌더 불가 칸을 확인한다. 375px와 1280px에서 상태와 이유를 읽을 수 있고, 로딩 화면 이미지도 원래 판정을 유지한다. |
| 세션 하나에서 명령 순차 처리 | CLI와 MCP로 불리언과 열거형을 변경한다. 독립된 조작 요소, 중복 요청, 오래된 요청, 연결 끊김, 초기화를 확인한다. 다시 읽은 값과 화면 근거를 모두 대조한다. |
| 내장 클라이언트와 불변 기록 | 깨끗한 체크아웃에서 설치하고 대상 앱을 꺼둔 채 상세 주소를 바로 연다. 없는 이미지는 오류를 표시한다. 라이브 상태를 저장하고 이전 기록과 새 기록을 모두 다시 연다. |
| 다국어 캡처와 뷰어 i18n ([#12](https://github.com/de-novo/dui/issues/12)) | 매니페스트 `locales` 또는 자동 감지된 메시지 파일(`locales/*.json` / `messages/*.json`)에서 `screen × state × width × locale`을 캡처한다. 로케일별 요약(`report.locales`), 번역 키 누락, 텍스트 넘침 선택자, RTL 불일치를 보고한다. 워크스페이스 레일에서 뷰어 UI 언어를 `en`, `zh-CN`, `ko`로 전환하고 아카이브 칸을 로케일별로 필터링한다(`npm run check:i18n`). |
| 캡처 비교와 픽셀 차이 오버레이 ([#11](https://github.com/de-novo/dui/issues/11)) | `dui diff BEFORE AFTER [--overlay-dir DIR]`, MCP `diff`, 뷰어의 `?view=diff` 화면(`/api/diff`)으로 두 캡처를 비교한다. 콘텐츠 해시가 같은 미변경 칸은 숨기고 추가·삭제·변경된 칸만 화면·상태·폭 순으로 묶어 칸별 변경 소스 파일을 표시한다. 검증된 칸은 이전·이후·픽셀 차이 오버레이를 제공하고, 미검증·렌더 불가 칸은 픽셀 차이 대신 상태 변경만 보고한다(`npm run check:diff`). |
| 지도 그리기 | `npm run check:viewer-renders`는 다이얼로그가 있는 24페이지 사이트와 요소가 50단계로 중첩된 페이지를 매핑해 각각 GPUI 뷰어로 열고, 페이지 오류나 빈 캔버스가 있으면 실패한다. |
| 뷰어와 사이트의 셀프 도그푸딩 | `npm run verify:pages-demo`는 정적 HTML 페이지를 매핑·감사하고 로컬 링크, 이미지 디코딩, 반응형 레이아웃을 검사한다. 1440×920과 390×844에서 Chromium으로 GPUI 데모를 구동해 툴바 아래 렌더링된 지도를 샘플링하고, 교차 출처 격리 없는 비공유 WASM 메모리를 확인하며 검색·선택·인스펙터 탭·테마·프로젝트 전환을 검증한다. 브라우저 오류, 누락된 모델, PNG 요청, 가로 넘침이 있으면 검증이 실패한다. [`demo.yml`](../../.github/workflows/demo.yml)은 모든 쇼케이스 프로젝트로 이 검증을 실행하며, 직접 시작할 때만 돈다. [`pages.yml`](../../.github/workflows/pages.yml)은 페이지 변경을 마지막으로 통과한 데모와 함께 배포한다. 페이지는 `--pages-only`로 검사한다. |
| Rust 뷰어 감사 | `npm run verify:pages-demo`는 준비된 각 HTML 페이지에 [Rust 검사기](../../tools/check/examples/viewer-check/main.rs)를 실행합니다. 저장한 캡처를 검사하려면 `cargo run --locked -p dui-check --example viewer-check -- --stage NEW_DIR`로 네이티브 플러그인과 [규칙](../../scripts/lib/audit/rules.json)을 준비한 뒤 `dui audit RUN_DIR --design NEW_DIR/dui.json`을 실행합니다. `dui map`과 `dui audit`은 각각 120초 동안 실행할 수 있으며 출력 스트림별 한도는 64 MiB입니다. 종료 코드가 5이면 진단 결과와 함께 검사가 실패합니다. 키보드나 닫기 동작의 증거가 없으면 해당 항목은 미검증으로 남습니다. |
| GPUI WebAssembly 뷰어 CI 스위트 | [`.github/workflows/gpui-viewer.yml`](../../.github/workflows/gpui-viewer.yml)은 GPUI WebAssembly 번들과 `dui`를 빌드한 뒤, 풀 리퀘스트와 `main` 푸시에서 `DUI_VIEWER=gpui` 및 `DUI_GPUI_WEB_DIR`로 5개 검증 스크립트 스위트(`check:viewer`, `check:viewer-renders`, `check:audit`, `check:hot-reload`, `cli-cases -- project-hot-reload`)를 실행한다. |

구현 순서는 기록·스키마 픽스처 → 라우터와 키보드 탐색 목록 → 지도 → 라이브 조회·편집 → 패키징·측정으로 한다. 실제 npmgraph 화면 두 개와 재배포 가능한 독립 조작 요소 두 개짜리 픽스처를 사용한다. 준비된 세션에서 30번 편집하며 호스트 재빌드와 브라우저 재시작이 모두 0회인지 확인한다. 최초 시작 시간과 편집의 p50·p95를 따로 보고한다. [shadcn/ui](../../.agents/skills/shadcn/SKILL.md)

워크스페이스의 Next.js 앱은 프로필의 `appRoot`로 선택합니다. 브라우저 없는 라우트 탐색은 선택한 앱에서 URL 경로를 구하며, 소스 파일과 상위 레이아웃, 핫 리로드 진입점은 워크스페이스 기준 경로로 기록합니다. 다른 앱의 라우트는 포함하지 않습니다.

## 공개 데모 화면 비교

`demo/?run=preact-www&view=compare`에서 저장된 경로 한 개를 390×844 또는 1440×920으로 비교합니다. 각 쌍은 리비전, 빌드 해시, 초기 HTML, 경로, 화면 크기, 언어, 색상 모드와 동작 줄이기 설정이 같습니다. 브라우저는 원본을 로컬에서 실행합니다. dui는 소스를 독립적으로 매핑하고 확장한 다음 모델만 PNG로 출력합니다. 프로젝트 지도에 일치하는 경로가 없으면 실제 제공된 문서의 진입 HTML을 사용할 수 있습니다. 프로젝트 전체 분석 수치는 별도로 표시합니다. 정적 결과와 재구성 불가 상태를 구분하며 빈 부분을 브라우저 픽셀로 채우지 않습니다.

비율은 RGB 채널 중 하나라도 차이가 255 중 12를 넘는 픽셀을 셉니다. 같은 앱도 시계, 애니메이션, 글꼴, 네트워크 응답 누락에 따라 값이 달라져 정확도나 실행 동등성을 입증할 수 없습니다. 연결된 메타데이터에서 해시, 알 수 없는 레이아웃 조회, 미확정 노드, 대체 표시를 확인합니다. 여러 경로를 보여 주는 캔버스는 별도로 캡처합니다.

프로젝트를 추가할 때는 먼저 원본 빌드 명령과 MIT 고지를 검토하고 [목록](../../scripts/showcase-projects.json)에 전체 커밋, 라이선스 해시, 프로덕션 빌드, 로컬 경로와 고유 포트를 등록합니다. 여러 경로를 캡처할 수 있을 때만 `archive`를 추가합니다. 인증 정보가 없는 격리된 새 체크아웃을 사용합니다. 릴리스 CLI를 먼저 빌드합니다. 아래 명령은 그림을 그리는 [`draw-models`](../../adapters/render-gpui/tools/draw-models/src/main.rs)도 빌드합니다. Node 26, Chromium과 해당 패키지 관리자를 설치한 후 아래 키를 바꿔 한 프로젝트만 갱신합니다.

```sh
cargo build --locked --release --manifest-path adapters/render-gpui/tools/draw-models/Cargo.toml --target-dir adapters/render-gpui/target
work=$(mktemp -d)
key=preact-www
cargo run --locked -p dui-check --example showcase -- prepare --root "$work/projects" --build "$key"
cargo run --locked -p dui-check --example showcase -- reference --capture --projects "$work/projects" --out "$work/reference" --only "$key"
cargo run --locked -p dui-check --example showcase -- reconstruct --capture --projects "$work/projects" --reference "$work/reference" --out "$work/reconstructed" --only "$key"
cargo run --locked -p dui-check --example showcase -- pack --projects "$work/projects" --input "$work" --out fixtures/showcase --only "$key"
cargo run --locked -p dui-check --example showcase -- site
cargo test --locked -p dui-check --example showcase
cargo run --locked -p dui-check --example showcase -- site --check
```

비교 항목에 `chartCount`를 지정하면 Canvas 2D 영역 1–8개를 요구합니다. 원본 캡처는 해당 개수를 기다리고 필요하면 첫 차트로 스크롤합니다. 재구성은 기본 Canvas 2D 프레임 기록에 의존하고 `--execute-virtual-clock`을 적용하며 기록된 차트가 누락되거나 첫 차트가 화면에 온전히 보이지 않으면 거부합니다. 갤러리의 차트 전용 비교는 두 캔버스의 비트맵을 원래 크기에서 비교합니다. 주변 페이지의 정확성은 보장하지 않으며 전체 화면 캡처 검사도 그대로 유지합니다.

공개 전 두 화면 크기에서 개인정보, 누락된 내용과 라이선스 제한을 점검합니다. 추적 파일이 바뀌면 해당 변경을 검토하고 정확한 해시를 `--accept-tracked-diff`로 승인해야 패키징할 수 있습니다. 작업 디렉터리는 저장소 밖에 둡니다. Pages는 비교용으로 승인된 PNG, 비교 메타데이터, 라이선스만 복사합니다. 깨끗한 체크아웃에서 `npm run build:pages-demo`와 `npm run verify:pages-demo`를 실행합니다. 검증 단계는 비교 전용 앱을 다시 빌드하지 않고 저장된 쌍과 두 화면 크기를 검사합니다.

### 저장된 앱 캔버스

[Excalidraw](https://github.com/excalidraw/excalidraw)와 [Hoppscotch](https://github.com/hoppscotch/hoppscotch)는 빌드된 첫 화면을 브라우저로 캡처해 390 또는 1440 px로 보여 줍니다. 캔버스에서 요소를 살펴볼 수 있습니다. 실시간 세션, 소스 재구성, 정확도 점수는 제공하지 않습니다. 두 앱은 비교 목록에서 제외하며 휴대폰 링크는 좁은 화면을 먼저 엽니다.

`/`에서 시작하는 정적 앱은 위 절차에 따라 깨끗한 환경에서 고정된 버전을 준비합니다. 새 출력 디렉터리를 지정해 다음 명령을 실행합니다.

```sh
cargo run --locked -p dui-check --example showcase -- canvas --capture --projects "$work/projects" --out "$work/canvases" --only "$key"
```

PNG 두 장, 그래프, 라이선스 고지문을 검토한 후 해당 디렉터리를 `fixtures/showcase/$key`에 복사합니다. 출력된 그래프 해시를 `canvasSha256`으로 지정하고 `archive`는 생략한 뒤 `cargo run --locked -p dui-check --example showcase -- site`로 갤러리를 다시 생성합니다. 그래프에는 빌드와 이미지의 해시가 기록됩니다. Pages는 고정된 버전과 해시, 고지문, 경로, 크기, 요소 트리를 검증한 후 파일을 설치하고 개요를 생성합니다. 원본 앱은 다시 빌드하지 않습니다.

### 소스 컴파일러 없이 빌드 진입점 확인하기

배포용 `index.html`이 들어 있는 디렉터리를 매핑합니다. 매핑된 HTML 문서의 경우 `dui expand --execute`는 워크스페이스 안에서 `snapshot.app`이 가리키는 앱 디렉터리를 탐색합니다. 디렉터리가 없거나 범위를 벗어나면 자동 탐색을 중단합니다. 명시한 빌드 경로와 기록된 라우트 셸은 기존 우선순위를 유지합니다. 빌드된 문서는 소스 컴파일러와 독립적으로 실행할 수 있습니다. 실행 결과만으로는 소스 호환성이나 편집 가능한 원본 위치를 입증할 수 없습니다.

```sh
dui map "$build"
dui expand "$run/source-model.json" --component 'index.html#document' --execute --execute-route / --width 390 --height 844 --out expanded.json --execution-report execution.json
```

매핑 결과의 `output`을 `$run`으로 사용합니다. 관측한 출처는 `--execute-base-url`로, 확인된 리소스 응답은 `--inputs`로 전달합니다. 응답을 모르는 요청은 대기 상태로 남습니다. 선택한 상태에서 실패가 확인된 경우에만 `failed`를 선언합니다. 보고서의 `missingBrowserApis`와 `measurementReads`를 확인합니다. 기존 문서 편집 명령은 실행할 수 없습니다. 요소의 `scroll`, `scrollTo`, `scrollBy`는 측정한 스크롤 영역과 표시 영역의 크기를 사용합니다. 위치가 바뀌면 해당 요소의 스크롤 이벤트를 대기열에 넣습니다. 부드러운 스크롤, 지원하지 않는 조건, 측정값이 부족한 경우에는 완료를 보류합니다. `scrollIntoView`와 마찬가지로 결과를 확정할 수 없는 요청마다 `unresolvedScrolls`를 증가시킵니다. 실제로 이동하면 `elementScrollMoved`를 설정합니다. 두 경우 모두 화면을 `layout-read-unknown`으로 표시합니다. 화면이 마운트되어도 미검증 상태일 수 있습니다.
