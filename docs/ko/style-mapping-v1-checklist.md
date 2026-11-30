# 프로젝트 비종속 스타일 매핑 기반 v1

[English](../en/style-mapping-v1-checklist.md) · [简体中文](../zh-CN/style-mapping-v1-checklist.md) · [한국어](../ko/style-mapping-v1-checklist.md)

네 플랫폼의 v1 픽스처 64칸을 모두 검증했다. 33칸은 검증 조건에서 통과했고, 31칸은 시각적 또는 의미적 손실을 확인했다.

- [x] 웹·iOS·Android·macOS에서 의미 16개의 읽기·그리기·손실 규칙을 등록했다. 툴킷 7개가 레지스트리를 공유한다. JSON 데이터만 추가해 플랫폼 열이나 웹뷰 별칭을 로드할 수 있다. Boat에서 레지스트리 테스트 7/7이 통과했다. [레지스트리](../../experiments/platform-style-rules/README.md)
- [x] 두 너비에서 독립 픽셀 픽스처 64칸을 검증했다. 웹·iOS·Android·macOS 각각 16/16이다. 마지막 칸인 Android 비지연 Grid는 M1 Robolectric Canvas에서 두 너비 모두 1,944픽셀 차이가 났다. [Grid](../../experiments/style-wrapper-round2/android-grid-source/evidence/results.json)
- [x] 재사용 규칙의 프로젝트 전용 분기·경로·픽스처 의존성을 점검했다. M1에서 관리 대상 검사 15개와 자체 테스트 5개가 통과했다. 점검한 재사용 매핑 파일 40개에서 위반은 0건이었다. [M1 검사 결과](../../experiments/style-wrapper-round2/android-grid-source/evidence/independence.json) [프로젝트 비종속 검사](../../experiments/platform-style-rules/independence-audit.md) 커밋 `03ebc6f`의 소스로 재검증했을 때는 재사용 파일 39개에서 위반 0건이었다. 작업 트리 검사에는 미추적 파일 `field-shapes/read.mjs`도 포함됐다. [커밋 기준 검사](../../experiments/platform-style-rules/evidence/independence-03ebc6f.json)
- [x] 연구 레지스트리에서 WinUI·WPF·GTK·GPUI의 의미 16개 매핑을 활성화했다. Electron·Tauri의 문서 영역은 웹 규칙을 재사용한다. Boat에서 레지스트리 테스트 7개, 비종속성 검사 테스트 5개, 검사 항목 15개가 통과했다. 네이티브 그리기 연산 4개는 미지원 진단을 반환한다. 네이티브 픽셀 검증은 남아 있다. [데스크톱 검증](../../experiments/platform-style-rules/evidence/desktop-activation.md) GTK 4.14.5에서는 두 너비와 두 배율에서 그리드를 네이티브로 캡처했다. GTK 4.24.1에서도 두 너비와 두 배율에서 네이티브 `layout.grid` 검증을 통과했다. 원본과 변환 결과 PNG 4쌍이 바이트 단위로 일치했다. 다른 데스크톱 항목은 별도 검증 대상이다. [목표 버전 검증](../../experiments/style-wrapper-round2/gtk-grid-pinned/README.md) [그리드 근거](../../experiments/style-wrapper-round2/gtk-grid-native/README.md)
  GTK 4.24.1의 세로 `flow.block` 사례도 두 너비와 두 배율에서 통과했다. [블록 흐름](../../experiments/style-wrapper-round2/gtk-flow-block/README.md)
  LTR `flow.inline`의 자식 앵커는 두 너비와 두 배율에서 통과했다. X11 루트 창에서 직접 읽은 16프레임 모두 GSK 스냅샷과 일치했다. [인라인 앵커](../../experiments/style-wrapper-round2/gtk-flow-inline/README.md)
  RTL 사례에서는 앵커를 논리 순서의 끝으로 옮기자 두 너비와 두 배율에서 위젯이 왼쪽으로 54 논리 픽셀 이동했다. X11 판독값 16개가 각각 GSK 스냅샷과 일치했다. 물리 패널 출력은 미측정이다. [RTL 근거](../../experiments/style-wrapper-round2/gtk-flow-inline-rtl/README.md)
  GTK `layout.axis` 사례에서 가로 배치가 보존됐다. 축만 세로로 바꾸자 상자 크기가 132×28에서 56×82 논리 픽셀로 바뀌었다. GTK 전용 `homogeneous` 필드를 복원하자 각 자식에 배정한 너비가 다시 같아졌다. 28프레임 모두 X11 판독값과 GSK 스냅샷이 일치했다. [축 검증 근거](../../experiments/style-wrapper-round2/gtk-layout-axis/README.md)
  GTK `layout.overlay` · 자식의 그리기 순서만 바꾸면 할당 좌표는 같고 36×30 겹침 영역만 달라졌다. 큰 자식을 크기 계산에 포함하면 GTK의 자연 크기가 120×80에서 180×104로 커졌다. X11 판독값 36개가 GSK 스냅샷과 일치했다. 클리핑과 물리 디스플레이 출력은 미측정이다. [겹침 배치 근거](../../experiments/style-wrapper-round2/gtk-layout-overlay/README.md)
  GTK `text.run` 사례는 한 줄 라틴·히브리 혼합 레이블을 재현했다. 이 문자열에서는 Pango의 언어가 en-us에서 fr로 바뀌어도 픽셀은 같았다. X11 판독값 48개 모두 GSK와 일치했다. 개별 글리프 ID와 물리 패널 출력은 미확인이다. [텍스트 실측 근거](../../experiments/style-wrapper-round2/gtk-text-run/README.md)
  GTK `image.fit`은 contain과 scale-down 원본을 재현했다. 192×144 영역에서 scale-down은 64×96 세로 이미지의 원래 크기를 유지했고, contain은 96×144로 확대했다. 48프레임 모두 X11 판독값과 GSK 스냅샷이 정확히 일치했다. 물리 디스플레이 출력은 미측정이다. [이미지 맞춤 실측](../../experiments/style-wrapper-round2/gtk-image-fit/README.md)
  GTK `control.edit`은 포커스가 없는 입력란에서 값이 있는 상태와 빈 상태를 재현했다. 안내 문구를 바꾸자 빈 입력란에서만 표시가 달라졌다. 52프레임 모두 X11 판독값과 GSK 스냅샷이 일치했다. 실제 키 입력·IME·물리 디스플레이 출력은 미측정이다. [입력란 실측](../../experiments/style-wrapper-round2/gtk-control-edit/README.md)
  GTK `control.action`은 원본 GtkButton의 모습과 연결된 액션을 재현했다. 40프레임 모두 X11 판독값과 GSK 스냅샷이 일치했다. 프로그램에서 버튼을 활성화하자 위젯만 비활성화한 경우에는 액션이 한 번 실행됐고, 액션 자체를 비활성화한 경우에는 실행되지 않았다. 두 경우 모두 `clicked` 신호가 발생했다. 물리 디스플레이 출력과 실제 포인터·키보드 입력은 미측정이다. [버튼 액션 실측](../../experiments/style-wrapper-round2/gtk-control-action/README.md)
  GTK `list.items`은 보이는 네 행을 재현했다. 가운데 두 항목을 맞바꾸자 각 행의 픽셀이 정확히 40논리 픽셀 이동했고 첫 행과 마지막 행은 그대로였다. 28프레임 모두 X11 판독값과 GSK 스냅샷이 일치했다. 화면 밖 행 재사용과 물리 디스플레이 출력은 미측정이다. [목록 실측](../../experiments/style-wrapper-round2/gtk-list-items/README.md)
- [x] 전체·라우트·중립 필드 단위 갱신을 동일 입력에서 비교했다. 세 방식에서 80개 조합을 모두 측정했다. 66ms 이내 화면 반영은 전체 12/80, 라우트 14/80, 중립 필드 15/80이었다. 모델 일치까지 요구하면 각각 2/80, 4/80, 5/80이다. admin 감시 모델은 캐시된 파일의 import 검사를 건너뛰면서 진단 4개를 잃었다. 같은 입력에서 import 검사를 다시 실행하면 4개가 모두 복원됐다. [대조 실험](../../experiments/style-wrapper-round2/invalidation-admin-cause/README.md) Astro 비교에는 편집 전 소스 상태를 썼고, 라우트 방식은 고정 버전의 파일 의존 관계를 따랐다. 선택적 갱신 비교 160건 중 84건에서 호출 직전 기록이 예상 컴포넌트와 일치했다. 별도 계측에서 160건 모두 실제 렌더러 반환을 기록했다. 반환 대상 카드 집합은 119건에서 일치했고, 예상 카드마다 정확히 한 번 반환하고 모델도 일치한 경우는 83건이었다. 중립 필드 방식의 속도 이점은 입증되지 않았다. [렌더러 직접 계측](../../experiments/style-wrapper-round2/invalidation-renderer-entry/README.md) [재렌더 검증](../../experiments/style-wrapper-round2/invalidation-render-audit/README.md) [동일 입력 비교](../../experiments/style-wrapper-round2/invalidation-workloads/README.md#four-workload-interpretation)

## 픽셀 검증표

P는 픽스처 통과, L은 확인된 시각적 또는 의미적 손실, —는 비교 캡처 미측정이다. 수치는 논리 너비 390·1440 순서로, 전체 화면에서 RGB 채널 최대 차이가 20을 넘은 픽셀 수다. L 0/0은 기본 그림이 일치하고 별도 소스 또는 동작 대조군이 정보 손실을 드러낸 경우다. 픽셀 수는 각 플랫폼의 캡처 배율을 기준으로 읽는다.

| ID | Web (390/1440) | iOS | Android | macOS |
|---|---|---|---|---|
| flow.block | L 3200/3200 | P 0/0 | P 0/0 | P 0/0 |
| flow.inline | P 0/0 | L 3145/3145 | L 24/24 | L 381/381 |
| layout.axis | L 386/4557 | P 0/0 | L 1159/1159 | P 0/0 |
| layout.grid | P 0/0 | P 0/0 | L 1944/1944 | P 0/0 |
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
| Android | Boat and M1 Pro, Robolectric SDK 33 네이티브 소프트웨어 Canvas. Compose는 고정한 원본, View는 중립 계획을 읽는다. 클립을 소유 요소에 적용하면 잘린 672픽셀이 복원되고 중첩 경계 바깥의 80픽셀도 제어된다. M1에서 비지연 Grid의 행 병합 값을 보존하면 각 너비에서 1,944픽셀 차이가 0이 된다. | [독립 검증 12개 행](../../experiments/style-wrapper-round2/android-field-independent/README.md) · [클리핑](../../experiments/style-wrapper-round2/android-clip-isolation/README.md) · [목록·이동](../../experiments/style-wrapper-round2/android-list-nav-independent/README.md) · [Grid](../../experiments/style-wrapper-round2/android-grid-source/README.md) |
| macOS | M1 Pro, macOS 26.5.2. 오프스크린 픽스처는 배율 1, 실제 창에서 캡처한 컨트롤은 배율 2다. 버튼 글자 안의 어두운 픽셀은 양쪽 모두 222개였고, 글자 위치가 물리 1픽셀 어긋나 전체 차이는 230픽셀이었다. 중립 계획의 라벨만 바꾸자 SwiftUI 해시는 유지되고 AppKit만 바뀌었다. | [매트릭스](../../experiments/style-wrapper-round2/macos/README.md) · [창 전체 캡처](../../experiments/style-wrapper-round2/macos-hosted/full-frame/README.md) · [버튼](../../experiments/style-wrapper-round2/macos-button-label/README.md) · [이미지](../../experiments/style-wrapper-round2/macos-image-orientation/README.md) · [컨텍스트](../../experiments/style-wrapper-round2/macos-context/README.md) |

이전 Linux 빌드의 compile SDK는 34였다. 별도 지연 Grid 대조군에서는 각 너비에서 972픽셀이 달랐다. 위 비지연 Grid 결과는 M1의 compile SDK 37.1과 SDK 33 네이티브 Canvas로 측정했다. [M1](../../experiments/style-wrapper-round2/android-grid-source/evidence/host.txt) · [Linux](../../experiments/style-wrapper-round2/android-grid-source/evidence/linux-sdk34/gradle.txt)

[원인과 수정 위치](style-loss-causes.md) · [영문·한국어 표와 측정 기록 검증](../../experiments/style-wrapper-round2/checklist.mjs)
