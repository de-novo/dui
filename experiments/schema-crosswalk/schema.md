# Source model v1 field and variant inventory

Pinned to main `0234313be1325619abf88a34d38d9b38507963cc`. [JSON Schema](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/schemas/source-model.v1.schema.json) · [Rust wire types](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/crates/dui-core/src/source_model/mod.rs) · [Model specification](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/docs/en/source-model.md) · [Reference fixture](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/fixtures/source-model/model.json)

The wire document describes screens, source locations, component trees and source-proven values. The IDs below name JSON Schema definitions. A question mark on a field means optional; angle brackets describe arrays or string-keyed maps. Bare names in a value union are string literals when they enumerate a field’s allowed values. Every object branch in a union occupies its own line. JSON represents any JSON value. The pinned schema supplies numeric bounds, regular expressions and cardinality constraints.

## Document and source identity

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

## Component tree and references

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

## Expression language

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

## Document styles, fonts and tokens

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

## Style property vocabulary

The serialized property enum contains 80 names. Extractor and renderer support can differ per name.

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

## Validation and evolution

Coordinates in location are 1-based line and Unicode-scalar column, plus 0-based UTF-8 byte offsets with exclusive end. Root fields schemaVersion, extractor and files are required. The single accepted version is 1. A token needs location or package. At least one bound is required in viewportMatches, and condition and documentStyle require at least one member. The Rust validator checks ordered IDs, references and scopes, source locations, token cycles and the compatibility of style properties with value types. The writer omits many absent values and empty collections. [Semantic validator](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/crates/dui-core/src/source_model/validate.rs) · [Fixture and rejection tests](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/crates/dui-core/src/source_model/tests.rs)

check:source-model validates the fixture; check:source-model-additive compares versioned schema structure against a base revision. The latter checks removed properties or enum members, changed constants and existing fields made mandatory. Neither test constitutes a visual fidelity measurement. [Fixture check](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/scripts/check-source-model.mts) · [Additive check](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/scripts/check-source-model-additive.mts)

## Other data formats in the rendering path

The archive graph can point to a separate source-model.json. The capture-domain run owns cells and evidence. In the browser viewer a cell has path, width and verification status with optional image, thumbnail, state and snapshot metadata; its optional renderTree is an array of observed nodes with rect and style, id, tag, text, and optional role, parentId, boxModel and attributes. Screen/edge identities occur in several contexts. In the source model edge.from is a trigger node ID and edge.to selects screen, route or opaque expression. ScreenEdge is a Rust-derived screen-to-edge relation. [Archive assembly](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/apps/canvas/preview.mts#L218) · [Observed node and cell](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/apps/canvas/src/data/overview.ts#L35) · [Run and evidence](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/crates/dui-core/src/model/capture.rs)

The portable source preview is a small versioned scene of frames with row, column, end, text and switch tokens and next-frame indices. Its decoder checks source hash, screen ID and entry. Separately, the research homepage fixture supplies width, height and tree, premeasured text advances and computed/source CSS to Taffy; the adapter emits an ID-to-rectangle map. Neither rect nor a premeasured pixel width is a required property of a v1 source node. [Portable preview decoder](https://github.com/de-novo/dui/blob/0234313be1325619abf88a34d38d9b38507963cc/apps/canvas/src/data/sourcePreview.ts) · [Taffy experiment](../home-source-layout/README.md)
