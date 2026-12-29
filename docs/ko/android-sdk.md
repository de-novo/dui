[English](../en/android-sdk.md) | [简体中文](../zh-CN/android-sdk.md) | 한국어

# Android Views와 XML · SDK 인벤토리

[화면](android-ui.md) · [View 시나리오](android-views.md) · [모델 입력](android-inputs.md) · [컨트롤 바인딩](android-controls.md) · [속성 사용 위치](android-attribute-owners.md) · [코드 호출](android-view-calls.md)

[`1232aca5cf56483d1d358603b933c987cc89561f`](https://github.com/de-novo/dui/commit/1232aca5cf56483d1d358603b933c987cc89561f) 기준 공개 [`R.attr`](https://developer.android.com/reference/android/R.attr) 필드 1,567개 중 660개에 정확히 일치하는 입력 경로가 있다. 나머지 907개 중 438개는 별도 규칙에 단서가 있다. 실제 화면에서 소유자부터 확인한다. 이름이 완전히 같아도 부모나 리소스에 따라 의미가 달라진다. 제안한 화면 검증은 모두 미검증이다.

## 대조 재현

검토일은 2026-12-29이다. [고정한 Google 보관 파일](../evidence/android/entry/archives.tsv)에서 플랫폼 `37.2-r2`와 소스 `37.2-r1`을 찾는다. SHA-256을 각각 확인한 뒤 `unzip -p`로 개별 항목을 읽는다. 행 번호는 1부터 시작한다. 스텁을 실행하지 않고 `android.jar`의 공개 선언, 상수값, JVM 서명을 살핀다. JDK가 있으면 `javap -public -constants -s -classpath android.jar 'android.R$attr'`로 교차 확인할 수 있다. 이번에는 보관 파일과 클래스 데이터만 읽었다.

[`sources.tsv`](../evidence/android/sdk/sources.tsv) · [`references.tsv`](../evidence/android/sdk/references.tsv) · [`dui.tsv`](../evidence/android/sdk/dui.tsv)

표에서 SDK 파일 8개, Java 소스 파일 47개, 사례 근거 59건, dui 입력 8개를 찾을 수 있다. 소스 보관 파일에는 `ViewGroup.java`, `Configuration.java`, `WindowManager.java` 등이 빠져 있다. 이때 공개 API, XML, 관측한 부모 또는 창 값을 사용한다. 파일이 없다고 클래스가 없다고 판단할 수 없다.

## 공개 이름 판별

[`attributes.tsv`](../evidence/android/sdk/attributes.tsv) · [`owners.tsv`](../evidence/android/sdk/owners.tsv) · [`options.tsv`](../evidence/android/sdk/options.tsv) · [`groups.tsv`](../evidence/android/sdk/groups.tsv)

| 대조 | 결과 | 해석 |
| --- | --- | --- |
| `public-final.xml` | 1,601 | 자체 ID가 있는 `type=attr`의 명시적 `public` 항목을 고른다. 십육진수 원문을 보존한다. 모두 XML에 등장한다. |
| `android/R$attr` · `api-versions.xml` | 1,567 | 공개 정수 필드와 판본 기록의 집합이 같다. XML과 모든 숫자 ID가 일치한다. 문자열 6개는 선행 영 표기만 다르다. 폐기 예정 83개 중 경로가 있는 항목은 36개, 없는 항목은 47개다. |
| `xml-only` | 34 | `embeddedViewTheme` 등 공개 필드가 없는 XML 이름이다. 공개 필드 분모에서 제외한다. |
| `staging-final` · `staging` | 150 + 4 | 그룹의 시작 ID를 따로 둔다. 확정 그룹의 이름은 중복 제외 130개다. 이번 판본의 대기 중인 4개는 모두 공개 필드에 없다. 그룹 출현 횟수를 명시적 ID에 더하지 않는다. |
| `attrs.xml` · `attrs_manifest.xml` · `attrs_car.xml` | 1,911 + 608 + 0 | 명시적 이름으로 결합한 뒤 센다. 출현 2,519건 중 반복된 **이름**은 428개이며 그중 425개가 공개 필드다. 파일, 행, 바깥 `declare-styleable`, 해당 위치의 형식을 보존한다. 대시는 참조나 명시되지 않은 필드를 나타낼 수 있다. |
| `enum` · `flag` | 829 + 363 | `attr`, 파일, 속성 행으로 연결한다. 선택지가 있는 이름은 169개다. 공개 필드의 선택지는 각각 829개, 357개다. 기호 별칭과 겹치는 마스크를 보존한다. 플래그 조합은 소비 API가 허용할 때만 사용한다. |

SDK의 신규 필드는 `37.0`에 9개, `37.2`에 7개다. 부 버전을 유지한다. 관련 화면이 나타날 때 입력 하위 유형의 `shortLabel`, 테마의 `actionModeLookUpDrawable`, 창 또는 테마의 `backgroundDimColor`를 확인한다. 여기서 스타일 경로가 있는 것은 마지막 항목뿐이다. `R.attr.state`의 소유자는 `AndroidManifestMemoryBudget`이다. 전경, 인지 가능, 배경 값은 100, 200, 300이다. 이 값으로 스위치가 켜졌는지 판단할 수 없다.

## 소유자별 규칙 대조

[`patterns.tsv`](../evidence/android/sdk/patterns.tsv) · [`probes.tsv`](../evidence/android/sdk/probes.tsv)

`path`를 [등록 경로 661개](../evidence/android/model/views/paths.tsv)와 연결한다. 속성 경로 660개 중 속성 목적지가 있는 경로는 427개, 묶음은 120개, 이유가 적힌 경로는 105개, 목적지가 없는 정의나 별칭은 8개다. 남은 등록 경로 `android.widget.TextView.setMinimumFontMetrics`는 API 35부터 제공되며 목적지가 있는 메서드다. 이를 합치면 목적지가 있는 경로는 428개다.

나머지 이름 907개는 단서를 모두 `otherClues`에 보존하고 아래 순서로 처음 일치하는 행에서 한 번만 센다. `screen`은 시나리오에 연결된 소유자가 하나 이상 있는 항목이다. `gated`는 이번 검토에서 매니페스트나 기기 메타데이터만 확인한 항목이며 실제 화면에서 필요할 때 다시 본다. 이 구분은 분석 범위 선택이다.

| `firstMatch` | `screen` | `gated` | 재현 방법 |
| --- | --- | --- | --- |
| `literal` | 201 | 3 | `content`, `content/android-parts`, `motion-inputs`의 정확한 항목이다. 표와 영부터 세는 행 번호를 보존한다. `value`는 판정 후보가 여러 개다. |
| `token` | 115 | 0 | `native-surroundings` 또는 `native-values/android`의 Android 부분에서 정확한 `R.attr` 토큰을 찾는다. 테마 내부에도 나타난다. |
| `name` | 28 | 0 | 공유·클래스 인수, 콘텐츠 타입 또는 종류의 키다. 전체 클래스명을 확인한다. 메뉴 항목과 복합 버튼의 `checked`는 소유자가 다를 수 있다. |
| `pattern` | 76 | 15 | 항목 표의 `*`를 대소문자를 구분해 전체 이름에 적용한다. `state_*`로 `state_checked`를 찾을 수 있다. 겹친 항목은 소유자에서 해소한다. |
| `no-hint` | 250 | 219 | 이번 대조에서 단서를 찾지 못했다. `labelFor`, `onClick`처럼 레이블 관계와 동작 대상을 먼저 본다. 소스 추출, 런타임 이벤트, 의미 정보를 개별 확인한다. |

항목 기록 246건은 리터럴 222건과 패턴 24건이다. 모두 공개 이름이 하나 이상 있다. 규칙 설명, 와일드카드, 이름이 비슷한 설정 메서드만으로는 값을 확정할 수 없다. 화면 후보 1,330개에 등록 이름 660개가 모두 포함된다. 그 밖의 공개 이름 237개는 조건부 보류다. 같은 이름이 여러 시나리오에 나타나므로 시나리오별 합계로 커버리지를 계산하지 않는다.

## 클래스·상속·오버로드

[`classes.tsv`](../evidence/android/sdk/classes.tsv) · [`members.tsv`](../evidence/android/sdk/members.tsv)

| 범위 | 수량 | 경계 |
| --- | --- | --- |
| `data/widgets.txt` | 37 W · 28 L · 10 P | 모든 항목을 찾았다. 클래스 파일 6,536개의 직접 상위 클래스 관계를 따른다. 루트를 포함해 공개 하위 타입을 센다. |
| `View` | 83 | 목록에 65개, 추가로 18개이며 추상 클래스 7개를 포함한다. 구체 클래스 76개 중 13개는 폐기 예정이다. 생성, 연결, 표시 여부를 별도로 확인한다. |
| `ViewGroup.LayoutParams` | 16 | 목록에 10개, 추가로 6개다. 실제 부모에서 자식의 배치 매개변수를 해석한다. 액티비티 창은 다른 매개변수 클래스를 제공할 수 있다. |
| `binding` · `contentType` | 38 · 13 | 정확한 이름과 `android.widget.` 접두어 규칙을 차례로 확인한다. 직접 컨트롤 바인딩이 없는 45개 중 `ImageView`와 `RadioGroup`에는 콘텐츠 타입이 있다. `nearestBoundParent`는 탐색 단서다. 구체 클래스를 부모로 대체하지 않는다. |
| `members.tsv` | 3,778 | 타입 99개의 공개 선언이다. 필드 430개, 생성자 378개, `set` 뒤에 대문자가 오는 메서드 926개와 기타 메서드 2,044개다. 서명을 보존한다. `int32`는 부호 있는 정수 상수만 해석한다. |
| `metadata` | 3,077 + 701 | 판본 파일에서 클래스와 필드명 또는 메서드명과 서명을 대조한다. 자체 항목이 도입 시점을 생략하면 클래스 판본을 쓴다. 합성 브리지 26개를 포함한 상위 일치 701개는 자체 가용성을 미확정으로 두고 상위 클래스와 인터페이스를 확인한다. |

`set`을 떼고 다음 글자를 소문자로 바꾸면 407건이 필드 이름 295개와 일치한다. 그중 경로가 없는 이름 105개는 이미 이름 인벤토리에 포함된다. 오버로드, 단위, 호출 순서, 확정한 소유자를 보존한다. 단위를 명시한 `setTextSize`와 생략한 호출을 비교한다. 선택한 클래스 밖의 공개 메서드, 사용자 정의 뷰, AndroidX, Material, Compose는 각 의존성 근거가 필요하다.
