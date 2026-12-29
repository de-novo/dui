[English](../en/android-view-calls.md) | [简体中文](../zh-CN/android-view-calls.md) | 한국어

# Android Views · 생성 뒤 호출

[SDK](android-sdk.md) · [XML](android-attribute-owners.md) · [뷰 사례](android-views.md) · [호스트](android-host.md) · [라이브러리 호출](android-library-ui-calls.md)

[`members.tsv`](../evidence/android/view-calls/members.tsv)의 2715, 3539, 3540행에 있는 `setTextSize`부터 비교한다. 확정된 XML 값에서 시작한다. 실제 수신자의 호출을 JVM 서술자와 함께 순서대로 기록한다. 같은 이름도 픽셀, 배율 단위나 무시된 요청을 뜻할 수 있다. 아래는 SDK 선언과 선택한 소스 분기다. 화면 결과는 전부 미검증이다.

2026-12-29 · [dui `a750f2a0bd805cefe2f6dad3735af176dda9bc17`](https://github.com/de-novo/dui/commit/a750f2a0bd805cefe2f6dad3735af176dda9bc17) · [Google `37.2-r2` · `37.2-r1`](../evidence/android/entry/archives.tsv) · [`files.tsv`](../evidence/android/view-calls/files.tsv) · [`dui.tsv`](../evidence/android/view-calls/dui.tsv)

## 첫 차이 비교

빌드, 대상 및 실행 API, 밀도, 글자 배율, 테마, 부모, 포커스와 시계를 고정한다. 새 실행, 코드 설정과 대응 사용자 동작을 비교한다. 되돌리고 재생성한 뒤 테마와 글자 크기를 따로 바꿔 반복한다. 이벤트 전달, 확정값, 모델, 배치, 각 렌더러, 독립 기준과 회귀 결과를 분리한다. 아래 행은 고정한 Java 소스 묶음의 `src/android/` 아래를 기준으로 한다.

| 선언과 소스 행 | 첫 비교 |
| --- | --- |
| [`TextView`](https://developer.android.com/reference/android/widget/TextView#setTextSize%28float%29) 4708–4728 · [`NumberPicker`](https://developer.android.com/reference/android/widget/NumberPicker#setTextSize%28float%29) 1753–1757 · `Paint` 1952–1953 | 두 컨트롤 모두 16을 쓴다. 텍스트 뷰는 인자 하나에 `sp`를 쓰고 두 개면 단위를 지정한다. 자동 크기가 켜져 있으면 이 수동 설정 분기를 건너뛴다. 선택기는 주석상 양수를 요구하며 휠과 편집기에 픽셀을 전달한다. 배율 변경 후 양쪽 기준선을 확인한다. 네이티브 그리기 결과는 미확인으로 둔다. |
| `TextView` 5042–5045, 6529–6538, 6564–6574 · 3478–3479, 3495 | `setLineHeight`를 픽셀과 명시 단위로 0 및 양수에서 비교한다. 음수는 거부 입력 사례로 둔다. API 35에서 `setMinimumFontMetrics`에 객체와 `null`을 각각 준다. 다음 측정과 마지막 줄을 확인한다. 참조 저장만으로 갱신을 단정할 수 없다. |
| `TextView` 7248–7251, 7611–7616, 12345–12347, 12398 · 3511–3512 | 문자열 리소스 ID와 숫자 문구를 비교한다. `setText(int)`는 리소스를 찾는다. `setSingleLine()`은 참인 분기를 호출한다. 줄바꿈을 넣은 뒤 명시적으로 되돌린다. 편집기에 포커스를 두고 변환 문구, 커서와 높이를 확인한다. |
| `EditText` 191–202 · `AbsSpinner` 281–295 · 2270–2271, 1881–1882 | `setSelection(1)`은 텍스트 오프셋 또는 어댑터 위치를 지정한다. 문구를 바꾸거나 행을 제거하고 배치 후 선택과 포커스를 확인한다. 애니메이션을 요청하면 현재 표시 자식 범위의 안팎 대상을 비교한다. |
| `ExpandableListView` 564–568, 600–612 · 2305–2307 | `setAdapter(ListAdapter)`는 예외를 던진다. `setAdapter(ExpandableListAdapter)`는 어댑터를 받으면 연결 객체를 설정한다. 비어 있음, 채움, 펼침, 분리와 다음 그룹 클릭을 확인한다. 같은 이름의 브리지만으로 오버로드를 고를 수 없다. |
| [`TimePicker`](https://developer.android.com/reference/android/widget/TimePicker#setHour%28int%29) 183–185, 204–206 · 3566, 3568 | 시는 0–23, 분은 0–59다. 소스에서 위임 전에 둘 다 제한한다. 양 끝과 호출 가능한 경우 바로 바깥을 확인한다. 표시 방식을 바꾼 뒤 시각 표시와 콜백 값을 비교한다. |
| `ProgressBar` 1729–1768 · `ViewFlipper` 105–108, 173–193 | 불확정 모드 종료 전후에 최댓값보다 큰 진행도를 쓴다. 처음은 무시될 수 있고 이후에는 범위가 제한된다. 전환 뷰는 시작 후 간격을 고정하고 가시성을 바꾼다. 논리적 자식과 표본 프레임을 따로 비교한다. |
| [`View`](https://developer.android.com/develop/ui/views/layout/custom-views/custom-drawing) 21454–21464, 21754, 26350, 29019, 29083 | `width`만 바꾸는 경우와 `setLayoutParams` 호출을 비교한다. `null`을 주면 예외가 난다. 할당 시 방향을 풀고 부모 그룹이 있으면 알린 뒤 배치를 요청한다. `onMeasure`, `onLayout`, `onSizeChanged`와 `onDraw`를 각각 확인한다. 다시 그려도 배치가 바뀌지 않을 수 있다. |

## 선언 읽기

[`classes.tsv`](../evidence/android/sdk/classes.tsv) · [`public`](../evidence/android/sdk/members.tsv) · [`members.tsv`](../evidence/android/view-calls/members.tsv) · [`parameters.tsv`](../evidence/android/view-calls/parameters.tsv) · [`versions.tsv`](../evidence/android/view-calls/versions.tsv)

헤더를 포함해 1부터 세는 파일 행이 `memberRow`다. `publicRow`는 기존 인벤토리 행이다. 뷰 83개와 매개변수 타입 16개에서 SDK의 공개 위치 3,778개와 보호 위치 517개를 확인했다. 하위 클래스용 보호 지점은 공개 앱 호출과 구별한다. 클래스 초기화 메서드 네 개와 패키지 범위 생성자 두 개는 양쪽에서 뺐다. 후자는 `InlineContentView`와 `SplashScreenView`에 속한다. 여기에는 두 타입의 공개 생성자가 없다.

| 대조 | 건수 | 재확인 방법 |
| --- | --- | --- |
| `literal` | 4247 | `android.jar`의 바이너리 주체, 이름과 서술자를 쓴다. `android-stubs-src.jar`에서 제네릭 인자를 제외한 매개변수와 결과 표기를 비교한다. 중첩 클래스는 바깥 Java 파일을 연다. `stubLine`은 1부터 센다. 스텁은 실행하지 않았다. |
| `generic` | 6 | 스텁의 `T`를 유지한다. 각 주체와 이름의 소스 후보는 하나다. 컴파일된 서술자를 나란히 보존한다. 프로젝트의 타입 인자는 미확인이다. |
| `result` · `adapter` | 36 + 6 | 합성 브리지는 분리한다. `nearRows`는 이 표 안에서 주체, 이름과 매개변수 타입이 같은 후보 행이다. `setAdapter`만 인자 수로 비교한다. 호출 서술자를 확인한다. 동작을 추가하거나 전달 대상을 추정하지 않는다. |
| `parameters.tsv` | 3787 | 각 소스 선언의 `slot`은 0부터 읽는다. 매개변수 464개와 선언 168개에 널 허용 표식이 있다. 최근 추가 표식은 따로 둔다. 표식이 없으면 널 정책은 미확인이다. |
| `versions.tsv` | 4302 | `data/api-versions.xml`을 클래스와 필드 또는 전체 메서드 서술자로 읽는다. 4,295개 위치 중 3,239개에 자체 메타데이터가 있다. 나머지 1,056개는 선언된 부모와 인터페이스를 따라간다. 두 곳에 맞는 7개는 `requestLayout`이며 양쪽을 남긴다. 상위 타입 참조 218행에서는 수신 클래스가 참조 멤버보다 늦게 나왔다. 개별 재정의 시점은 알 수 없다. |

`36.1`, `37.0`, `37.1`, `37.2`는 원문대로 둔다. 클래스와 멤버 버전, 클래스 파일의 사용 중단 표식과 시점은 분리한다. 소스 선언 4,253개 중 652개가 220개 그룹에서 주체와 이름이 겹친다. 생성자와 매개변수 순서를 보존한다.

## 값 제약과 XML 단서

[`annotations.tsv`](../evidence/android/view-calls/annotations.tsv) · [`symbols.tsv`](../evidence/android/view-calls/symbols.tsv) · [`paths.tsv`](../evidence/android/model/views/paths.tsv) · [`uses.tsv`](../evidence/android/attribute-owners/uses.tsv)

`data/annotations.zip`의 패키지 XML마다 `item`을 1부터 읽는다. 항목 428개에 주석 432개가 있다. 클래스에 2개, 보호 사례를 포함한 멤버 412행에 430개다. `CallSuper`, 스레드, 단위, 리소스 종류, 크기와 열린 경계를 보존한다. 선언 범위만으로 범위 밖 처리 방식을 정하지 않는다. `GLSurfaceView`와 `InlineContentView` 패키지 XML은 여기에 없다.

`IntDef` 124건은 정수 필드 291개를 528번 참조한다. `fields`의 각 ID를 `symbols.tsv`에서 부호 있는 값과 선언 바이너리로 확인한다. 단일 선택지와 명시된 `flag=true` 조합을 보존한다. 여기서 `getFitInsetsTypes`와 `setFitInsetsTypes`의 목록은 모두 비었다. 0만 허용한다고 추정하지 않는다.

공개 926개와 보호 13개의 설정 메서드 표기에서 브리지 6개와 호스트 정적 메서드 3개를 뺀다. 인스턴스 선언 930개 중 3개는 인자가 없고 89개는 여러 개다. `set` 뒤 첫 글자를 소문자로 바꾸면 공개 XML 이름과 407개가 맞는다. 속성 경로가 있는 것은 246개다. 나머지 161개는 없다. 표기가 다른 523개 중 `setMinimumFontMetrics`에는 메서드 경로가 있고 522개는 여기서 두 단서 모두 없다. 속성으로 표현할지 정하기 전에 주체와 오버로드를 보존한다.

## 사례 선택

26개 시작점은 수신자, 이름과 종류로 고른다. 읽기에도 부수 효과가 있고 설정이 무시될 수도 있다. 모델 역할을 정하기 전에 실제 전달을 확인한다. 내장 표면은 Android 경계까지만 다룬다.

| `trial` | 행 | 화면에서 비교할 항목 |
| --- | --- | --- |
| `construct` | 295 | 테마가 다른 두 부모 아래에서 뷰를 만든다. 기본 스타일 속성, 대체 스타일 리소스와 명시값을 비교한 뒤 다시 연결한다. |
| `params` | 128 | 다른 부모에서 자식을 재사용한다. 매개변수 복사, 필드 변경과 객체 재할당을 비교하고 다음 측정을 확인한다. |
| `window` | 98 | 인셋 마스크나 창 필드만 바꾼다. 재배치 후 반영된 창 설정, 클립과 탭 가능 영역을 확인한다. |
| `children` | 78 | 자식을 추가하고 순서를 바꾼 뒤 제거한다. 다시 붙이기 전후의 부모 식별자, 그리기 순서, 겹침, 포커스와 입력 수신자를 기록한다. |
| `geometry` | 280 | 내용을 고정하고 경계 하나를 한 픽셀 바꾼다. 측정 제약, 보고 크기, 기준선과 최종 영역을 분리한다. |
| `paint` | 137 | 그리기 상태 하나를 교체한다. 갱신 영역, 그리기 콜백과 실제 합성 픽셀을 구별한다. 부모와 자식 클립을 비교한다. |
| `text` | 128 | 리소스와 리터럴 문구를 번갈아 쓴다. 글꼴, 방향과 너비를 고정하고 크기 조절 후 서식 범위, 기준선, 줄바꿈과 선택을 비교한다. |
| `style` | 138 | 같은 영역에 두 값을 쓰는 순서를 바꾼다. 상태 변경 후 실제 색조, 변환, 투명도와 클립을 비교한다. |
| `write` | 227 | 값을 지정하고 한 번 더 지정한 뒤 이전 값으로 되돌린다. 다음 프레임, 활성 동작이나 접근성 노드가 바뀌었는지 확인한다. |
| `change` | 147 | 코드 변경과 사용자 동작 한 번을 비교한다. 콜백, 논리적 선택, 실제 표시와 다음 동작을 구별한다. |
| `adapter` | 17 | 겉보기는 같고 ID가 다른 데이터로 교체한다. 다음 배치 후 선택, 재사용 행의 내용과 리스너 주체를 비교한다. |
| `scroll` | 184 | 화면 밖 항목으로 이동을 요청하고 도중에 끊는다. 요청 위치, 처리 거리, 최종 표시 범위와 남은 포커스를 비교한다. |
| `focus` | 177 | 연결 전후 포커스를 요청한다. 입력 방식을 바꾸고 대상을 제거한다. 실제 수신자, 편집 선택과 키보드 경계를 비교한다. |
| `semantics` | 173 | 합성 콘텐츠의 레이블, 동작이나 민감도를 바꾼다. 내보낸 노드, 이벤트와 가능한 접근성 동작을 그리기와 별도로 비교한다. |
| `listen` | 147 | 리스너를 등록, 교체, 제거하며 동작 하나를 반복한다. 화면 변화의 원인을 정하기 전에 수신자와 이벤트 횟수를 확인한다. |
| `dispatch` | 143 | 겹친 대상에서 누름, 취소와 완료를 비교한다. 수신자, 반환값, 콜백과 다시 그리기를 별개의 관측으로 기록한다. |
| `callback` | 102 | 기본 위젯과 하위 클래스에 같은 입력을 준다. 콜백 순서, 필요한 상위 호출과 각 호출 전후 상태를 확인한다. |
| `lifecycle` | 145 | 분리, 재생성과 복원을 거친다. 안정적인 ID 유무에 따른 상태를 비교한다. 각 콜백의 실제 연결과 가시성을 기록한다. |
| `timing` | 78 | 요청 시각, 처음 바뀐 프레임과 마지막 프레임을 기록한다. 중간에 취소하거나 분리한다. 같은 시계의 새 실행과 비교한다. |
| `command` | 27 | 명명된 동작 전에 실제 수신자와 조건을 확인한다. 반환이나 거부를 기록한 뒤 바뀐 화면이 있는지 본다. |
| `read` | 641 | 동작 전과 배치 후에 읽는다. 독립 화면이나 노드와 비교한다. 반환값을 자동으로 입력으로 바꾸지 않는다. |
| `field` | 1 | `QuickContactBadge`는 합성 연락처로 가능한 경우 선택지 변화를 관찰한다. 보호 필드는 공개 설정 메서드와 구별한다. |
| `symbol` | 418 | 먼저 사용하는 곳을 찾는다. 특히 마스크와 리소스 ID에서 같은 수라도 주체가 다르면 구별한다. |
| `bridge` | 42 | 서술자와 실제 전달 대상을 대조한다. 브리지 때문에 사용자 동작 하나를 두 번 세지 않는다. |
| `host` | 339 | Android 경계, 표면 영역, 클립, 사용 가능한 콘텐츠와 대체 표시를 기록한다. 대응 호스트 없이 외부 프레임과 기기 동작은 미검증으로 둔다. |
| `context` | 5 | 진단이나 스케줄링 단서는 실패하거나 누락된 관측을 설명할 때만 유지한다. |
