[English](../en/ios-member-scenarios.md) | [简体中文](../zh-CN/ios-member-scenarios.md) | 한국어

# iOS · 멤버별 화면 대조 시나리오

[멤버 근거](ios-screen-members.md) · [점검 항목 23개](ios-visual-index.md) · [사례 29개](../evidence/ios/members/cases.tsv) · [기존 시나리오](../evidence/ios/control-inputs/trials.tsv) · [호스트](ios-host.md)

**[IM07](#im07)부터 본다.** 색상 견본이 맞아도 다음 조작이 빠질 수 있다. 처음 보이는 조작부, 조작 결과와 복원 화면을 남긴다. 모든 사례의 상태는 `unverified`다. 입력값은 대조를 위한 제안이며 실측치나 공통 허용 범위를 뜻하지 않는다.

앱 리비전, 대상 SDK, 배포 대상, 오버로드, 언어, 장면, 화면 크기, 배율, 안전 영역, 데이터, 지역, 글꼴, 모드, 접근성 설정과 시간을 고정한다. 변경마다 같은 시작 상태로 되돌린다. 로컬 리소스를 쓴다. 출력 대조 전에 부족한 전제 조건을 기록한다.

[사례 표](../evidence/ios/members/cases.tsv)를 멤버 표와 함께 읽는다. `row`는 기본 주제의 행이다. `related`는 앞서 보관한 [소유 타입 응답](../evidence/ios/owners/sources.tsv)도 가리킨다. 연결된 컨트롤은 자식이거나 화면을 띄우는 쪽일 수 있다. 실제 수신자는 호출 위치에서 확인한다. `inspect`에는 이 사례에서 확인할 상태, 스타일, 배치, 접근성, 동작을 표시한다.

## 장면과 상태

| 사례 · 항목 | Apple · 기록 | 보존할 조건 | 변경·복원·대조 |
| --- | --- | --- | --- |
| <a id="im01"></a>`IM01` · `entry` | [`windows`](https://developer.apple.com/documentation/uikit/uiwindowscene/windows) · `IMU7634` | 실제 장면의 창 목록을 읽는다. 목록만으로 전면 컨트롤러를 정할 수 없다. | 실행 후 두 번째 창을 열고 복원한 뒤 닫는다. 장면, 키 윈도, 최상위 컨트롤러, 선택 탭과 첫 포커스 대상을 대조한다. |
| <a id="im02"></a>`IM02` · `identity` | [`accessibilityIdentifier`](https://developer.apple.com/documentation/swiftui/modifiedcontent/accessibilityidentifier%28_:isenabled:%29) · `IMS1658` | `false`면 기존 식별자를 유지한다. 테스트용 문자열은 화면에 보이지 않는다. | 모양이 같은 두 항목에 서로 다른 식별자를 주고 한쪽만 교체를 켠다. 위치를 바꿨다가 복원해 유지된 상태, 읽어 주는 이름과 탭 수신자를 따로 본다. |
| <a id="im03"></a>`IM03` · `present` | [`custom(identifier:resolver:)`](https://developer.apple.com/documentation/uikit/uisheetpresentationcontroller/detent/custom%28identifier:resolver:%29) · `IMU5516` · `IC098` | 식별자를 생략하면 시스템이 생성한다. 계산 결과가 `nil`이면 그 높이 단계는 비활성이다. 높이는 안전 영역 안의 값이다. | 고정 식별자를 쓴다. 떠 있을 때 높이 200과 가장자리에 붙었을 때 200에 아래 여백을 더한 값을 대조한다. 외부 입력을 바꿔 `nil`을 반환하게 하고 재계산한 뒤 복원하고 닫는다. 선택 단계, 손잡이, 포커스를 기록한다. |
| <a id="im04"></a>`IM04` · `bridge` | [`sizeThatFits`](https://developer.apple.com/documentation/swiftui/uiviewrepresentable/sizethatfits%28_:uiview:context:%29-5tdxh) · `IMS3014` | 레이아웃 한 번에 여러 크기를 제안할 수 있다. `nil`을 반환하면 기본 측정 방식을 쓴다. | 호스트를 유지하고 짧은 레이블을 줄 바꿈되는 레이블로 바꾼다. `nil`과 명시한 크기를 대조한 뒤 복원한다. 각 제안과 응답을 짝짓고 배정 영역과 탭 좌표를 확인한다. |
| <a id="im05"></a>`IM05` · `change` | [`wrappedValue`](https://developer.apple.com/documentation/swiftui/state/wrappedvalue) · `IMS2457` | 실제 레이블과 동작이 읽는 상태값을 쓴다. 값 쓰기만으로 프레임 변화를 입증할 수 없다. | 펼쳤다가 접는다. 변경이 반영될 때마다 저장값, 레이블, 펼친 자식, 첫 실행 가능 동작을 대조한다. 부모 식별자를 바꾸고 반복한다. |
| <a id="im06"></a>`IM06` · `environment` | [`colorSchemeContrast`](https://developer.apple.com/documentation/swiftui/environmentvalues/colorschemecontrast) · `IMS0899` | 환경에서 표준 또는 높은 대비를 읽는다. 화면 모드와 대비는 따로 바꾼다. | 글자 크기를 고정해 밝은 모드와 어두운 모드를 대조한다. 원복하고 시스템 대비를 높인 뒤 반복한다. 두 형제의 전경, 배경, 테두리와 상속된 색조를 기록한다. |

## 컨트롤과 동작

| 사례 · 항목 | Apple · 기록 | 보존할 조건 | 변경·복원·대조 |
| --- | --- | --- | --- |
| <a id="im07"></a>`IM07` · `control` | [`supportsOpacity`](https://developer.apple.com/documentation/swiftui/colorpicker/init%28_:selection:supportsopacity:%29) · `IMS0424` · `IC008` | 이 생성자의 `supportsOpacity` 기본값은 `true`다. 현재 키 기록은 `skip`이다. | 알파 1에서 생략, `true`, `false`를 대조한다. 가능할 때 0.5와 0을 시도한다. 취소하거나 바인딩을 복원한다. 제공된 조작부, 값, 색상 견본과 돌아온 포커스를 기록한다. |
| <a id="im08"></a>`IM08` · `collection` | [`init(selection:content:)`](https://developer.apple.com/documentation/swiftui/list/init%28selection:content:%29) · `IMS1570` · `IC028` | 먼저 정확한 오버로드를 고른다. 바인딩 없음, 빈 선택, 선택된 행을 구분한다. | 행 식별자를 고정한다. 선택 후 앞에 삽입하고 화면 밖으로 스크롤했다 돌아온다. 삽입 행을 제거하고 가능하면 선택을 해제한다. 단일·다중 선택에서 키, 선택 수, 오프셋과 재사용 강조를 대조한다. |
| <a id="im09"></a>`IM09` · `command` | [`primaryAction`](https://developer.apple.com/documentation/swiftui/menu/init%28content:label:primaryaction:%29) · `IMS1618` · `IC029` | 메뉴에 내용과 기본 동작이 함께 있다. 메뉴 열기와 기본 동작 실행을 구분한다. | 기본 조작 후 항목 목록을 별도로 열고 취소한다. 비활성화한 뒤 다시 시도한다. 보이는 항목, 활성 상태, 실행 횟수, 포커스 복귀를 대조한다. |
| <a id="im10"></a>`IM10` · `gesture` | [`DragGesture`](https://developer.apple.com/documentation/swiftui/draggesture/init%28minimumdistance:coordinatespace:%29) · `IMS0709` | 이 선언은 최소 거리 10과 `.local` 좌표를 기본으로 표시한다. | 스크롤 가능한 부모 안에서 한 축으로 9, 10, 11만큼 움직인다. 임계값 0으로 반복한 뒤 취소하고 돌아온다. 최초 인식 지점, 스크롤 주체, 이동량과 최종 오프셋을 기록한다. |
| <a id="im11"></a>`IM11` · `transfer` | [`canHandle`](https://developer.apple.com/documentation/uikit/uidropinteractiondelegate/dropinteraction%28_:canhandle:%29) · `IMU2889` | 긍정 응답은 제공된 유형에 대한 답이다. 드롭 수락과 데이터 전달은 별도로 확인한다. | 맞는 로컬 항목, 미지원 유형, 맞는 유형을 제공한 뒤 취소하는 경우를 각각 시도한다. 제안, 강조, 확정 순서, 미리보기 제거를 대조하고 원래 목록을 복원한다. |
| <a id="im12"></a>`IM12` · `access` | [`layoutChanged`](https://developer.apple.com/documentation/uikit/uiaccessibility/notification/layoutchanged) · `IMU0893` | 알림에 VoiceOver 대상을 지정할 수 있다. 알림 전송만으로 실제 포커스 위치를 알 수 없다. | 명시한 대상이 있는 경우와 없는 경우에 입력 오류를 삽입하고 제거한다. 호환 장비에서 읽기 순서, 발화, 접근성 영역과 실제 다음 실행 대상을 대조한다. |
| <a id="im13"></a>`IM13` · `focus` | [`isFocused`](https://developer.apple.com/documentation/swiftui/environmentvalues/isfocused) · `IMS0930` | 가장 가까운 포커스 가능 조상 기준이며 없으면 `false`다. | 부모에 포커스를 맞추고 포커스된 필드를 제거했다 복원한다. 포커스 가능 조상이 없는 곳에서도 반복한다. 포커스 표시, 응답자, 키보드, 포커스 값과 접근성 포커스를 따로 본다. |

## 레이아웃과 그리기

| 사례 · 항목 | Apple · 기록 | 보존할 조건 | 변경·복원·대조 |
| --- | --- | --- | --- |
| <a id="im14"></a>`IM14` · `geometry` | [`EdgeInsets`](https://developer.apple.com/documentation/swiftui/edgeinsets/init%28top:leading:bottom:trailing:%29) · `IMS0833` | 생성자에는 `top`, `leading`, `bottom`, `trailing`이 있다. 방향별 값과 물리적인 가장자리를 따로 잰다. | 순서대로 2, 5, 7, 11의 여백을 준다. 레이아웃 방향을 바꿨다가 복원한다. 실제 간격, 자식 영역, 기준선, 잘림과 탭 좌표를 대조한다. |
| <a id="im15"></a>`IM15` · `text` | [`accessibility5`](https://developer.apple.com/documentation/swiftui/dynamictypesize/accessibility5) · `IMS0787` · [`IMS0790`](https://developer.apple.com/documentation/swiftui/dynamictypesize/large) | Dynamic Type의 명명된 크기를 쓴다. 글꼴 전체에 동일한 배율을 가정하지 않는다. | 혼합 문자 레이블을 `large`에 두고 너비를 고정한다. `accessibility5`로 바꿨다가 복원한다. 적용 글꼴, 줄 수, 기준선, 말줄임, 인접 버튼과 읽기 순서를 대조한다. |
| <a id="im16"></a>`IM16` · `paint` | [`mask`](https://developer.apple.com/documentation/quartzcore/calayer/mask) · `IMQ0132` | 기본값은 `nil`이다. 마스크 알파가 표시량을 정한다. 이미 상위 레이어에 속한 마스크의 동작은 정의되지 않는다. | 다른 레이어에 속하지 않은 마스크를 정렬한다. 없음과 알파 0, 0.5, 1을 대조한 뒤 제거한다. 배경, 경계 픽셀과 내부를 따로 측정한다. 히트 테스트는 표시 면적과 별도로 확인한다. |
| <a id="im17"></a>`IM17` · `motion` | [`repeatCount`](https://developer.apple.com/documentation/swiftui/animation/repeatcount%28_:autoreverses:%29) · `IMS0165` · [`IO0896`](https://developer.apple.com/documentation/swiftui/environmentvalues/accessibilityreducemotion) · [`IO0218`](https://developer.apple.com/documentation/quartzcore/calayer/presentation%28%29) | `autoreverses`의 기본값은 `true`다. 목표값과 중간 표시 상태를 구분한다. | 횟수를 2로 두고 생략과 `false`를 시작, 중간, 전환, 종료 시점에 대조한다. 같은 시점에 중단하고 복원한 뒤 동작 줄이기를 켜고 반복한다. 위치와 다음 입력 대상을 본다. |
| <a id="im18"></a>`IM18` · `resource` | [`init(request:scale:)`](https://developer.apple.com/documentation/swiftui/asyncimage/init%28request:scale:%29) · `IMS0232` · `IC006` | 요청을 받는 이 오버로드에는 iOS 27.0과 기본 배율 1이 표시된다. 소유 타입은 15.0이다. | 대상 SDK가 맞을 때 같은 로컬 바이트를 쓴다. 배율 1과 2, 전달 지연과 실패를 대조한다. 자리표시자를 복원한다. 픽셀 대조 전에 고유 크기와 잘림을 잰다. |
| <a id="im19"></a>`IM19` · `surface` | [`drawableSize`](https://developer.apple.com/documentation/quartzcore/cametallayer/drawablesize) · `IMQ0234` | 기본 픽셀 크기는 레이어 크기에 `contentsScale`을 곱한 값이다. 레이어 크기만으로 이미지 내용을 알 수 없다. | 프레임은 고정한다. 버퍼 크기를 바꾸고 표면의 절반을 가렸다가 드러낸다. 표시된 프레임, 픽셀 크기와 겹침 순서를 맞춘다. 프레임이 없으면 해당 영역을 미검증으로 둔다. |

## 장비와 문맥의 한계

| 사례 · 항목 | Apple · 기록 | 보존할 조건 | 변경·복원·대조 |
| --- | --- | --- | --- |
| <a id="im20"></a>`IM20` · `handoff` | [`excludedActivityTypes`](https://developer.apple.com/documentation/uikit/uiactivityviewcontroller/excludedactivitytypes) · `IMU1144` | 기본값 `nil`은 어떤 서비스도 제외하지 않는다. 실제 제공 여부는 내용과 시스템에 달려 있다. | 같은 로컬 항목을 제시하고 앞서 보인 서비스 하나를 제외한다. 취소 후 제외를 해제하고 다시 연다. 전송 없이 앱 영역, 시스템 항목과 복귀한 포커스를 대조한다. |
| <a id="im21"></a>`IM21` · `platform` | [`zOffset`](https://developer.apple.com/documentation/uikit/uihovergesturerecognizer/zoffset) · `IMU3452` | 정규화 거리는 최대 거리에서 1이고 화면에 가까워지면 0에 접근한다. 미지원 장비도 0을 반환한다. | 기기 기능을 확인하고 호환 장비에서 멀리, 가까이, 이탈을 대조한다. 미지원 장비를 따로 둔다. 0을 접촉으로 간주하지 않고 미리보기 크기, 포인터 위치와 제거를 확인한다. |
| <a id="im22"></a>`IM22` · `legacy` | [`secureTextInput`](https://developer.apple.com/documentation/uikit/uialertviewstyle/securetextinput) · `IMU1177` | 이전 경고창 스타일과 실제 호출자를 확인한 뒤 비교 대상을 고른다. 분류명만으로 개별 멤버의 사용 중단을 판단할 수 없다. | 빌드가 선택한 경우에만 빈 필드에 모의 값을 넣고 지운 뒤 취소한다. 선택된 대체 경로와 가림 표시, 포커스, 동작을 대조한다. 입력 내용은 증빙에 남기지 않는다. |
| <a id="im23"></a>`IM23` · `context` | [`PreviewModifier.body`](https://developer.apple.com/documentation/swiftui/previewmodifier/body%28content:context:%29) · `IMS1894` | 공유 문맥은 미리보기용이다. 해당 요소로 가는 독립적인 실행 경로를 확인한다. | 미리보기 전용 재정의를 제거한다. 앱 자체 장면을 통해 같은 표시 상태에 도달해 대조한다. 해당 장면에 갈 수 없으면 미리보기 산출물은 실행 결과에서 제외한다. |

## 개별 멤버 추가 대조

| 사례 · 항목 | Apple · 기록 | 보존할 조건 | 변경·복원·대조 |
| --- | --- | --- | --- |
| <a id="im24"></a>`IM24` · `control` | [`displayedComponents`](https://developer.apple.com/documentation/swiftui/datepicker/init%28_:selection:displayedcomponents:%29) · `IMS0602` · `IC013` | 이 날짜 생성자는 범위 제한이 없고 기본값은 `[.hourAndMinute, .date]`다. 입력 규칙은 `displayedComponents`를 `mode`로 바꾼다. | 달력, 지역과 시간대를 고정한다. 같은 시각으로 생략, 날짜만, 시간만을 대조하고 편집 후 복원한다. 이어 지역을 바꿔 필드, 선택, 순서와 발화 값을 확인한다. |
| <a id="im25"></a>`IM25` · `control` | [`buttonWithConfiguration:primaryAction:`](https://developer.apple.com/documentation/uikit/uibutton/buttonwithconfiguration:primaryaction:) · `IMU1561` · `IC061` | 이 Objective-C 생성자에는 15.0이 표시된다. 기본 동작이 제공한 제목이나 이미지를 구성으로 복사한다. | 구성과 동작에 서로 다른 제목과 이미지를 준다. 동작의 각 필드를 따로 제거한다. 표시값과 한 번 탭한 뒤 기본 이벤트 횟수를 대조하고 비활성 상태에서 반복한다. |
| <a id="im26"></a>`IM26` · `control` | [`automaticallyUpdateForSelection`](https://developer.apple.com/documentation/uikit/uibutton/configuration-swift.struct/automaticallyupdateforselection) · `IMU1565` · `IC061` | Apple은 `plain()`, `gray()`, `tinted()`에서 기본값을 `true`로 명시한다. 나머지는 미확인으로 둔다. | 같은 내용으로 구성별 선택과 해제를 수행한다. 생략과 `false`를 대조한다. 색조, 채움, 선택 의미, 이벤트 횟수를 일시적 강조와 구분한다. |
| <a id="im27"></a>`IM27` · `control` | [`showsActivityIndicator`](https://developer.apple.com/documentation/uikit/uibutton/configuration-swift.struct/showsactivityindicator) · `IMU1581` · `IC061` | 표시기가 이미지를 대신하고 `imagePlacement`를 따른다. 제목은 계속 보일 수 있다. | 이미지와 제목으로 시작한다. 표시기를 켰다 끄고 이미지 위치를 반대편으로 바꿔 반복한다. 이미지 제거, 간격, 텍스트 기준선, 동작과 접근성 값을 확인한다. |
| <a id="im28"></a>`IM28` · `control` | [`indexPathsForSelectedItems`](https://developer.apple.com/documentation/uikit/uicollectionview/indexpathsforselecteditems) · `IMU1938` · [`IMU1939`](https://developer.apple.com/documentation/uikit/uicollectionview/indexpathsforvisibleitems) · `IC063` | 선택이 없을 때 문서상 결과는 `nil`이다. 별도의 가시 항목 목록은 정렬되지 않고 보조 뷰를 제외하며 보이는 셀이 없으면 `[]`다. | 헤더를 보이게 둔다. 셀을 선택하고 화면 밖으로 보냈다가 돌아온 뒤 선택을 해제하고 목록을 비운다. 선택 식별자와 가시 셀 집합, 실제 배치 순서를 대조한다. 셀별 재사용을 확인한다. |
| <a id="im29"></a>`IM29` · `identity` | [`chartLegend`](https://developer.apple.com/documentation/swiftui/view/chartlegend%28position:alignment:spacing:%29) · `IMS3091` | 이 차트 수정자의 위치, 정렬과 간격 기본값은 `.automatic`, `nil`, `nil`이다. 인덱스 분류만으로 시각 효과를 알 수 없다. | 같은 계열과 범례를 두고 간격 생략, `nil`, 0을 대조한다. 복원 후 너비를 바꾼다. 범례와 그래프 영역, 겹침과 남는 입력 영역을 잰다. |

## 독립적으로 남길 근거

| 단계 | 상태별 확인 |
| --- | --- |
| 선언 | 소스 위치와 프로젝트 컴파일러가 선택한 선언을 맞춘다. 생략, 명시적 부재, 제공된 값과 미해결 입력을 구분한다. |
| 관측 | 조건을 충족한 공식 호스트에서 해당 대상에 한정된 결과를 얻을 수 있다. 확정값, 프레임, 동작과 이벤트 순서에 실제 소유자를 남긴다. 장비 전용 표면, 포커스와 시스템 UI는 각각 별도 근거가 필요하다. |
| 변환 | 관측한 인스턴스, 최종 스타일, 배치, 접근성, 전이와 공백을 [버전 모델](source-model.md)과 대조한다. 표현할 수 없는 최종 스타일은 `unmodeledStyle`에 남긴다. 방문하지 않은 분기는 미검증으로 둔다. |
| 그리기 | GPUI 픽셀을 보기 전에 공통 레이아웃과 텍스트 위치를 확인한다. 같은 모델로 데스크톱과 WebAssembly를 독립적으로 대조한다. 그릴 수 없는 영역은 이유를 남긴다. |
| 독립 대조 | 같은 앱과 대상에서 독립적으로 얻은 기준을 쓴다. 같은 시점의 프레임, 픽셀, 읽어 주는 값과 다음 동작을 대조한다. 빠진 레이어를 명시한다. |
| 회귀 | 복원 후 초기 실행부터 반복한다. 증분 변경, 새 빌드와 취소한 시도를 대조한다. 첫 차이, 소스 리비전과 이전 프레임 잔존 여부를 남긴다. |
