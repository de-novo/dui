[English](../en/flutter-semantics.md) | [简体中文](../zh-CN/flutter-semantics.md) | 한국어

# Flutter 접근성 계약

보이는 제목, 접근성 레이블과 실제 음성 안내는 다를 수 있다. 뷰·프레임마다 세 식별자를 추적한다. 소스 선언, 마운트된 하위 트리, 별도 부모·자식을 가진 노출 의미 노드를 남긴다. 병합·분할·제거를 기록한다. [위젯 사례 W32–W41](flutter-widget-scenarios.md) 및 [입력 검사](flutter-input.md)와 대조한다. 이번 분석에서 접근성 서비스는 실행하지 않았다.

## 생성자 입력

[2339f351f](https://github.com/de-novo/dui/tree/2339f351fb600c0e64310644f3f2028d1c2e40ad)에서 [Flutter 3.50.4 기준](flutter-audit.md)으로 [`Semantics`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7816) 인자 84개와 [`SliverSemantics`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4427) 인자 84개를 비교한다. 후자는 선택 `child`를 필수 `sliver`로 바꾼다. 둘 다 스위치 4개는 `false`, `validationResult`는 `SemanticsValidationResult.none`이 기본이다. 나머지 선택 인자는 기본 `null`이다.

| Σ | 인자 | 검사 |
| --- | --- | --- |
| 2 | `key`, `child` | 위젯 식별자와 내부 내용을 추적한다. 키 하나로 병합 노드를 식별할 수 없다. |
| 4 | `container`, `explicitChildNodes`, `excludeSemantics`, `blockUserActions` | 스위치 4개는 노드 생성, 자식 경계, 하위 의미와 사용자 동작 차단을 따로 다룬다. |
| 8 | `enabled`, `checked`, `mixed`, `selected`, `toggled`, `expanded`, `isRequired`, `inMutuallyExclusiveGroup` | 생략과 명시한 거짓을 나눈다. 체크, 혼합, 토글과 선택을 각각 추적한다. |
| 9 | `button`, `slider`, `keyboardKey`, `image`, `link`, `linkUrl`, `header`, `headingLevel`, `role` | 플래그와 역할을 모두 보존한다. URI에는 링크 플래그가 필요하다. 지정한 제목 수준은 1–6이다. |
| 7 | `textField`, `readOnly`, `obscured`, `multiline`, `inputType`, `maxValueLength`, `currentValueLength` | 필드 특성, 키보드 힌트와 보고 길이를 구별한다. 민감 값은 가린다. |
| 5 | `focusable`, `focused`, `accessibilityFocusBlockType`, `hidden`, `hitTestBehavior` | 포커스 가능성, 실제 포커스, 접근성 포커스 제외, 숨김과 의미 입력 정책을 비교한다. |
| 3 | `scopesRoute`, `namesRoute`, `liveRegion` | 탐색 중 경로 경계, 이름 출처와 실시간 변경을 남긴다. |
| 6 | `identifier`, `traversalParentIdentifier`, `traversalChildIdentifier`, `sortKey`, `tagForChildren`, `controlsNodes` | 테스트 식별자, 탐색 관계, 정렬 그룹, 자식 태그와 제어 대상 식별자를 나눈다. |
| 10 | `label`, `attributedLabel`, `value`, `attributedValue`, `increasedValue`, `attributedIncreasedValue`, `decreasedValue`, `attributedDecreasedValue`, `hint`, `attributedHint` | 5쌍마다 한 형식만 지정할 수 있다. 범위와 언어권·철자 속성을 보존한다. |
| 5 | `tooltip`, `onTapHint`, `onLongPressHint`, `textDirection`, `localeForSubtree` | 동작별 힌트, 도움말, 실제 방향과 언어권을 비교한다. |
| 3 | `validationResult`, `minValue`, `maxValue` | 역할별 해석 전에 검증 상태와 최소·최대 문자열 원본을 남긴다. |
| 17 | `onTap`, `onLongPress`, `onScrollLeft`, `onScrollRight`, `onScrollUp`, `onScrollDown`, `onIncrease`, `onDecrease`, `onCopy`, `onCut`, `onPaste`, `onDismiss`, `onDidGainAccessibilityFocus`, `onDidLoseAccessibilityFocus`, `onFocus`, `onExpand`, `onCollapse` | 인자 없는 콜백 17개다. 전달과 이후 상태 변경을 분리한다. |
| 5 | `onMoveCursorForwardByCharacter`, `onMoveCursorBackwardByCharacter`, `onSetSelection`, `onSetText`, `customSemanticsActions` | 커서 콜백은 선택 확장 여부를 받는다. 나머지는 선택 영역, 문자열과 사용자 동작별 콜백 맵이다. |

[`SemanticsProperties`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L1721)는 인자 78개다. 기본 위젯과 이름 75개가 같고 동작 힌트 2개는 `hintOverrides`로 묶으며 `onMoveCursorForwardByWord`와 `onMoveCursorBackwardByWord`를 더한다. 78개 중 `validationResult`만 기본이 널이 아니다. [박스](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L7904)와 [슬리버](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/basic.dart#L4515) `fromProperties` 생성자는 인자 8개다. `key`, 슬리버에서도 선택인 `child`, 스위치 4개, `localeForSubtree`와 필수 `properties`를 쓴다. 슬리버 렌더 계약은 유지한다.

### 조건 검사

- [속성 단언 7개](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L1806)는 텍스트 5쌍, 제목 범위와 링크 의존성을 검사한다. [데이터 인자 35개](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L1105)는 다음 단계다. 이때 제목 없음은 0을 허용하고 비어 있지 않은 도움말이나 속성 텍스트는 방향이 필요하다.
- [렌더 주석](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L4949)은 경로 범위에 명시적 자식 노드를 요구하고 체크와 토글이 동시에 참이면 단언에 걸린다. [혼합 상태](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L6530)는 체크 다음에 적용한다. 입력 둘과 결과 열거값을 남긴다. 혼합 거짓만으로 체크 값이 정해지지 않는다.
- [포커스 설정](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L6584)은 생략, 가능하나 비집중, 집중을 구분한다. [주석 순서](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L5008)는 `focusable`을 `focused`보다 먼저 적용한다. 선언이 충돌해도 최종 플래그를 관측한다.

## 해석된 역할 검사

[역할](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L361) 34개를 [노드 갱신 단언](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L4216)의 [프레임워크 검사](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L162)로 분류한다. 이 조건은 해당 디버그 경로에 대한 것이다. 출시판 검증이나 기기 음성 안내는 별도로 확인한다.

| Σ | `SemanticsRole` | 디버그 조건 |
| --- | --- | --- |
| 7 | `none`, `dialog`, `alertDialog`, `tabPanel`, `list`, `form`, `loadingSpinner` | 역할별 추가 검사가 없다. 공통 검사는 수행한다. |
| 2 | `tab`, `tabBar` | 탭 막대에 탭이 있고 각 탭은 선택 상태가 있어야 한다. 비활성 또는 사용자 동작 차단이 아니면 탭 동작이 필요하다. |
| 4 | `table`, `row`, `cell`, `columnHeader` | 표 자식은 행이다. 행의 부모는 표이고 자식은 셀이나 열 제목이다. 셀과 열 제목의 부모는 행이나 셀이다. |
| 1 | `radioGroup` | 상호 배타 표시된 멤버 중 체크가 참인 항목은 최대 하나다. 중첩 그룹은 제외한다. |
| 5 | `menu`, `menuBar`, `menuItem`, `menuItemCheckbox`, `menuItemRadio` | 메뉴나 메뉴 막대에는 자식이 필요하다. 항목의 조상은 메뉴나 막대를 포함한다. 체크박스·라디오 항목은 체크 상태가 필요하다. |
| 1 | `listItem` | 직접 부모는 목록이어야 한다. |
| 2 | `alert`, `status` | 이 검사에서는 실시간 영역 플래그와 함께 쓸 수 없다. |
| 3 | `complementary`, `contentInfo`, `main` | 랜드마크 조상을 허용하지 않는다. 역할이 반복되면 비어 있지 않은 레이블을 검사한다. 실제 고유성은 별도 확인한다. |
| 2 | `navigation`, `region` | 탐색 랜드마크가 반복되면 레이블이 필요하다. 영역은 항상 필요하다. |
| 2 | `progressBar`, `slider` | 값과 순서가 맞는 최소·최대 문자열을 제공한다. 양 끝, 범위 밖, 0%와 100%를 확인한다. 잘못된 숫자와 비유한 값은 별도 검사한다. |
| 5 | `dragHandle`, `spinButton`, `comboBox`, `tooltip`, `hotKey` | 고정 디버그 분기는 해당 역할의 검사 미구현 오류를 반환한다. 플랫폼 연결부가 인식해도 실패를 남긴다. |

숫자 중간에 퍼센트 기호를 넣은 반례를 쓴다. [진행률](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L215)은 끝의 퍼센트 기호를 확인한다. [슬라이더](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L268)는 퍼센트 기호를 제거해 파싱하고 포함 여부를 확인한다. 원본, 파싱 결과와 진단을 남긴다. 두 디버그 파서를 일반 값 문법으로 간주하지 않는다.

[공통 검사](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L616)는 펼침 상태가 있을 때 동시 펼침·접기를 거부한다. 펼쳐진 노드의 펼침, 접힌 노드의 접기 동작을 시험한다. 키보드 포커스가 가능한데 접근성 포커스가 차단된 노드도 거부한다.

## 플래그, 동작과 엔진 갱신

[플래그 상수 31개](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L594)와 [구조화 필드 24개](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L1223)는 표현이 다르다. 존재 여부와 값을 함께 비교한다. 구조화 형식을 먼저 남긴다.

| Σ | 필드 | 값 | 기본값 |
| --- | --- | --- | --- |
| 1 | `isChecked` | `none`, `isTrue`, `isFalse`, `mixed` | `CheckedState.none` |
| 6 | `isSelected`, `isEnabled`, `isToggled`, `isExpanded`, `isRequired`, `isFocused` | `none`, `isTrue`, `isFalse` | `Tristate.none` |
| 17 | `isButton`, `isTextField`, `isInMutuallyExclusiveGroup`, `isHeader`, `isObscured`, `scopesRoute`, `namesRoute`, `isHidden`, `isImage`, `isLiveRegion`, `hasImplicitScrolling`, `isMultiline`, `isReadOnly`, `isLink`, `isSlider`, `isKeyboardKey`, `isAccessibilityFocusBlocked` | `false`, `true` | `false` |
| + | `validationResult` | `none`, `valid`, `invalid` | `SemanticsValidationResult.none` |
| + | `inputType` | `none`, `text`, `url`, `phone`, `search`, `email` | `null` |
| + | `hitTestBehavior` | `defer`, `opaque`, `transparent` | `null` |
| + | `accessibilityFocusBlockType` | `none`, `blockSubtree`, `blockNode` | `null` |

`+` 행은 별도 위젯 인자와 해당 기본값이다. 예를 들어 위젯에 입력 정책이 없으면 갱신 시 `defer`가 될 수 있다. [동작 상수 26개](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L14)를 입력 경로별로 확인한다.

| Σ | `SemanticsAction` | 대조 |
| --- | --- | --- |
| 6 | `tap`, `longPress`, `dismiss`, `focus`, `expand`, `collapse` | 활성·비활성·차단 노드별 제공 동작, 처리기와 결과 상태를 비교한다. |
| 2 | `increase`, `decrease` | 값, 안내할 다음 값, 경계 동작과 실제 반영 결과를 비교한다. |
| 4 | `scrollLeft`, `scrollRight`, `scrollUp`, `scrollDown` | 축 반전 및 중첩 스크롤로 반복해 어느 위치가 변하는지 본다. |
| 5 | `copy`, `cut`, `paste`, `setText`, `setSelection` | 합성 클립보드·텍스트 입력 뒤 실제 선택 영역과 가린 내용을 기록한다. |
| 2 | `moveCursorForwardByCharacter`, `moveCursorBackwardByCharacter` | 선택 확장 여부 양쪽, 문자소 묶음과 역방향 선택을 시험한다. |
| 2 | `didGainAccessibilityFocus`, `didLoseAccessibilityFocus` | 접근성 포커스와 키보드 포커스를 분리한다. [차단 마스크](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L157)는 존재하는 이 2개만 보존한다. |
| 1 | `customAction` | 사용자 ID, 레이블, 힌트, 재정의한 동작과 호출 콜백을 본다. |
| 2 | `moveCursorForwardByWord`, `moveCursorBackwardByWord` | [속성 경로](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/object.dart#L5158)와 [편집 렌더러](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/editable.dart#L1396)를 확인한다. |
| 2 | `scrollToOffset`, `showOnScreen` | 속성 콜백 밖의 [위치 처리기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L5693)와 [기본 표시 경로](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/semantics/semantics.dart#L5327)를 확인한다. |

[`updateNode`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/semantics.dart#L1942)는 인자 43개 중 널 허용 값을 포함해 38개가 필수다. 생략한 `headingLevel`, `linkUrl`, `role`, `validationResult`, `hitTestBehavior`는 각각 `0`, `''`, `none`, `none`, `defer`다. 탐색·입력 자식 순서, 변환, 스크롤, 선택 양 끝, 플랫폼 뷰, 사용자 동작과 언어권을 노드에 연결한다. 이는 엔진 경계 필드다. 프레임워크 공개 조회로는 갱신 일부만 보일 수 있다.

## 현재 DUI 모델의 구분 범위

- [생성자 인자 12,968개](flutter-values.md)에서 대소문자를 무시하고 `semantic` 부분 문자열을 찾으면 195건, 이름 37개, 생성자 141개, 소유자·인자 경로 127개다. 수신 표기 3,740개에 이 경로는 없다. `label`, `enabled`, `onTap` 같은 일반 이름은 이 검색에서 빠진다. 이름 기준의 범위만 뜻한다.
- [콘텐츠 규칙](../../rules/input/content.v1.json)의 `widgets.Image.semanticLabel`과 `widgets.Text.semanticsLabel` 항목은 널이다. 화면 변환에서는 이미지와 텍스트가 남아도 의미 재정의는 다를 수 있다. `widgets.RawTooltip.semanticsTooltip`에는 [별도 판정](../../rules/input/content/tooltips.v1.json)이 있다. 대체 레이블, 제외 여부와 출처 관계를 따로 남긴다.
- [요소 역할 10개](../../crates/dui-core/src/source_model/role.rs), [상호작용 조건 4개](../../crates/dui-core/src/source_model/condition.rs), [컨트롤 상태 11개](../../crates/dui-core/src/source_model/control.rs)는 서로 다른 차원이다. 컨트롤 상태 생략은 거짓 확정이다. 관측하지 않은 의미 상태를 거짓으로 넣으면 안 된다. 배치에 쓰는 역할로 음성 안내 역할을 확정할 수 없다. 일반 [속성](../../crates/dui-core/src/source_model/tree.rs)만으로 병합 후 트리와 동작 전달을 증명할 수 없다.

향후 모델 결정에서는 출처 연결, 순서 있는 관계, 선택 플래그, 가능한 동작과 관측 출처를 갖춘 별도 접근성 트리 보존을 검토한다. 미확인은 따로 남긴다. 노드 하나가 여러 시각 부분에 연결되고 장식 자식은 연결이 없을 수도 있는지 검증한다. 이는 누락 분석이며 스키마 변경은 적용하지 않았다.
