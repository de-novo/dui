[English](../en/flutter-platform-views.md) | [简体中文](../zh-CN/flutter-platform-views.md) | 한국어

# Flutter 플랫폼 뷰와 모델 경계

[인수](flutter-native-arguments.md) · [Android](flutter-android-views.md) · [iOS](flutter-uikit-views.md) · [텍스처](flutter-textures.md) · [시나리오](flutter-native-scenarios.md)

Flutter `fd84ba6db81a704a5cc59ea539c3ecc244c930b3`와 dui `fdc6ff05ae4fe5a5888e26085f716e6c835c793f`를 기준으로 한다. 소스 출현 위치에 마운트된 소유자, 엔진, 뷰 타입, 생성 시도와 프레임을 연결한다. 텍스처 식별자와 플랫폼 뷰 식별자는 서로 다른 레지스트리에 속한다. 여러 프레임에서 유지될 수 있으나 안정적인 소스 식별자로 쓸 수 없다.

## 생성과 교체

| 경계 | 비교할 내용 |
| --- | --- |
| [`AndroidView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L76) · [`UiKitView`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L317) | 둘 다 `viewType`이 필수다. `creationParams`가 널이 아니면 단언으로 코덱을 요구한다. 적중 판정 기본값은 모두 `opaque`다. Android는 `Clip.hardEdge`, iOS는 플러그인에 제스처 차단 정책을 위임하는 것이 기본이다. 경계가 있는 크기, 방향과 주변 환경 변화는 팩토리 데이터와 독립적으로 확인한다. |
| [`getNextPlatformViewId`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L52) | 프레임워크 카운터는 0에서 시작하며 증가 전에 2147483647 상한을 단언한다. 엔진 대상 뷰, 네이티브 뷰, 플랫폼 뷰 인스턴스, 렌더 객체, 레이어와 선택적 외부 텍스처를 구분한다. 새 엔진이나 재시작으로 연결이 바뀔 수 있다. |
| [Android](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L1382) · [iOS](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/services/platform_views.dart#L283) | 외부 메서드 호출 전에 생성 매개변수를 인코딩한다. 두 곳 모두 버퍼 오프셋 0과 인코딩한 길이로 바이트 뷰를 만든다. 사용자 코덱이 `[9, 8, 1, 2]`의 바이트 2에서 시작하는 길이 2인 조각을 반환하면 기대한 `[1, 2]`와 구성된 `[9, 8]`을 비교한다. 정적 경계 예측이다. 네이티브 팩토리 코덱을 확인하고 내용은 저장하지 않는다. |
| [`PlatformViewLink`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L1273) | 컨트롤러가 없으면 빈 상자를 확장한다. 생성 전에는 크기가 비어 있지 않고 컨트롤러가 대기 중이면 `create`를 호출할 수 있다. [표면 팩토리](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L1289)의 결과를 캐시한다. `onCreatePlatformView`, 콜백 연결, 최초 비어 있지 않은 크기, 생성 응답, 표면 구성과 페인트를 개별 추적한다. |
| [교체](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L1308) | `viewType` 변경 시 이전 컨트롤러 폐기를 예약하고 캐시된 표면을 지운다. 이 경로는 `_platformViewCreated`를 바꾸지 않는다. [완료 처리](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/platform_view.dart#L1329)는 `mounted`를 확인하지만 콜백 ID와 현재 ID를 대조하지 않는다. 생성 완료 후 교체, 대기 중 교체, 지연 완료, 키 변경과 제거를 비교한다. 화면 영향은 미검증이다. |

## 적중 판정, 제스처 결정과 접근성


상자 안의 점에서 [플랫폼 표면](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L852)과 [Darwin 분기](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L358)를 대조한다. 상자 밖에서는 둘 다 항목을 추가하지 않는다. 적중 반환값이 참이면 부모가 뒤쪽 형제 방문을 멈출 수 있다. 적중 항목만으로 제스처 승리를 알 수 없다.

| `PlatformViewHitTestBehavior` | 항목 추가 | 반환 |
| --- | --- | --- |
| `opaque` | `true` | `true` |
| `translucent` | `true` | `false` |
| `transparent` | `false` | `false` |

[인식기 갱신](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L824)은 팩토리 타입의 유일성을 단언하며 타입 집합이 같으면 교체를 건너뛸 수 있다. 드래그 중 같은 타입의 새 팩토리와 다른 집합을 차례로 비교한다. [포인터 캐시](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L656)는 수락 시 내보내고 거부 시 버리며 0이 아닌 제스처 식별자에는 별도의 거부 콜백이 있다. [iOS 결정](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L560)은 따로 비교한다.

[일반 렌더 상자](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L796)와 [Darwin 렌더 상자](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L395)는 `platformViewId`와 투명한 시맨틱 적중 판정으로 시맨틱 경계를 표시한다. 노출된 네이티브 하위 요소, 탐색, 포커스, 동작과 변환은 독립 검증한다. 팩토리 이름에서 네이티브 역할이나 레이블을 추정하지 않는다.

## 근거가 있는 범위만 대응

| 단계 | dui 판정 제안 |
| --- | --- |
| [선언](https://github.com/de-novo/dui/blob/fdc6ff05ae4fe5a5888e26085f716e6c835c793f/crates/dui-core/src/source_model/tree.rs#L269) | 표현 가능한 소스 위치, 상위 분기, 슬롯, 키, 선언 제약과 팩토리 참조를 보존한다. [스타일 레이어](https://github.com/de-novo/dui/blob/fdc6ff05ae4fe5a5888e26085f716e6c835c793f/crates/dui-core/src/source_model/tree.rs#L594)는 스타일 연산을 기록한다. 플랫폼 레지스트리나 엔진 핸들을 담지 않는다. |
| [관측](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/layer.dart#L1024) | 상자, 변환, 클립, 페인트 순서, 포커스, 시맨틱, 생성과 폐기를 연결한다. [장면 배치](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/engine/src/flutter/lib/ui/compositing.dart#L1057)와 네이티브 프레임은 따로 추적한다. 채널 픽스처와 Flutter 레이어로 요청한 사각형은 보여도 네이티브 내용은 확인되지 않을 수 있다. |
| [변환](flutter-conversion.md) | 외부 합성 콘텐츠의 공통 표현에는 출현 위치, 경계, 변환, 클립, 쌓임 순서, 수명, 생성자 분류와 근거 상태가 필요하다. 상호작용, 생명주기와 접근성 누락 개념은 따로 추적한다. `unmodeledStyle`은 최종 선택된 스타일 사실의 어휘 공백에만 사용한다. |
| [렌더링](https://github.com/de-novo/dui/blob/fdc6ff05ae4fe5a5888e26085f716e6c835c793f/crates/dui-core/src/source_model/tree.rs#L830) | 모델을 통해 표현 가능한 주변 기하를 그린다. 미해결 콘텐츠에는 위치와 사유가 있는 표시용 자리표시자를 쓴다. 자리표시자 자체에는 실측 사각형이 없다. 독립 근거가 없는 시스템 시트, 지도, 카메라, 광고나 동영상 프레임은 채우지 않는다. |
| [검증](https://github.com/de-novo/dui/blob/fdc6ff05ae4fe5a5888e26085f716e6c835c793f/crates/dui-core/src/model/capture/cell.rs#L30) | 확인 근거가 없으면 `unverified`로 둔다. 대상 셀을 그릴 수 없으면 사유와 함께 `unrenderable`로 두고 [이미지를 넣지 않는다](https://github.com/de-novo/dui/blob/fdc6ff05ae4fe5a5888e26085f716e6c835c793f/crates/dui-core/src/model/capture/cell.rs#L113). 일부 영역이 미해결인 화면과 셀 전체를 그릴 수 없는 경우를 구분한다. 네이티브 뷰 ID로 렌더러에서 플러그인을 호출하면 안 된다. |
