# 소스 모델 v1 필드·변형 목록

기준 main 커밋 `0234313be1325619abf88a34d38d9b38507963cc`. [JSON 스키마](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/schemas/source-model.v1.schema.json) · [Rust 직렬화 타입](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/crates/dui-core/src/source_model/mod.rs) · [모델 명세](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/docs/ko/source-model.md) · [참조 픽스처](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/fixtures/source-model/model.json)

이 문서 형식에는 화면, 소스 위치, 컴포넌트 트리, 소스에서 확인한 값이 담긴다. 아래 이름은 JSON 스키마 정의를 따른다. 필드의 물음표는 생략 가능함을, 꺾쇠 표기는 배열 또는 문자열 키의 맵을 뜻한다. 허용 값을 나열한 필드에서 따옴표 없는 이름들은 문자열 리터럴이다. 유니온의 객체 변형은 줄마다 하나씩 표시했다. JSON은 임의의 JSON 값이다. 정규식, 수치 범위, 원소 개수 제약은 위에 연결한 스키마에서 확인할 수 있다.

## 문서와 소스 식별

**SourceModel**

```text
{schemaVersion: 1, extractor: {name: text, version: text}, files: Array<file>, screens?: Array<screen>, components?: Array<component>, documentStyle?: documentStyle, itemSchemas?: Array<itemSchema>, tokens?: Array<token>, edges?: Array<edge>, diagnostics?: Array<diagnostic>}
```

**text**

```text
string
```

**id**

```text
string
```

**path**

```text
string
```

**route**

```text
string
```

**origin**

```text
syntax | compiler | inferred
```

**location**

```text
{file: path, line: integer, column: integer, start: integer, end: integer}
```

**file**

```text
{path: path, language: typescript | vue | swift | kotlin | dart | css | html, sha256: string, imports?: Array<path>}
```

**screen**

```text
{id: id, name: text, route?: route, component: id, origin: origin, location: location}
```

**component**

```text
{id: id, name: text, location: location, slots?: Array<slot>, root: node}
```

**slot**

```text
{id: id, name: text, kind: prop | local | store | context | route | query | external, type: type, optional?: boolean, initial?: expr, source?: text, origin: origin, location: location}
```

**type**

```text
{kind: boolean | string | number | node | function}
{kind: "enum", values: Array<JSON>}
{kind: "array", item: type}
{kind: "object", schema: id}
{kind: "unknown", text?: string}
```

**itemSchema**

```text
{id: id, name: text, fields: Array<{name: text, type: type, optional?: boolean}>, origin: origin, location: location}
```

**diagnostic**

```text
{code: text, message: text, location?: location}
```

## 컴포넌트 트리와 참조

**node**

```text
{kind: "fragment", id: id, children: children, location: location, provides?: {context: id, value: expr}}
{kind: "element", id: id, tag: text, module?: text, props?: props, style?: Array<styleDeclaration>, unresolvedStyle?: Array<unresolvedStyle>, children?: children, location: location}
{kind: "instance", id: id, component: id, props?: props, children?: children, location: location}
{kind: "text", id: id, parts: Array<expr>, location: location}
{kind: "branch", id: id, on: expr, arms: Array<arm>, location: location}
{kind: "list", id: id, source: expr, item: text, itemType: type, key?: expr, children: Array<node>, location: location}
{kind: "outlet", id: id, slot: id, location: location}
{kind: "renderFunction", id: id, parameters?: Array<bindingPattern>, children: children, location: location}
{kind: "invoke", id: id, callee: expr, arguments?: Array<expr>, location: location}
{kind: "createElement", id: id, tag: expr, props?: Map<string, expr>, children?: children, location: location}
{kind: "placeholder", id: id, reason: text, location: location}
```

**children**

```text
Array<node>
```

**props**

```text
Map<string, expr>
```

**arm**

```text
{when: "otherwise" | {equals: JSON} | {truthy: boolean}, children?: children}
```

**bindingPattern**

```text
{kind: "identifier", name: text}
{kind: "object", properties: Map<string, text>}
```

**edge**

```text
{id: id, from: id, kind: link | navigate | present, to: {kind: "screen", screen: id} | {kind: "route", route: route} | {kind: "opaque", expr: expr}, origin: origin, location: location}
```

## 표현식

**expr**

```text
{kind: "literal", value: JSON}
read
{kind: "object", properties: Map<string, expr>}
{kind: "index", object: expr, key: expr}
{kind: "conditional", condition: expr, consequent: expr, alternate: expr}
{kind: "unary", operator: "!", value: expr}
{kind: "binary", operator: + | && | || | ?? | === | !== | > | >= | < | <=, left: expr, right: expr}
{kind: "opaque", text: text, reads?: Array<read>}
{kind: "context", context: id, path?: fieldPath}
{kind: "record", fields: Map<string, expr>, base?: expr}
{kind: "array", items: Array<expr>}
{kind: "template", node: node<kind = "renderFunction">}
{kind: "project", source: expr, parameter: text, body: expr}
{kind: "entries", source: expr}
{kind: "viewportMatches", minWidth?: length, maxWidth?: length}
```

**read**

```text
{kind: "slot", slot: id, path?: fieldPath}
{kind: "item", list: id, path?: fieldPath}
{kind: "binding", name: text, path?: fieldPath}
```

**fieldPath**

```text
Array<text>
```

## 문서 스타일·글꼴·토큰

**documentStyle**

```text
{root?: documentElementStyle, body?: documentElementStyle, externalStylesheets?: Array<string>, fontFaces?: Array<fontFace>, displayClasses?: Map<string, Array<{className: text, declaration: styleDeclaration}>>}
```

**fontFace**

```text
{id: id, family: text, style?: text, weight?: text, stretch?: text, display?: text, unicodeRange?: text, stylesheet?: text, stylesheetSha256?: string, sources: Array<fontSource>, origin: origin, location: location}
```

**fontSource**

```text
{kind: "asset", path: path, asset: string, sha256: string, bytes: integer, format?: text, license?: text}
{kind: "external", url: string, format?: text, asset?: string, sha256?: string, bytes?: integer, retrievedUrl?: string, license?: text}
```

**documentElementStyle**

```text
{style: Array<styleDeclaration>}
```

**token**

```text
{id: id, name: text, group: color | spacing | typography | radius | size | other, value: styleValue, modes?: Map<string, styleValue>, syntax: styleSyntax, location?: location, package?: text}
```

**styleSyntax**

```text
class | inline | modifier | stylesheet | theme
```

**styleSource**

```text
{syntax: styleSyntax, text: text, location: location}
```

**styleDeclaration**

```text
{property: styleProperty, value: styleValue, when?: condition, from: styleSource}
```

**unresolvedStyle**

```text
{syntax: styleSyntax, text: text, reason: text, location: location}
```

**condition**

```text
{minWidth?: length, maxWidth?: length, interaction?: hover | focus | pressed | disabled, colorScheme?: light | dark, expr?: expr, equals?: JSON}
```

**length**

```text
{value: number, unit: px | rem | em | percent | pt | dp | vw | vh | svw | svh | lvw | lvh | dvw | dvh | vmin | vmax}
```

**styleValue**

```text
finalValue
{kind: "token", token: id, resolved?: finalValue}
```

**finalValue**

```text
{kind: "length", value: number, unit: px | rem | em | percent | pt | dp | vw | vh | svw | svh | lvw | lvh | dvw | dvh | vmin | vmax}
{kind: "clamp", min: length, preferred: length, max: length}
{kind: "color", value: string}
{kind: "number", value: number}
{kind: "keyword", value: text}
{kind: "unresolved", text: text, reason: text, refinement?: refinedValue}
```

**refinedValue**

```text
{kind: "length", value: number, unit: px | rem | em | percent | pt | dp | vw | vh | svw | svh | lvw | lvh | dvw | dvh | vmin | vmax}
{kind: "clamp", min: length, preferred: length, max: length}
{kind: "color", value: string}
{kind: "number", value: number}
{kind: "keyword", value: text}
```

## 스타일 속성 이름

직렬화 속성 열거형에는 이름이 80개 있다. 속성마다 추출기와 렌더러의 지원 범위가 다를 수 있다.

```text
display gridColumnMinimum order overflowX direction alignItems
justifyContent wrap grow shrink flexBasis rowGap
columnGap gap paddingTop paddingBottom paddingStart paddingEnd
marginTop marginBottom marginStart marginEnd width height
minWidth maxWidth minHeight maxHeight color background
borderColor opacity fontFamily fontSize fontWeight fontStyle
lineHeight letterSpacing textAlign textDecorationLine borderCollapse verticalAlign
textTransform whiteSpace backdropBlur position top right
bottom left zIndex dotRadius dotColor tileWidth
tileHeight shadowX shadowY shadowBlur shadowSpread shadowColor
boxShadow borderTopLeftRadius borderTopRightRadius borderBottomRightRadius borderBottomLeftRadius borderStyle
borderTopWidth borderTopColor borderTopStyle borderRightWidth borderRightColor borderRightStyle
borderBottomWidth borderBottomColor borderBottomStyle borderLeftWidth borderLeftColor borderLeftStyle
borderRadius borderWidth
```

## 검증과 변경 호환성

location의 행과 유니코드 스칼라 기준 열은 1부터 센다. UTF-8 바이트 오프셋은 0부터 세며 끝 위치는 범위에서 제외한다. 문서의 필수 항목은 schemaVersion, extractor, files이며 허용 버전은 1이다. token에는 location 또는 package가 필요하다. viewportMatches에는 너비 경계가 하나 이상 있어야 하고 condition과 documentStyle에는 속성이 하나 이상 있어야 한다. Rust 검증기는 ID 정렬, 참조와 유효 범위, 소스 위치, 토큰 순환, 스타일 속성과 값 타입의 조합을 검사한다. 직렬화 시 여러 선택적 값과 빈 컬렉션을 생략한다. [의미 검증기](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/crates/dui-core/src/source_model/validate.rs) · [픽스처·거부 테스트](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/crates/dui-core/src/source_model/tests.rs)

check:source-model은 참조 픽스처를 검증한다. check:source-model-additive는 기준 커밋과 스키마 구조를 비교하며 필드·열거값 삭제, 상수 변경, 기존 필드의 필수화 등을 검사한다. 화면 일치율은 별도 실측 대상이다. [픽스처 검사](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/scripts/check-source-model.mts) · [추가 호환성 검사](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/scripts/check-source-model-additive.mts)

## 렌더링 경로의 다른 데이터 형식

아카이브 그래프는 별도 source-model.json을 가리킬 수 있다. 캡처 도메인에서는 실행(run)이 셀과 증거를 소유한다. 웹 뷰어의 셀에는 path, width, 검증 상태가 있고 이미지·썸네일·상태·스냅숏 메타데이터는 선택적이다. 셀의 선택적 renderTree는 관측한 노드 배열이며 각 노드는 rect, style, id, tag, text와 선택 필드 role, parentId, boxModel, attributes를 갖는다. 화면·간선 ID는 여러 형식에 등장한다. 소스 모델의 edge.from은 트리거 노드 ID이며 edge.to는 화면·경로·불투명 표현식을 지정한다. Rust의 ScreenEdge는 여기서 계산한 화면과 간선의 관계다. [아카이브 구성](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/apps/canvas/preview.mts#L218) · [관측 노드와 셀](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/apps/canvas/src/data/overview.ts#L35) · [실행과 증거](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/crates/dui-core/src/model/capture.rs)

휴대 가능한 소스 프리뷰는 row, column, end, text, switch 토큰과 다음 프레임 인덱스로 구성한 별도 버전의 장면이다. 디코더는 소스 해시, 화면 ID, 진입점을 확인한다. 연구용 홈 픽스처는 width, height, tree와 사전 측정한 글자 폭 및 소스·계산 CSS를 Taffy에 전달하고, 어댑터는 ID별 사각형을 출력한다. v1 소스 노드 자체는 rect나 사전 측정한 픽셀 폭을 필수 필드로 두지 않는다. [휴대용 프리뷰 디코더](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/apps/canvas/src/data/sourcePreview.ts) · [Taffy 실험](../home-source-layout/README.md)
