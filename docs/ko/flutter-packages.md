[English](../en/flutter-packages.md) | [简体中文](../zh-CN/flutter-packages.md) | 한국어

# Flutter 패키지와 로케일 차이

패키지 전환은 [선언 쌍](flutter-package-deltas.md)과 [바뀌지 않은 소비자](flutter-package-consumers.md)에서 시작해 [호환 전달](flutter-compatibility.md), [대비와 버튼 표](flutter-expressive.md), [영향 경로](flutter-package-effects.md), [검증 시나리오](flutter-package-scenarios.md) 순으로 확인한다.

[로케일 분석](flutter-locales.md)은 이 판본을 [클래스 행렬](flutter-locale-index.md)과 [메시지 표](flutter-messages.md)로 풀어낸다.

[Flutter 3.50.4](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/pubspec.lock)는 [Material](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/material.dart)과 [Cupertino](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/cupertino.dart)를 계속 내보내며 폐기 예정임을 표시한다. [이전 안내](https://docs.flutter.dev/release/breaking-changes/material-ui-and-cupertino-ui)에 독립 패키지가 설명돼 있다. 클래스 이름이 같아도 앱에서 해석한 import URI와 잠금 파일부터 확인한다. 감사 중에는 import를 변경하지 않는다.

## 비교 범위

[2e6e69418](https://github.com/de-novo/dui/tree/2e6e694183bd9b9bc498be16b2e15d58935caf7d)에서 [선언 대조 방법](flutter-declarations.md)으로 SDK 워크스페이스 잠금 파일을 비교 사례로 삼았다. 앱의 잠금 파일이 다르면 다시 비교한다. 라이브러리를 읽기 전에 압축 파일 SHA-256을 확인한다.

| 입력 | Dart 파일 | 압축 파일 해시 또는 SDK 리비전 |
|---|---|---|
| [material_ui 1.5.0](https://pub.dev/packages/material_ui/versions/1.5.0) | 227 | `32d98f11cf5942a095a8c3e01b03e4de3b17941437713dcf36b1088fb62e23d2` |
| [cupertino_ui 1.1.1](https://pub.dev/packages/cupertino_ui/versions/1.1.1) | 56 | `c23816577a1280cff409e989541767887011f8f1d8c1863a794ed308af46f2a9` |
| [flutter_localizations](https://github.com/flutter/flutter/tree/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib) | 9 | `fd84ba6db81a704a5cc59ea539c3ecc244c930b3` |

추가 292개 단위에서 분석기 오류 0개, 경고 0개, 정보 진단 1,071개가 나왔다. 이름과 해석된 소스로 내보내기를 센 뒤 종류와 소유자로 공개 선언을 비교한다. 인자는 이름 또는 위치, 표시 타입, null 허용, 필수 여부, 자체·전달 기본식, 폐기 표시로 대조한다. 표시 타입이 같아도 참조 라이브러리는 다를 수 있다.

| SDK → 패키지 | Material | Cupertino |
|---|---|---|
| 내보낸 이름 | 1,894 → 2,023 | 1,491 → 1,613 |
| 같은 소스 대상 | 1,370 | 1,370 |
| 같은 이름, 다른 소스 | 524 | 121 |
| 추가 / 삭제된 내보내기 이름 | 129 / 0 | 122 / 0 |
| 자체 공개 선언 | 14,803 → 29,878 | 2,529 → 7,869 |
| 생성자 | 423 → 544 | 101 → 221 |
| 생성자 인자 | 5,205 → 6,421 | 1,014 → 2,211 |
| 기존 생성자에 추가된 인자 | 13 | 4 |
| 새 지역화 생성자 인자 | 1,200 | 1,190 |
| 이전용 연결 위젯의 새 인자 | 3 | 3 |
| 소유자 표기와 표시 타입이 유지된 매트릭스 수신 이름 | 2,073 / 2,073 | 253 / 253 |

기존 생성자 인자 6,219개는 이 비교를 통과했다. 양쪽에서 공유하는 프레임워크 내보내기는 한 번만 센다. 소스 식별자가 달라진 645개는 따로 보존한다. 일치만으로 대입 호환성, 새 URI의 변환기 등록, 스타일 결정, 동작 일치를 입증할 수 없다.

## 앱에서 확인할 변경점

기존 생성자에 추가된 선택 이름 인자 17개다. 자체 기본식이 없으면 암시적 null이다. 고정 압축 파일의 `lib/src`에서 코드를 확인한 뒤 [시나리오 ID](flutter-scenarios.md)를 사용한다.

| 소유자 | 새 인자 이름 | 검사 |
| --- | --- | --- |
| C02 · `ButtonStyle` | `sizeVariant`, `shapeVariant`, `iconButtonWidth` | `xSmall / small / medium / large / xLarge` × `round / square` × `narrow / standard / wide`. 버튼별 스타일을 테마보다 먼저 확인하고 그리기·입력 영역을 잰다. |
| C02 · `IconButtonThemeData` | `variant` | Material 3 분기에서 생략 시 `material3`다. 위 조합 30개를 `material3Expressive`와 대조한다. |
| C47 · `DataTable`, `DataTableThemeData`, `PaginatedDataTable` | `sortIconBuilder` | 정렬 가능한 열만 정렬 여부와 오름차순 여부로 생성 함수를 호출한다. 표, 테마, 내장 화살표 순서다. 반환 위젯을 기록한다. |
| C13 · `InputDecoration` | `labelTextDirection` | 편집 방향과 별도로 레이블의 주변 방향, `ltr`, `rtl`을 비교한다. `collapsed`에서는 이 필드가 null로 고정된다. |
| C04 · `MaterialPage`, `MaterialPageRoute`, `CupertinoPage`, `CupertinoPageRoute` | `includeRouteSemantics` | 기본 true. 경로 범위와 명시적 하위 노드를 전환한다. 포커스, 뒤로 가기, 안내를 따로 기록한다. |
| C29 · `MenuAnchor` | `semanticLabel` | 열린 하위 메뉴에서 레이블 생략과 지정을 비교하고 닫을 때 제외 여부를 본다. |
| C02 · `ThemeData` | `contrastLevel` | 기본 0.0. 시드가 없으면 디버그에서 0.0, 0.5, 1.0을 허용한다. 시드가 있으면 SDK 오차를 적용해 −1.0…1.0을 검사한다. 0.25를 양쪽에 넣는다. |
| C68 · `TooltipThemeData` | `ignorePointer` | 위젯, 테마, 일반 메시지 존재 여부 순이다. 서식 메시지, 호버, 터치, 닫기를 비교한다. |
| C27 · `CupertinoSheetRoute`, `CupertinoSheetTransition` | `hasPlatformViews` | 기본 false. true는 변환 필터를 바꾼다. 진입 시트와 아래 시트를 따로 본다. 플래그만으로 네이티브 동기화를 확인할 수 없다. |

같은 이름이 `ButtonStyle.copyWith`와 `IconButton.styleFrom`에 각각 3개, `DataTableThemeData.copyWith`, `InputDecoration.copyWith`, `TooltipThemeData.copyWith`에 각각 1개 추가됐다. Cupertino 시트 플래그는 `showCupertinoSheet`와 `CupertinoSheetTransition.delegateTransition`에도 있다. C37에서는 새 `CalendarDelegate.keyboardInputFormatters` 메서드를 확인한다. 기본 반환은 null이다.

## 이름이 같은 선언의 차이

짝이 맞는 자체 공개 선언 중 타입 본체는 제외하고 주석·메타데이터 뒤 첫 토큰부터 끝 토큰까지 분석기로 대조했다. Material은 14,367개 중 46개(생성자 13개, 메서드 28개, 읽기 접근자 5개), Cupertino는 2,435개 중 10개(생성자 7개, 메서드 2개, 함수 1개)가 다르다. 서명도 비교에 포함한다. 토큰이 같아도 비공개 함수, 의존성, 플랫폼 분기에 따라 동작이 바뀔 수 있다.

- C59 · [`CupertinoTabBar`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/bottom_tab_bar.dart)는 SDK 디버그 검사에서 항목을 2개 이상 요구한다. 패키지는 1개도 허용한다. 항목 0개, 1개, 2개와 음수 인덱스, 길이와 같은 인덱스를 확인한다.
- C13 · `TextField`, `CupertinoTextField`, `CupertinoTextField.borderless`의 줄바꿈과 키보드 타입 검사가 객체 동일성에서 동등성으로 바뀐다. 한 줄·여러 줄과 키보드 동작을 바꾼다. 실제 결과 차이는 미확인이다. 탭·대비 변경과 합쳐 생성자 검사식이 달라진 5개 전부다.
- C14, C31, C51 · 패키지의 `Autocomplete`, `PopupMenuButton`, `DrawerHeader` 구현을 따라간다. 강조된 후보의 선택 의미, 자식이 있는 메뉴 버튼의 활성·펼침 상태, 제목 의미를 기록한다. 그리기가 같아도 시맨틱 트리를 검사한다.

## 로케일 선택과 대체

[생성된 언어 집합과 리소스](https://github.com/flutter/flutter/tree/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/l10n)를 각 패키지의 `lib/src/l10n`과 비교한다. 동명 ARB 파일별로 `@`로 시작하는 메타데이터를 제외하고 최상위 키의 합집합을 대조했다. Material과 Cupertino 모두 빠진 키나 다른 값이 없었다. 자리표시자 메타데이터, 앱 번역, 글꼴, 복수형 형식과 화면 출력은 별도 확인한다.

| 라이브러리 | 언어 코드 | 로케일 클래스 | SDK ARB | 일치한 메시지 쌍 |
|---|---|---|---|---|
| Widgets | 82 | 120 | 117 | — |
| Material | 82 | 119 | 116 | 17,206 |
| Cupertino | 81 | 118 | 115 | 4,404 |

[로케일 해석](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/localizations.dart)은 목록 콜백, 단일 로케일 콜백 순으로 시도하고 둘 다 값이 없으면 [기본 매칭](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/app.dart)을 쓴다. 순서, 문자 체계, 국가를 보존한다. 선호 목록이 없으면 지원 목록의 첫 항목이다. 런타임 타입별로 지원하는 첫 델리게이트를 불러온다. 선택 로케일, 타입, 방향, 메시지, 서식 값, 글자 배율, 글꼴을 별도 기록한다. 앱 설정은 [국제화 안내](https://docs.flutter.dev/ui/internationalization)를 따른다.

| 사례 | 제안 조건과 판정할 관측값 |
|---|---|
| L01 · C37 | `ko-KR` → `en-US`. 지원 순서를 바꾸고 전역 델리게이트보다 앱 델리게이트를 앞에 둔다. 날짜 레이블, 형식, 검증 메시지의 출처를 확인한다. <a id="case-l01"></a> |
| L02 · C13 | `zh-Hant-TW`를 선호하고 `zh-Hans`와 `zh-Hant`를 지원한다. 언어만으로 대체하기 전에 문자 체계 선택을 확인한다. 필드 방향을 명시해 반복한다. <a id="case-l02"></a> |
| L03 · C29 | `ar`과 `ps`를 비교한다. Widgets와 Material에는 둘 다 있고 Cupertino에는 `ps`가 없다. 응답하는 델리게이트가 없으면 리소스 부재와 조회 실패 여부를 기록한다. 영어 레이블을 지어내지 않는다. <a id="case-l03"></a> |
| L04 · C04 | 독립 패키지 부모와 SDK 자식을 `MaterialUiCompatibilityBridge` 또는 `CupertinoUiCompatibilityBridge`의 적용 전후로 비교한다. 양쪽 테마 조회와 델리게이트 타입을 확인한다. 두 연결 위젯은 폐기 예정이며 일부 테마 필드를 대응시킨다. <a id="case-l04"></a> |
| L05 · C19 | [Widgets 주석](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter_localizations/lib/src/widgets_localizations.dart)에는 `sd`가 있지만 생성 집합에는 없다. 생성된 RTL 항목 `ar / fa / he / ps / ur`과 앱에서 직접 제공한 `sd` 델리게이트를 별도로 확인한다. <a id="case-l05"></a> |

소스 비교와 제안한 관측 사례다. 이전 작업, 호스트 실행, 음성 출력, 렌더링 시험은 하지 않았다.
