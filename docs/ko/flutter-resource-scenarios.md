[English](../en/flutter-resource-scenarios.md) | [简体中文](../zh-CN/flutter-resource-scenarios.md) | 한국어

# Flutter 자산 시나리오

[#2038](https://github.com/de-novo/dui/issues/2038)과 [#2048](https://github.com/de-novo/dui/issues/2048)을 위한 관측 제안이다. [호스트 한계](flutter-host.md)와 [프레임 기록](flutter-observations.md)을 따른다. 명시한 변경 외 빌드, 대상, 픽스처, 번들 식별, 바이트 해시, 배율, 로케일, 테마와 시계를 고정한다. 선언, 해석된 선택, 모델, 페인팅, 독립 결과를 비교한다. 새 실행과 픽셀 비교는 모두 `unverified`다. 허용된 지역 입력만 쓰고 실시간 네트워크는 필요하지 않다.

## [포함과 조회](flutter-assets.md)

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| R01 | `assets/` · `2.0x/` · `nested/` | 직속 파일, 배율 변형과 일반 하위 파일을 비교한다. 하위 폴더를 따로 선언한 뒤 기본 파일을 지운 조건을 비교한다. manifest와 실제 키를 기록한다. <a id="case-r01"></a> |
| R02 | `platforms: [ios]` · `flavors: [red]` | Android, iOS, `tester`에서 `red` 다음 `blue`를 고른다. 테스트 대상은 Android 제외 파일을 포함할 수 있다. 플레이버 제한은 남는다. <a id="case-r02"></a> |
| R03 | `dependencies` ↔ `dev_dependencies` | 개발 전용 의존성과 공유 의존성을 차례로 쓴다. 테스트 캐시와 앱 번들을 읽기 전에 자격을 비교한다. <a id="case-r03"></a> |
| R04 | 동일 키의 플레이버 충돌 또는 셰이더 중복 | 필터 전 검사를 본다. 실패와 이전 번들을 구분한다. 이전 이미지가 새 성공으로 집계되면 안 된다. <a id="case-r04"></a> |
| R05 | 변환기 순서 `A → B` ↔ `B → A` | 소스 이름은 고정한다. 의존성, 출력 해시, 동등성, 무효화를 비교한다. 두 번째 변환 실패도 포함한다. <a id="case-r05"></a> |
| R06 | `DefaultAssetBundle` ↔ `rootBundle` | 같은 키에 다른 바이트를 준다. 상속 번들만 교체한다. 문맥 조회와 직접 루트 조회를 대조하고 캐시를 따로 제거한다. <a id="case-r06"></a> |
| R07 | 51,199 · 51,200 · 51,201바이트 | 유효한 다중 바이트 텍스트 다음 잘못된 입력을 쓴다. 51,200 미만 직접 해독과 그 이상 예약 해독을 비교한다. 우회와 제거 뒤 반복한다. <a id="case-r07"></a> |
| R08 | 누락 키 · 지연 항목 · 빈 데이터 | 바이너리 색인, 전달 파일과 로드 예외를 독립 검사한다. 키 등재만으로 가용성을 알 수 없다. <a id="case-r08"></a> |

## [이미지](flutter-images.md)

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| R09 | `1x, 3x` · DPR `1.99 → 2 → 2.01` | 저밀도 규칙과 동률 하한으로 `3x → 1x → 3x`를 예상한다. 논리 치수와 물리 치수를 독립 기록한다. <a id="case-r09"></a> |
| R10 | `Image.asset` · `scale: 1.0` ↔ `null` | 기본 키가 없고 변형만 있을 때 명시 키 실패와 자동 선택을 비교한다. <a id="case-r10"></a> |
| R11 | 두 패키지의 같은 경로 | 패키지, 번들, 배율을 하나씩 바꾼다. 캐시 키, 파일 해시와 모델 참조를 비교한다. 같은 경로라도 그림이 다를 수 있다. <a id="case-r11"></a> |
| R12 | `400 × 200` → `600 × 100` | 확대 없이 `exact`의 `400 × 100`과 `fit`의 `200 × 100`을 대조한다. 최종 자르기와 상자는 별도로 본다. <a id="case-r12"></a> |
| R13 | `400 × 200` · 폭 41 · DPR 2.5 | 논리 캐시 크기를 켜고 계산한 `103 × 51`과 실제 디코더 치수를 대조한다. 캐시 폭 영은 별도 단언 사례다. <a id="case-r13"></a> |
| R14 | `pending` · `live` · `keepAlive` | 리스너를 제거하고 축출한 뒤 다시 연결한다. 보관 한도 초과 항목으로 반복한다. 활성 재사용과 키 포함을 대조한다. <a id="case-r14"></a> |
| R15 | `gaplessPlayback` · `errorBuilder` | 디코딩한 이미지에서 지연 실패로 전환한다. 이전 픽셀, 대체 표시, 첫 프레임, 오류 하위 트리와 시맨틱을 전후 비교한다. <a id="case-r15"></a> |
| R16 | `repetitionCount: -1` | 프레임 한도와 시계로 관측을 제한한다. 프레임 인덱스, 지속 시간, 리스너 이탈과 재개를 기록한다. 모든 동작의 종료를 기다리지 않는다. <a id="case-r16"></a> |

## [글꼴](flutter-fonts.md)과 [아이콘](flutter-icons.md)

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| R17 | `weight: 450` · `FontWeight(450)` | manifest 검사와 실행 스타일 범위를 대조한다. 바이트는 유지하고 서체 선언만 바꾼다. 실제 일치 스타일을 기록하거나 미상으로 둔다. <a id="case-r17"></a> |
| R18 | `fontWeight: 450` · `wght: 600 → 700` | 축 항목 둘을 순서대로 준다. 요청 스타일 450, 최종 좌표 700, 측정 진행 폭을 가변 및 정적 서체에서 비교한다. <a id="case-r18"></a> |
| R19 | `package: 'p'` · `fontFamily: null` | `packages/p/null`과 대체 접두사를 본다. 사전 한정 이름, 중복 항목, 한글과 라틴 문자와 이모지 혼합으로 반복한다. <a id="case-r19"></a> |
| R20 | `FontLoader` · 일부 실패 | 첫 파일 성공, 다음 퓨처 실패 뒤 추가와 로드를 재시도한다. 등록, `StateError`, 알림, 줄바꿈, 베이스라인, 커서와 선택을 확인한다. <a id="case-r20"></a> |
| R21 | `FlutterTest` · `Ahem` · 미상 패밀리 | 자산 글꼴 자동 로드를 끄고 명시 요청과 미상 요청을 비교한다. 대체를 판정하기 전 테스트 관리자까지 도달했는지 본다. 기기 결과를 독립 비교한다. <a id="case-r21"></a> |
| R22 | `Icons.adaptive.share` · `Icons.adaptive.more_rounded` | 대상 변경 후 테마 플랫폼만 바꾼다. `share`와 `ios_share`, `more_vert_rounded`와 `more_horiz_rounded`를 비교한다. 미상 대상은 그대로 둔다. <a id="case-r22"></a> |
| R23 | `share` · `share_up` · `square_arrow_up` | Cupertino 원본 글꼴에서 이름 3개, 코드포인트 2개와 글리프 1개를 대조한다. 전달된 부분집합에서 반복한다. `U+FFFF` 위의 Material 스칼라도 본다. <a id="case-r23"></a> |
| R24 | `Icon(null)` · `applyTextScaling` · RTL | 라벨 있는 빈 상자와 실제 글리프를 대조한다. 배율, 큰 글자와 어두운 테마를 바꾼다. 상자, 색, 반전 플래그와 내부 텍스트 시맨틱 제외를 확인한다. <a id="case-r24"></a> |
| R25 | `recorded_uses.json` · `IconData` | 기록 부재, 비상수 사용, 미사용, 확인된 사용 지점을 비교한다. 도구 실패, 패밀리 누락 기록, 잔류 기본 글리프와 실제 범위를 나눈다. <a id="case-r25"></a> |

## [애니메이션 아이콘](flutter-animated-icons.md)과 [셰이더](flutter-shaders.md)

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| R26 | `add_event` · `event_add` · `ellipsis_search` · `search_ellipsis` | 누락 끝점과 반대 끝점을 대조한다. 원본과 같은 하위 경로 수를 요구한다. `Z` 직후 명령과 안쪽 윤곽을 파싱 상태와 별개로 본다. <a id="case-r26"></a> |
| R27 | `list_view` · `arrow_menu` · RTL | 진행도 `0, 0.5, 1`과 미상 입력을 쓴다. 비대칭 부분에서 회전과 좌우 반전을 비교한다. 누락 진행도와 영을 구분한다. <a id="case-r27"></a> |
| R28 | `impellerc` · 재시도 | 최초 요청한 모든 단계와 SkSL 없는 재시도를 대조한다. 선택 기기와 호스트에 각각 활성 단계가 있는지 본다. <a id="case-r28"></a> |
| R29 | `FragmentProgram.fromAsset` | 공백이 있는 키를 완료 전후 재요청한다. 다른 인스턴스를 유지하며 한쪽 실수만 바꾼다. 양쪽 그리기를 대조하고 해당 인스턴스를 폐기한다. <a id="case-r29"></a> |
| R30 | `Paint.shader` ↔ `ImageFilter.shader` | 첫 샘플러를 엔진만 공급하게 한다. 페인트 단언, 필터 입력 주체, 백엔드 거부와 추가 샘플러 누락을 대조한다. <a id="case-r30"></a> |
| R31 | `getUniformVec2Array` · 재로드 | 원소 0과 1에 다른 값을 준다. 유니폼 재정렬 전후 핸들을 유지한다. 인덱스와 출력을 새 핸들 및 초기 실행과 비교한다. <a id="case-r31"></a> |
| R32 | `InkSparkle` · 240 ms | 로드 전후 첫 사용을 비교한다. 출력 배율 1과 2에서 시드 1337을 쓴다. 백엔드를 바꿔도 누름, 클리핑, 시간과 입력 해상도를 고정한다. <a id="case-r32"></a> |
| R33 | `StretchEffect` · `-1, 0, 1e-10, 0.5, 1` | 축과 지원 여부를 바꾼다. 임계값, 준비 상태, 항등, 부호 방향, 유효 배율, 클리핑과 필터 입력을 비교한다. <a id="case-r33"></a> |

## [Compass 샘플](flutter-compass-assets.md)

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| R34 | `botswana` · `320, 331` ↔ `okavango-delta` · `1762, 1767` | 중복 하나를 선택하고 저장한다. 선택 참조 1개와 일치 입력 행 2개를 대조한다. 두 행까지 스크롤해 라벨과 예약 목록을 보고 해제한다. <a id="case-r34"></a> |
| R35 | `slovenia` · `duration: 1.5, 2.5` | 빈 저녁 그룹에 행을 만들어 넣지 않는다. 별도로 해당 입력이 있는 곳에서 원본 기간, 타입 변환값 1과 2, 표시 라벨을 비교한다. <a id="case-r35"></a> |
| R36 | `assets/logo.svg` · `assets/user.jpg` · `CachedNetworkImage` | 지역 파일을 유지하고 외부 응답을 제공한 경우와 없는 경우를 비교한다. SVG 디코더, JPEG 자르기, 캐시, 실패, 테마와 글자 배율을 확인한다. URL 수로 픽셀 해독을 증명할 수 없다. <a id="case-r36"></a> |
