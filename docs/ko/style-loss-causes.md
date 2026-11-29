# 스타일 래퍼 손실의 원인과 수정 지점

[English](../en/style-loss-causes.md) · [简体中文](../zh-CN/style-loss-causes.md) · [한국어](../ko/style-loss-causes.md)

## 미확인 픽스처 · Android 비지연 Grid

| 단계 | 근본원인과 근거 | 영향 | 다음 검증 |
|---|---|---|---|
| 캡처 전 빌드 | Gradle이 AGP 9.1.1을 찾아 적용했다. foundation-layout 1.13.0 AAR은 compile SDK 37.1을 요구한다. Linux 호스트에는 android-34가 설치돼 있었고 대상 SDK를 찾는 단계에서 실패했다. | 390·1440 모두 비교 캡처 0쌍. 픽셀 오차는 미측정이다. | compile SDK 37.1이 있는 호스트에서 Robolectric SDK 33 네이티브 Canvas로 두 너비의 반복 프레임과 형제 경계를 비교한다. 에뮬레이터 캡처는 보류한다. |
| 중립 의미 → View 배치 | Compose 원본은 행 병합 값 2를 읽는다. 추출 결과에는 이 값이 소스 잔여 정보로 보존된다. View로 전달되는 필드에는 열 병합만 있고 그리기 코드는 행 병합 값을 1로 설정한다. | 선언한 행 병합 값이 View 배치에 도달하지 않는다. 픽셀 영향은 미측정이다. | 현재 View 계획과 항목별 행 병합을 보존하는 실험용 레지스트리를 비교한다. Compose 원본·열 병합·자식 높이를 고정하고 마지막 형제의 경계와 두 View 결과의 전체 프레임을 확인한다. |
| 픽스처 배치 | 보관된 5개 조건에서는 행 병합 값과 자식의 명시적 높이가 함께 바뀌었다. 기존 9개 조건 중 4개에서는 열 병합을 고정하고 행 병합 1·2와 높이 1·2셀을 독립적으로 조합한다. | 색칠된 면적만으로 형제의 배치가 달라졌는지 판별할 수 없다. | 같은 높이에서 병합 항목의 실측 높이를 확인한 뒤 마지막 형제의 x·y와 양쪽 반복 프레임을 두 뷰포트에서 비교한다. [소스 대조군](../../experiments/style-wrapper-round2/android-grid-source/plan.test.mjs) |
| 열 병합 대조군 | 기준선에서는 한 값이 첫 자식의 너비와 열 병합 수를 함께 결정한다. Compose는 트랙 너비를 선언하고 View GridLayout은 자식 크기로 트랙 너비를 정한다. | 첫 항목이 넓어지거나 트랙 너비가 달라진 효과를 열 점유 변화로 잘못 판단할 수 있다. | 세 자식의 너비를 모두 한 셀로 고정하고 첫 항목의 열 병합만 바꾼다. 각 조건에서 한 열짜리 자식 두 개로 트랙 간격을 확인하고, 뒤따르는 두 형제의 행·열과 두 뷰포트의 Canvas 반복 프레임을 비교한다. |
| 정답 입력 | 보관된 계획은 양쪽 모두 변환된 필드를 읽었다. 현재 픽스처는 변환 전에 원본을 복사하고 View 쪽 계획의 열 병합 값만 바꿀 수 있다. | 양쪽 입력이 같으면 매핑 오류를 놓칠 수 있다. | 수정 대조군의 초기 버전은 중첩된 행 병합 맵을 공유해 View 변경이 Compose 원본에도 반영됐다. 양쪽 필드를 조건별로 복사한 뒤 View 값을 바꿔도 원본과 다른 높이의 대조군이 유지됨을 소스 테스트에서 확인했다. 픽셀 검증은 대기 중이다. [계획 생성기](../../experiments/style-wrapper-round2/android-grid-source/plan.mjs) |
| 근거 보존과 픽셀 판정 | 실행 스크립트가 새 계획과 빌드 로그를 기존 근거 폴더에 썼다. 판정기는 크기가 다른 이미지의 공통 직사각형만 비교한 뒤 면적 차이의 절댓값을 더했다. | 재실행에 실패해도 기존 실패 근거가 덮일 수 있었다. 면적이 같은 두 프레임은 모양이 달라도 겹치는 픽셀이 같으면 오차 0으로 집계될 수 있었다. | 실행마다 새 폴더에 기록하고, 모든 캡처가 요청한 뷰포트 크기와 일치할 때만 픽셀을 센다. [실행 스크립트](../../experiments/style-wrapper-round2/android-grid-source/run.sh) · [판정 코드](../../experiments/style-wrapper-round2/android-grid-source/src/test/java/sh/dui/gridsource/Measure.kt) |

기존의 너비별 972픽셀 차이는 LazyVerticalGrid에서 측정했다. 비지연 Grid의 픽셀 오차는 아직 알 수 없다. [AAR 요구 사항과 빌드 실패](../../experiments/style-wrapper-round2/android-grid-source/evidence/blocker.json) · [기록된 계획](../../experiments/style-wrapper-round2/android-grid-source/evidence/plan.json) · [View 그리기 코드](../../experiments/style-wrapper-round2/android-grid-source/src/test/java/sh/dui/gridsource/ViewGrid.kt)


아래 표는 처음 확인할 수 있는 실패 단계와 관측한 결과를 구분한다. 같은 픽셀 수가 나와도 원인이 같다고 가정하지 않는다. 단일 변수를 바꾼 대조 실험이 없는 경우 픽셀 전체를 한 원인에 귀속하지 않는다. 웹 수치는 RGB 채널 차이 20 초과 기준이다. [웹 원자료](../../experiments/wrapper-followup/web-measure/evidence/results.json) · [추출 결과](../../experiments/run39-rule-fixtures/evidence/results.json) · [카드 기본 스타일과 노드 처리](../../apps/canvas/src/features/model/modelDocument.ts)

| 픽스처 | 단계와 원인 | 관측 근거 | 영향 | 수정 지점 또는 판별 실험 |
|---|---|---|---|---|
| 웹 블록 흐름 | 의미 매핑 → 배치. 간격 하나로 바꾸면서 두 블록의 인접 마진을 잃는다 | 녹색 상자는 y=20에 그려진다. 원본 마진 24px·16px를 복원하면 정답 y=44가 된다 | 두 너비 모두 3,200픽셀 | 배치 엔진에서 마진을 병합할 때까지 양쪽 선언을 유지 |
| 웹 flex | 의미 매핑 → 배치. 자식의 basis·grow·shrink와 부모의 정렬을 잃는다 | 390에서 아이콘은 x=371에 너비 19px다. Chrome은 x=366, y=7에 너비 24px로 그린다 | 386 / 4,557픽셀. 390의 고정 크롭은 0 | 부모·자식 필드를 각각 유지하고 전체 화면으로 판정 |
| 웹 스크롤 | 의미 매핑 → 배치. 축 하나로는 overflow 단축 선언의 두 축과 스크롤 영역의 마진을 잃는다 | 녹색 내용은 80×90으로 보이며 두 축과 마진을 복원하면 80×36으로 잘린다 | 두 너비 모두 4,320픽셀 | 양쪽 축의 overflow와 원본 마진을 보존 |
| 웹 grid | 추출. 고정 트랙과 열 병합이 소실됨 | v1에 span이 없었고 재생 후 병합 상자 폭이 160→108px로 정답과 일치 | 두 너비 모두 래퍼 적용 뒤 오차 0 | 트랙·아이템 span을 출처와 함께 보존 |
| 웹 overlay | 추출→layout. 부모의 물리적 왼쪽 마진이 미해결 | 부모 x=0/28, 자식 x=24/52. 로컬 간격은 양쪽 모두 24 | 잘못된 부모 원점이 자식 전체를 이동 | 부모 margin-left 보존. 자식 offset 유지 |
| 웹 important | 추출·style. 우선순위가 표시된 값을 미해결로 저장 | 기존 카드의 유색 픽셀 0. 레이어·중요도 반영 뒤 배경색과 네 방향 18px 패딩 일치 | 기존 카드 내용이 보이지 않음 | 값과 우선순위를 분리하고 선언 승자를 선택 |
| 웹 image.fit | 추출과 paint 입력이 각각 실패 | 기존 모델에 fit 누락. cover 복원 후에도 정책이 PNG를 막아 0×0. 동일 자산 허용 뒤 32×24 디코딩 | 불일치 1,536→1,669→0px | 선언 보존과 아카이브 자산 재생을 독립 검증 |
| 웹 fit 모드 식별 | 검증 입력의 한계. 두 띠는 자르기와 늘이기 차이를 가릴 수 있음 | 16×16 원본에서 contain과 scale-down이 구별됨. 세 자산에서 모드 10쌍 모두 구별 | 재생 30/30건이 반복 편차 이내. 구별된 맞춤 영역의 최소 차이는 338픽셀 | 원본 크기와 중심을 벗어난 표식, 잘못된 모드 대조군을 보존. [모드별 측정](../../experiments/style-wrapper-round2/fit/README.md) |
| 웹 text.run | 스타일 → 배치. 카드가 문단 마진을 초기화 | 두 블록 모두 90×96, 줄 높이 24px. 카드 영역을 16px 내리면 기준을 넘는 글자 차이가 0 | 원래 프레임에서 2,808픽셀 차이 | 그린 카드의 문단 마진을 복원하고 두 너비에서 재측정 |
| 웹 control.edit | 의미 매핑→paint. 입력 요소가 자리표시자로 대체됨 | 모델에는 두 값이 있고 렌더러가 input을 미해결 처리 | 1,332px 불일치, 네이티브 필드 외관 손실 | inert 입력 요소에 값과 포커스 상태를 따로 매핑 |
| 웹 control.action | 그리기에서 비활성 플래그 소실. 스타일이 버튼 고유 크기도 변경 | 모델과 Chrome에는 disabled가 있으나 카드에서 누락. 카드 55.28×25, 정답 46.39×21. 활성 정답 대조군도 정답과 같은 크기 | 두 변수가 달라진 상태에서 960픽셀 차이 | disabled와 폰트 상속을 독립적으로 변경 |
| 웹 list.items | 스타일 → 배치. 카드가 목록 상단 마진을 초기화 | Chrome/카드 상단 마진 16/0, 왼쪽 패딩 40/40, 높이 42/42. 16px 이동하면 측정한 그림의 잔차 0 | 4,583픽셀 차이 | UA 마진 복원. 항목 추가 전후의 키는 별도 검증 |
| 웹 navigation.destination | 추출에서 물리 마진 소실. 그리기에서 href도 누락 | 두 번째 링크 영역을 12px 옮기면 차이 623픽셀 중 622픽셀이 설명됨. 두 목적지 값은 모델에 있음 | 기준을 넘는 경계 1픽셀의 원인은 미확정. 실제 이동은 별도 검증 필요 | 마진을 보존하고 격리된 대상에서 이동을 실행 |
| 웹 style.default | 추출→style. display:initial을 재생하지 못함 | 정답은 inline, 카드는 block. revert 표본은 양쪽 block | 2,352px 불일치 | initial과 revert를 별개 연산으로 보존 |
| 웹 length.resolve | 추출→layout. 루트 폰트 맥락 누락과 vw 미해결 | 390에서 4rem은 80/64px, 10vw는 39/200px. %와 em 표본은 일치 | 390/1440에서 각각 2,832/1,152px 불일치 | 루트 글자 크기와 뷰포트 단위를 각각 복원해 기여도 분리 |
| Android overlay | 의미 매핑→paint. 부모별 자식 클리핑 정책 소실 | Compose와 View의 자식 위치는 (4,2)로 동일. Compose는 720px, 기본 FrameLayout은 교차 영역 48px만 그림 | 672px 손실. 반복 편차 0 | 해당 부모의 clipChildren만 매핑하고 명시적으로 자르는 조상을 포함한 대조군으로 검증 |

Android 근거는 Robolectric native Canvas 측정이다. 이미지 디코딩 대조군은 동일 모델·자산·뷰포트에서 정책만 다르게 적용했다. [Android 위치·잉크 측정](../../experiments/wrapper-followup/android/README.md) · [이미지 대조군](../../experiments/wrapper-followup/image-recheck/results.json)

위 위치 보정과 소스·DOM 대조에는 원본 PNG를 사용했다. 해당 실행에서 손실이 있었던 웹 일곱 행은 기존 카드로 그렸다. [소스별 진단과 원본 픽셀 검산](../../experiments/style-wrapper-round2/web-ledger/README.md)

## 같은 웹 픽스처에서 원인별 개입

390과 1440에서 고정 카드의 복사본에 각 변경을 따로 적용했다. 반복 정답에서 기준을 넘은 픽셀은 0이었다. 개입 실험으로 특정 표현을 재사용 래퍼에 구현하기 전에도 오차의 원인을 검증할 수 있다.

| 변경 | 390 / 1440에서 기존 → 개입 픽셀 수 | 원인을 구별한 관측 |
|---|---|---|
| UA 문단 마진 복원 | 2,808 → 0 / 2,808 → 0 | 역개입에서 2,808로 돌아감. 문단이 16px 내려감. |
| UA 목록 마진 복원 | 4,583 → 0 / 4,583 → 0 | 역개입에서 4,583으로 돌아감. 왼쪽 패딩은 40px 유지. |
| 버튼 폰트 상속 제거 | 960 → 252 / 960 → 252 | 46.39×21로 크기가 일치. 남은 픽셀은 활성 버튼 정답 대조군과 일치. |
| 소스의 오른쪽 마진 12px 복원 | 623 → 0 / 623 → 0 | 두 번째 링크의 x가 43.78에서 55.78로 이동. href는 별도 동작 검증 필요. |
| `display:initial` 재생 | 2,352 → 0 / 2,352 → 0 | 실제 상자가 80×16 block에서 25.578×19 inline으로 바뀜. |
| 루트 글꼴 크기와 뷰포트 너비 표현 복원 | 2,832 → 0 / 1,152 → 0 | 루트 20px만 복원하면 2,576 / 896픽셀이 남음. %·em 대조군은 각각 100·80px 유지. |

[마진·버튼 폰트](../../experiments/style-wrapper-round2/web-default-interventions/evidence/results.json) · [기본값·상대 단위](../../experiments/style-wrapper-round2/web-default-units/evidence/results.json)

## Android 클리핑과 픽스처 판정

모든 클리핑 실험에서 View가 계산한 자식 좌표는 정답과 같았다. 중첩 실험에서 Compose가 그린 자식은 640픽셀이었다. 래퍼가 소유한 FrameLayout의 플래그만 바꾸면 두 너비 모두 48픽셀만 보이고 592픽셀이 달랐다. 모든 조상의 클립을 끄면 720픽셀이 보이지만 그중 80픽셀은 명시한 조상 경계 밖이었다. 부모 안에 자식이 들어가는 양성 대조군만으로 클리핑 방식을 고를 수 없다.

함께 측정한 16행 하네스는 중립 필드를 보고서에 기록했지만 그리기 함수에는 연산 이름만 전달했다. 이 픽스처는 정답 화면과 툴킷 기본값의 차이를 기록한다. 중립 필드를 바꿨을 때 View가 바뀌는지 판정하려면 필드를 실제로 읽는 재생 경로가 필요하다. SDK 33 원본 캡처는 Robolectric native Canvas를 사용했다. [클리핑·행별 근거](../../experiments/style-wrapper-round2/android/README.md) · [반복 정답·음성 PNG 검산](../../experiments/style-wrapper-round2/android-negative-results.json)

## 독립 네이티브 캡처

| 의미 | 단계와 근거 | 영향 | 수정 위치 또는 후속 검증 |
|---|---|---|---|
| Android 오버레이 | 그리기. 외부 부모가 래퍼 소유 스테이지를 그 프레임에서 자른다. 스테이지의 플래그만 바꾸면 자식 720픽셀 중 48만 보인다. | 뷰포트 크기의 호스트를 두고 경계를 선언한 소유자에게 사각 클립을 적용하면 사라진 672픽셀이 복원되고 명시한 조상 경계도 유지된다. 양쪽 구현 모두 최대 채널 차이 0. | 외부 루트 클립을 유지한다. 소유 컨테이너의 자식을 그릴 때 한 번 사각 클립을 적용할 수 있다. 자식 하나인 사례에서는 개별 자식 클립도 결과가 같다. 불투명한 도형은 미해결이다. |
| macOS 인라인·텍스트 | 텍스트 배치. LTR 글자열과 레이블은 사후에 세로로 4pt, 레이블은 가로로도 2pt 옮기면 맞는다. | 실제 LTR 글자열 381픽셀, 레이블 337 또는 498픽셀 차이. RTL은 정렬한 뒤에도 173픽셀 차이. | 줄 원점·베이스라인·글자열 방향을 분리해 측정한다. |
| macOS image.fit | 오프스크린 그리기. 수동 순회에서 뒤집지 않은 NSImageView의 위아래가 바뀐다. | 같은 이미지를 cacheDisplay로 배치하면 CGImage·URL·비트맵 표현 모두 y=16에서 고유 크기의 모든 픽셀이 일치한다. | 늘이기 샘플링에서 두 너비 모두 12픽셀 차이가 남는다. 원본 맞춤은 유지하고 캡처 좌표 변환을 고친다. |
| macOS 수식자 순서 | 스타일 → 배치. SwiftUI에서는 바깥 장식이 60×44로 커진다. AppKit은 마지막 setter를 원래 40×24 뷰에 적용한다. | padding 다음 background는 2,100픽셀, 역순은 1,080픽셀 차이. | 장식의 적용 순서와 각 장식의 경계를 함께 전달한다. |
| iOS 이미지·목록·이동 | 그리기와 네이티브 컨트롤. contain은 가장자리 24픽셀이 기준을 넘는다. 항목 삽입 전후 키 순서는 같지만 행 외관이 다르다. 이동 경로는 같지만 SwiftUI 목적지 위쪽에 흰 띠가 있다. | 390/1440에서 contain은 24/24픽셀, 이동 뒤 목적지는 46,951/216,151픽셀 차이. | 이미지 샘플링·셀 외관·막대와 배경 경계를 각각 독립적으로 변경해 검증한다. |

[Android 클리핑 대조군](../../experiments/style-wrapper-round2/android-clip-isolation/README.md) · [macOS 입력 경로·비교 PNG](../../experiments/style-wrapper-round2/macos/README.md) · [iOS 상태 추적·비교 PNG](../../experiments/style-wrapper-round2/ios/README.md)

iOS 이동 실험에서는 목적지 상태와 그리기를 분리했다. 정답의 위 여백은 상태 영역 62pt와 막대 54pt를 더한 116pt였다. 아래 여백은 390에서 4pt, 1440에서 34pt였다. 이 경계로 정답의 흰 픽셀 46,800개와 216,000개가 모두 설명됐다. 막대만 숨기면 54 × 뷰포트 너비만큼 줄었다. 목적지 배경을 안전 영역 뒤까지 그리면 전체 화면 차이는 436픽셀이었다. 목적지·인수·실제 이동 순서는 고정했다. [두 너비와 역개입](../../experiments/style-wrapper-round2/ios-navigation-cause/README.md)

[390px](../../experiments/style-wrapper-round2/web-layout-plates/evidence/plates/plate-layout.axis-390-x366.png) · [1440px](../../experiments/style-wrapper-round2/web-layout-plates/evidence/plates/plate-layout-axis-1440.png) · [JSON](../../experiments/style-wrapper-round2/web-layout-plates/evidence/results.json)

웹 아카이브 리더는 매핑할 수 없는 최종 선언·선택자·조건의 원본 스타일시트와 위치를 기록한다. 이미지의 플랫폼 전용 기하 정보로 남은 크기와 그리기 연산까지 도달하지 못한 크기도 구별한다. 기존 실측의 그리기 입력은 같다. [PostCSS](../../experiments/wrapper-followup/web/source-sheets.test.mjs)

## 독립 입력으로 확인한 Android·Apple 컨트롤

| 중립 의미 | 원인과 근거 | 실측 영향 | 수정 위치 |
|---|---|---|---|
| Android 인라인·축 배치·텍스트 | 두 그리기 경로가 선언된 텍스트 조각과 간격을 읽었다. View는 ReplacementSpan과 TextView를 쓴다. 좌표 대조군에서 줄의 라벨은 Compose 100×48, View 100×40이었고 너비 90px인 텍스트의 높이는 76·79px이었다. | 두 너비에서 전체 화면 차이는 각각 24·1,159·1,120픽셀이다. 글자 차이 전부를 단일 원인에 귀속할 근거는 아직 없다. | 인라인 자리표시자의 메트릭과 줄 상자를 검증한 뒤 글자 페인트를 조정한다. |
| Android 입력 필드·버튼 | Material TextField와 EditText는 같은 200×80 상자에 서로 다른 장식을 그렸다. 버튼은 원본을 고정하고 중립 계획의 라벨만 바꿔도 그림이 달라졌다. | 필드 15,769픽셀, 버튼 940픽셀. 중립 계획의 입력값만 바꾸면 171픽셀, 버튼 라벨만 바꾸면 160픽셀이 변했다. | 툴킷 장식·최소 크기와 값·라벨·활성화 동작을 각각 검증한다. |
| Android 수정자 순서·상속 색·길이 | 배경과 패딩의 순서를 바꾸면 Compose는 2,448픽셀이 달라졌고 View 설정 순서는 그림에 영향이 없었다. 미지정 CompositionLocal과 View 테마의 기본색이 달랐다. 길이 픽스처는 dp를 적용하기 전에 코드로 너비를 계산한다. | 기본 순서 0픽셀이지만 순서 정보 손실이 확인됐다. 기본색은 320픽셀, 고정 입력 길이는 0픽셀이며 부모 크기 변화를 따르는지는 미검증이다. | 장식 순서와 경계를 보존하고 선언된 기본값·길이의 기준을 추적한다. |
| iOS 컨트롤 외형 | 새 호스트에서는 입력값·힌트·빈 필드의 그림이 양쪽 모두 일치했다. 둘 다 글꼴 17pt와 같은 인셋을 사용했다. 비활성 UIKit 버튼을 기존 구성에서 bordered 구성으로 바꾸자 차이가 1,710→325픽셀로 줄었고, 활성 버튼은 1,879→2,509픽셀로 늘었다. | 원래 필드의 167픽셀 차이는 호스트에 따라 달랐다. XCUITest 탭에서 활성 컨트롤은 각각 1번, 비활성 컨트롤은 0번 실행됐다. | 페인트 원인은 호스트·구성으로 좁히고 활성화는 실제 입력으로 따로 검증한다. |
| macOS 버튼 | SwiftUI 41.5pt와 NSButton 42pt의 어두운 글자 픽셀 수는 각각 222개였다. AppKit의 등록 라벨만 바꿀 때 SwiftUI 그림이 유지됐다. | 각 너비에서 활성 230픽셀, 비활성 151픽셀이 달랐다. 이전 카운터 대조군에는 라벨 픽셀이 없었다. | 라벨·활성화 필드를 보존하고 베젤 크기·글자 배치를 네이티브 페인트로 기록한다. |

[Android 소스와 계획](../../experiments/style-wrapper-round2/android-field-independent/README.md) · [iOS 컨트롤](../../experiments/style-wrapper-round2/ios-control-causes/README.md) · [macOS 라벨](../../experiments/style-wrapper-round2/macos-button-label/README.md)
