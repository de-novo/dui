[English](../en/flutter-lifecycle-scenarios.md) | [简体中文](../zh-CN/flutter-lifecycle-scenarios.md) | 한국어

# Flutter 식별, 생명주기와 복원 시나리오

[#2038](https://github.com/de-novo/dui/issues/2038)과 [#2048](https://github.com/de-novo/dui/issues/2048)에 대한 비교 제안이다. 실행과 픽셀은 `unverified`다. 초기, 편집, 기본, 복원 값은 서로 다른 합성값을 쓴다. 확인점마다 출현 ID, 소스, 부모 슬롯, 관측한 키 비교, 소유자, 프레임, 범위 경로, 앱 수명을 기록한다. 같은 동작을 새 상태와 유지된 상태에서 비교한다. 과거 근거는 변경하지 않는다.

## [요소 식별](flutter-identity.md)

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| U01 | `StatefulWidget` · `A → B → A` | 타입, 키, 위치를 유지한다. 교체 전에 편집한다. 살아남은 요소의 초기화 한 번, 매 갱신의 전후 값과 결과 프레임을 확인한다. <a id="case-u01"></a> |
| U02 | `Key('x')` · `ValueKey<String>('x')` · `ValueKey<Object>('x')` | 앞 쌍의 동등성과 마지막 키의 런타임 타입 차이를 확인한다. 새 `UniqueKey`로 재마운트를 대조한다. <a id="case-u02"></a> |
| U03 | `ObjectKey` · `ValueKey` | 값이 같고 비교가 안정적인 별도 객체를 쓴다. 교환 후 동일성, 동등성, 유지된 편집값을 비교한다. <a id="case-u03"></a> |
| U04 | `[A,B,C] → [C,A,B]` | 키 없는 형제, 고정 키, 인덱스 콜백 유무에 따른 지연 빌더를 비교한다. 행별 상태 소유자, 포커스 유지, 폐기를 확인한다. <a id="case-u04"></a> |
| U05 | `GlobalKey` · `F → F` · `F → F+1` | 다른 테마 아래 부모 간에 자식을 같은 프레임에서 옮긴 뒤 프레임 마무리를 사이에 두고 반복한다. 비활성화, 활성화, 폐기, 의존성과 색을 비교한다. <a id="case-u05"></a> |
| U06 | `GlobalKey` × 2 | 두 분기에 전역 키 하나를 동시에 둔다. 진단 시점과 단언 모드를 기록한다. 식별자 충돌은 콘텐츠 누락과 구분한다. <a id="case-u06"></a> |
| U07 | [`CupertinoDatePicker`](https://github.com/flutter/flutter/blob/fd84ba6db81a704a5cc59ea539c3ecc244c930b3/packages/flutter/lib/src/cupertino/date_picker.dart#L782) · `time → date` | 같은 키와 새 키를 대조한다. 기존 시간 상태의 모드 단언과 별도로 생성된 날짜 상태를 기록한다. <a id="case-u07"></a> |
| U08 | `AutomaticKeepAliveClientMixin` · `true → false` | 캐시 범위 밖으로 나갔다가 돌아온다. 유지 요청 갱신 후 반복한다. 마운트 수명, 스크롤값, 저장한 행 데이터를 분리해 비교한다. <a id="case-u08"></a> |

## [갱신과 컨트롤러](flutter-state-index.md)

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| U09 | `InheritedWidget` · `dependOnInheritedWidgetOfExactType` · `getInheritedWidgetOfExactType` | 자식을 고정하고 제공자 항목 하나를 바꾼다. 구독자, 한 번 읽은 자식, 알림 필터와 제공자 부재를 비교한다. <a id="case-u09"></a> |
| U10 | `ValueNotifier<List>` · `A → A → B` | 같은 리스트를 편집해 재대입한 뒤 새 일반 리스트를 준다. 프레임 진행 전후의 세터 호출, 알림, 빌드 수를 센다. <a id="case-u10"></a> |
| U11 | `ValueListenableBuilder` · `A → B → dispose` | 교체와 폐기 후에 두 소스 모두에서 알린다. 활성 구독만 새 값을 전달할 수 있다. 픽셀과 별개로 잔존 리스너를 확인한다. <a id="case-u11"></a> |
| U12 | `FutureBuilder` · `A → B` | 이전 퓨처를 마지막에 완료한다. 오래된 완료가 무시되는지 확인하고 동기 완료와 지연 완료를 대조한다. 실제로 본 대기 프레임을 기록한다. <a id="case-u12"></a> |
| U13 | `StreamBuilder` · `data → error → done` | 이벤트 대기 중 교체해 반복한다. 취소와 유지값은 표시용으로 선택된 스냅샷과 구분해 확인한다. <a id="case-u13"></a> |
| U14 | `TextField` · `external → local → external` | 선택과 조합 문자가 있는 상태로 시작한다. 복사된 편집값, 리스너 이동, 지역 객체 폐기, 독립 포커스 소유를 확인한다. <a id="case-u14"></a> |
| U15 | `TextFormField` · `initialValue A → edit B → initialValue C → reset` | 키를 유지한다. 저장한 초기 텍스트, 현재 필드 값, 표시 텍스트, 콜백을 즉시 그리고 다음 프레임에 비교한다. 새 키로 반복한다. <a id="case-u15"></a> |
| U16 | `setState` · `dispose` | 지연 갱신을 예약하고 하위 트리를 제거한 뒤 작업을 완료한다. 단언을 켜고 취소된 작업과 뒤늦은 갱신을 비교한다. 상태가 여전히 마운트됐는지 기록한다. <a id="case-u16"></a> |

## [복원](flutter-restoration.md)

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| U17 | `restorationScopeId` × `restorationId` × `enabled` | 범위, 자식 ID, 플랫폼 복원의 유무를 조합한다. 루트 도착, 자식 버킷, 등록, 저장값을 확인한다. 초기 복원 콜백은 데이터가 없어도 발생할 수 있다. <a id="case-u17"></a> |
| U18 | `RestorableStringN` · `absent → null → '' → 'A'` | 널이 아닌 기본값으로 키 부재, 저장 널, 빈 문자열을 구분한다. 기본값 생성, 디코딩, 값 초기화를 비교한다. <a id="case-u18"></a> |
| U19 | `bucket A/x` · `bucket B/x` | 다른 부모에 같은 지역 ID를 쓰고 같은 부모 안에서는 프레임 마무리까지 충돌시킨다. 소유자와 충돌 진단을 기록한다. <a id="case-u19"></a> |
| U20 | `A/x → A/y → B/y` | 상태를 유지하며 버킷 이름과 위치를 바꾼다. 루트를 다른 데이터로 교체한다. 버킷 이동, 새 등록, 재복원을 구분한다. <a id="case-u20"></a> |
| U21 | `RestorableTextEditingController` · `A → B` | 비어 있지 않은 선택과 조합 범위를 쓴다. 제출한 문자열은 별도 기록한다. 복원 텍스트와 사라진 범위를 외부 관리 컨트롤러와 대조한다. <a id="case-u21"></a> |
| U22 | `DropdownMenuFormField` · `A/X, B/X → B/Y` | 뒤의 중복 항목을 선택하고 저장한 뒤 재정렬한다. 로캘 변경 후 반복한다. 첫 일치 레이블, 널 가능 결과, 폼 값, 표시 텍스트를 비교한다. <a id="case-u22"></a> |
| U23 | `RestorableDateTime` · `UTC → local` · `09:37` | 밀리초 미만 값이 있는 시각에서 시간대를 바꾼다. 시·분과 에포크 시각을 따로 디코딩한다. 저장 순서 `[37, 9]`를 확인한다. <a id="case-u23"></a> |
| U24 | `RestorableEnum` · `index → name` | 열거 항목 재정렬, 이름 삭제, 호환되지 않는 저장 타입을 비교한다. 단언 모드와 기본값을 따로 확인한다. <a id="case-u24"></a> |
| U25 | `keepScrollOffset` × `restorationId` × `PageStorageKey` | 구분할 위치로 스크롤하고 동작 완료를 기다린다. 자식만 재생성하고 다음에는 트리를 재생성한다. 페이지 저장 조회, 등록 위치, 레이아웃 후 범위 보정을 비교한다. <a id="case-u25"></a> |
| U26 | `PageView` · `1.5` · `320 → 480` | 스냅을 끄고 소수 페이지를 저장한 뒤 뷰포트 폭을 바꾼다. 페이지 번호, 뷰포트 비율, 다시 계산한 픽셀을 비교한다. 이차원 뷰의 두 축에서도 독립적으로 반복한다. <a id="case-u26"></a> |
| U27 | `Page A → push B → restorablePush C → Page D` | 모두 복원 가능한 경로와 대조한다. 일반 푸시에서 끊김, 새 페이지 경계, 파서 입력, 등록된 경로 퓨처의 재연결을 확인한다. <a id="case-u27"></a> |
| U28 | `WidgetTester.restartAndRestore` · `restoreFrom` | 등록된 값과 미등록 프로세스 전역값을 바꾼다. 데이터 재주입, 새 루트, 실제 새 프로세스를 비교한다. 살아남은 전역값으로 복원을 입증할 수 없다. <a id="case-u28"></a> |

## [생명주기와 리로드](flutter-lifecycle.md)

| ID | 입력과 변경 | 비교 기준 |
| --- | --- | --- |
| U29 | `∅ → P` · `D → P` · `P → P` | 목표만 전달, 경로 확장, 바인딩 변화 없음을 대조한다. 원본 메시지, 생성 상태, 리스너 콜백, 프레임을 분리한다. 표의 30행 전체에 반복한다. <a id="case-u29"></a> |
| U30 | `R → P → R` | `I → H → P`와 `H → I → R`를 예상한다. 복귀 시 `onRestart`와 `onShow`를 확인한다. 스케줄러 조건과 표시 프레임을 구분한다. <a id="case-u30"></a> |
| U31 | `AppLifecycleListener` · `attach → dispose` | 첫 전이 뒤 연결하고 상태를 바꾸고 폐기한 뒤 반복한다. 초기 재생과 폐기 후 콜백이 없는지 확인한다. 종료 요청은 별도 관측한다. <a id="case-u31"></a> |
| U32 | `Android` · `focus true → false → true` | 액티비티 재개를 유지한다. 창 포커스, 앱 상태, 편집 포커스, 텍스트 선택, 키보드, 경로를 연결한다. 정지와 재개에 걸쳐 반복한다. <a id="case-u32"></a> |
| U33 | `iOS` · `active → inactive → active` | 실제 배경 전환을 넣어 반복한다. 장면, 보이는 컨트롤러, 생명주기 채널, 복원 자료를 대조한다. 중단만으로 프로세스 종료를 추론하지 않는다. <a id="case-u33"></a> |
| U34 | `Image` · `PaginatedDataTable` · `reassemble` | 기존 리로드 기록에서 이미지 제공자 재해석, 캐시 갱신과 재마운트를 구분한다. 앞선 편집과 행 순서를 따로 확인한다. <a id="case-u34"></a> |
| U35 | `initState` · `build` · `main` | 구분되는 초기화 표시로 디버그 리로드, 핫 재시작, 새 프로세스 시작을 대조한다. 거부된 리로드와 유지한 전역값을 기록한다. 알려진 프레임에서만 모델 근거를 비교한다. <a id="case-u35"></a> |
| U36 | `Android` · `iOS` · `cold → edit → restore` | 별도 허용된 기기 실행에서 엔진 옵션과 OS 데이터 전달을 확인한다. 복원 끄기, ID 누락, 마지막 콜백 누락, 초기 설치 기준에서 반복한다. 기기 근거가 없으면 미검증으로 둔다. <a id="case-u36"></a> |

확인점마다 [호스트 기록](flutter-observations.md), [모델 추적](flutter-traces.md), 표시 기하, 시맨틱, 독립 픽셀 근거를 비교한다. 미확인 소유권과 프레임 부재를 명시한다. 표현할 개념이 없는 경우와 비교 캡처가 없는 경우의 판정은 다르다. 위 시나리오는 [기본 경로](flutter-host.md)를 바꾸지 않는다.
