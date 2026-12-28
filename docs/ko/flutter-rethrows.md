[English](../en/flutter-rethrows.md) | [简体中文](../zh-CN/flutter-rethrows.md) | 한국어

# Flutter 다시 던지기와 단언 이탈

[검사 위치 조회](flutter-guards.md) · [열과 규칙](flutter-guard-fields.md) · [사례 대조](flutter-guard-runs.md) · [다시 던지기](flutter-rethrows.md) · [생성자 검사](flutter-predicates.md)

[dui `1620d9deb`](https://github.com/de-novo/dui/tree/1620d9deb64b0aa56e2f20b23b3c8529b5359647) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

[`sites.tsv`](../evidence/flutter/3.50.4/guards/sites.tsv) · [`nested.tsv`](../evidence/flutter/3.50.4/guards/nested.tsv) · [`expressions.tsv`](../evidence/flutter/3.50.4/guards/expressions.tsv) · [`atoms.tsv`](../evidence/flutter/3.50.4/guards/atoms.tsv) · [`numbers.tsv`](../evidence/flutter/3.50.4/guards/numbers.tsv)

[Dart 다시 던지기](https://dart.dev/language/error-handling#catch)는 잡은 실패를 전파한다. 원래 오류와 스택, 새 관측 위치, 그 사이의 정리를 보존한다. 정리 중 새 오류가 발생하면 이 경로가 끊길 수 있다. 시도한 동작과 결과는 구분한다. 다음은 통제된 향후 실행을 위한 예측이다.

## 다시 던지기 아홉 곳

| 위치 | 바꿀 조건 | 첫 이탈과 효과 순서 확인 |
| --- | --- | --- |
| <a id="gx0328"></a> [gx0328](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/platform_isolate.dart#L105) · `_spawnPlatformIsolate` | 네이티브 생성 경계에서 성공 요청과 동기 실패를 대조한다. | 포착부에서 수신기를 닫고 전파한다. 반환된 비동기 결과의 이후 완료는 다른 단계다. |
| <a id="gx1771"></a> [gx1771](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/scaffold.dart#L380) · `material.ScaffoldMessengerState.showSnackBar` | 하위 스캐폴드를 둔다. 사용자 동작과 빌드 중에 각각 스낵바를 요청한다. | 빌드 중 일치하는 실패는 단언 안에서 대체 진단을 낼 수 있다. 처리부 끝까지 가면 원래 예외를 보존한다. 대기열은 따로 본다. |
| <a id="gx2114"></a> [gx2114](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/_network_image_io.dart#L157) · `NetworkImage._loadAsync` | IO 이미지 경로에 로컬 응답 바이트를 준다. 전달과 디코딩 실패를 나눈다. | 제거를 마이크로태스크로 예약한다. 예약, 다시 던지기, 마무리 요청과 실제 제거를 나눈다. |
| <a id="gx2240"></a> [gx2240](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_cache.dart#L384) · `painting.ImageCache.putIfAbsent` | 새 캐시 키의 로더가 동기로 예외를 내게 한다. 기록하는 오류 콜백을 주고 반복한다. | 처리기가 없으면 다시 던진다. 정상 반환하는 처리기가 있으면 오류와 스택을 전하고 `null`을 반환한다. 이후 이미지 스트림 오류는 따로 본다. |
| <a id="gx2254"></a> [gx2254](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/image_provider.dart#L791) · `AssetBundleImageProvider._loadAsync` | 번들 버퍼 로드를 `FlutterError`로 실패시킨 뒤 정상 로드 후 디코딩을 실패시킨다. | 타입을 지정한 포착부는 로드 오류를 다시 던지기 전에 키를 제거한다. 디코딩은 보호 블록 뒤다. 양쪽 경계에서 캐시를 본다. |
| <a id="gx4084"></a> [gx4084](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/text_input.dart#L2182) · `TextInput._loudlyHandleTextInputInvocation` | 합성 텍스트 입력 호출과 실패 응답을 준다. 내용과 개인 데이터는 기록하지 않는다. | 기다린 실패를 전파하기 전 오류 보고를 본다. 보고와 전파가 같은 사건을 가리킬 수 있다. |
| <a id="gx4670"></a> [gx4670](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L2146) · `_InactiveElements._deactivateRecursively` | 알려진 하위 트리에서 비활성화를 실패시킨다. 정상 재귀 비활성화와 대조한다. | 실패 하위 정리 후 전파한다. 일반 순회가 이어졌는지, 어느 하위가 바뀌었는지 확인한다. |
| <a id="gx4786"></a> [gx4786](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/framework.dart#L4613) · `widgets.Element.inflateWidget` | 새 요소의 마운트와 키가 있는 비활성 자식의 재활성화를 각각 실패시킨다. | 보호 대상 자식을 정리한 뒤 전파한다. 외부 마무리와 남은 부모 슬롯을 본다. 앞선 요소 생성의 경계는 다르다. |
| <a id="gx5957"></a> [gx5957](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollbar.dart#L1592) · `RawScrollbarState._debugCheckHasValidScrollPosition` | 단언에서 여러 위치가 연결된 제어기와 다른 위치 조회 실패를 대조한다. 앞선 클라이언트 부재 검사도 본다. | 제어기가 없거나 위치가 하나 이하면 다시 던진다. 여러 위치면 새 진단에 닿는다. 바깥 단언 전체가 생략될 수 있다. |

## 조건 타입이 `Never`인 단언

나머지 단언 피연산자 `5806`개는 정적 타입이 `bool`이다. 아래 인라인 호출 다섯 개는 불리언을 정상 반환할 수 없다. 단언 전 도달 여부와 단언을 끈 경우의 다음 문장을 확인한다.

| 위치 | 바꿀 조건 | 첫 이탈과 효과 순서 확인 |
| --- | --- | --- |
| <a id="gx2478"></a> [gx2478](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/binding.dart#L911) · `_DefaultRootPipelineOwner.rootNode` | 기본 루트 파이프라인 소유자의 노드 설정을 시도한다. 별도 구성한 소유자와 대조한다. | 단언 진단을 예상한다. 생략 시 이 설정기에 남는 대입은 없다. |
| <a id="gx3160"></a> [gx3160](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/paragraph.dart#L224) · `rendering.RenderInlineChildrenContainerDefaults.positionInlineChildren` | 인라인 자식 수보다 많은 상자를 주고 같은 수와 대조한다. | 처음 부족해지는 자식을 확인한다. 진단을 생략해도 조기 반환에 닿는다. |
| <a id="gx3360"></a> [gx3360](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L1640) · `rendering.RenderSliver.childMainAxisPosition` | 슬리버 기본 주축 조회에 닿게 한다. 실제 재정의와 비교한다. | 단언 생략 시 `0.0`이 남는다. 배치값으로 받기 전 선택한 구현을 기록한다. |
| <a id="gx3363"></a> [gx3363](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/sliver.dart#L1683) · `rendering.RenderSliver.applyPaintTransform` | 알려진 행렬로 슬리버 기본 그리기 변환을 본다. | 단언 진단과 생략 시 기본 메서드가 남긴 행렬을 대조한다. 구체 렌더러가 재정의할 수 있다. |
| <a id="gx4214"></a> [gx4214](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/actions.dart#L918) · `widgets.Actions.maybeFind` | 동작 없음, 호환 동작과 찾았으나 요청한 제네릭 타입과 맞지 않는 동작을 대조한다. | 널 가능 패턴에서 먼저 반환할 수 있다. 불일치로 여기에 닿으면 진단과 이후 `null` 반환을 대조한다. |
