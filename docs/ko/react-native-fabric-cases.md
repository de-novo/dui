[English](../en/react-native-fabric-cases.md) | [简体中文](../zh-CN/react-native-fabric-cases.md) | 한국어

# 화면 변화로 확인할 Fabric 필드

[UI 지도](react-native-ui.md) · [Fabric 필드](react-native-fabric-props.md) · [값과 초기화](react-native-fabric-defaults.md) · [사례](react-native-fabric-cases.md)

RN `0.89.1`의 [첫 화면](react-native-screen-cases.md) 검증을 확장한 사례다. 모두 `unverified`다. 로컬 데이터·경로·OS·빌드·크기·밀도·글꼴·방향·테마·시계를 고정한다. 재현마다 한 요소만 바꾼다. 최초 마운트, 해당 키 없이 다른 값만 변경, 명시적 삭제, 재마운트를 비교한다. 초기화 규칙을 판단하기 전에 래퍼 출력과 네이티브에 전달된 입력을 잡는다.

<a id="rn163"></a>

## RN163 · 스위치 값과 색

[스위치 두 개](react-native-switch.md#ownership)에서 `on-off-initial-off`만 누른다. 해당 라벨이 바뀌고 이웃 스위치가 켜진 채인지 확인한다. 별도 제어 사례에서 변경 거부, 비활성화, 색 변경을 각각 확인한다. Android의 [`enabled`, `on`, `trackTintColor`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L243)와 iOS의 [`disabled`, `value`, `onTintColor`](https://github.com/react/react-native/blob/83347d9dad0e9049beaa0ed77826832534af0bc2/packages/react-native/Libraries/Components/Switch/Switch.js#L266)를 각 플랫폼 프레임과 비교한다. `FN06`과 `FN21`을 따른다. 상태가 다시 맞춰지기 전후 손잡이 위치를 살핀다. 콜백·일시적 이동·최종 제어값의 근거를 구분한다.

<a id="rn164"></a>

## RN164 · 스위치를 가린 모달

처음에는 `visible`을 생략한다. `false`로 바꾸고 사라지는 도중에 다시 연 뒤 닫는다. `FC485`를 래퍼 기본값, 창 순서, 어두운 배경층, 포커스, 터치 대상, 닫기 콜백과 맞춰 본다. 가린 동안과 닫힌 뒤 같은 스위치 위치를 눌러 아래 동작이 가능해지는 시점을 기록한다. 창이나 전환 이벤트 관측이 빠진 곳에서 판정을 멈춘다.

<a id="rn165"></a>

## RN165 · Android 여백과 텍스트 이력

아래로 뻗는 글자와 결합 부호를 넣은 두 줄 입력란에서 [두 삭제 이력](react-native-fabric-defaults.md#padding)을 재현한다. `FC012`와 `FC176`을 출력된 차이와 측정한 기준선에 대조한다. `paddingStart=0`을 지정하고 `paddingLeft`를 바꾼 뒤 논리 변을 지운다. RTL과 큰 글자로 각각 반복한다. 테마가 각 변에 적용한 여백, 잘림, 선택 손잡이, 커서 경계를 남긴다. 문자가 같아도 이전 시작 여백이 남으면 차이로 기록한다.

<a id="rn166"></a>

## RN166 · 줄바꿈·편집·확대

문단과 입력란을 같은 좁은 폭에 둔다. `numberOfLines`를 1에서 2로 바꿨다가 지운다. 선택 범위를 유지하고 편집 중 시스템 글자 배율을 바꾼다. 줄 끝, 생략, 콘텐츠 높이, 다음 행을 비교한다. Android는 선택된 분기가 `minimumFontScale`을 받았는지 기록한다. iOS는 두 필드의 `autoCapitalize`와 적용된 입력 특성을 기록한다. 키보드 제안이나 자동 대체는 실제 입력 근거가 필요하다.


<a id="rn167"></a>

## RN167 · 스크롤 행의 여백 우선순위

Android `FN03`과 세로 스크롤 컨테이너에 같은 행을 각각 둔다. `marginStart=4`와 `marginInlineStart=12`, 이어서 `marginTop=4`와 `marginBlockStart=12`를 지정한다. 두 쌍을 받으면 별칭 처리 단계의 예상값은 시작 12, 위 4다. 우선값을 지운 뒤 결과를 적는다. RTL에서 반복하고 물리 경계, 잘림, 보이는 행, 터치 지점을 비교한다. `normal`과 `fast`는 초기 위치와 제스처를 고정한다. 정지 위치 변화만으로 감쇠율을 정하지 않는다.

<a id="rn168"></a>

## RN168 · 테마가 바뀔 때의 배경 별칭

고정 상자에 구분되는 로컬 그라데이션 두 개를 쓴다. 실제 경로를 통과한 이름을 하나씩 비교하고 두 이름이 허용되면 함께 전달한다. 순서를 바꾼다. 실험 키를 남기고 정식 키를 지운다. 밝고 어두운 화면에서 `FC227`과 `FC285`, 크기·위치·반복을 추적한다. 래퍼나 스타일 필터가 처음 거부한 지점을 남긴다. 층 순서, 보이는 색상 지점, 잘림, 다음 누르기를 비교한다. 거부된 키를 주입해 앱 관측을 채우지 않는다.

<a id="rn169"></a>

## RN169 · iOS 배율과 재사용

선명한 글자와 둥근 외곽선이 있는 행에서 `shouldRasterizeIOS`를 전환한다. 실제 경로가 각 이름에 도달할 때만 `FC342`와 `FC341`을 비교한다. 재사용 전, 값 삭제 후, 새 행에서 화면 배율, 레이어 배율, 경계, 픽셀을 기록한다. 행을 화면 밖으로 보냈다가 되돌린다. 레이어만 바뀌고 픽셀이 같다면 두 관측을 남기고 다른 배율은 미검증으로 둔다.

<a id="rn170"></a>

## RN170 · 역할·포커스·동작

라벨이 있는 컨트롤에 서로 다른 `role`과 `accessibilityRole`을 주고 첫 값을 지운다. 선택 미지정에서 `false`, `true`로 바꾸고 비활성화 후 복원한다. `FC098`, `FC100`, `FC110`을 OS 트리, 포커스 순서, 표시, 동작 결과와 대조한다. iOS에서는 `onMagicTap` 등록부터 `FC108`과 콜백까지 추적한다. 연결을 확인하지 못했다면 손가락 탭이 돼도 이 동작은 미검증이다.

## 재현마다 필요한 근거

[선언](react-native-host-inputs.md), [호스트 관측](react-native-host.md), [버전 모델 변환](react-native-model.md), 공통 배치, 그리기, 독립 검증을 분리한다. 최종값·단위·상태·이벤트 순서를 남긴다. 확인한 스타일을 모델이 표현하지 못하면 `unmodeledStyle`에 둔다. 나머지 누락은 상태·리소스·동작·측정 중 무엇인지 적는다. 그리기 한계는 `unrenderable`과 사유를 남긴다.

OS별로 같은 상태의 독립 네이티브 기준과 대조한다. GPUI 양쪽 진입점을 390 × 844와 1440 × 920에서 확인한다. 호스트 시작 실패·멈춤·시간 초과 시 마지막 확인 단계와 정적 대체 표시를 남기고 빠진 네이티브 관측을 적는다. 기본 경로에 시뮬레이터와 에뮬레이터를 쓰지 않는다.
