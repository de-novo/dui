# 스타일 래퍼 손실의 원인과 수정 지점

[English](../en/style-loss-causes.md) · [简体中文](../zh-CN/style-loss-causes.md) · [한국어](../ko/style-loss-causes.md)

아래 표는 처음 확인할 수 있는 실패 단계와 관측한 결과를 구분한다. 같은 픽셀 수가 나와도 원인이 같다고 가정하지 않는다. 단일 변수를 바꾼 대조 실험이 없는 경우 픽셀 전체를 한 원인에 귀속하지 않는다. 웹 수치는 RGB 채널 차이 20 초과 기준이다. [웹 원자료](../../experiments/wrapper-followup/web-measure/evidence/results.json) · [추출 결과](../../experiments/run39-rule-fixtures/evidence/results.json) · [카드 기본 스타일과 노드 처리](../../apps/canvas/src/features/model/modelDocument.ts)

| 픽스처 | 단계와 원인 | 관측 근거 | 영향 | 수정 지점 또는 판별 실험 |
|---|---|---|---|---|
| 웹 grid | 추출. 고정 트랙과 열 병합이 소실됨 | v1에 span이 없었고 재생 후 병합 상자 폭이 160→108px로 정답과 일치 | 두 너비 모두 래퍼 적용 뒤 오차 0 | 트랙·아이템 span을 출처와 함께 보존 |
| 웹 overlay | 추출→layout. 부모의 물리적 왼쪽 마진이 미해결 | 부모 x=0/28, 자식 x=24/52. 로컬 간격은 양쪽 모두 24 | 잘못된 부모 원점이 자식 전체를 이동 | 부모 margin-left 보존. 자식 offset 유지 |
| 웹 important | 추출·style. 우선순위가 표시된 값을 미해결로 저장 | 기존 카드의 유색 픽셀 0. 레이어·중요도 반영 뒤 배경색과 네 방향 18px 패딩 일치 | 기존 카드 내용이 보이지 않음 | 값과 우선순위를 분리하고 선언 승자를 선택 |
| 웹 image.fit | 추출과 paint 입력이 각각 실패 | 기존 모델에 fit 누락. cover 복원 후에도 정책이 PNG를 막아 0×0. 동일 자산 허용 뒤 32×24 디코딩 | 불일치 1,536→1,669→0px | 선언 보존과 아카이브 자산 재생을 독립 검증 |
| 웹 fit 모드 식별 | 검증 입력의 한계. 두 띠는 자르기와 늘이기 차이를 가릴 수 있음 | 16×16 원본에서 contain과 scale-down이 구별됨. 세 자산에서 모드 10쌍 모두 구별 | 재생 30/30건이 반복 편차 이내. 구별된 맞춤 영역의 최소 차이는 338픽셀 | 원본 크기와 중심을 벗어난 표식, 잘못된 모드 대조군을 보존. [모드별 측정](../../experiments/style-wrapper-round2/fit/README.md) |
| 웹 text.run | style→layout. 카드가 단락 마진을 초기화 | 줄 높이 24, 너비 90, 높이 96 모두 동일. y만 16→0 | 2,808px 불일치. 셰이핑 원인은 입증되지 않음 | 단락 기본 마진만 복원하고 잔차 재측정 |
| 웹 control.edit | 의미 매핑→paint. 입력 요소가 자리표시자로 대체됨 | 모델에는 두 값이 있고 렌더러가 input을 미해결 처리 | 1,332px 불일치, 네이티브 필드 외관 손실 | inert 입력 요소에 값과 포커스 상태를 따로 매핑 |
| 웹 control.action | style→layout. 버튼 글꼴 상속이 후보 원인 | 배경은 일치하나 크기가 46.39×21에서 55.28×25로 변함. 카드에 button 폰트 상속 규칙 존재 | 960px 불일치 | 상속 규칙 하나만 꺼서 고유 크기·잔차 대조 |
| 웹 list.items | style→layout. 목록 위 마진 차이 확인 | margin-top 16/0, padding-left 40/40, 높이 42/42 | 4,583px 불일치. 이 비교로 키 안정성을 판정할 수 없음 | 기본 목록 마진 복원 후 삽입 전후 식별자 별도 확인 |
| 웹 navigation.destination | 추출. 링크의 물리적 오른쪽 마진이 미해결 | 첫 링크 위치·색은 일치. 두 링크의 12px 마진이 미해결 목록에 있음 | 623px 불일치. 마진의 단독 기여도 미확정 | 두 번째 링크의 x와 실제 목적지를 별도로 검증 |
| 웹 style.default | 추출→style. display:initial을 재생하지 못함 | 정답은 inline, 카드는 block. revert 표본은 양쪽 block | 2,352px 불일치 | initial과 revert를 별개 연산으로 보존 |
| 웹 length.resolve | 추출→layout. 루트 폰트 맥락 누락과 vw 미해결 | 390에서 4rem은 80/64px, 10vw는 39/200px. %와 em 표본은 일치 | 390/1440에서 각각 2,832/1,152px 불일치 | 루트 글자 크기와 뷰포트 단위를 각각 복원해 기여도 분리 |
| Android overlay | 의미 매핑→paint. 부모별 자식 클리핑 정책 소실 | Compose와 View의 자식 위치는 (4,2)로 동일. Compose는 720px, 기본 FrameLayout은 교차 영역 48px만 그림 | 672px 손실. 반복 편차 0 | 해당 부모의 clipChildren만 매핑하고 명시적으로 자르는 조상을 포함한 대조군으로 검증 |

Android 근거는 Robolectric native Canvas 측정이다. 이미지 디코딩 대조군은 동일 모델·자산·뷰포트에서 정책만 다르게 적용했다. [Android 위치·잉크 측정](../../experiments/wrapper-followup/android/README.md) · [이미지 대조군](../../experiments/wrapper-followup/image-recheck/results.json)
