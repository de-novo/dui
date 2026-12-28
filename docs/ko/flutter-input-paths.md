[English](../en/flutter-input-paths.md) | [简体中文](../zh-CN/flutter-input-paths.md) | 한국어

# Flutter 입력 위치 조회

[SDK 전체 검사와 생성자 밖의 실패](flutter-guards.md)

[입력 위치에서 생성자 조건 추적](flutter-predicates.md)

[생략과 널](flutter-input-defaults.md) · [값 확인](flutter-input-probes.md) · [호출 시그니처](flutter-arguments.md) · [SDK 선언](flutter-records.md)

[dui `756beee0e`](https://github.com/de-novo/dui/tree/756beee0ef1d747d103c7885ea95736e0f1b4133) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

선언 라이브러리를 고른 뒤 소유자, 인자명과 위치로 검색한다. 상속한 멤버는 [공개 수신자](flutter-access-paths.md)부터 본다. 세터의 대입은 이름이 같은 게터와 구분한다. 표에는 목록의 위치 23,623개와 별도 멤버 세터 입력 571개가 있다. 라이브러리 세터 입력 2개는 첫 집계에 이미 포함된다.

[`sdk26086.3`](../evidence/flutter/3.50.4/inputs/material-06.tsv)인 `Switch.new.onChanged`를 본다. 호출자는 이 명명 인자를 반드시 제공하며 명시적으로 널을 넘길 수 있다. 콜백의 [세부 시그니처](../evidence/flutter/3.50.4/nested/material-06.tsv)는 위치 인자 `bool`이 필수이고 반환 타입은 `void`다. 상태 변화를 추론하기 전에 [필드와 소비자](flutter-operation-cases.md)를 확인한다.

## 입력 위치와 세부 타입

라이브러리 안에서 대소문자를 무시한 선언 이름, 위치와 인자 순번으로 정렬한다. 범위는 양 끝을 포함한다. 호출 대상 하나는 한 파일에 모은다. 타입 링크가 줄표이면 중첩 항목이 없다.

| 표 | 타입 | 시작 | 끝 | 입력 | 생성자 | 중첩 |
| --- | --- | --- | --- | --- | --- | --- |
| [`animation`](../evidence/flutter/3.50.4/inputs/animation.tsv) | [세부](../evidence/flutter/3.50.4/nested/animation.tsv) | `animation.AlwaysStoppedAnimation.addListener` | `animation.TweenSequenceItem.new` | 183 | 92 | 62 |
| [`cupertino-01`](../evidence/flutter/3.50.4/inputs/cupertino-01.tsv) | [세부](../evidence/flutter/3.50.4/nested/cupertino-01.tsv) | `cupertino.createCupertinoColorProperty` | `cupertino.CupertinoThemeData.debugFillProperties` | 1197 | 968 | 342 |
| [`cupertino-02`](../evidence/flutter/3.50.4/inputs/cupertino-02.tsv) | [세부](../evidence/flutter/3.50.4/nested/cupertino-02.tsv) | `cupertino.CupertinoThemeData.new` | `cupertino.showCupertinoSheet` | 116 | 46 | 19 |
| [`dart-ui`](../evidence/flutter/3.50.4/inputs/dart-ui.tsv) | [세부](../evidence/flutter/3.50.4/nested/dart-ui.tsv) | `dart:ui.AccessibilityFeatures.==` | `dart:ui.ViewFocusEvent.new` | 1074 | 393 | 121 |
| [`foundation`](../evidence/flutter/3.50.4/inputs/foundation.tsv) | [세부](../evidence/flutter/3.50.4/nested/foundation.tsv) | `foundation.AbstractNode.adoptChild` | `foundation.WriteBuffer.putUint8List` | 498 | 239 | 135 |
| [`gestures`](../evidence/flutter/3.50.4/inputs/gestures.tsv) | [세부](../evidence/flutter/3.50.4/nested/gestures.tsv) | `gestures.BaseTapAndDragGestureRecognizer.acceptGesture` | `gestures.VerticalMultiDragGestureRecognizer.new` | 772 | 485 | 107 |
| [`material-01`](../evidence/flutter/3.50.4/inputs/material-01.tsv) | [세부](../evidence/flutter/3.50.4/nested/material-01.tsv) | `material.AboutDialog.adaptive` | `material.Chip.build` | 1191 | 811 | 214 |
| [`material-02`](../evidence/flutter/3.50.4/inputs/material-02.tsv) | [세부](../evidence/flutter/3.50.4/nested/material-02.tsv) | `material.Chip.new` | `material.DropdownButton.new` | 1199 | 817 | 121 |
| [`material-03`](../evidence/flutter/3.50.4/inputs/material-03.tsv) | [세부](../evidence/flutter/3.50.4/nested/material-03.tsv) | `material.DropdownButtonFormField.new` | `material.InputChip.build` | 1170 | 790 | 243 |
| [`material-04`](../evidence/flutter/3.50.4/inputs/material-04.tsv) | [세부](../evidence/flutter/3.50.4/nested/material-04.tsv) | `material.InputChip.new` | `material.NavigationRail.new` | 1199 | 717 | 204 |
| [`material-05`](../evidence/flutter/3.50.4/inputs/material-05.tsv) | [세부](../evidence/flutter/3.50.4/nested/material-05.tsv) | `material.NavigationRailDestination.new` | `material.SearchAnchor.bar` | 1173 | 651 | 271 |
| [`material-06`](../evidence/flutter/3.50.4/inputs/material-06.tsv) | [세부](../evidence/flutter/3.50.4/nested/material-06.tsv) | `material.SearchAnchor.new` | `material.Tab.new` | 1197 | 694 | 285 |
| [`material-07`](../evidence/flutter/3.50.4/inputs/material-07.tsv) | [세부](../evidence/flutter/3.50.4/nested/material-07.tsv) | `material.TabBar.new` | `material.ZoomPageTransitionsBuilder.new` | 1135 | 725 | 173 |
| [`painting-01`](../evidence/flutter/3.50.4/inputs/painting-01.tsv) | [세부](../evidence/flutter/3.50.4/nested/painting-01.tsv) | `painting.Accumulator.increment` | `painting.TextPainter.computeDistanceToActualBaseline` | 1193 | 359 | 192 |
| [`painting-02`](../evidence/flutter/3.50.4/inputs/painting-02.tsv) | [세부](../evidence/flutter/3.50.4/nested/painting-02.tsv) | `painting.TextPainter.computeMaxIntrinsicWidth` | `painting.WordBoundary.getTextBoundaryAt` | 221 | 57 | 25 |
| [`physics`](../evidence/flutter/3.50.4/inputs/physics.tsv) | — | `physics.BoundedFrictionSimulation.isDone` | `physics.Tolerance.new` | 70 | 46 | 0 |
| [`rendering-01`](../evidence/flutter/3.50.4/inputs/rendering-01.tsv) | [세부](../evidence/flutter/3.50.4/nested/rendering-01.tsv) | `rendering.AlignmentGeometryTween.lerp` | `rendering.RenderIntrinsicHeight.new` | 1200 | 320 | 150 |
| [`rendering-02`](../evidence/flutter/3.50.4/inputs/rendering-02.tsv) | [세부](../evidence/flutter/3.50.4/nested/rendering-02.tsv) | `rendering.RenderIntrinsicWidth.computeDryBaseline` | `rendering.SliverGridLayout.getMinChildIndexForScrollOffset` | 1200 | 319 | 143 |
| [`rendering-03`](../evidence/flutter/3.50.4/inputs/rendering-03.tsv) | [세부](../evidence/flutter/3.50.4/nested/rendering-03.tsv) | `rendering.SliverGridRegularTileLayout.computeMaxScrollOffset` | `rendering.ViewportOffset.moveTo` | 110 | 44 | 12 |
| [`scheduler`](../evidence/flutter/3.50.4/inputs/scheduler.tsv) | [세부](../evidence/flutter/3.50.4/nested/scheduler.tsv) | `scheduler.debugAssertAllSchedulerVarsUnset` | `scheduler.timeDilation` | 43 | 3 | 27 |
| [`semantics`](../evidence/flutter/3.50.4/inputs/semantics.tsv) | [세부](../evidence/flutter/3.50.4/nested/semantics.tsv) | `semantics.AnnounceSemanticsEvent.new` | `semantics.TooltipSemanticsEvent.new` | 310 | 145 | 90 |
| [`services`](../evidence/flutter/3.50.4/inputs/services.tsv) | [세부](../evidence/flutter/3.50.4/nested/services.tsv) | `services.AndroidMotionEvent.new` | `services.UndoManagerClient.handlePlatformUndo` | 742 | 258 | 110 |
| [`web`](../evidence/flutter/3.50.4/inputs/web.tsv) | [세부](../evidence/flutter/3.50.4/nested/web.tsv) | `web.dart.Console.debug` | `web.dart.XMLHttpRequest.setRequestHeader` | 33 | 0 | 1 |
| [`widget_previews`](../evidence/flutter/3.50.4/inputs/widget_previews.tsv) | [세부](../evidence/flutter/3.50.4/nested/widget_previews.tsv) | `widget_previews.MultiPreviewThemeData.apply` | `widget_previews.PreviewThemeData.apply` | 19 | 14 | 19 |
| [`widgets-01`](../evidence/flutter/3.50.4/inputs/widgets-01.tsv) | [세부](../evidence/flutter/3.50.4/nested/widgets-01.tsv) | `widgets.AbsorbPointer.createRenderObject` | `widgets.EditableText.getEditableButtonItems` | 1153 | 713 | 254 |
| [`widgets-02`](../evidence/flutter/3.50.4/inputs/widgets-02.tsv) | [세부](../evidence/flutter/3.50.4/nested/widgets-02.tsv) | `widgets.EditableText.new` | `widgets.intentForMacOSSelector` | 1196 | 849 | 429 |
| [`widgets-03`](../evidence/flutter/3.50.4/inputs/widgets-03.tsv) | [세부](../evidence/flutter/3.50.4/nested/widgets-03.tsv) | `widgets.InteractiveViewer.builder` | `widgets.PageTransitionsBuilder.buildTransitions` | 1190 | 557 | 384 |
| [`widgets-04`](../evidence/flutter/3.50.4/inputs/widgets-04.tsv) | [세부](../evidence/flutter/3.50.4/nested/widgets-04.tsv) | `widgets.PageView.builder` | `widgets.ScrollNotification.debugFillDescription` | 1199 | 654 | 290 |
| [`widgets-05`](../evidence/flutter/3.50.4/inputs/widgets-05.tsv) | [세부](../evidence/flutter/3.50.4/nested/widgets-05.tsv) | `widgets.ScrollNotification.new` | `widgets.Text.new` | 1193 | 731 | 325 |
| [`widgets-06`](../evidence/flutter/3.50.4/inputs/widgets-06.tsv) | [세부](../evidence/flutter/3.50.4/nested/widgets-06.tsv) | `widgets.Text.rich` | `widgets.Wrap.updateRenderObject` | 1018 | 471 | 404 |
| Σ | — | — | — | 24194 | 12968 | 5152 |

## 열 연결

| 키 | 확인 방법 |
| --- | --- |
| `key` · `owner` · `kind` · `ordinal` · `name` | SDK 호출 대상 ID, 점과 선언 순서상 첫 위치를 하나로 센 순번이다. 정확한 인자 표기를 유지한다. 명명 인자도 순번으로 선언 위치를 식별한다. |
| `site` · `source` | [파일 위치](flutter-record-fields.md)와 원래 인자 ID가 있으면 표시한다. 생성자 위치 12,968개 중 12,398개에 자체 ID가 있다. 나머지 570개는 비공개 필드를 초기화한다. 명명 인자 539개와 위치 인자 31개다. 공개 호출에서의 위치를 유지한다. |
| `form` · `binding` · `required` | 생성자 인자는 `this` 8,333개, `super` 2,500개와 `other` 2,135개다. 기타 호출은 `formal`, 세터는 `write`다. `named`와 `position`은 연결 방식이다. `1`은 필수다. |
| `type` · `outer` · `typeSource` · `bound` | 분석기 표기, 바깥 타입 종류, 클래스와 열거형 출처와 제네릭 상한이 있으면 표시한다. `sdk`, `x`와 파일 참조는 [접근 표](flutter-access-bases.md)와 같다. 기타 라이브러리 표기는 해당 라이브러리까지다. |
| `alias` · `aliasSource` · `flags` | 해석된 타입과 별칭을 함께 유지한다. 인자 493개에는 `covariant`, 179개에는 `deprecated`가 있다. 실제 수신자와 가져온 판본을 확인한다. |
| `literalNull`에서 `targetNull`까지 | [호출자, 생략값과 리디렉션](flutter-input-defaults.md)을 구분한다. |
| `directChecks` · `guardRoute` · `otherChecks` | 단언의 직접 인자 참조, 생성자 의존성 분류와 추가로 도달하는 단언 위치다. 도우미가 여기서 인자를 직접 가리키지 않고 검사할 수도 있다. 예외와 필드를 쓰는 로컬 검사는 [소유자](flutter-checks.md)도 본다. |
| `reach` · `fields` · `registration` · `receivers` | [생성자 근거](flutter-field-uses.md), 표현식 의존성을 포함한 필드 후보 ID, 직접 등록과 필드 수신자 경로 후보다. [연산](flutter-decisions.md)으로 값 소비 여부를 확인한다. |
| `probe` | 선언한 값 형태의 첫 [비교](flutter-input-probes.md)다. 값 제약과 유효한 조합을 우선한다. |

단언의 직접 참조가 있는 위치 2,162개 중 생성자 입력은 1,252개다. 생성자 입력 210개는 직접 전달을 통해 검사에 도달하고 추가 56개에는 표현식 의존성 추적이 필요하다. 위치 목록은 집합이며 표시 순서로 실행 순서를 추론하지 않는다.
