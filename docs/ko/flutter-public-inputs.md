[English](../en/flutter-public-inputs.md) | [简体中文](../zh-CN/flutter-public-inputs.md) | 한국어

# Flutter 스타일 목록 밖의 입력

[다음 단계](flutter-next.md) · [멤버 4,149개](../evidence/flutter/3.50.4/reverse/members.tsv) · [그 밖의 쓰기 69개](../evidence/flutter/3.50.4/reverse/external-writes.tsv) · [스위치 사례](#thumb)

**스타일 목록에 없는 스위치 아이콘도 콘텐츠 슬롯에 들어갈 수 있다.** 어떤 상태에서 이 아이콘을 선택하고 그릴 때 크기를 어떻게 정하는지 확인한다. 제스처, 선택과 접근성 값도 전달과 실제 적용을 구분한다.

[dui `884803166`](https://github.com/de-novo/dui/tree/88480316640f6c3d04c0851374e4d0c06010cec1) · [Flutter `3.50.4`](https://github.com/flutter/flutter/tree/fd84ba6db81a704a5cc59ea539c3ecc244c930b3) · Dart `3.14.4` · analyzer `14.8.0` · [#2033](https://github.com/de-novo/dui/issues/2033)

## 선언에서 시작한 집계

보존한 SDK의 [선언](flutter-record-fields.md)과 [연산](flutter-decisions.md)을 `id`로 연결한다. 식별자 47,664개 중 모바일 가져오기 범위 밖이 201개, 범위 안에서 내보내기 기록이 없는 항목이 611개다. `mobile=1`이면서 `exported=1`인 46,852개를 취한다. 내보낸 이름만으로 보호된 멤버 접근, 특정 OS의 사용 가능 여부나 실제 앱 적용을 확정할 수 없다.

| 단계 | 수 | 재확인 |
| --- | --- | --- |
| `field` · `variable` · `setter` · `library-setter` | 19,181 | 조회, 호출, 인수, 타입 이름은 각각의 [표](flutter-arguments.md)에서 확인한다. |
| `role=constant` | 11,770 | 선택된 색과 기호를 사용처에서 확인한다. |
| [수신자](../evidence/flutter/3.50.4/registry/receivers.tsv) `target` ∪ `writer` | 3,262 | 필드 3,004개와 설정자 258개다. 표기 3,740개에서 공유된 선언은 한 번 센다. |
| [나머지](../evidence/flutter/3.50.4/reverse/members.tsv) | 4,149 | 필드 3,768개, 변수 83개, 멤버 설정자 296개, 라이브러리 설정자 2개다. 이 집합에는 정확히 일치하는 스타일 수신자 이름이 없다. |

나머지와 [이전 선별표](../evidence/flutter/3.50.4/registry/style.tsv)의 교집합을 구한다. 공개 항목 중 경로가 없던 23개가 모두 [`H01–H12`](flutter-missing-effects.md)에 다시 나온다. 다른 4,126개는 그 선별 범위 밖이었다. [미변환 905개](flutter-screen-effects.md)는 등록 경로에서 시작하므로 따로 센다. 명시적 조회자 2,874개 중 수신 대상은 649개다. 나머지 2,225개는 [읽기](flutter-access-paths.md)로 보존한다.

## 멤버 조회

1. 경로로 [`members.tsv`](../evidence/flutter/3.50.4/reverse/members.tsv)를 연다. `site`를 [단위·원본·해시](../evidence/flutter/3.50.4/sources.tsv)와 맞춘다. `via`, `operation`, `limit`은 ID로 연산에 연결한다. 직접 단서 3,950개와 기반 선언 단서 23개가 있다. 그 외 176개는 [추가 증거](flutter-use-gaps.md)를 따른다. 본문 연결이 없어도 호출자가 있을 수 있다.

2. 내보낸 모바일 호출 대상의 [인수 키](flutter-arguments.md)에 `inputs`를 연결한다. 생성자 `fields`는 ID로, 설정자의 인수는 소유자 ID로 맞춘다. 위치 6,882개에서 7,323쌍이다. 연결이 없는 멤버 316개는 선언 초기화, 간접 사용이나 다른 공급자를 확인한다. `omission`, `defaults`, `probes` 집합은 대안을 요약한다. 인수별 null 허용, 단언 경로와 해석한 타입을 원본 행에서 확인한다. `widgetInputs`는 일치하는 [위젯 위치](flutter-widget-roles.md)의 수다.

3. `accesses`는 [수신 경로](flutter-access-paths.md)의 읽기와 쓰기 합계이고 `writes`는 쓰기 수다. `exposures`는 멤버 자체의 내보내기 행을 센다. `accessFR`는 상속을 포함한 수신자 표기를 확인한다. `readCandidate`는 쓰기 뒤 로컬 또는 상속 조회자를 따른다. 쓴 값이 반환되는지 확인한다. `proofs`를 [사례 레이블](../evidence/flutter/3.50.4/effects/labels.tsv)과 정확한 이름으로 맞춘다. [콘텐츠·주변 조건 파일](flutter-fixtures.md) 6개에 멤버와 사례 224쌍이 있고 멤버 218개가 해당한다. 예제가 간접 경로를 쓸 수도 있다.

## 한 가지 변화부터 확인

`H01–H12`를 배정한 뒤 각 나머지 ID의 첫 [연산 역할](flutter-decisions.md)을 사용한다. 아래 각 행은 선언 그룹과 대표 사례 하나를 보여 준다. 다른 사례에 검사를 재사용하기 전 같은 원리가 적용되는지 확인한다.

| ID | 역할 | 수 | 예 | 첫 대조 |
| --- | --- | --- | --- | --- |
| FW01 | `presentation` | 23 | `widgets.CustomPaint.foregroundPainter` | 전경만 바꾸고 고정된 자식과 그리기 순서를 비교한다. |
| FW02 | `resolvedStyle` | 39 | `material.Switch.thumbIcon` | 두 끝과 중간에서 선택한 글리프를 비교한다. |
| FW03 | `geometry` | 143 | `widgets.DisplayFeatureSubScreen.anchorPoint` | 힌지 양쪽으로 기준점을 옮겨 선택한 하위 화면과 클립을 본다. |
| FW04 | `timing` | 209 | `animation.AnimationController.duration` | 경과 시간을 고정한 뒤 정규화한 진행률을 고정한다. |
| FW05 | `setter` | 160 | `animation.AnimationController.value` | 설정한 끝값을 넘겨 쓰고 조회값, 리스너와 프레임을 확인한다. |
| FW06 | `contract` | 97 | `widgets.TextEditingController.selection` | 양 끝을 뒤집고 선택, 조합 범위와 커서 쪽을 본다. |
| FW07 | `stateInput` | 138 | `material.SwitchListTile.selected` | 값을 고정하고 행 강조만 바꾼다. |
| FW08 | `boolean` | 306 | `material.Switch.value` | 같은 변경 요청을 거부한 뒤 수락한다. |
| FW09 | `interaction` | 686 | `material.TextField.controller` | 글자가 같고 선택이 다른 컨트롤러로 교체한다. |
| FW10 | `semanticsInput` | 227 | `material.ProgressIndicator.semanticsValue` | 채움은 유지하고 계산한 안내와 지정한 안내를 비교한다. |
| FW11 | `callback` | 696 | `material.Switch.onChanged` | 콜백 제거 뒤 비활성 모양과 가능한 동작을 확인한다. |
| FW12 | `builder` | 110 | `widgets.Image.errorBuilder` | 로컬 이미지 로드 실패 후 다른 키로 복구한다. |
| FW13 | `composition` | 415 | `material.Scaffold.body` | 본문 교체 후 고정된 막대 아래 자식의 동일성을 확인한다. |
| FW14 | `resource` | 37 | `widgets.Icon.icon` | 포함한 글리프, 없는 서체와 빈 슬롯을 비교한다. |
| FW15 | `environment` | 48 | `widgets.MediaQueryData.devicePixelRatio` | 논리 경계를 유지하고 리소스 선택과 물리 경계를 확인한다. |
| FW16 | `data` | 527 | `material.ProgressIndicator.value` | 같은 시점에서 값 없음과 영을 비교한다. |
| FW17 | `openType` | 41 | `widgets.FormField.initialValue` | 편집 후 공급한 초기값을 바꾸고 재설정한다. |
| FW18 | `infrastructure` | 224 | `material.ExpansionTile.controller` | 명시적 펼치기 요청을 추적한다. 관련 없는 진단은 보류한다. |

## 쓰기 추적

판독기의 쓰기 경로 1,846개 중 1,362개는 이 표의 멤버 516개에 도달한다. 516개 중 설정자 296개, 가변 필드 219개, [보호된 `late final` 페인터](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollbar.dart#L1438-L1442) 1개다. 이 페인터의 [초기화](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/scrollbar.dart#L1483)를 반복 가능한 공개 설정으로 취급하지 않는다. 라이브러리 설정자 2개는 클래스 수신자가 없다. `TextEditingController.value`는 `sdk39520` 쓰기와 `x0302`의 상속된 `ValueNotifier.value` 읽기를 맞춘다. `ServicesBinding.systemContextMenuClient`와 `WidgetInspectorService.isSelectMode`는 이 검사로 조회자가 확인되지 않아 사용하는 명령을 추적한다.

판독기 밖의 [나머지 쓰기 69개](../evidence/flutter/3.50.4/reverse/external-writes.tsv)는 선언으로 `targetFR`, 공개 표기로 `receiverFR`를 대조한다. 비공개 소유자 경로 41개 중 26개는 등록된 클립 또는 물리 모델 입력에 연결된다. 그 외는 [탭 시작과 초기화](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/gestures/tap_and_drag.dart#L497-L501) 8개, [플랫폼 뷰 터치 판정](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/platform_view.dart#L851-L861) 2개와 [복원값](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/restoration_properties.dart#L139-L156) 5개다. 나머지 쓰기 28개는 타입 지정 목록 경로 15개, 알림·리스너 경로 9개, 행렬 행 4개다. 화면이 사용할 때만 연관 값, 알림이나 변환 경계를 비교한다.

<a id="thumb"></a>

## FW02 · 스위치 하나와 아이콘 크기 두 개

[`CC068`](https://github.com/de-novo/dui/blob/88480316640f6c3d04c0851374e4d0c06010cec1/fixtures/native-content/flutter.json#L339-L343)에서 시작한다. [조합 규칙](https://github.com/de-novo/dui/blob/88480316640f6c3d04c0851374e4d0c06010cec1/rules/input/content.v1.json#L142-L143)이 `thumbIcon`을 내부 스위치로 보내고 [슬롯 규칙](https://github.com/de-novo/dui/blob/88480316640f6c3d04c0851374e4d0c06010cec1/rules/input/content.v1.json#L248)은 `icon`을 선택한다. [일반 아이콘](https://github.com/de-novo/dui/blob/88480316640f6c3d04c0851374e4d0c06010cec1/rules/input/content.v1.json#L22)과 저장된 슬롯 값은 `fontSize=24`다. 고정한 [페인터](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L1819-L1839)는 크기 미지정 아이콘에 `16`을 쓴다. 두 값은 서로 다른 단계다. 최종 글리프와 손잡이를 독립 비교한다. 이 예제에는 [필수이지만 null을 허용하는 콜백](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch_list_tile.dart#L175-L193)도 생략돼 있다. 실제 위젯에는 명시한다.

| 단계 | 변경 | 확인 |
| --- | --- | --- |
| FW02-A | [`SwitchListTile`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch_list_tile.dart#L579-L675) · `selected=false` · `value=true` | 레이블과 조작부를 따로 누른다. 요청을 거부했다가 수락한다. [행 강조](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch_list_tile.dart#L51-L57), 콜백과 확정값은 다를 수 있다. `onChanged=null`도 따로 본다. |
| FW02-B | [`Switch.thumbIcon`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L1004-L1012) · [`SwitchThemeData.thumbIcon`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L1004-L1012) | 각 [상태 집합](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/toggleable.dart#L298-L307)에서 `selected`가 있는 경우와 없는 경우를 해석한다. 결과가 null이면 해당 쪽의 테마를 시도한다. 글리프 데이터만 null인 아이콘 객체는 이 대체를 막는다. |
| FW02-C | [Material 3](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L2315-L2370) · [`thumbRadiusWithIcon`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L2370) | 이미지 없는 정지 상태에서 꺼짐 반경 `8`과 아이콘이 있을 때의 `12`를 비교한다. 글리프를 그리지 않아도 [아이콘 존재](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L1065-L1071)가 반경에 영향을 준다. 켜짐 반경은 `12`다. 꺼짐 이미지만 넣고 반복한다. |
| FW02-D | [`position.value`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L1512) · `0.49 → 0.50 → 0.51` | 서로 다른 글리프와 색을 쓴다. 경계와 같아지면 [글리프](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L1670-L1676)는 켜짐으로 바뀐다. 색은 보간한다. 크기 `24` 명시와 생략을 비교한다. 위치와 경과 시간을 구분한다. |
| FW02-E | [`Switch.adaptive`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L925-L950) · [`CupertinoSwitch`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/switch.dart#L729-L736) | 사용자 지정 적응 규칙 없이 테마에만 아이콘을 준다. [기본 적응](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L1892-L1908)은 Android 테마를 유지하고 iOS에서 빈 스위치 설정을 반환한다. [Cupertino 페인터](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/switch.dart#L1334-L1342)도 기본으로 `16`을 쓴다. 명시한 색과 비활성 조작부는 따로 본다. |

[호스트 입력](https://github.com/de-novo/dui/blob/88480316640f6c3d04c0851374e4d0c06010cec1/scripts/platforms/flutter-host/test/dressed.dart#L223-L240)은 켜진 스위치의 빨간 더하기 기호로 고정한다. [저장 항목](https://github.com/de-novo/dui/blob/88480316640f6c3d04c0851374e4d0c06010cec1/rules/controls/measured/flutter-styles.v1.json#L57)만으로 전체 전환은 확인되지 않는다. 기기 배율과 글꼴을 고정하고 각 위치에서 네이티브 원본, 확정값, 모델 슬롯, 두 뷰어의 글리프 경계와 픽셀을 기록한다. 어두운 테마와 글자 배율 변경을 독립적으로 반복한다. 이번 검토에서 앱, 뷰어, 위젯 테스트는 실행하지 않았으며 비교 결과는 `unverified`다.
