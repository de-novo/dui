# 프로젝트 비종속 스타일 매핑 기반 v1

[English](../en/style-mapping-v1-checklist.md) · [简体中文](../zh-CN/style-mapping-v1-checklist.md) · [한국어](../ko/style-mapping-v1-checklist.md)

v1의 세 가지 기준은 중립 의미 16개와 플랫폼 4개를 대상으로 한다. 64칸 중 33칸은 검증한 조건에서 통과했고 30칸은 픽셀이나 의미 손실을 확인했다. 1칸은 비교 캡처가 없다. 손실의 근거가 있는 칸도 픽스처 검증 범위에 포함한다.

- [x] 웹·iOS·Android·macOS에서 의미 16개의 읽기·그리기·손실 규칙을 등록했다. 툴킷 7개가 레지스트리를 공유한다. JSON 데이터만 추가해 플랫폼 열이나 웹뷰 별칭을 로드할 수 있다. Boat에서 레지스트리 테스트 7/7이 통과했다. [레지스트리](../../experiments/platform-style-rules/README.md)
- [ ] 두 너비에서 독립 픽셀 픽스처 64칸을 검증한다. 웹 16/16, iOS 16/16, Android 15/16, macOS 16/16. Android 비지연 Grid는 기존 조건 9개, 행 병합을 보존하는 View 대조군 2개, 자식 너비를 고정한 열 병합 대조군 2개를 준비했다. 두 뷰포트의 Robolectric Canvas 픽셀 검증이 남았고 에뮬레이터 캡처는 보류한다. [Grid 빌드 기록](../../experiments/style-wrapper-round2/android-grid-source/evidence/blocker.json)
- [x] 재사용 규칙의 프로젝트 전용 분기·경로·픽스처 의존성을 점검했다. Boat에서 관리 대상 검사 15/15와 검사기 자체 테스트 5개가 통과했다. 문서에 검사 범위와 사각지대를 기록했다. [프로젝트 비종속 검사](../../experiments/platform-style-rules/independence-audit.md)
- [ ] 네 플랫폼 검증 후 Windows·GTK·GPUI 데이터를 활성화하고 확인한다. Electron·Tauri의 문서 영역은 웹 규칙을 재사용한다. [준비한 플랫폼 열](../../experiments/platform-style-rules/platforms/next)
- [ ] 동일 입력에서 전체·라우트 단위·중립 필드 단위 갱신을 비교한다. 과거 라우트 기준선은 80건 중 45건이 66ms 이내였다. 래퍼 적용 후 통과 건수는 아직 측정하지 않았다. [실험 절차](style-wrapper-study.md)

## 픽셀 검증표

P는 픽스처 통과, L은 확인된 시각적 또는 의미적 손실, —는 비교 캡처 미측정이다. 수치는 논리 너비 390·1440 순서로, 전체 화면에서 RGB 채널 최대 차이가 20을 넘은 픽셀 수다. L 0/0은 기본 그림이 일치하고 별도 소스 또는 동작 대조군이 정보 손실을 드러낸 경우다. 픽셀 수는 각 플랫폼의 캡처 배율을 기준으로 읽는다.

| ID | Web (390/1440) | iOS | Android | macOS |
|---|---|---|---|---|
| flow.block | L 3200/3200 | P 0/0 | P 0/0 | P 0/0 |
| flow.inline | P 0/0 | L 3145/3145 | L 24/24 | L 381/381 |
| layout.axis | L 386/4557 | P 0/0 | L 1159/1159 | P 0/0 |
| layout.grid | P 0/0 | P 0/0 | — | P 0/0 |
| layout.overlay | P 0/0 | P 0/0 | P 0/0 | P 0/0 |
| text.run | P 0/0 | L 778/778 | L 1120/1120 | L 337/337 |
| image.fit | P 0/0 | L 24/24 | P 0/0 | L 12/12 |
| control.edit | P 0/0 | L 167/167 | L 15769/15769 | L 2465/2465 |
| control.action | L 836/836 | L 1710/1710 | L 940/940 | L 230/230 |
| list.items | P 0/0 | L 1397/1397 | P 0/0 | L 24440/24440 |
| scroll.axis | L 4320/4320 | P 0/0 | P 0/0 | P 0/0 |
| navigation.destination | L 623/623 | L 46951/216151 | L 224/224 | L 59052/59052 |
| style.winner | P 0/0 | P 0/0 | L 0/0 | L 2100/2100 |
| style.default | P 0/0 | P 0/0 | L 320/320 | P 0/0 |
| length.resolve | L 0/0 | P 0/0 | L 0/0 | P 0/0 |
| paint.order | P 0/0 | P 0/0 | P 0/0 | P 0/0 |

## 플랫폼별 근거

| 플랫폼 | 대조군으로 확인한 범위 | 캡처와 기록 |
|---|---|---|
| 웹 | Boat의 Chrome 151, DPR 1. 종횡비가 다른 이미지 3개로 맞춤 방식 5개를 구분했다. 두 너비의 30개 재생이 정답과 일치했고 열 가지 방식 쌍이 모두 구별됐다. 좁은 flex 행은 고정 크롭 밖에서만 386픽셀이 어긋났다. | [이미지 맞춤](../../experiments/style-wrapper-round2/fit/README.md) · [텍스트·CSS](../../experiments/style-wrapper-round2/web-context-replay/README.md) · [입력](../../experiments/style-wrapper-round2/web-registered-input/README.md) · [버튼·링크](../../experiments/style-wrapper-round2/web-registered-actions/README.md) · [전체 레이아웃](../../experiments/style-wrapper-round2/web-layout-plates/README.md) |
| iOS | M1 Pro, iPhone 17 시뮬레이터, iOS 26.5, 배율 1. 별도 호스트에서 입력 필드를 그리면 차이는 0이었고 기존 매트릭스에서는 167픽셀이었다. 내비게이션의 116pt 흰 띠는 안전 영역 62pt와 바 54pt로 나뉜다. | [매트릭스](../../experiments/style-wrapper-round2/ios/README.md) · [인라인 텍스트](../../experiments/style-wrapper-round2/ios-inline/README.md) · [버튼·필드](../../experiments/style-wrapper-round2/ios-control-causes/README.md) · [내비게이션](../../experiments/style-wrapper-round2/ios-navigation-cause/README.md) |
| Android | Boat, Robolectric SDK 33 네이티브 소프트웨어 Canvas. Compose는 고정한 원본, View는 중립 계획을 읽는다. 클립을 소유 요소에 적용하면 잘린 672픽셀이 복원되고 중첩 경계 바깥의 80픽셀도 제어된다. 비지연 Grid는 행 병합 손실이 확인됐고 정답 비트맵이 없다. | [독립 검증 12개 행](../../experiments/style-wrapper-round2/android-field-independent/README.md) · [클리핑](../../experiments/style-wrapper-round2/android-clip-isolation/README.md) · [목록·이동](../../experiments/style-wrapper-round2/android-list-nav-independent/README.md) · [Grid](../../experiments/style-wrapper-round2/android-grid-source/README.md) |
| macOS | M1 Pro, macOS 26.5.2. 오프스크린 픽스처는 배율 1, 실제 창에서 캡처한 컨트롤은 배율 2다. 버튼 글자 안의 어두운 픽셀은 양쪽 모두 222개였고, 글자 위치가 물리 1픽셀 어긋나 전체 차이는 230픽셀이었다. 중립 계획의 라벨만 바꾸자 SwiftUI 해시는 유지되고 AppKit만 바뀌었다. | [매트릭스](../../experiments/style-wrapper-round2/macos/README.md) · [창 전체 캡처](../../experiments/style-wrapper-round2/macos-hosted/full-frame/README.md) · [버튼](../../experiments/style-wrapper-round2/macos-button-label/README.md) · [이미지](../../experiments/style-wrapper-round2/macos-image-orientation/README.md) · [컨텍스트](../../experiments/style-wrapper-round2/macos-context/README.md) |

측정한 Linux 호스트에는 compile SDK 34가 있었다. Compose foundation-layout 1.13.0은 SDK 37.1이 필요하다. AGP 9.1.1은 정상 적용됐고 SDK 조회에서 빌드가 멈췄다. 지연 그리드 대조군은 양쪽 너비에서 972픽셀이 어긋났으며 소스 연산이 다르다. [빌드 출력](../../experiments/style-wrapper-round2/android-grid-source/evidence/gradle.txt)

[원인과 수정 위치](style-loss-causes.md) · [영문·한국어 표와 측정 기록 검증](../../experiments/style-wrapper-round2/checklist.mjs)
