[English](../en/android-view-host.md) | [简体中文](../zh-CN/android-view-host.md) | 한국어

# Android Views · Material 호스트 입력

[호스트 한계](android-host.md) · [기존 라이브러리 표본](android-libraries.md) · [호출 순서](android-view-calls.md) · [XML 사용 위치](android-attribute-owners.md) · [Compose 호스트 입력](android-compose-host.md)

**컨트롤 비교 전에 Material 묶음부터 확인한다.** 2026-12-29에 호스트가 45행에 선택하는 주소로 직접 GET을 보냈고 HTTP 404가 반환됐다. Google Maven의 `material-1.14.0.aar`는 고정한 해시와 일치했다. 캐시 파일이 없으면 검토한 로더는 이 응답에서 중단된다. 일치하는 캐시가 있으면 요청을 건너뛴다. 호스트 준비, 빌드, 실행과 모든 UI 결과는 미검증이다.

[dui `a750f2a0bd805cefe2f6dad3735af176dda9bc17`](https://github.com/de-novo/dui/commit/a750f2a0bd805cefe2f6dad3735af176dda9bc17) · [`material.txt`](https://github.com/de-novo/dui/blob/a750f2a0bd805cefe2f6dad3735af176dda9bc17/scripts/platforms/android-host/material.txt) · [`libraries.mjs`](https://github.com/de-novo/dui/blob/a750f2a0bd805cefe2f6dad3735af176dda9bc17/scripts/platforms/android-host/libraries.mjs#L18-L31) · [Google Maven](https://developer.android.com/build/remote-repositories) · [Material 1.14.0](https://github.com/material-components/material-components-android/releases/tag/1.14.0)

[`artifacts.tsv`](../evidence/android/view-host/artifacts.tsv) · [`archives.tsv`](../evidence/android/view-host/archives.tsv) · [`dui.tsv`](../evidence/android/view-host/dui.tsv)

46개 목록의 `pinLine`과 `sha256`을 확인한다. `receipt`는 조사한 묶음, `hostUrl`은 다운로드 로직이 고른 주소다. `hostProbe=same`이면 주소가 같다. 45행과 46행은 서로 다르다. 각 주소에서 `curl -sSL -o /dev/null -w "%{http_code}" URL` 결과를 비교하고 성공한 다운로드는 고정 해시와 대조한다. 46행 코루틴 묶음은 200이고 바이트도 일치했다. HTTP 결과는 바뀔 수 있다. 다운로드 누락과 컨트롤 비교 실패를 구별한다.

## 추가 묶음의 영향

| 고정 범위 | 클래스 | JVM 공개 | `View` | `LayoutParams` | `R.txt` | `attr` | `styleable` | 슬롯 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| [17](android-libraries.md) | 3378 | 1511 | 150 | 18 | 9767 | 1566 | 205 | 2325 |
| 29 | 1836 | 1241 | 0 | 0 | 136 | 12 | 5 | 33 |
| 46 | 5214 | 2752 | 150 | 18 | 9903 | 1578 | 210 | 2358 |

AAR 38개와 JAR 8개의 해시가 모두 일치했다. 최상위 JAR과 각 AAR의 `classes.jar`를 센다. 전체 바이너리 이름으로 찾고 고정한 Android 37.2 SDK까지 상위 타입을 추적한다. 이 입력에는 클래스 중복이 없다. 공개 뷰와 매개변수 후보 168개는 모두 [기존 표](../evidence/android/libraries/views.tsv)에 있다. JVM 공개 표식이 앱 작성 API를 보장하지는 않는다. 추가 묶음은 여전히 측정, 상태와 움직임에 영향을 준다.

[`recovered.tsv`](../evidence/android/view-host/recovered.tsv) · [`stdlib.tsv`](../evidence/android/view-host/stdlib.tsv) · [`nested.tsv`](../evidence/android/view-host/nested.tsv) · [`emoji.tsv`](../evidence/android/view-host/emoji.tsv)

[상위 타입 누락](../evidence/android/libraries/open-bases.tsv)을 재확인한다. 고정판 10행 중 여덟은 `constraintlayout-core` 1.1.1, 하나는 `versionedparcelable` 1.1.1, 하나는 [`kotlin-stdlib` 2.2.10](https://github.com/de-novo/dui/blob/a750f2a0bd805cefe2f6dad3735af176dda9bc17/scripts/platforms/android-host/setup.sh#L31)으로 이어진다. 46개 전체의 공개 상속 경로 141개가 목록 밖 Kotlin 타입 10개를 참조한다. 이 표준 라이브러리로 해당 상속 경로가 연결된다. 전체 인터페이스, 메서드 의존성, 클래스 로딩이나 프로젝트별 버전 선택은 별도다.

비교판 18행에는 해당 배포본의 의존성 근거만 쓴다. POM에서 [ConstraintLayout](https://developer.android.com/jetpack/androidx/releases/constraintlayout) 코어 1.1.2, Kotlin 2.2.20, VersionedParcelable 1.1.1과 NavigationEvent 1.0.0을 확인한다. 마지막 모듈은 Android 실행 변형을 따른다. 모든 대상을 찾았다. 호스트 고정 목록과 별도로 센다.

[클래스 경로 목록](https://github.com/de-novo/dui/blob/a750f2a0bd805cefe2f6dad3735af176dda9bc17/scripts/platforms/android-controls.mjs#L69-L81)은 직접 JAR과 `classes.jar`를 쓴다. AAR 안에는 린트 묶음 6개와 `emoji2/libs/repackaged.jar`도 있다. 후자에는 클래스 파일 49개가 있다. Emoji2 기본 클래스 네 개가 그 안의 `MetadataList` 바이너리 이름을 참조한다. 목록 구성에서 이 중첩 경로는 빠진다. 글꼴 문제로 판단하기 전에 다른 클래스 경로에서 해당 클래스를 제공하는지와 실제 로딩이 그 지점에 도달하는지 확인한다. 클래스 누락 오류를 관측한 것은 아니다.

## 이름으로 리소스 추적

[`loader-slots.tsv`](../evidence/android/view-host/loader-slots.tsv) · [`other-resources.tsv`](../evidence/android/view-host/other-resources.tsv) · [`slots.tsv`](../evidence/android/libraries/slots.tsv) · [`R.java`](https://github.com/de-novo/dui/blob/a750f2a0bd805cefe2f6dad3735af176dda9bc17/scripts/platforms/android-host/libraries.mjs#L66-L73)

추가 묶음은 심벌 136행을 더한다. [Loader](https://developer.android.com/jetpack/androidx/releases/loader)의 스타일 배열 외 93개는 중복이며 자체 값 XML은 없다. 속성명 12개는 기존 표본에 있어 고유 이름은 1,451개다. 다른 5개는 소유자 또는 부모 ID 4개와 시작 문자열이다. 배열 선언 5개와 슬롯 33개는 분리한다. `priorRows`는 헤더를 포함해 1부터 세는 기존 표의 물리 행이다.

선언 모듈, 그룹, 네임스페이스와 이름으로 맞춘다. 프레임워크 슬롯 21개와 라이브러리 슬롯 8개는 Core의 자체 인덱스와 같다. `FontFamily`에서 Loader 위치 2–5는 Core 3–6에 해당한다. Core의 2에는 `fontProviderFallbackQuery`가 있다. 가져오기 방식, 시간 제한, 패키지와 검색어를 각각 비교한다. 로컬 글꼴을 바꾸고 대체를 허용한 뒤 실제 빌드 리소스와 대조해 선택된 글꼴, 줄 높이와 최종 줄바꿈을 확인한다. 배열 안 위치만으로 적용값을 알 수 없다.

## 다음 빌드의 UI 확인 사례

[`sources.tsv`](../evidence/android/view-host/sources.tsv)

추가 모듈 12개의 소스 파일 15개에서 23개 범위를 확인했다. 다른 의존성은 화면에 필요해질 때까지 맥락으로 둔다. 각 행에 빌드, 초기 상태, 동작, 원상복구와 첫 차이 프레임을 남긴다. 글자 확대와 테마 변경을 따로 반복한다. 같은 입력과 시각에서 모델, 양쪽 렌더러와 독립 기준을 비교한다.

| 사례 | 분기와 처음 확인할 차이 |
| --- | --- |
| `AH01` · [Core](https://developer.android.com/jetpack/androidx/releases/core) | 세 행 중 가운데에 `isVisible=false`, 그다음 `isInvisible=true`를 쓴다. 각각 `GONE`, `INVISIBLE`을 선택한다. 아래 행의 위치, 포커스와 동작을 비교한다. 다시 보이게 한다. `updateLayoutParams`로 여백을 바꾸고 부모가 재할당을 받는지 확인한다. |
| `AH02` · `ViewTree` | 분리된 부모 태그를 준 뒤 실제 부모에 붙인다. Core 도우미에서 태그는 대체 경로다. 고정판 저장 상태 조회는 뷰의 부모를 따라간다. 재생성 전후 실제 레지스트리 주체, 필드 값과 선택을 기록한다. 태그만으로 복원을 단정할 수 없다. |
| `AH03` · `CursorAdapter` | 연결하고 재사용한 뒤 빈 결과를 반환하고 데이터를 복구한다. `swapCursor`는 교체 때 이전 커서를 반환하고 `changeCursor`는 이전 것을 닫는다. 같은 커서를 다시 쓰면 `null`이 올 수 있다. 콜백, 연결 행 식별자, 포커스와 빈 상태를 따로 비교한다. |
| `AH04` · `ConstraintWidget` | 양쪽 앵커를 고정한다. 기본 편향 0.5에서 펼침, 내용 맞춤, 백분율과 비율을 비교한다. 한 앵커를 없애고 방향을 바꾼다. 모델 배치에 옮기기 전 실제로 계산된 경계를 비교한다. 계산이 끝난 비율 표식과 요청 모드를 구별한다. |
| `AH05` · [SpringForce](https://developer.android.com/jetpack/androidx/releases/dynamicanimation) | 초기 강성은 1500, 감쇠비는 0.5다. 강성은 0보다 커야 한다. 감쇠비는 0을 허용하고 음수를 거부한다. 중간 시점과 중단을 확인한다. 표 기반 보간기는 별도로 입력 0과 1 및 바깥을 양 끝으로 보낸다. 이 규칙으로 스프링을 제한하지 않는다. |
| `AH06` · [RoundedPolygon](https://developer.android.com/jetpack/androidx/releases/graphics) | 꼭짓점 3개로 시작한다. 좌표 개수 홀수, 좌표 6개 미만과 모서리 설정 수 불일치를 따로 시험한다. 유효한 쌍에서는 진행도 0, 0.5, 1에 양방향으로 곡선 형상과 클립을 비교한다. |
| `AH07` · [Emoji2](https://developer.android.com/jetpack/androidx/releases/emoji2) | 줄바꿈 경계에 시퀀스 하나를 넣는다. 기본 제한 `Integer.MAX_VALUE`를 0, 1과 비교한다. 음수 최댓값은 거부된다. 초기화를 지연시키거나 필터를 제거하거나 편집기를 분리한다. 실제 교체가 일어난 뒤에만 글꼴 지표에 따른 범위 너비, 선택과 줄바꿈을 비교한다. |
