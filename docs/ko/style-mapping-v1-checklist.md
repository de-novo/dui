# 프로젝트 비종속 스타일 매핑 기반 v1

[English](../en/style-mapping-v1-checklist.md) · [简体中文](../zh-CN/style-mapping-v1-checklist.md) · [한국어](../ko/style-mapping-v1-checklist.md)

Astra 6.2가 판정하며 Grok 4.7 Fast가 조사와 실측을 수행한다. v1은 네 플랫폼에서 아래 세 관문을 모두 충족하면 완료다.

- [x] 새 플랫폼 열과 웹뷰 별칭을 데이터만으로 등록하는 테스트가 Boat에서 통과했다.
- [x] 웹·iOS·Android·macOS에서 중립 의미 16개마다 읽기·그리기·손실을 등록했다. 데이터로 불러오는 툴킷 열은 일곱 개다. Boat에서 웹뷰 별칭과 지원되지 않는 그리기의 원본 위치 진단을 포함한 레지스트리 테스트가 6/6 통과했다. [레지스트리 테스트](../../experiments/platform-style-rules/registry.test.mjs)
- [ ] 64칸 모두 독립 정답·후보·반복 정답·차이를 드러내는 대조군을 연결한다. 두 너비에서 정답 대비 차이가 반복 편차 이내면 통과다. 초과하면 해당 행·플랫폼·원본 표현·측정 차이를 손실로 기록한다. 양성 화면이 비거나 없을 때, 또는 음성 대조군이 구별되지 않을 때 보류한다. 빈 목록을 의도한 대조군은 항목이 있는 정답과 구별되면 유효하다.
- [x] 재사용 규칙과 일반 픽스처 전수 점검 및 자동 검사에서 프로젝트 전용 규칙 0개를 확인한다. 검사한 버전에서 Boat 목록·동작 검사 15건과 검사기 자체 테스트 5건이 모두 통과했다. 위반·누락은 0건이었고 프로젝트·픽스처 식별자를 주입한 대조군은 거부됐다. 소스를 추가하면 다시 실행한다. [검사 범위와 한계](../../experiments/platform-style-rules/independence-audit.md#reproducible-inventory-on-the-native-matrix-revision)
- [ ] v1 완료 뒤 Windows·Linux·GPUI 열을 검증한다. 이후 변경 카드만 갱신되는지와 66ms 통과율을 짝지어 측정한다.

## 픽셀 근거 현황

P는 래퍼 픽스처 통과, L은 실측 또는 소스로 확인한 래퍼 손실, C는 캡처한 대조군, —는 짝지은 근거 대기다. C 옆 숫자는 기존 카드·대체 연산·부분 정답에서 관측한 픽셀 차이다. 각 근거 문서에 해당 조건을 적었다. 숫자는 390/1440 전체 화면에서 RGB 채널 차이가 20을 넘은 픽셀 수다. 기록한 웹·Android 쌍의 반복 정답 편차는 두 너비 모두 0이었다. Android는 Robolectric SDK 33 native Canvas를 사용했다. 일반 픽스처 재생기는 연산 이름을 받고, 별도 오버레이 실험은 클리핑 정책을 읽는다. 웹 오버레이 오차를 고친 필드는 length.resolve의 부모 마진이었다.

| ID | Web (390/1440) | iOS | Android | macOS |
|---|---|---|---|---|
| flow.block | L 3200/3200 | P 0/0 | C 0/0 | P 0/0 |
| flow.inline | P 0/0 | L 3145/3145 | C 70/70 | L 381/381 |
| layout.axis | L 386/4557 | P 0/0 | C 0/0 | P 0/0 |
| layout.grid | P 0/0 | P 0/0 | C 972/972 | P 0/0 |
| layout.overlay | P 0/0 | P 0/0 | P 0/0 | P 0/0 |
| text.run | P 0/0 | L 778/778 | C 0/0 | L 337/337 |
| image.fit | P 0/0 | L 24/24 | C 0/0 | L 12/12 |
| control.edit | P 0/0 | L 167/167 | C 249/249 | L 2465/2465 |
| control.action | L 836/836 | L 1710/1710 | C 321/321 | C 0/0 |
| list.items | P 0/0 | L 1397/1397 | P 0/0 | L 24440/24440 |
| scroll.axis | L 4320/4320 | P 0/0 | C 0/0 | P 0/0 |
| navigation.destination | L 623/623 | L 46951/216151 | L 224/224 | L 59052/59052 |
| style.winner | P 0/0 | P 0/0 | C 0/0 | L 2100/2100 |
| style.default | P 0/0 | P 0/0 | C 320/320 | P 0/0 |
| length.resolve | L 0/0 | P 0/0 | C 0/0 | P 0/0 |
| paint.order | P 0/0 | P 0/0 | C 0/0 | P 0/0 |

[Web](../../experiments/wrapper-followup/web-measure/evidence/results.json) · [image.fit](../../experiments/wrapper-followup/image-recheck/results.json) · [iOS](../../experiments/wrapper-followup/ios/README.md) · [Android](../../experiments/wrapper-followup/android/README.md) · [Registry](../../experiments/platform-style-rules/README.md)

## 웹 이미지 맞춤 검증

다섯 맞춤 모드·PNG 세 개·두 너비를 조합한 30건에서 아카이브 재생과 Chrome 정답이 일치했다. 열 가지 모드 쌍은 각각 하나 이상의 입력에서 구별됐다. 16×4 표에서는 웹 한 칸으로 센다. 처음 웹 비교에서 열두 행은 기존 카드를 그대로 그린 대조군이었다. 그 픽셀로는 래퍼가 가져온 개선 폭을 추정할 수 없다. [390px](../../experiments/style-wrapper-round2/fit/plate-paired-390.png) · [1440px](../../experiments/style-wrapper-round2/fit/plate-paired-1440.png) · [JSON](../../experiments/style-wrapper-round2/fit/results.json)


앞선 웹 비교의 픽셀 결과는 일치 9행, 차이 7행이었다. 네 플랫폼의 완료 판정에서는 해당 중립 의미를 실제로 재생한 칸을 센다. [실측 근거와 원인](style-loss-causes.md) · [Android 비교](../../experiments/style-wrapper-round2/android/README.md) · [양쪽 표 검산](../../experiments/style-wrapper-round2/checklist.mjs)

## 네이티브 클리핑과 macOS 측정 범위

Android 오버레이는 SDK 33 소프트웨어 Canvas에서 그린 세 경우 모두 통과했다. 뷰포트 크기의 래퍼는 Android 루트의 경계를 유지했다. 컨테이너가 자신의 경계를 적용하면 음수 원점에서 사라졌던 672픽셀이 복원됐고, 중첩 경계 사이에 보여야 할 592픽셀도 보존됐다. 그룹 단위와 자식 단위 클리핑의 결과는 같았다. 해석할 수 없는 수식자는 미해결로 남는다. [390px](../../experiments/style-wrapper-round2/android-clip-isolation/evidence/plate-clip-390.png) · [1440px](../../experiments/style-wrapper-round2/android-clip-isolation/evidence/plate-clip-1440.png)

macOS 정답은 작성한 선언을, AppKit 후보는 중립 필드를 읽었다. 오프스크린에서 기하 배치 다섯 행이 두 너비 모두 통과했다. 표의 텍스트·이미지·수식자 행에는 첫 측정 사례를 적었다. RTL 인라인 텍스트는 392픽셀, 다른 문자열은 498픽셀, fill은 348픽셀, 수식자 역순은 1,080픽셀이 달랐다. 포인트 고정 너비와 계산이 끝난 색은 일치했다. 비율 너비 자식과 스크롤 정답은 양성 비교에 필요한 그림을 얻지 못했다. 입력·버튼·목록·목적지는 이 캡처에서 상태값만 검증했다. [방법과 전체 사례](../../experiments/style-wrapper-round2/macos/README.md) · [390px 이미지 방향](../../experiments/style-wrapper-round2/macos/evidence/plate-image.fit-390.png) · [1440px 수식자 순서](../../experiments/style-wrapper-round2/macos/evidence/plate-style.winner-1440.png)

M1 Pro의 iPhone 17 시뮬레이터(iOS 26.5)에서 72개 사례·뷰포트 쌍 모두 양쪽 반복 캡처가 일치했다. UIKit은 cover에서 일치했고 contain에서는 가장자리 24픽셀이 달랐다. 이동 행은 목적지를 연 뒤의 수치다. 인라인 행은 이어 붙인 텍스트로 선언했지만 양쪽 모두 스택으로 그렸으므로 232픽셀 차이를 대조군으로 기록했다. 독립성 검사에서 정답 입력을 고정한 채 후보의 기본값 정책만 바꾸면 1,152픽셀, 길이 단위만 바꾸면 640픽셀이 달라졌다. 이 의도적인 차이는 손실 건수에서 제외했다. [iOS 소스·측정 방법·비교판 32장](../../experiments/style-wrapper-round2/ios/README.md)

웹 입력 시제품은 저장된 값을 모델의 상자에 그려 전체 화면 차이가 0이었다. 값을 비우면 141픽셀이 달라졌다. 이 시제품은 별도 필드 객체를 사용했다. 웹 배치 다섯 행의 시제품은 지정 영역을 비교하고 후보의 반복 캡처를 측정했다. 둘 다 다음 레지스트리 비교의 대조군으로 사용한다. [입력](../../experiments/style-wrapper-round2/web-form/README.md) · [배치](../../experiments/style-wrapper-round2/web-layout-controls/README.md)

`node experiments/style-wrapper-round2/checklist.mjs --evidence`를 실행하면 두 언어의 판정과 전체 화면 차이를 측정 파일과 대조한다.

파일 출처를 고정한 웹 재생에서 텍스트·목록·오버레이·기본값·길이는 레지스트리를 거쳐 그려졌고 다섯 행 모두 두 너비에서 반복 정답과 일치했다. 8em 너비의 중립 필드에는 백분율과 같은 containing 기준이 기록됐다. 실제 기준은 해당 요소의 계산된 글꼴 크기다. CSS를 내보내면 브라우저가 값을 계산해 이 차이가 가려지므로 표에 L과 픽셀 차이 0을 함께 적었다. 입력의 값·안내 문구·활성 여부를 후보에서만 바꾸면 각각 111·139·403픽셀이 달라졌고, 각 상태에 대응하는 독립 정답과 일치했다. [웹 다섯 행](../../experiments/style-wrapper-round2/web-context-replay/README.md) · [입력 비교판과 필드 대조군](../../experiments/style-wrapper-round2/web-registered-input/README.md)

iOS에서 실제 단일 SwiftUI Text와 UILabel.attributedText는 LTR 순서 사례에서 일치했고 RTL은 3,145픽셀, 줄바꿈은 867픽셀이 달랐다. macOS에서 기본색 정책만 바꾸면 720픽셀, 부모 비율 제약만 고정 포인트로 바꾸면 800픽셀이 달라졌다. 두 정답 이미지는 그대로였다. 부모와의 관계가 없는 백분율에는 미해결 진단이 남았다. [iOS 인라인](../../experiments/style-wrapper-round2/ios-inline/README.md) · [macOS 상속·부모 크기](../../experiments/style-wrapper-round2/macos-context/README.md)

AndroidX 목록 식별자와 뒤로 가기 경로를 두 너비에서 확인했다. 이 대조군에서는 Compose와 View가 같은 하위 계획을 읽었다. 목적지 표식 영역은 224픽셀이 달랐다. 별도 프레임버퍼 실험에서는 Boat의 KVM이 열렸지만 해당 SDK의 라이선스가 수락되지 않아 sdkmanager가 에뮬레이터 설치를 건너뛰었다. [목록·이동](../../experiments/style-wrapper-round2/android-list-navigation/README.md) · [에뮬레이터 환경](../../experiments/style-wrapper-round2/android-framebuffer/README.md)

웹 배치 다섯 행에서 전체 화면을 비교했다. 중립 표가 블록 마진, flex 크기·정렬, 축별 overflow를 잃었다. 390 화면에서 360px 크롭은 flex 아이콘 전체를 놓쳤다. 선언을 추가한 후보는 두 너비에서 세 행을 모두 복원했다. 표의 점수는 현재 등록된 필드로 그린 결과다. [390px](../../experiments/style-wrapper-round2/web-layout-plates/evidence/plates/plate-layout.axis-390-x366.png) · [1440px](../../experiments/style-wrapper-round2/web-layout-plates/evidence/plates/plate-layout-axis-1440.png) · [JSON](../../experiments/style-wrapper-round2/web-layout-plates/evidence/results.json)

웹 16개 행에서 등록된 래퍼 경로를 검증했다. 10개가 통과했고 6개에는 확인된 손실이 있다. 비활성 플래그를 보존하자 버튼 클릭이 차단됐고 전체 화면 차이는 960픽셀에서 836픽셀로 줄었다. 링크는 선언된 두 목적지를 전달했다. href만 복원했을 때 바뀐 픽셀은 0개였고 12px 마진 누락으로 623픽셀 차이가 남았다. 두 정답의 반복 편차는 0이었다. 별도 시제품에서 기본 컨트롤 크기와 마진을 복원한 결과는 이 표의 등록 경로와 구별해 기록했다. [390px](../../experiments/style-wrapper-round2/web-registered-actions/evidence/plate-390.png) · [1440px](../../experiments/style-wrapper-round2/web-registered-actions/evidence/plate-1440.png)

AndroidX 독립 재생에서 Compose는 원본을, View 목록과 Fragment는 중립 계획을 읽었다. 양쪽 너비 모두 목록의 다섯 단계가 일치했고 View 키만 바꾸면 크롭 3,000픽셀이 달라졌다. 이동 후 화면은 방문 기록 검증을 통과했고 전체 화면에서 224픽셀이 달랐다. Compose는 16px 표식을 원점에 그렸고 View는 양축에 4px 마진을 적용했다. 초기 및 뒤로 가기 화면은 512픽셀이 달랐다. Robolectric 소프트웨어 Canvas로 측정했다. [390px](../../experiments/style-wrapper-round2/android-list-nav-independent/evidence/plate-nav-390.png) · [1440px](../../experiments/style-wrapper-round2/android-list-nav-independent/evidence/plate-nav-1440.png) · [JSON](../../experiments/style-wrapper-round2/android-list-nav-independent/evidence/stats.json)

macOS 이미지 실험에서는 캡처 방식의 오차를 분리했다. CGContext를 수동으로 순회하면 빨간 표식이 y=16에서 y=34로 옮겨졌다. NSImageView.cacheDisplay는 세 이미지 표현 모두 y=16에 그렸다. 고유 크기에서는 전체 화면이 일치했고 늘여 그릴 때에는 두 너비 모두 12픽셀 차이가 남았다. 표에는 남은 손실을 기록했다. [390px](../../experiments/style-wrapper-round2/macos-image-orientation/evidence/plate-frame-390.png) · [1440px](../../experiments/style-wrapper-round2/macos-image-orientation/evidence/plate-frame-1440.png)

macOS 창 측정 행은 논리 너비 390·1440에서 실제 2배 래스터(780×1688, 2880×1840)를 채점했다. 전체 화면 차이는 크롭 안에만 있었고 반복 편차는 0이었다. 스크롤 전후 내용은 일치했다. 텍스트 편집과 목록 키는 동작했으며 컨트롤 모양과 행 여백에서 차이가 났다. AppKit 목적지에는 인수 표식이 없었다. 버튼은 카운터가 바뀌었지만 양쪽 버튼 영역이 비어 있어 동작 대조군으로 기록했다. [390px](../../experiments/style-wrapper-round2/macos-hosted/full-frame/plate-full-390.png) · [1440px](../../experiments/style-wrapper-round2/macos-hosted/full-frame/plate-full-1440.png)

별도 길이 픽스처에서 width:2em은 자식의 10px 글꼴을 따라 20px, font-size:2em은 부모의 16px 글꼴을 따라 32px, width:50%는 200px 컨테이너를 따라 100px가 됐다. 기준을 구별한 후보는 두 너비 모두 전체 화면 차이를 7,428픽셀에서 0으로 줄였다. 위 웹 행에는 기존 리더에서 확인한 의미 손실을 기록했다. [390px](../../experiments/style-wrapper-round2/web-length-bases/native-reference/evidence/plate-390.png) · [1440px](../../experiments/style-wrapper-round2/web-length-bases/native-reference/evidence/plate-1440.png)
