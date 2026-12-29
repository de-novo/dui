[English](../en/react-native-ui.md) | [简体中文](../zh-CN/react-native-ui.md) | 한국어

# React Native 모바일 UI 분석

화면 변화 하나에서 출발한다. [버튼 하나](react-native-entry.md#button)도 제목, 색상이 적용되는 레이어와 누를 수 있는 조건이 달라진다. 비교 전 프로젝트 판본, 패키지 잠금 파일, 플랫폼, 빌드 변형, 데이터, 방향, 화면 크기와 글자 배율을 고정한다.

<a id="map"></a>

## 찾을 곳

[진입점과 플랫폼 분기](react-native-entry.md) · [최상위 이름](../evidence/react-native/0.89.1/entry/roots.tsv) · [플랫폼별 첫 모듈](../evidence/react-native/0.89.1/entry/modules.tsv)
[주제별 화면 시나리오 170개](react-native-scenarios.md)
[화면 속성, 필수 이름과 재정의](react-native-props.md)
[스타일 필드, 값 경계와 모델 경로](react-native-styles.md)
[허용값, 기본값과 경계](react-native-values.md)
[복합 입력, 콜백과 이벤트 데이터](react-native-events.md)
[스타일 처리, 변환과 그리기](react-native-processing.md)
[모바일 뷰, 시스템 효과와 전체 컴포넌트 사례](react-native-views.md)
[보관된 Yoga·GPUI 배치, 모델과 픽셀 경계](react-native-layout-evidence.md)
[빌드 산출물, Hermes와 소스 식별](react-native-builds.md)
[헤드리스 관측과 호스트 사례](react-native-host.md)
[테마, 크기, 접근성과 나머지 진입 이름](react-native-environment.md)
[제스처·키보드·애니메이션·시스템 UI](react-native-actions.md)
[공식 예제 화면과 시각 검사 대상](react-native-catalog.md)
[저장된 텍스트·이미지 기준 검사](react-native-reference.md)
[첫 앱 화면, 스위치와 판정 절차](react-native-screen.md)
[모델 변환, 기록된 예제와 한계](react-native-model.md)
[시작 화면과 Android 팝업 메뉴](react-native-companions.md)
[앱 전용 뷰·탭과 중첩 루트](react-native-app-views.md)
[호스트 필드와 뷰 설정](react-native-host-inputs.md)
[Android 뷰 변경](react-native-android-writes.md)
[iOS Fabric 갱신](react-native-ios-writes.md)
[Fabric 속성 경로와 초기화 사례](react-native-fabric-props.md)

<a id="layers"></a>

## 결과별로 판단할 수 있는 범위

| 단계 | 사례별로 보존할 자료 | 판단을 멈출 조건 |
| --- | --- | --- |
| 선언 | 선택된 내보내기, 파일, 소유자, 입력, 명시 값 또는 생략, 출처 범위 | 타입 이름만으로 활성 분기를 고를 수 없다. |
| 관측 | 선택 상태와 동작, 마운트된 호스트 식별자, 경계, 줄, 접근성 트리, 시계와 이벤트 순서 | 결정된 스타일이나 JSX 태그만으로 실제 마운트를 확인할 수 없다. |
| 변환 | 최종 값과 단위, 조건, 목적지와 손실 사유 | 최종 값이 없으면 미해결로 둔다. 모델에 없는 확정 스타일은 `unmodeledStyle`에 남긴다. |
| 렌더링 | 버전이 있는 모델, 공통 배치, 양쪽 뷰어의 그리기, 잘림과 누락 리소스 | 그릴 수 없는 원인을 확인하면 사유와 함께 렌더 불가(`unrenderable`)로 남긴다. |
| 검증 | 같은 상태의 iOS와 Android 관측을 분리한다. 양쪽 뷰어를 390 × 844와 1440 × 920으로 기록한다. | 대조가 없으면 미검증(`unverified`), 출처에서 확인하지 못한 사실은 미확인(`unconfirmed`)으로 둔다. |

[기존 Yoga 비교](https://github.com/de-novo/dui/blob/e4dcf1f0724aed833ee3f2b32b38e95dbcced070/.github/pr-evidence/react-native-layout/README.md) 범위는 트리 136개, 박스 548개와 키 제거 41건이다. [호스트](https://github.com/de-novo/dui/blob/e4dcf1f0724aed833ee3f2b32b38e95dbcced070/scripts/platforms/react-native-host/README.md)는 값이 결정된 뷰를 입력으로 받고 소수점 위치를 유지한다. 네이티브 글자, 기기 반올림, 입력과 그리기는 별도 근거가 필요하다. 이 분석에서는 앱이나 뷰어를 실행하지 않았다.

[로드맵](roadmap.md#visual-priority) · [플랫폼 목록](platform-inventory.md) · [실제 화면](https://github.com/de-novo/dui/issues/2241) · [호스트](https://github.com/de-novo/dui/issues/1495) · [뷰어 검증](https://github.com/de-novo/dui/issues/2039)
