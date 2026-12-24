# 웹 스타일 추출

[English](../en/style-extraction.md) | [简体中文](../zh-CN/style-extraction.md) | 한국어

> 상태: 2026-11-30 잠금, [#762](https://github.com/de-novo/dui/issues/762)의 실행 결정에 맞춰 재범위화되었고 [#529](https://github.com/de-novo/dui/issues/529)에 맞게 문서화되었다. 관련: [로드맵 compile level](roadmap.md#compile-level) · [소스 모델](source-model.md).

웹 스타일은 애플리케이션의 compile 또는 build가 내놓은 CSS에서만 온다. dui는 의미를 재구성하려고 스타일링 라이브러리의 소스를 파싱하지 않는다. 클래스 목록과 애플리케이션만 계산할 수 있는 다른 값은 dui의 브라우저리스 결정적 런타임에서 앱의 빌드된 client JS를 실행해 얻는다([#762](https://github.com/de-novo/dui/issues/762)). syntax 규칙으로 다시 구현하지 않는다.

## Compile level

Compile level은 포괄적이다. 앱의 TypeScript/bundler compile, 프로덕션 웹 build, CSS compilation, 그리고 내보낸 JS, CSS, HTML, SVG artifact를 포함한다. `dui` 바이너리를 다시 빌드하는 것은 이 compile level이 아니다.

스타일시트 입력은 build가 실제로 내놓은 CSS이거나, 그 artifact를 가리키는 명시적 `--built-css`다. `src/styles.css`, `globals.css`, `@import "tailwindcss"`, `@theme`, `@apply`, `@utility` 같은 소스 CSS는 compiled CSS가 아니다. 빌드된 시트로 취급하지 않는다.

## 잘못된 입력과 올바른 입력

```mermaid
flowchart LR
  subgraph wrong [Wrong]
    L[Library source or class-token meaning] --> P[Library-specific parser]
    S[Source CSS as if it were built CSS] --> P
    P --> G[Guessed style]
  end
  subgraph right [Right]
    B[App build / compile] --> C[Emitted compiled CSS]
    B --> J[Built client JS]
    J --> R[Browserless execution under a selected state]
    C --> M[Source-model style declarations]
    R --> N[Class lists and runtime values]
    N --> M
  end
  G -. forbidden .-> M
```

| 입력 | 상태 |
| --- | --- |
| 앱 build가 내놓은 compiled CSS 또는 그 artifact를 가리키는 `--built-css` | 허용 |
| 그 시트 안의 표준 CSS: custom properties, `var()`, `calc()`, `clamp()`, `color-mix()`, `oklch()`, `lab()`, `lch()`, `:is()`, `@media`, `@layer` | 공유 CSS 모델 범위에서 허용 |
| 소스 증거 또는 브라우저리스 실행으로 증명된 class 이름을 compiled CSS selector에 맞추는 일 | 허용 |
| #762에 따라 앱의 빌드된 JS를 일반 모듈 해석하고 실행하는 일 | 허용 |
| `p-8`, `teal-600` 같은 class token에서 의미를 추론하는 일 | 금지 |
| Tailwind, tailwind-merge, cva, clsx/classnames, lucide, shadcn 또는 다른 라이브러리 전용 parser, palette, resolver, rewrite, special case | 스타일 추출 입력으로 금지. 제거는 [#530](https://github.com/de-novo/dui/issues/530)에서 추적 |
| 소스 CSS를 compiled sheet로 취급하는 일 | 금지 |
| 빠지거나 증명되지 않은 값을 새 parser나 브라우저 폴백으로 채우는 일 | 금지 |

compiled CSS 또는 실행이 스타일이나 값을 증명하지 못하면 unresolved 또는 placeholder로 남긴다. 에이전트는 그것을 채우기 위한 불필요한 parser를 개발하면 안 된다.

컴파일된 CSS의 [`:lang()`](https://www.w3.org/TR/selectors-4/#the-lang-pseudo)는 해당 요소부터 확인된 조상까지 가장 가까운 HTML `lang` 선언으로 판정합니다. 요청한 UI 언어와 경로는 콘텐츠 언어의 근거로 쓰지 않습니다. 이스케이프하지 않은 ASCII 범위, 목록과 따옴표로 감싼 와일드카드는 대소문자를 구분하지 않고 [확장 경계](https://www.rfc-editor.org/rfc/rfc4647#section-3.3.2)를 지켜 하위 태그와 대조합니다. 명시한 빈 값은 상속을 중단합니다. 언어 근거 누락, 확정되지 않은 속성, XML 또는 SVG의 모호함과 미지원 토큰은 미확정으로 남깁니다. 레지스트리 별칭 변환은 지원 범위에서 제외합니다.

옛 속성 이름은 표준 속성으로 cascade에 참여한다. `crates/dui-css/src/legacy.rs`의 표에는 Chromium 161이 해당 표준 속성으로 파싱하거나 계산하는 이름만 있다. 옛 문법에서 뜻이 다른 값은 표준 값으로 바꾼다. 예를 들어 `-webkit-border-radius: 1px 2px`는 가로와 세로 반지름을 정하므로 `1px / 2px`가 된다. 표준에 대응하는 값이 없거나 `var()`에 의존하는 옛 값은 미확정으로 남는다. 원본 텍스트는 작성자가 쓴 표기를 유지한다.

## 개발 흐름

1. 앱 자체 toolchain으로 앱을 build 또는 compile한다.
2. 내보낸 stylesheet와 built client JS를 증거로 사용한다.
3. 선택한 상태에 runtime-computed 값이 필요할 때만 dui의 bounded browserless runtime에서 built JS를 실행한다.
4. 증명된 class 이름을 compiled selector에 맞추고 표준 CSS declaration을 source-model schema에 매핑한다.
5. 증명되지 않은 것은 unresolved로 남기고 library-specific branch를 추가하지 않는다.
