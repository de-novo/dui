[English](../en/ios-swiftui.md) | [简体中文](../zh-CN/ios-swiftui.md) | 한국어

# SwiftUI 화면 검증 사례

[iOS UI](ios-ui.md) · [Apple 대조표](ios-apple.md) · [모델 입력](ios-inputs.md) · [사례 출처](../evidence/ios/apple/cases.tsv)

기록된 창과 데이터 스냅샷으로 매 분기를 시작해 하나씩 바꾼다. 수정자 순서와 경계마다 전달된 값을 보존한다. 가운데 열은 문서 조건과 시험 입력을 구분한다. 마지막 열은 검증 계획이다. 모든 비교는 미검증이다. 탐색은 [IS01과 IS02](ios-ui.md)를 본다.

## 상태와 다음 동작

| 사례와 API | 입력과 문서 조건 | 독립 대조 |
| --- | --- | --- |
| <a id="is03"></a>`IS03` [`State`](https://developer.apple.com/documentation/swiftui/state) · [`Binding`](https://developer.apple.com/documentation/swiftui/binding) · [`init(isOn:label:)`](https://developer.apple.com/documentation/swiftui/toggle/init%28ison:label:%29) | `false`에서 탭한 뒤 소유자가 한 번 쓰기를 거부하게 한다. 같은 식별자와 새 식별자로 반복한다. | 시도한 값·저장값·손잡이·접근성 값·콜백 순서를 대조한다. 재구성 때 상태를 재사용할 수 있다. |
| <a id="is04"></a>`IS04` [`disabled(_:)`](https://developer.apple.com/documentation/swiftui/view/disabled%28_:%29) · [`isEnabled`](https://developer.apple.com/documentation/swiftui/environmentvalues/isenabled) | 부모·자식 불리언 4조합을 시험한다. 외부 비활성화는 내부 활성화보다 우선할 수 있다. | 유효 `isEnabled`, 외형·활성화·변경 횟수를 기록한다. 다시 활성화하고 같은 위치를 누른다. |
| <a id="is05"></a>`IS05` [`init(value:in:onEditingChanged:)`](https://developer.apple.com/documentation/swiftui/slider/init%28value:in:oneditingchanged:%29) · [`init(value:in:step:onEditingChanged:)`](https://developer.apple.com/documentation/swiftui/slider/init%28value:in:step:oneditingchanged:%29) | 연속형 기본 범위는 `0...1`이다. 여기의 단계형은 범위가 필수이고 기본 간격은 1이다. `0...4`와 간격 2를 시험한다. | 양 끝·중간·단계 경계 양쪽으로 드래그한다. 편집 단계와 바인딩 쓰기, 접근성 증가 동작을 구분한다. |
| <a id="is06"></a>`IS06` [`init(value:total:)`](https://developer.apple.com/documentation/swiftui/progressview/init%28value:total:%29) | 기본 합계는 1이다. 값이 없으면 진행률 미정이다. 합계 1로 `nil`, −1, 0, 0.5, 1, 2를 시험한다. | 확정 진행률의 범위 보정과 고정 시각의 움직이는 표시기를 대조한다. 원래 범위 밖 값도 보존한다. |
| <a id="is07"></a>`IS07` [`FocusState`](https://developer.apple.com/documentation/swiftui/focusstate) · [`focused(_:equals:)`](https://developer.apple.com/documentation/swiftui/view/focused%28_:equals:%29) · [`submitLabel(_:)`](https://developer.apple.com/documentation/swiftui/view/submitlabel%28_:%29) | 첫 입력란에서 둘째로 이동하고 제출한 뒤 포커스를 해제하고 입력란을 비활성화한다. | 포커스 ID·자리표시자·선택·유효성 문구·다음 동작을 대조한다. 키보드 여백은 휴대폰에서 확인한다. |
| <a id="is08"></a>`IS08` [`sheet(isPresented:onDismiss:content:)`](https://developer.apple.com/documentation/swiftui/view/sheet%28ispresented:ondismiss:content:%29) · [`allowsHitTesting(_:)`](https://developer.apple.com/documentation/swiftui/view/allowshittesting%28_:%29) | 시트를 열고 가려진 동작을 시도한다. 일부 닫기를 취소한 뒤 완전히 닫는다. 별도 오버레이의 터치 판정도 바꾼다. | 최상단 대상과 포커스 복원을 확인한다. 표시 바인딩·터치 참여·접근성 노출을 구분한다. |

## 배치·텍스트·리소스

| 사례와 API | 입력과 문서 조건 | 독립 대조 |
| --- | --- | --- |
| <a id="is09"></a>`IS09` [`frame(width:height:alignment:)`](https://developer.apple.com/documentation/swiftui/view/frame%28width:height:alignment:%29) · [`padding(_:_:)`](https://developer.apple.com/documentation/swiftui/view/padding%28_:_:%29) | 프레임 크기는 `nil`, 정렬은 `center`가 기본이다. 패딩 기본값은 전체 변과 플랫폼 지정량이다. 생략·0·8 pt를 시험한다. | 패딩과 고정 프레임의 순서를 바꾼다. 방향 반전 전후의 제안 크기·자식 응답·외곽·배경을 대조한다. |
| <a id="is10"></a>`IS10` [`layoutPriority(_:)`](https://developer.apple.com/documentation/swiftui/view/layoutpriority%28_:%29) · [`ViewThatFits`](https://developer.apple.com/documentation/swiftui/viewthatfits) | 긴 글자 형제 둘에 통상 우선순위 0을 쓰고 하나를 1로 올린 뒤 후보가 바뀔 때까지 폭을 줄인다. | 경계 양쪽의 선택된 자식·기준선·잘림을 기록한다. 표시되지 않은 대안은 후보로 남긴다. |
| <a id="is11"></a>`IS11` [`lineLimit(_:)`](https://developer.apple.com/documentation/swiftui/view/linelimit%28_:%29-513mb) · [`lineLimit(_:)`](https://developer.apple.com/documentation/swiftui/view/linelimit%28_:%29) · [`lineLimit(_:reservesSpace:)`](https://developer.apple.com/documentation/swiftui/view/linelimit%28_:reservesspace:%29) | `nil`, 1, `2...4`와 제한 2의 공간 확보 여부를 비교한다. 선택 정수와 범위 오버로드를 구분한다. | 짧은 글과 넘치는 글을 측정한다. `Text` 잘림과 세로 `TextField` 내부 스크롤, 행 높이를 비교한다. |
| <a id="is12"></a>`IS12` [`dynamicTypeSize(_:)`](https://developer.apple.com/documentation/swiftui/view/dynamictypesize%28_:%29-26aj0) · [`minimumScaleFactor(_:)`](https://developer.apple.com/documentation/swiftui/view/minimumscalefactor%28_:%29) | `large`를 `accessibility3`으로 바꾼 뒤 하위 한 곳을 `xxxLarge`까지 제한한다. 문서 범위 안에서 축소 계수 0·0.5·1을 시험한다. | 유효 범주·글꼴 메트릭·기준선·마지막 가시 글리프를 비교한다. 축소 전 문자열과 접근성 이름을 보존한다. |
| <a id="is13"></a>`IS13` [`opacity(_:)`](https://developer.apple.com/documentation/swiftui/view/opacity%28_:%29) · [`preferredColorScheme(_:)`](https://developer.apple.com/documentation/swiftui/view/preferredcolorscheme%28_:%29) | 불투명도는 0부터 1까지다. 같은 뷰에 0.5를 두 번 적용한 뒤 바깥 수정자를 겹친 자식의 그룹으로 옮긴다. 밝음에서 어두움 전환은 따로 한다. | 첫 시험의 곱 0.25를 확인한다. 겹침과 외부 픽셀을 따로 측정하고 표시 계층마다 실제 테마를 기록한다. |
| <a id="is14"></a>`IS14` [`resizable(capInsets:resizingMode:)`](https://developer.apple.com/documentation/swiftui/image/resizable%28capinsets:resizingmode:%29) · [`AsyncImagePhase`](https://developer.apple.com/documentation/swiftui/asyncimagephase) | 기본 캡 여백은 없고 모드는 `stretch`다. 반복·늘임 테두리와 오프라인에서 제공한 비어 있음·성공·실패 단계를 비교한다. | 이미지 해시·배율·색조·자르기·자리표시자 경계를 고정한다. 이미지 교체 후 이전 응답을 수락하지 않는다. |
| <a id="is15"></a>`IS15` [`ForEach`](https://developer.apple.com/documentation/swiftui/foreach) · [`scrollPosition(id:anchor:)`](https://developer.apple.com/documentation/swiftui/view/scrollposition%28id:anchor:%29) · [`init(_:showsIndicators:content:)`](https://developer.apple.com/documentation/swiftui/scrollview/init%28_:showsindicators:content:%29) | 이 초기화는 세로 방향과 표시기 켜짐이 기본이다. 안정 ID 항목으로 이동해 앞에 삽입하고 순서를 바꾼 뒤 해당 항목을 지운다. | 가시 행과 실제 생성된 행·오프셋·기준점·포커스 항목을 기록한다. 배치한 적 없는 행의 기하는 추정하지 않는다. |

## 접근성과 갱신

| 사례와 API | 입력과 문서 조건 | 독립 대조 |
| --- | --- | --- |
| <a id="is16"></a>`IS16` [`accessibilityElement(children:)`](https://developer.apple.com/documentation/swiftui/view/accessibilityelement%28children:%29) · [`accessibilityLabel(_:)`](https://developer.apple.com/documentation/swiftui/view/accessibilitylabel%28_:%29) · [`accessibilityValue(_:)`](https://developer.apple.com/documentation/swiftui/view/accessibilityvalue%28_:%29) | 이 그룹화는 `ignore`가 기본이다. 레이블·값·동작 둘이 있는 행에서 `combine`과 `contain`을 비교한다. | 포커스 정지점·읽힌 레이블과 값·특성·동작 수신자를 기록한다. 스크린샷이 같아도 따로 확인한다. |
| <a id="is17"></a>`IS17` [`animation(_:value:)`](https://developer.apple.com/documentation/swiftui/view/animation%28_:value:%29) · [`disablesAnimations`](https://developer.apple.com/documentation/swiftui/transaction/disablesanimations) · [`accessibilityReduceMotion`](https://developer.apple.com/documentation/swiftui/environmentvalues/accessibilityreducemotion) | 추적값 하나를 바꾸고 중간에 끊어 되돌린다. 동작 줄이기와 별도 트랜잭션 재정의를 나눠 반복한다. | 요청 상태·표본 시각의 가시 위치·최종 포커스를 비교한다. 애니메이션이 남아도 관측 정책을 보존한다. |

## iOS 27 추가 분기

| 사례와 API | 입력과 문서 조건 | 독립 대조 |
| --- | --- | --- |
| <a id="is18"></a>`IS18` [`splitArrangementLayoutRatio(_:)`](https://developer.apple.com/documentation/swiftui/view/splitarrangementlayoutratio%28_:%29) · [`contentMargins(for:edges:alignment:)`](https://developer.apple.com/documentation/swiftui/view/contentmargins%28for:edges:alignment:%29) | 비대칭 여백과 크기 변경에 선호 비율 0·0.5·1을 시험한다. | 선택된 배치·실제 구분선·콘텐츠 경계를 기록한다. 선호값만으로 최종 분할을 정하지 않는다. |
| <a id="is19"></a>`IS19` [`toolbarVerticalBehavior(_:)`](https://developer.apple.com/documentation/swiftui/view/toolbarverticalbehavior%28_:%29) · [`textInputBorderShape(_:)`](https://developer.apple.com/documentation/swiftui/view/textinputbordershape%28_:%29) | 시스템 배치와 세로 막대 해제를 비교한다. 별도로 포커스 안팎의 입력란 테두리를 바꾼다. | 가시·더보기 동작, 콘텐츠 폭, 포커스 링, 모서리 마스크를 확인한다. 재현하지 못한 기기 조건을 남긴다. |
| <a id="is20"></a>`IS20` [`scrollGestureAxisLock(_:)`](https://developer.apple.com/documentation/swiftui/view/scrollgestureaxislock%28_:%29) · [`swipeActionsContainer()`](https://developer.apple.com/documentation/swiftui/view/swipeactionscontainer%28%29) | 스와이프 동작이 있는 행에서 대각선으로 스크롤한다. 주축 반전·취소·해제를 나눠 시험한다. | 스크롤 오프셋, 드러난 버튼과 이벤트 수신자를 확인한다. 드러난 동작과 실제 실행을 구분한다. |
| <a id="is21"></a>`IS21` [`photosPicker(isPresented:selection:selectionRange:selectionBehavior:matching:preferredItemEncoding:)`](https://developer.apple.com/documentation/swiftui/view/photospicker%28ispresented:selection:selectionrange:selectionbehavior:matching:preferreditemencoding:%29) · [`fileExporter(isPresented:document:contentType:defaultFilename:onCompletion:onCancellation:)`](https://developer.apple.com/documentation/swiftui/view/fileexporter%28ispresented:document:contenttype:defaultfilename:oncompletion:oncancellation:%29) | iOS 27.3에서 로컬 예제 선택기를 연다. 최소 경계에서 취소한 뒤 최대 개수까지 선택한다. 내보내기 취소도 따로 시험한다. | 실제 표시·반환 선택·취소·복귀 포커스를 기록한다. 일회용 예제 콘텐츠를 쓴다. 외부 시스템 화면은 관측 전까지 미검증이다. |

## 간접 선언 확인

| 사례와 API | 입력과 문서 조건 | 독립 대조 |
| --- | --- | --- |
| <a id="is22"></a>`IS22` [`MagnifyGesture`](https://developer.apple.com/documentation/swiftui/magnifygesture) · [`RotateGesture`](https://developer.apple.com/documentation/swiftui/rotategesture) | 배율과 각도를 각각 바꾸고 서로 다른 속도로 취소·종료한다. 제스처 기준점과 좌표를 고정한다. | 전달값·남은 변환·클리핑·최종 터치 영역을 비교한다. 중첩 값의 필드는 프로젝트 SDK에서 확인한다. |
| <a id="is23"></a>`IS23` [`path(in:)`](https://developer.apple.com/documentation/swiftui/shape/path%28in:%29) · [`layoutDirectionBehavior`](https://developer.apple.com/documentation/swiftui/shape/layoutdirectionbehavior) · [`corners(in:)`](https://developer.apple.com/documentation/swiftui/roundedrectangularshape/corners%28in:%29) | 정사각형·직사각형에 비대칭 도형을 놓는다. 배치 방향을 뒤집고 모서리 반지름을 따로 바꾼다. | 구체 형식별 실제 경로를 얻어 윤곽·클리핑·터치 영역을 비교한다. 프로토콜 제목만으로 경로 데이터를 알 수 없다. |
| <a id="is24"></a>`IS24` [`scale(by:)`](https://developer.apple.com/documentation/swiftui/vectorarithmetic/scale%28by:%29) | 보이는 전환의 시작·중간·중단을 비교한다. 애니메이션 벡터와 크기 변환을 구분한다. | 가시 값이 바뀔 때만 해당 계산을 검토한다. 보간된 상태와 시간을 별도로 기록한다. |
| <a id="is25"></a>`IS25` [`spacing(subviews:cache:)`](https://developer.apple.com/documentation/swiftui/layout/spacing%28subviews:cache:%29) | 같은 자식으로 그리드와 형식 소거된 배치를 대조한다. 자식 하나를 바꾼 뒤 새 배치로 반복한다. | 부모로 전달한 선호 간격과 최종 간격·프레임을 구분한다. 편집 뒤 캐시 무효화를 확인한다. |
| <a id="is26"></a>`IS26` [`intersection(_:)`](https://developer.apple.com/documentation/swift/setalgebra/intersection%28_:%29) · [`symmetricDifference(_:)`](https://developer.apple.com/documentation/swift/setalgebra/symmetricdifference%28_:%29) · [`union(_:)`](https://developer.apple.com/documentation/swift/setalgebra/union%28_:%29) | 열 옵션이 화면에 영향을 줄 때만 허용된 표 사용자화 집합을 바꾼다. | 표시 메뉴·보이는 열·저장 순서를 확인한다. 일반 집합 연산은 시각 분석에서 제외한다. |
