[English](../en/flutter-bundle-extra.md) | [简体中文](../zh-CN/flutter-bundle-extra.md) | 한국어

# Flutter 스타일 표 밖의 UI 입력

[결과](flutter-bundles.md) · [화면 사례](flutter-bundle-cases.md) · [선택 규칙](flutter-bundle-controls.md) · [표 읽기](flutter-bundle-fields.md)

[dui `cbc1b4b28`](https://github.com/de-novo/dui/tree/cbc1b4b280e4852ecb0be588dfd56065b34fcb37) · [Flutter `3.50.4`](flutter-declarations.md) · `Dart 3.14.4` · `analyzer 14.8.0`

빠진 멤버가 자식, 주변 환경, 상태 전환 또는 계산된 기본값을 통해 화면에 영향을 주는지 확인한다. 의미상 공백이 확인된 경우에만 모델 개념을 추가한다. 콜백이나 캐시 힌트만으로 그리기 값을 만들 수 없다.

대상 타입 `63`개에서 등록된 멤버 `788`개 외에 게터 `85`개가 더 있다. 소유 타입에서 생성자 인자로만 나타나는 이름은 `24`개다. [`extra`](../evidence/flutter/3.50.4/bundles/extra.tsv)에서 `109`개를 모두 비교 사례에 배정했다. [`inputs`](../evidence/flutter/3.50.4/bundles/inputs.tsv)는 해당 위치 `116`개와 나머지 `893`개를 연결한다. `77`개 이름은 콘텐츠 패턴과도 맞는다. 실제 소비 지점을 확인한다. 아래 관측은 모두 제안이다.

## 테마·콘텐츠·상태

| ID | `fm` | 조건 하나 변경 | 관측 또는 제외 |
| --- | --- | --- | --- |
| `FA01` | `fm001–003`, `fm086` | [`CupertinoSwitch`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/switch.dart#L682). 밝기, 테마 범위와 위젯 적용 여부를 따로 바꾼다. | 기본색 선택을 확인한다. `CupertinoTextThemeData`에서 유도한 액션 글자와 명시한 스타일을 별도로 비교한다. |
| `FA02` | `fm004`, `fm008`, `fm016`, `fm038`, `fm042`, `fm062` | [`enableFeedback`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L452). 동작하는 컨트롤과 비활성 컨트롤에서 바꾼다. | 콜백, 피드백 요청, 보이는 잉크 효과를 구분한다. 소리와 진동은 플랫폼에서 검증한다. |
| `FA03` | `fm005`, `fm010`, `fm012–014`, `fm017`, `fm039–040`, `fm043`, `fm045`, `fm050`, `fm053`, `fm056` | [포인터](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/data_table.dart#L1154). 정렬 가능한 머리글과 행에 진입하고 비활성화한 뒤 벗어난다. 터치로도 반복한다. | 부위와 장치별 실제 커서를 확인한다. 커서 스타일로 탭 처리기를 추론하지 않는다. |
| `FA04` | `fm007`, `fm009`, `fm011`, `fm057`, `fm061` | [버튼 계층](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_style_button.dart#L382). 전경과 배경 빌더를 하나씩 추가한다. 누른 뒤 취소한다. | 자식 순서, 잘라내기, 잉크 시작점과 수명을 기록한다. 추가 구조는 빌더의 출력을 확인한다. |
| `FA05` | `fm006`, `fm015`, `fm025`, `fm037`, `fm055`, `fm060` | [힌트 전환](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/input_decorator.dart#L2350), 확장, 탭, 버튼, 경로 변경에서 허용되는 기본값·지속 시간 0·중단을 비교한다. | 처음과 마지막 값, 중간점, 곡선, 교체와 동작 줄이기를 기록한다. |
| `FA06` | `fm018–019`, `fm021–024`, `fm026–032`, `fm034–036` | [장식 슬롯](flutter-bundle-cases.md). 유효한 별도 필드에서 문자열과 자식 버전을 바꾼다. 앞뒤 장식, 도움말, 오류, 카운터를 바꾼다. | 차지한 폭, 줄 상자, 기준선, 겹침, 넘침, 오류 시 표시 교체를 비교한다. |
| `FA07` | `fm020`, `fm033`, `fm063` | 활성 여부와 카운터 안내를 바꾼다. 이어 [툴팁 제외](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tooltip.dart#L535)를 전환한다. | 표시 문구, 접근성 라벨, 활성 플래그, 지원 동작, 실제 읽어 주기를 구분한다. |
| `FA08` | `fm041`, `fm048`, `fm054` | 하위 메뉴, 선택된 세그먼트와 [스위치 손잡이](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/switch.dart#L1821)의 아이콘을 바꾼다. | 선택한 상태의 교체, 예약 공간, 방향, 아이콘 글꼴과 색을 추적한다. |

## 동작·환경·기본값

| ID | `fm` | 조건 하나 변경 | 관측 또는 제외 |
| --- | --- | --- | --- |
| `FA09` | `fm044`, `fm046–047`, `fm049`, `fm051–052` | 진행 표시 정지, 스크롤바 끌기, 검색 대문자 요청, 슬라이더 조작 방식 변경, 겹친 [손잡이](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/range_slider.dart#L1392) 선택, 알림 바 밀기를 각각 시험한다. | 프레임, 스크롤 위치, IME 요청, 활성 손잡이, 사라짐을 각각 비교한다. [허용된 제스처](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider.dart#L1585)와 소유자, 다음 동작을 확인한다. |
| `FA10` | `fm064–067` | [`Tooltip`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/tooltip.dart#L546). 진입, 지연 전 이탈, 재진입, 닫기를 순서대로 시험한다. 터치와 명시적 호출로 반복한다. | 표시 조건, 호버 대기, 터치 표시 시간, 종료 지연과 최종 오버레이 경계를 각 시점에서 확인한다. |
| `FA11` | `fm068–071` | [배경 이미지](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/painting/decoration_image.dart#L391)를 지연 후 실패시킨다. 아이콘 테마 멤버를 제거한다. | 대체 이미지와 오류 처리, [아이콘 기본값](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/icon_theme.dart#L66)을 확인한다. [`isComplex`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/rendering/proxy_box.dart#L2504)는 독립 스타일에서 제외한다. |
| `FA12` | `fm072–085`, `fm107–109` | [`MediaQueryData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/widgets/media_query.dart#L231). 뷰, 픽셀 비율, 인셋, 접힘, 모서리를 각각 바꾼다. 접근성, 탐색, 스위치 라벨, 시간 형식, 동작, 제스처 설정도 바꾼다. | 실제 뷰, 논리 안전 영역, 캐럿 가시성, 안내와 다음 가능한 동작을 확인한다. 기능 플래그만으로 시스템 메뉴 표시를 입증할 수 없다. |
| `FA13` | `fm058–059`, `fm100–106` | [`ThemeData`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/theme_data.dart#L431). 시드, 색상 견본, 시스템 색을 유효한 조합으로 시험한다. 글꼴, 대체 글꼴, 패키지, 확장과 적응 설정을 따로 바꾼다. | 실제 팔레트와 선택된 글꼴, 글자 치수를 추적한다. 사용자 확장은 소비 지점을 요구한다. 시드 충돌은 단언 사례로 남긴다. |
| `FA14` | `fm087` | [데이터 생성자](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar_theme.dart#L390)와 [상속 테마](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/app_bar_theme.dart#L90)에서 `color`만, `backgroundColor`만, 둘 다 지정해 본다. | 이 판본에서 `AppBarThemeData.new`는 예전 인자를 단언으로만 검사한다. `AppBarTheme.new`는 대체값으로 쓸 수 있다. 디버그 충돌, 저장된 색, 실제 앱 바 그리기를 구분한다. |
| `FA15` | `fm088–094` | [머티리얼 버튼](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_theme.dart#L435)의 활성·비활성·포커스·호버·눌림을 비교한다. | 비공개 필드가 메서드에 쓰인다. 채우기와 잉크를 비교한 뒤 [탭 영역](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/button_theme.dart#L660)을 보이는 크기와 대조한다. `ButtonStyle`은 분리한다. |
| `FA16` | `fm095–099` | [칩](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/chip_theme.dart#L226) 또는 [슬라이더](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/material/slider_theme.dart#L332) 팩터리 색을 따로 바꾼다. | 각 부위·상태별 결과색과 불투명도를 기록한다. 색 누락을 제안하기 전에 선택·비활성·활성 변형을 재확인한다. |
