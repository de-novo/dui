[English](../en/ios-versioned-controls.md) | [简体中文](../zh-CN/ios-versioned-controls.md) | 한국어

# iOS 27 · 화면을 바꾸는 입력 조건

[Apple 목록](ios-apple.md) · [주제 108개](../evidence/ios/versions/topics.tsv) · [인수 247개](../evidence/ios/versions/arguments.tsv) · [SwiftUI](ios-swiftui.md) · [UIKit](ios-uikit.md) · [호스트 한계](ios-host.md)

**빈 값을 받아도 호출할 때 값을 써야 할 수 있다.** [보정 이미지를 받는 파일 뷰어](https://developer.apple.com/documentation/swiftui/view/photosreferenceimageviewer%28fileurl:adjustedimage:onprocessingcompletion:%29)에는 이미지나 `nil`을 넘긴다. 그 레이블을 빼려면 [이전 형식](https://developer.apple.com/documentation/swiftui/view/photosreferenceimageviewer%28fileurl:onprocessingcompletion:%29)을 선택한다. 바인딩, 선택된 오버로드와 실제로 표시된 이미지를 기록한다. 보정 이미지를 읽지 못해도 오류 없이 원래 이미지가 보일 수 있다.

## 선언 식별

[`ea5af9e56`](https://github.com/de-novo/dui/tree/ea5af9e5683d67c4872a7aab53a056e645afdcfd)의 [기존 조사 대상](https://github.com/de-novo/dui/blob/ea5af9e5683d67c4872a7aab53a056e645afdcfd/docs/evidence/ios/apple/delta.tsv)은 Apple 주제 108개, 제목 91개다. iOS 최초 표기는 27.0에 71개, 27.1에 17개, 27.2에 5개, 27.3에 15개다. 이 수는 해당 조사 범위에만 적용된다. 그룹 페이지와 연결된 페이지는 서로 관련된 선언을 설명할 수 있다. 기본 77개, 그룹 12개, 대체 19개 응답을 유지한다. `topic`으로 [기존 소유자, 식별자와 해시](../evidence/ios/apple/members.tsv)를 찾는다.

선언 모듈은 SwiftUI(73), PhotosUI(24), UIKit(8)과 DataDetection, StoreKit, ScreenCaptureKit 각 1개다. 프로젝트 도구 체인으로 가져온 모듈, 배포 대상, 수신 타입, 제약과 선택한 심볼을 확인한다. 이전 26.5 추출과 분리한다. 저장된 형식은 문서 토큰이다. 이것으로 컴파일되는 오버로드를 확정할 수 없다.

| 필드 | 인수 표 읽는 법 |
| --- | --- |
| `id` · `ordinal` | 메서드 104개 중 102개에 인수가 있다. 속성 3개와 구조체 1개에는 인수 행이 없다. 외부 레이블, 내부 이름, 순서와 값 타입을 대조한다. 반복되는 `_` 자리를 구분한다. |
| `default` | 76자리에 기본값이 보이며 이 중 38개는 `nil`이다. `pass-through`는 항목을 그대로 둔다. `variadic` 3자리는 배치 목록을 받는다. 나머지 168자리는 기본값이 표시되지 않는다. 생략한 호출과 기본값을 명시한 호출을 따로 확인한다. |
| `optional` | `top` 61자리는 옵셔널이며 23자리에 표시된 기본값이 없다. `nested` 15자리는 바인딩이나 클로저 결과 안에 옵셔널이 있다. 바인딩 부재와 `nil`을 가진 바인딩을 구분한다. `innerOptionals`로 내부 인수도 비어 있을 수 있는 옵셔널 앨범 콜백 2개를 확인한다. |
| `form` · `parameterNote` | 바인딩 22개, 빌더 20개를 포함한 클로저 68개와 기타 값 157개다. `inner`는 구조화된 매개변수 설명에 내부 이름이 있음을 뜻한다. 나머지 29개는 본문이나 SDK를 확인한다. `-`는 해당 필드에 정보가 없다는 뜻이다. |

## 한 번에 한 조건 비교

데이터, 기기 구성과 보이는 시작 프레임을 고정한다. 사례마다 초기화한다. 연결된 번호는 범위 안의 Apple 응답 하나를 가리킨다. 각 행에 독립 실행에서 바꾸고 비교할 대상을 적었다.

### 동작과 표시

| Apple · `id` | 바꿀 조건 | 독립 관측 |
| --- | --- | --- |
| [`ID001`](https://developer.apple.com/documentation/swiftui/view/onlongpressgesture%28minimumduration:maximumdistance:inputkinds:perform:onpressingchanged:%29)–[`ID002`](https://developer.apple.com/documentation/swiftui/view/ontapgesture%28count:coordinatespace:inputkinds:perform:%29) | 시간 0.5와 거리 10 경계를 따로 넘은 뒤 입력 종류를 바꾼다. 탭은 `.local`에서 1회로 시작한다. | 누름, 인식, 취소와 보고된 좌표를 구분한다. 둘 다 기본은 `.all`이다. |
| [`ID003`](https://developer.apple.com/documentation/swiftui/view/copyable%28_:%29)–[`ID006`](https://developer.apple.com/documentation/swiftui/view/pastedestination%28for:action:validator:%29) | 같은 합성 선택 영역을 복사하거나 잘라 낸다. 전부, 일부, 빈 목록을 허용해 붙여 넣는다. 데이터 감지는 따로 바꾼다. | 명령 활성, 원문, 포커스와 삽입 순서를 확인한다. 감지 결과는 비동기로 스타일이 바뀔 수 있다. 안정된 뒤 다음 접근성 동작을 비교한다. |
| [`ID007`](https://developer.apple.com/documentation/swiftui/view/alert%28error:actions:%29-dxc7)–[`ID008`](https://developer.apple.com/documentation/swiftui/view/alert%28error:actions:message:%29-27vbr) | 지역화 텍스트와 메시지 빌더 유무에 따라 바인딩된 오류를 넣고 지운다. | 제목 출처, 메시지, 동작 순서, 닫힘과 선택 후 `nil` 초기화를 비교한다. |
| [`ID009`](https://developer.apple.com/documentation/swiftui/view/dismissalconfirmationdialog%28_:shouldpresent:actions:%29)–[`ID016`](https://developer.apple.com/documentation/swiftui/view/dismissalconfirmationdialog%28_:shouldpresent:actions:message:%29-5eq5n) | iOS에서 `shouldPresent`를 켜고 사용자 닫기와 코드 닫기를 비교한다. 끄고 반복한다. | 여기서는 사용자 닫기만 대상이다. 지역화된 제목 형식, 메시지 유무, 기본 동작, 취소와 복귀 포커스를 비교한다. |
| [`ID017`](https://developer.apple.com/documentation/swiftui/view/documentlaunchsubtitle%28_:%29)–[`ID024`](https://developer.apple.com/documentation/swiftui/view/documentlaunchtitle%28_:%29-obcp) | 앱 이름에서 시작해 시작 뷰와 상위 뷰에서 카드 제목과 부제목을 따로 바꾼다. | 실제 지역화 문자열, 줄 수, 잘림과 문서 생성 대상을 비교한다. |
| [`ID025`](https://developer.apple.com/documentation/swiftui/view/presentationplacement%28_:%29)–[`ID026`](https://developer.apple.com/documentation/swiftui/view/asyncimageurlsession%28_:%29) | 시트와 다른 표시 방식에서 자동, 시작, 끝 배치를 비교한다. 로컬 응답을 고정하고 이미지 세션은 따로 바꾼다. | 배치는 시트에만 적용된다. 가려지지 않은 콘텐츠, 자리표시자, 실패와 처음 사용할 수 있는 이미지를 기록한다. |

### 배치와 도구 모음

| Apple · `id` | 바꿀 조건 | 독립 관측 |
| --- | --- | --- |
| [`ID027`](https://developer.apple.com/documentation/swiftui/view/arrangementviewstyle%28_:%29)–[`ID029`](https://developer.apple.com/documentation/swiftui/view/ignoressafearea%28_:edges:alignment:%29) | 배치 스타일을 바꾸고 한쪽 여백만 안으로 넣는다. 안전 영역 확장 시 고정 콘텐츠와 채우는 콘텐츠를 비교한다. | 제안 크기, 정렬, 미변경 가장자리, 잘림과 입력 영역을 비교한다. 채우는 콘텐츠에서는 정렬 차이가 안 보일 수 있다. |
| [`ID030`](https://developer.apple.com/documentation/swiftui/view/onhingechange%28isenabled:_:%29)–[`ID032`](https://developer.apple.com/documentation/swiftui/view/overlayarrangementedge%28_:%29-4tjwn) | 힌지가 있는 상태에서 갱신을 껐다 켠다. 가로와 세로 가장자리 선호를 준 오버레이는 따로 회전한다. | 초기, 변경, 마지막 힌지 없음 콜백을 기록한다. 배치는 배열이나 예약 영역의 기하를 사용한다. 가로 화면의 수평 정렬과 세로 화면의 수직 정렬을 비교한다. |
| [`ID033`](https://developer.apple.com/documentation/swiftui/view/splitarrangementfixedlayoutsize%28horizontal:vertical:%29)–[`ID036`](https://developer.apple.com/documentation/swiftui/view/splitarrangementlayoutsize%28minwidth:idealwidth:maxwidth:minheight:idealheight:maxheight:%29) | 형제 우선순위를 바꾼다. 비율 0, 0.5, 1을 시도한 뒤 가용 공간보다 작거나 맞거나 큰 포인트 제약을 준다. 범위 밖 동작은 미결로 둔다. | 두 프레임과 남은 공간을 잰다. 고정 선호도 줄어들 수 있다. 남는 공간과 우선순위가 높은 자식의 확장을 확인한다. 가로 이상 너비와 세로 이상 높이에 각각의 한계를 적용한다. |
| [`ID037`](https://developer.apple.com/documentation/swiftui/view/defaulttabbarplacement%28_:%29)–[`ID039`](https://developer.apple.com/documentation/swiftui/view/textinputbordershape%28_:%29) | 고정 탭과 적응형 탭, 장면 부속 뷰의 가용성, 필드와 상위 뷰의 테두리 범위를 각각 대조한다. | 이 배치는 iPadOS 적응형 탭에 영향이 없다. 장면 단계와 부속 뷰 등장 및 퇴장을 분리한다. 형제 테두리와 포커스 표시를 확인한다. |
| [`ID040`](https://developer.apple.com/documentation/swiftui/view/toolbarcontainerbehavior%28_:%29)–[`ID043`](https://developer.apple.com/documentation/swiftui/view/toolbarminimizationsafeareaadjustment%28_:for:%29) | 열 전용 바와 부모로 모인 항목을 비교한다. `navigationBar`에 `onScrollDown`을 주고 가장자리 전에 역방향으로 스크롤한 뒤 끝까지 간다. | 기본 역방향 복원과 `atScrollEdge`를 비교한다. 기본 안전 영역 조정에서 통합된 상단 탭 바와 첫 표시 행을 기록하고 조정을 끈다. 모든 배치에 일반화하지 않는다. |
| [`ID044`](https://developer.apple.com/documentation/swiftui/view/toolbaroverflowmenu%28content:%29)–[`ID047`](https://developer.apple.com/documentation/swiftui/view/toolbarverticalcompressionbehavior%28_:%29) | 도구 모음을 좁히고 글자를 키운다. 제목 정렬, 수직 동작과 압축 우선순위는 따로 바꾼다. | 제목 경계, 보이는 동작, 명시적 더보기 항목과 메뉴 안 포커스 순서를 비교한다. 기기의 자동 선택은 관측해 기록한다. |

### 드래그와 스크롤, 스와이프

| Apple · `id` | 바꿀 조건 | 독립 관측 |
| --- | --- | --- |
| [`ID048`](https://developer.apple.com/documentation/swiftui/view/dragconfiguration%28_:%29)–[`ID053`](https://developer.apple.com/documentation/swiftui/view/dragcontainerselection%28_:containernamespace:%29) | 선택 항목과 미선택 항목을 끈다. 단일 식별자 또는 배열을 쓰고 중첩 컨테이너의 네임스페이스를 어긋나게 한다. | 가장 가까운 일치 선택, 실제 페이로드 순서와 강조된 원본 행을 비교한다. 식별자 타입과 키 경로를 보존한다. |
| [`ID054`](https://developer.apple.com/documentation/swiftui/view/draggable%28_:%29)–[`ID062`](https://developer.apple.com/documentation/swiftui/view/draggable%28containeritemid:containernamespace:%29) | 항목, 지연 평가 항목, 값 없음, 미리보기 빌더와 컨테이너 식별자를 따로 바꾼다. | 드래그 시작 여부, 미리보기 경계와 잘림을 비교한다. 이동 중 취소해 미리보기가 남거나 원본을 가리는지 확인한다. |
| [`ID063`](https://developer.apple.com/documentation/swiftui/view/dropconfiguration%28_:%29)–[`ID069`](https://developer.apple.com/documentation/swiftui/view/reordercontainer%28for:itemid:isenabled:move:%29) | 대상에 진입하고 벗어난다. 허용 여부를 바꾸고 `isEnabled`를 켜고 꺼서 섹션 안과 사이의 순서를 바꾼다. | 출발지와 대상의 세션 갱신을 확정된 이동과 분리한다. 취소와 놓기 후 예상 간격, 최종 식별자, 순서, 선택과 포커스를 비교한다. |
| [`ID070`](https://developer.apple.com/documentation/swiftui/view/scrollgestureaxislock%28_:%29) | 자동, 방향 고정, 해제로 대각선 이동한다. 단일 축 부모와 두 축 부모 아래에 두 축 스크롤을 차례로 둔다. | 단일 축 부모는 선호를 전달한다. 두 축 부모는 자체 적용한다. 두 오프셋과 다음 도달 가능한 컨트롤을 비교한다. |
| [`ID071`](https://developer.apple.com/documentation/swiftui/view/swipeactions%28edge:allowsfullswipe:content:onpresentationchanged:%29)–[`ID072`](https://developer.apple.com/documentation/swiftui/view/swipeactionscontainer%28%29) | 연속한 행의 동작을 열고 닫은 뒤 무해한 첫 동작을 끝까지 민다. 일반 스택과 `List`를 비교한다. | 기본은 끝 가장자리이며 전체 스와이프를 허용한다. 표시 콜백과 실행을 구분한다. `List`는 이미 행 닫기를 조정한다. |

### 시스템 화면과 UIKit

| Apple · `id` | 바꿀 조건 | 독립 관측 |
| --- | --- | --- |
| [`ID073`](https://developer.apple.com/documentation/swiftui/view/fileexporter%28ispresented:document:contenttype:defaultfilename:oncompletion:oncancellation:%29)–[`ID075`](https://developer.apple.com/documentation/swiftui/view/offercoderedemption%28options:ispresented:oncompletion:%29) | 문서 하나와 모음, 콘텐츠 타입과 취소를 바꾼다. 혜택 코드는 승인된 테스트 환경의 표시만 분리한다. | 내보내기는 완료 전 닫힘과 별도 취소 경로를 확인한다. 시스템으로 넘긴 시점과 앱 피드백을 기록한다. 이 분석에서는 구매하거나 파일을 저장하지 않는다. |
| [`ID076`](https://developer.apple.com/documentation/swiftui/view/photospicker%28ispresented:selection:selectionrange:selectionbehavior:matching:preferreditemencoding:%29)–[`ID077`](https://developer.apple.com/documentation/swiftui/view/photospicker%28ispresented:selection:selectionrange:selectionbehavior:matching:preferreditemencoding:photolibrary:%29) | 선택 경계의 직전, 경계, 직후를 확인한다. 범위를 열어 두고 라이브러리, 필터와 인코딩을 따로 바꾼다. | 열린 경계는 시스템 제한을 쓴다. 표시 항목, 선택 순서, 수와 확인 가능 상태를 비교한다. 반환 항목과 썸네일을 따로 보존한다. |
| [`ID078`](https://developer.apple.com/documentation/swiftui/view/photospickerautomaticdismissdisabled%28_:%29)–[`ID083`](https://developer.apple.com/documentation/swiftui/view/photospickeronsecondaryaction%28_:%29) | 인수 없이 자동 닫기 억제를 설정한 뒤 거짓을 준다. 확인 불가한 컨테이너 식별자를 쓰고 메타데이터 옵션을 바꿔 각 버튼을 누른다. | 수정자 기본값은 참이다. 확인 불가한 식별자는 `nil`처럼 취급된다. 동작 콜백, 항목, 남은 선택과 선택기 유지 여부를 비교한다. |
| [`ID084`](https://developer.apple.com/documentation/swiftui/view/photospickerprompt%28_:%29)–[`ID087`](https://developer.apple.com/documentation/swiftui/view/photospickertitle%28_:%29) | 안내문, 제목과 검색어를 따로 바꾼다. 전용 타입과 문자열 검색 입력을 구분한다. | 큰 글자에서 표시 문자열, 줄바꿈, 결과, 지우기와 포커스를 비교한다. |
| [`ID088`](https://developer.apple.com/documentation/swiftui/view/photosreferenceimageviewer%28asset:adjustedimage:onprocessingcompletion:%29)–[`ID095`](https://developer.apple.com/documentation/swiftui/view/photosreferenceimageviewer%28pickerresult:onprocessingcompletion:%29) | 자산, 파일, 선택 항목과 선택 결과를 구분한다. 폐기할 수 있는 데이터로 원본, 보정, 읽을 수 없는 보정을 대조한다. | 시트, 실제 이미지와 완료 결과 식별자를 확인한다. 처리 결과가 원본을 대체할 수 있다. 사용자 라이브러리에서 파괴적 비교를 실행하지 않는다. |
| [`ID096`](https://developer.apple.com/documentation/swiftui/view/photossharedalbumcreationsheet%28ispresented:defaulttitle:defaultsharingpolicy:photolibrary:oncompletion:%29)–[`ID099`](https://developer.apple.com/documentation/swiftui/view/photossharedalbumpostingsheet%28ispresented:items:defaultalbumidentifier:photolibrary:completion:%29-9fot8) | 생성, 수정과 게시 시트를 구분한다. 식별자 없음과 유효한 값을 쓰고 결과 배열과 항목 배열을 대조한다. 공유 전 멈춘다. | 생성 정책이 `nil`이면 기본은 비공개다. 수정은 표시 시점에 식별자가 필요하다. 생성과 수정 취소는 완료 콜백을 건너뛴다. 게시에서 수동 앨범 선택을 확인한다. |
| [`ID100`](https://developer.apple.com/documentation/swiftui/view/recordingeditor%28_:%29) | 로컬 녹화 URL을 주고 편집기를 닫는다. | 편집 화면, `nil` 초기화와 복귀 포커스를 비교한다. |
| [`ID101`](https://developer.apple.com/documentation/uikit/uiview/reservedregion)–[`ID102`](https://developer.apple.com/documentation/uikit/uiviewcontroller/arrangementviewcontroller) | 컨트롤러 사이에서 뷰를 옮기고 예약 영역 안과 밖으로 이동한다. | 가장 가까운 배치 소유자와 실제 점유 영역을 따로 기록한다. 영역 타입만으로 사각형을 알 수 없다. |
| [`ID103`](https://developer.apple.com/documentation/uikit/uiviewcontroller/childforpreferredverticalbarbehavior)–[`ID104`](https://developer.apple.com/documentation/uikit/uiviewcontroller/preferredverticalbarbehavior) | 자식의 선호를 지정하고 자식을 제거한 뒤 자동과 비활성 수직 바를 비교한다. | 선택한 자식이 없으면 컨트롤러 선호를 확인한다. 채택된 컨트롤러와 보이는 바를 따로 기록한다. |
| [`ID105`](https://developer.apple.com/documentation/uikit/uiviewcontroller/registersceneaccessory%28_:%29)–[`ID108`](https://developer.apple.com/documentation/uikit/uiviewcontroller/unregistersceneaccessory%28_:%29) | 부속 뷰 등록값을 보존한다. `[]`와 비활성 영역 포함 조건에서 겹친 영역을 조회한다. 바 갱신은 따로 요청한다. 표시 중 등록을 해제한다. | 기본은 뷰 좌표계의 활성 겹침만 센다. 영역 변경 후 제약 갱신, 바 경계와 등록한 부속 뷰의 닫힘을 확인한다. |

## 남길 근거

프로젝트 빌드와 배포 대상을 고정한다. 앱 프레임, 시스템 소유 화면, 콜백과 복귀 첫 프레임을 구분한다. 콘텐츠를 고정하고 새 시작, 단일 동작, 어두운 테마와 확대 글자를 반복한다. 사각형, 텍스트와 픽셀에 더해 접근성 이름, 역할, 순서와 다음 가능 동작을 비교한다. 중단과 하드웨어 부재를 별도 결과로 남긴다.

[모델 변환](mobile-model.md)에는 관측된 적용값, 좌표계, 순서와 식별자를 남긴다. 예약 영역은 뷰 일부와만 겹칠 수 있어 균일한 인셋으로 바꾸면 차이를 잃는다. 표시 플래그만으로 소유자, 반환값과 복원 포커스를 알 수 없다. 누락 사실을 각각 명시한다. 독립 앱 기준, 변환 모델과 두 렌더러를 따로 확인한다. 이 분석에서 앱을 실행하지 않았다. 실행과 렌더링은 모두 미검증이다.
