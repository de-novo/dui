English | [简体中文](../zh-CN/flutter-consumers.md) | [한국어](../ko/flutter-consumers.md)

# Flutter declaration consumers

[Declaration roles](flutter-roles.md) · [Parameter flow](flutter-field-uses.md) · [Dispatch](flutter-dispatch.md) · [Official examples and tests](flutter-sample-uses.md) · [Open questions](flutter-use-gaps.md) · [Cases](flutter-use-scenarios.md)

[dui eb08fe8ef](https://github.com/de-novo/dui/tree/eb08fe8ef0aa5f0e572075dff79a73ed46b2039c) · [Flutter 3.50.4](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/pubspec.lock) · `Dart 3.14.4` · [`analyzer 14.8.0`](https://pub.dev/packages/analyzer/versions/14.8.0) · [#2033](https://github.com/de-novo/dui/issues/2033)

A caller may supply a value, a constructor may store it, and another member may read it. Check these separately. Of 47,664 original identities, 18,153 have a direct value or operation reference in a framework body under the rules below. 21,168 have no matched reference there or in a declaration or assertion. The [outside check](flutter-sample-uses.md) finds 4,841 of the latter in examples or tests. None of these counts establishes an executed path or a rendered effect.

## Reconcile the source universe

Use the [same resolved units](flutter-declarations.md) and preserve the shipped `dart:ui` mapping and its 237 errors. Index the base element by source file and first-fragment offset. A property accessor synthesized for a variable uses that variable's key. Keep the declared kind and enclosing parameter owner as independent checks. All 57,264 declaration keys and 38,200 formal keys are distinct. Join to the earlier location by file, line and column, including the [80 scope records](flutter-areas.md). A spelling alone can match an argument, a field and a getter.

| Reference target | Count | Disposition |
| --- | --- | --- |
| Reader | 437,382 | Allocate to one of the 47,664 identities after matching kind and owner. |
| Other indexed declaration or formal | 153,792 | Useful intermediate targets, including private fields and method inputs. Retain separately. |
| No key in this index | 5,624 | 4,205 parameter references, 1,402 import prefixes and 17 constructor references. Preserve the unmatched sites, including the private [`_AxisSize`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/flex.dart#L20) primary constructor. |
| Implicit constructor | 646 | 479 creations, 162 implicit base calls and 5 explicit base calls point at a class key. Keep [implicit construction](flutter-construction.md) distinct. |
| Kind conflict | 136 | 66 field reads at enum keys. At an extension type key there are 47 field reads and 23 creations. See [`BaselineOffset`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/box.dart#L985). Keep the role on the access, away from the type totals. |
| Σ | 597,580 | One expression may contribute a constructor, type and several argument references. |

## Ordered assignment

Visit the 695 framework and 19 engine Dart units. Keep the nearest declared type, top-level declaration or member, source position, resolved base target, operation and context. Attribute nested functions to that outer declaration. Skip comments, annotations, local symbols and targets outside the two roots. A nested operation can short-circuit, occur later or never run.

First classify each reference by context. An enclosing assertion wins over body and declaration. Bodies include functions, field values, enum constants, constructor initializers and resolved factory or base-constructor links. Otherwise use the declaration context. Within bodies separate a type target first, then a supplied argument or field initialization, then other operations. Finally give each identity its first present group in the following order.

| ID | References | Declarations | Evidence |
| --- | --- | --- | --- |
| B | 166,811 | 18,153 | Body value, invocation, operation, write or construction. |
| S | 118,744 | 4,980 | Body argument bound by label or position, or explicit constructor field initialization. |
| T | 88,259 | 2,018 | Body type, alias or type owner reference. |
| G | 11,537 | 657 | Assertion, including a function inside it. |
| D | 52,031 | 688 | Other declaration context, including signature and default argument. |
| N | 0 | 21,168 | No matched incoming reference. Check field forwarding, inherited dispatch and outside use. |

There are 21,142 identities with one reference group, 4,703 with two, 650 with three and one with four. For the last, inspect the [`Color` argument](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/painting.dart#L132) separately from its getter. Repeated generated data can dominate volume. The two [`Offset` arguments](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/geometry.dart#L118) each receive 29,524 positional references.

## Original decisions

| Group | Declarations | B | S | T | G | D | N | References |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `alias` | 8109 | 98 | 3880 | 52 | 421 | 275 | 3383 | 46094 |
| `container` | 4491 | 1611 | 0 | 1966 | 18 | 376 | 520 | 196537 |
| `style` | 1672 | 1654 | 0 | 0 | 0 | 0 | 18 | 10421 |
| `unclassified` | 20698 | 12526 | 1100 | 0 | 196 | 9 | 6867 | 164207 |
| `value` | 12694 | 2264 | 0 | 0 | 22 | 28 | 10380 | 20123 |
| Σ | 47664 | 18153 | 4980 | 2018 | 657 | 688 | 21168 | 437382 |

| Reason | Declarations | B | S | T | G | D | N | References |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `constructor-field-initializer` | 7763 | 98 | 3880 | 0 | 421 | 0 | 3364 | 43442 |
| `constructor-parameters` | 2132 | 1611 | 0 | 0 | 4 | 7 | 510 | 58161 |
| `dart-member-effect-not-reviewed` | 5684 | 5505 | 4 | 0 | 10 | 0 | 165 | 29614 |
| `dart-type-alias` | 346 | 0 | 0 | 52 | 0 | 275 | 19 | 2652 |
| `declared-presentation-type` | 1464 | 1446 | 0 | 0 | 0 | 0 | 18 | 9149 |
| `declared-state-presentation-type` | 107 | 107 | 0 | 0 | 0 | 0 | 0 | 722 |
| `declaring-type` | 2359 | 0 | 0 | 1966 | 14 | 369 | 10 | 138376 |
| `enum-constant` | 910 | 798 | 0 | 0 | 15 | 10 | 87 | 8657 |
| `library-constant` | 120 | 91 | 0 | 0 | 0 | 3 | 26 | 753 |
| `numeric-style-measure` | 101 | 101 | 0 | 0 | 0 | 0 | 0 | 550 |
| `resolve-constructor-and-inherited-arguments` | 4635 | 1938 | 1096 | 0 | 18 | 0 | 1583 | 81003 |
| `screen-effect-not-reviewed` | 10379 | 5083 | 0 | 0 | 168 | 9 | 5119 | 53590 |
| `static-dart-constant` | 11664 | 1375 | 0 | 0 | 7 | 15 | 10267 | 10713 |

## Source forms

| Group | Declarations | B | S | T | G | D | N | References |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `dart-alias` | 346 | 0 | 0 | 52 | 0 | 275 | 19 | 2652 |
| `dart-class` | 2359 | 0 | 0 | 1966 | 14 | 369 | 10 | 138376 |
| `dart-constructor` | 2132 | 1611 | 0 | 0 | 4 | 7 | 510 | 58161 |
| `dart-enum-value` | 910 | 798 | 0 | 0 | 15 | 10 | 87 | 8657 |
| `dart-field` | 18496 | 8060 | 4 | 0 | 22 | 15 | 10395 | 48982 |
| `dart-function` | 133 | 67 | 0 | 0 | 21 | 1 | 44 | 1424 |
| `dart-getter` | 2988 | 1782 | 0 | 0 | 41 | 0 | 1165 | 25499 |
| `dart-library-getter` | 21 | 15 | 0 | 0 | 0 | 0 | 6 | 214 |
| `dart-library-setter` | 2 | 1 | 0 | 0 | 1 | 0 | 0 | 3 |
| `dart-method` | 7101 | 3142 | 0 | 0 | 60 | 8 | 3891 | 25980 |
| `dart-parameter` | 12398 | 2036 | 4976 | 0 | 439 | 0 | 4947 | 124445 |
| `dart-setter` | 571 | 508 | 0 | 0 | 0 | 0 | 63 | 1887 |
| `dart-variable` | 207 | 133 | 0 | 0 | 40 | 3 | 31 | 1102 |

## Operation checks

Read [Dart operations](https://dart.dev/language/operators) and [constructor paths](https://dart.dev/language/constructors) through the resolved AST. Use a [compound assignment](https://pub.dev/documentation/analyzer/latest/dart_ast_ast/CompoundAssignmentExpression-class.html) for its write target and any read of the old value. Include pattern fields, assignments to patterns, index and other operator targets. Only count a computed operation when its target resolves inside the selection. Use the operator token to disambiguate nested expressions with the same starting position.

For identifiers omit declaration sites, assignment targets and duplicated constructor selectors. Distinguish a named invocation from a function receiver and an explicit `call` receiver. Follow the resolved parameter and owner from each actual argument. Constructors can produce an instance, a reference, a redirect or an implicit or explicit super call. Record [field formals](https://pub.dev/documentation/analyzer/latest/dart_element_element/FieldFormalParameterElement-class.html) and super formals in the [forwarding pass](flutter-field-uses.md). The online API pages explain the probes. Counts use the pinned analyzer.

| Operation | Body | Assertion | Declaration | References |
| --- | --- | --- | --- | --- |
| `callReceiver` | 270 | 2 | 0 | 272 |
| `construct` | 54939 | 962 | 145 | 56046 |
| `factoryTarget` | 32 | 0 | 0 | 32 |
| `functionReceiver` | 356 | 39 | 0 | 395 |
| `implicitSuper` | 1673 | 0 | 0 | 1673 |
| `initialize` | 663 | 0 | 0 | 663 |
| `invoke` | 21809 | 857 | 0 | 22666 |
| `label` | 36604 | 123 | 39 | 36766 |
| `operator` | 3612 | 602 | 0 | 4214 |
| `patternRead` | 52 | 2 | 0 | 54 |
| `position` | 81477 | 1001 | 115 | 82593 |
| `read` | 99526 | 6264 | 4379 | 110169 |
| `redirect` | 24 | 0 | 0 | 24 |
| `super` | 383 | 0 | 0 | 383 |
| `tearOff` | 3 | 0 | 0 | 3 |
| `type` | 69564 | 1593 | 47353 | 118510 |
| `updateRead` | 115 | 1 | 0 | 116 |
| `write` | 2712 | 91 | 0 | 2803 |

Member setters account for 1,831 body writes and 56 assertion writes. Library setters add 1 and 2. Keep a field initialized by a constructor separate from a write through a setter. Compare the [`RichText` update](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L6685) to the [`RenderParagraph` setter](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/paragraph.dart#L423). A write can take an early exit. Look for actual invalidation, relayout and paint in a later observation.

## Recheck a row

Keep SDK sources and detailed rows local per the [inventory rules](platform-inventory.md). In the reader order, join the following with tabs. Use decimal counts, UTF-8, LF after every row and no header. This compact signature detects a changed allocation. It cannot prove two call graphs equivalent.

1. `identity`, first group, then separate counts in `B S T G D` order.
2. [Dispatch](flutter-dispatch.md) marker for each declaration, `-` for a formal. [Flow](flutter-field-uses.md) marker for each formal, `-` for a declaration.
3. [External source presence](flutter-sample-uses.md) in example then test order, each `1` or `0`.

SHA-256 · `b2bbdea67cab1f65c3c471102cb8d63d5d4576c3ab8cc7552fe6129d075f40fe`
