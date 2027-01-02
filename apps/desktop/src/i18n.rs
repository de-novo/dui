//! Trilingual UI strings (`en`, `ko`, `zh-CN`) aligned 1:1 with `apps/canvas/src/i18n/messages.ts`.
use crate::model_card::Unpainted;
use dui_render_gpui::viewer::{
    live::{LiveNotice, StandIn},
    unproven_size::MAY_BE_INCOMPLETE,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UiLang {
    En,
    Ko,
    ZhCn,
}

impl UiLang {
    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "ko" | "ko-kr" => Self::Ko,
            "zh" | "zh-cn" | "zh-hans" => Self::ZhCn,
            _ => Self::En,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::En => Self::Ko,
            Self::Ko => Self::ZhCn,
            Self::ZhCn => Self::En,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Ko => "한국어",
            Self::ZhCn => "简体中文",
        }
    }

    pub fn open_comments(self, open: usize) -> String {
        match self {
            Self::En => format!("{open} unresolved"),
            Self::Ko => format!("미해결 코멘트 {open}개"),
            Self::ZhCn => format!("{open} 条待处理评论"),
        }
    }

    pub fn diff_counts(self, changed: usize, added: usize, removed: usize) -> String {
        match self {
            Self::En => format!("{changed} changed · {added} added · {removed} removed"),
            Self::Ko => format!("변경 {changed} · 추가 {added} · 삭제 {removed}"),
            Self::ZhCn => format!("变更 {changed} · 新增 {added} · 删除 {removed}"),
        }
    }

    pub fn screens_changed(self, count: usize) -> String {
        match self {
            Self::En => format!("{count} changed"),
            Self::Ko => format!("{count}개 변경됨"),
            Self::ZhCn => format!("{count} 处变更"),
        }
    }

    pub fn cards_wait(self, count: usize) -> String {
        match self {
            Self::En if count == 1 => "1 card waits to be drawn".to_owned(),
            Self::En => format!("{count} cards wait to be drawn"),
            Self::Ko => format!("카드 {count}개가 그릴 차례를 기다리는 중"),
            Self::ZhCn => format!("{count} 张卡片等待绘制"),
        }
    }

    pub fn screens(self, count: usize) -> String {
        match self {
            Self::En => format!("{count} screens"),
            Self::Ko => format!("화면 {count}개"),
            Self::ZhCn => format!("{count} 个界面"),
        }
    }

    pub fn unpainted(self, why: &Unpainted) -> String {
        use Unpainted::{
            InvalidExpanded, InvalidSource, LayoutFailed, NoComponent, NoModel, NoScreen,
        };
        match (self, why) {
            (Self::En, NoModel) => "no source model archived for this run".to_owned(),
            (Self::Ko, NoModel) => "이 실행에 보관된 소스 모델이 없습니다".to_owned(),
            (Self::ZhCn, NoModel) => "此次运行没有归档的源模型".to_owned(),
            (Self::En, NoScreen(path)) => format!("source model has no screen for {path}"),
            (Self::Ko, NoScreen(path)) => format!("소스 모델에 {path} 화면이 없습니다"),
            (Self::ZhCn, NoScreen(path)) => format!("源模型中没有 {path} 界面"),
            (Self::En, NoComponent(from, name)) => {
                format!("the {} model has no component {name}", from.label())
            }
            (Self::Ko, NoComponent(from, name)) => {
                format!("{} 모델에 {name} 컴포넌트가 없습니다", from.label())
            }
            (Self::ZhCn, NoComponent(from, name)) => {
                format!("{} 模型中没有组件 {name}", from.label())
            }
            (Self::En, InvalidExpanded(why)) => format!("invalid expanded model: {why}"),
            (Self::Ko, InvalidExpanded(why)) => format!("확장 모델이 올바르지 않습니다: {why}"),
            (Self::ZhCn, InvalidExpanded(why)) => format!("展开模型无效：{why}"),
            (Self::En, InvalidSource(why)) => format!("invalid source model: {why}"),
            (Self::Ko, InvalidSource(why)) => format!("소스 모델이 올바르지 않습니다: {why}"),
            (Self::ZhCn, InvalidSource(why)) => format!("源模型无效：{why}"),
            (Self::En, LayoutFailed(why)) => format!("layout failed: {why}"),
            (Self::Ko, LayoutFailed(why)) => format!("레이아웃 실패: {why}"),
            (Self::ZhCn, LayoutFailed(why)) => format!("布局失败：{why}"),
        }
    }

    /// The words for a card that is too narrow for the notice.
    pub fn short_notice(self, notice: &LiveNotice) -> Option<&'static str> {
        let title = notice.shortest_title()?;
        if matches!(notice, LiveNotice::Preview(_)) {
            return Some(match self {
                Self::En => title,
                Self::Ko => "미리보기",
                Self::ZhCn => "预览",
            });
        }
        let incomplete = matches!(notice, LiveNotice::Incomplete(_));
        let no_source = matches!(notice, LiveNotice::NoSource(_));
        Some(match self {
            Self::En => title,
            Self::Ko if no_source => "서버 없음",
            Self::ZhCn if no_source => "无服务器",
            Self::Ko if incomplete => "불완전",
            Self::Ko => "미완성",
            Self::ZhCn if incomplete => "不完整",
            Self::ZhCn => "未完成",
        })
    }

    /// Why the shown picture is not what the developer's running server has.
    pub fn live_notice(self, notice: &LiveNotice) -> &'static str {
        match (self, notice) {
            (Self::En, _) => notice.title(),
            (Self::Ko, LiveNotice::Loading) => "이전 화면: 불러오는 중",
            (Self::Ko, LiveNotice::Measuring) => "미완성: 크기 계산 중",
            (Self::Ko, LiveNotice::Partial(_)) => "미완성: 일부가 빠짐",
            (Self::Ko, LiveNotice::Unsettled(_)) => "미완성: 크기 불일치",
            (Self::Ko, LiveNotice::Incomplete(_)) => "불완전: 일부를 그리지 못함",
            (Self::Ko, LiveNotice::Opening(_)) => "아직 여는 중",
            (Self::Ko, LiveNotice::Computing) => "계산 중, 이전 화면일 수도",
            (Self::Ko, LiveNotice::Silent(_)) => "이전일 수도: 서버 무응답",
            (Self::Ko, LiveNotice::Old(_)) => "이전 화면: 변경 반영 안 됨",
            (Self::Ko, LiveNotice::TimeLimit { .. }) => "시간 제한 초과: 다시 시도",
            (Self::Ko, LiveNotice::Preview(_)) => "저장된 미리보기",
            (Self::Ko, LiveNotice::NotShown(_)) => "현재 페이지를 그리지 못함",
            (Self::Ko, LiveNotice::Unbuilt(_)) => "이전일 수도: 새 소스 있음",
            (Self::Ko, LiveNotice::NoSource(_)) => "빌드도 서버도 없음",
            (Self::ZhCn, LiveNotice::Loading) => "旧画面：正在加载更改",
            (Self::ZhCn, LiveNotice::Measuring) => "未完成：仍在计算尺寸",
            (Self::ZhCn, LiveNotice::Partial(_)) => "未完成：缺少一部分",
            (Self::ZhCn, LiveNotice::Unsettled(_)) => "未完成：尺寸不一致",
            (Self::ZhCn, LiveNotice::Incomplete(_)) => "不完整：部分内容未绘制",
            (Self::ZhCn, LiveNotice::Opening(_)) => "此界面仍在打开",
            (Self::ZhCn, LiveNotice::Computing) => "仍在计算，可能是旧画面",
            (Self::ZhCn, LiveNotice::Silent(_)) => "可能是旧画面：服务器无响应",
            (Self::ZhCn, LiveNotice::Old(_)) => "旧画面：最后更改未显示",
            (Self::ZhCn, LiveNotice::TimeLimit { .. }) => "超过时间限制：请重试",
            (Self::ZhCn, LiveNotice::Preview(_)) => "已保存的预览",
            (Self::ZhCn, LiveNotice::NotShown(_)) => "未能绘制当前页面",
            (Self::ZhCn, LiveNotice::Unbuilt(_)) => "可能是旧画面：有更新的源码",
            (Self::ZhCn, LiveNotice::NoSource(_)) => "没有构建，也没有服务器",
        }
    }

    /// The reason of a notice. dui has words of its own for the time limit only; the others come from
    /// the server or the page.
    pub fn live_reason(self, notice: &LiveNotice) -> Vec<String> {
        let words = match (self, notice) {
            (
                Self::Ko,
                LiveNotice::TimeLimit {
                    seconds, picture, ..
                },
            ) => [
                match picture {
                    StandIn::SavedPreview => "저장된 미리보기이며 실행 중인 페이지가 아닙니다.",
                    StandIn::Old => "이전 실행의 오래된 그림입니다.",
                    StandIn::Unfinished => "미완성 그림이며 일부가 빠져 있습니다.",
                    StandIn::Unsettled => "미완성 그림이며 크기가 서로 맞지 않습니다.",
                }
                .to_owned(),
                format!("페이지가 프로세서 시간 {seconds}초를 모두 썼습니다."),
                "지금 이 컴퓨터가 너무 느리거나,".to_owned(),
                "페이지의 스크립트가 끝나지 않는 것일 수 있습니다.".to_owned(),
            ],
            (
                Self::ZhCn,
                LiveNotice::TimeLimit {
                    seconds, picture, ..
                },
            ) => [
                match picture {
                    StandIn::SavedPreview => "已保存的预览，不是运行中的页面。",
                    StandIn::Old => "旧画面，来自之前的运行。",
                    StandIn::Unfinished => "画面未完成，缺少一部分。",
                    StandIn::Unsettled => "画面未完成，尺寸不一致。",
                }
                .to_owned(),
                format!("页面用完了 {seconds} 秒处理器时间。"),
                "这台电脑现在可能太慢，".to_owned(),
                "或者页面的某个脚本不会结束。".to_owned(),
            ],
            _ => return notice.reason().to_vec(),
        };
        // Behind the words about the limit stand the elements whose content is missing.
        let missing = notice.reason().iter().skip(words.len());
        words.iter().chain(missing).cloned().collect()
    }

    /// How many elements of a screen changed, as its badge says it.
    pub fn changed_elements(self, count: usize) -> String {
        match self {
            Self::En => format!("{count} el"),
            Self::Ko => format!("{count}요소"),
            Self::ZhCn => format!("{count} 处元素"),
        }
    }
}

pub struct Strings {
    pub select_workspace: &'static str,
    pub theme_dark: &'static str,
    pub theme_light: &'static str,
    pub collapse_rail: &'static str,
    pub archive: &'static str,
    pub back_to_overview: &'static str,
    pub find_screen: &'static str,
    pub no_matching_screens: &'static str,
    pub map_options: &'static str,
    pub compare_captures: &'static str,
    pub diff_title: &'static str,
    pub before_capture: &'static str,
    pub after_capture: &'static str,
    pub try_again: &'static str,
    pub refresh: &'static str,
    pub workspace_empty: &'static str,
    pub widths: &'static str,
    pub matched: &'static str,
    pub unmatched: &'static str,
    pub not_observed: &'static str,
    pub capture_verified: &'static str,
    pub observed_heading: &'static str,
    pub visible_match: &'static str,
    pub did_not_settle: &'static str,
    pub screen_evidence: &'static str,
    pub project_condition: &'static str,
    pub default_readiness: &'static str,
    pub states_and_widths: &'static str,
    pub links: &'static str,
    pub no_links: &'static str,
    pub link_back: &'static str,
    pub link_forward: &'static str,
    pub link_go: &'static str,
    pub link_keys: &'static str,
    pub link_click_goes: &'static str,
    pub link_click_inspects: &'static str,
    pub link_discovered: &'static str,
    pub link_observed: &'static str,
    pub link_here: &'static str,
    pub link_external: &'static str,
    pub link_no_screen: &'static str,
    pub link_computed: &'static str,
    pub link_several: &'static str,
    pub link_ambiguous: &'static str,
    pub link_conflict: &'static str,
    pub departure_state: &'static str,
    pub no_element_tree: &'static str,
    pub no_element_history: &'static str,
    pub no_element_missing: &'static str,
    pub no_element_several: &'static str,
    pub verified: &'static str,
    pub unverified: &'static str,
    pub may_be_incomplete: &'static str,
    pub mock_data: &'static str,
    pub not_found: &'static str,
    pub unrenderable: &'static str,
    pub reads_map: &'static str,
    pub waits_for_turn: &'static str,
    pub capture_evidence: &'static str,
    pub review_comments: &'static str,
    pub comment_placeholder: &'static str,
    pub post: &'static str,
    pub resolve: &'static str,
    pub reopen: &'static str,
    pub no_comments: &'static str,
    pub target_screen: &'static str,
    pub target_width: &'static str,
    pub target_transition: &'static str,
    pub before: &'static str,
    pub after: &'static str,
    pub overlay: &'static str,
    pub need_two_runs: &'static str,
    pub no_changes: &'static str,
    pub inspect_1x: &'static str,
    pub close: &'static str,
    pub compare: &'static str,
    pub compare_off: &'static str,
    pub changed_only: &'static str,
    pub diff_elements: &'static str,
    pub diff_after: &'static str,
    pub diff_before: &'static str,
    pub diff_pixels: &'static str,
    pub no_ui_changes: &'static str,
    pub added: &'static str,
    pub removed: &'static str,
    pub changed: &'static str,
    pub comment_open: &'static str,
    pub comment_resolved: &'static str,
    pub overlay_short: &'static str,
    pub element_inspector: &'static str,
    pub box_model: &'static str,
    pub attributes: &'static str,
    pub expand_rail: &'static str,
    pub zoom_in: &'static str,
    pub zoom_out: &'static str,
    pub zoom_fit: &'static str,
    pub zoom_full: &'static str,
    pub compare_next: &'static str,
}

pub fn strings(lang: UiLang) -> &'static Strings {
    match lang {
        UiLang::En => &EN,
        UiLang::Ko => &KO,
        UiLang::ZhCn => &ZH_CN,
    }
}

static EN: Strings = Strings {
    select_workspace: "Select workspace",
    theme_dark: "Dark theme",
    theme_light: "Light theme",
    collapse_rail: "Collapse rail",
    archive: "Archive",
    back_to_overview: "Back to overview",
    find_screen: "Find screen",
    no_matching_screens: "No matching screens",
    map_options: "Map options",
    compare_captures: "Compare captures",
    diff_title: "Capture diff",
    before_capture: "Before capture",
    after_capture: "After capture",
    try_again: "Try again",
    refresh: "Refresh",
    workspace_empty: "No captures in ~/.dui/dui.db yet.",
    widths: "Widths",
    matched: "Matched",
    unmatched: "Not matched",
    not_observed: "Not observed",
    capture_verified: "Capture verified",
    observed_heading: "Observed heading",
    visible_match: "Visible match",
    did_not_settle: "Page did not settle",
    screen_evidence: "Screen verification",
    project_condition: "Project condition",
    default_readiness: "Default readiness only",
    states_and_widths: "States & widths",
    links: "Links",
    no_links: "No outgoing links recorded.",
    link_back: "Back",
    link_forward: "Forward",
    link_go: "Go",
    link_keys: "L next, Enter go, Alt+click inspect",
    link_click_goes: "Click: go",
    link_click_inspects: "Click: inspect",
    link_discovered: "Discovered",
    link_observed: "Observed",
    link_here: "Stays on this screen",
    link_external: "External, not opened",
    link_no_screen: "Unresolved, no screen",
    link_computed: "Unresolved, address computed at run time",
    link_several: "Unresolved, leads to several places",
    link_ambiguous: "Unresolved, several screens match",
    link_conflict: "its own address says",
    departure_state: "replay ran in state",
    no_element_tree: "no element: the step names a place in the tree",
    no_element_history: "no element: the step went through the history",
    no_element_missing: "no element has the ID that the step names",
    no_element_several: "several elements have the ID that the step names",
    verified: "Verified",
    unverified: "Unverified",
    may_be_incomplete: MAY_BE_INCOMPLETE,
    mock_data: "Mock data",
    not_found: "Not found",
    unrenderable: "Unrenderable",
    reads_map: "Reading the saved map",
    waits_for_turn: "Waiting to be drawn",
    capture_evidence: "Capture evidence",
    review_comments: "Review comments",
    comment_placeholder: "Leave review feedback…",
    post: "Post",
    resolve: "Resolve",
    reopen: "Reopen",
    no_comments: "No review comments on this screen yet.",
    target_screen: "Screen",
    target_width: "Width",
    target_transition: "Transition",
    before: "Before",
    after: "After",
    overlay: "Pixel difference overlay",
    need_two_runs: "Capture at least two runs for this project to compare changes.",
    no_changes: "All cells match between these captures.",
    inspect_1x: "Inspect 1:1",
    close: "Close",
    compare: "Compare",
    compare_off: "No diff",
    changed_only: "Changed only",
    diff_elements: "Elements",
    diff_after: "After",
    diff_before: "Before",
    diff_pixels: "Pixel",
    no_ui_changes: "No UI changes",
    added: "Added",
    removed: "Removed",
    changed: "Changed",
    comment_open: "open",
    comment_resolved: "resolved",
    overlay_short: "Overlay",
    element_inspector: "Element inspector",
    box_model: "Box model",
    attributes: "Attributes",
    expand_rail: "Expand rail",
    zoom_in: "Zoom in",
    zoom_out: "Zoom out",
    zoom_fit: "Fit map",
    zoom_full: "Actual size",
    compare_next: "Compare with the next capture",
};

static KO: Strings = Strings {
    select_workspace: "워크스페이스 선택",
    theme_dark: "다크 테마",
    theme_light: "라이트 테마",
    collapse_rail: "사이드바 접기",
    archive: "아카이브",
    back_to_overview: "개요로 돌아가기",
    find_screen: "화면 찾기",
    no_matching_screens: "일치하는 화면이 없습니다",
    map_options: "지도 옵션",
    compare_captures: "캡처 비교",
    diff_title: "캡처 변경 비교",
    before_capture: "이전 캡처",
    after_capture: "이후 캡처",
    try_again: "다시 시도",
    refresh: "새로고침",
    workspace_empty: "~/.dui/dui.db에 저장된 캡처가 없습니다.",
    widths: "폭",
    matched: "일치",
    unmatched: "불일치",
    not_observed: "관측되지 않음",
    capture_verified: "캡처 검증됨",
    observed_heading: "관측한 제목",
    visible_match: "보이는 요소",
    did_not_settle: "페이지 안정화 미확인",
    screen_evidence: "화면 검증",
    project_condition: "프로젝트 조건",
    default_readiness: "기본 준비 조건만 확인",
    states_and_widths: "상태 및 폭",
    links: "링크",
    no_links: "기록된 링크가 없습니다.",
    link_back: "뒤로",
    link_forward: "앞으로",
    link_go: "이동",
    link_keys: "L 다음, Enter 이동, Alt+클릭 검사",
    link_click_goes: "클릭: 이동",
    link_click_inspects: "클릭: 검사",
    link_discovered: "발견됨",
    link_observed: "관측됨",
    link_here: "이 화면에 머무름",
    link_external: "외부 주소, 열지 않음",
    link_no_screen: "미해결, 화면 없음",
    link_computed: "미해결, 실행 중 계산되는 주소",
    link_several: "미해결, 여러 곳으로 연결됨",
    link_ambiguous: "미해결, 여러 화면과 일치",
    link_conflict: "요소 자체의 주소:",
    departure_state: "재생이 실행된 상태",
    no_element_tree: "요소 없음: 단계가 트리의 위치를 가리킴",
    no_element_history: "요소 없음: 단계가 방문 기록으로 이동함",
    no_element_missing: "단계가 가리키는 ID를 가진 요소가 없음",
    no_element_several: "단계가 가리키는 ID를 가진 요소가 여러 개임",
    verified: "검증됨",
    unverified: "미검증",
    may_be_incomplete: "페이지가 불완전할 수 있음",
    mock_data: "목 데이터",
    not_found: "찾을 수 없음",
    unrenderable: "렌더 불가",
    reads_map: "저장된 맵을 읽는 중",
    waits_for_turn: "그릴 차례를 기다리는 중",
    capture_evidence: "캡처 증거",
    review_comments: "리뷰 코멘트",
    comment_placeholder: "리뷰 의견을 입력하세요…",
    post: "등록",
    resolve: "해결",
    reopen: "다시 열기",
    no_comments: "이 화면에 등록된 코멘트가 없습니다.",
    target_screen: "화면",
    target_width: "폭",
    target_transition: "전환",
    before: "이전",
    after: "이후",
    overlay: "픽셀 차이 오버레이",
    need_two_runs: "캡처를 비교하려면 이 프로젝트의 캡처가 2회 이상 필요합니다.",
    no_changes: "두 캡처의 모든 칸이 동일합니다.",
    inspect_1x: "1:1 전체 보기",
    close: "닫기",
    compare: "비교",
    compare_off: "비교 끄기",
    changed_only: "변경된 화면만",
    diff_elements: "요소",
    diff_after: "이후",
    diff_before: "이전",
    diff_pixels: "픽셀",
    no_ui_changes: "UI 변경 없음",
    added: "추가됨",
    removed: "삭제됨",
    changed: "변경됨",
    comment_open: "미해결",
    comment_resolved: "해결됨",
    overlay_short: "오버레이",
    element_inspector: "요소 인스펙터",
    box_model: "박스 모델",
    attributes: "속성",
    expand_rail: "사이드바 펼치기",
    zoom_in: "확대",
    zoom_out: "축소",
    zoom_fit: "지도 맞춤",
    zoom_full: "실제 크기",
    compare_next: "다음 캡처와 비교",
};

static ZH_CN: Strings = Strings {
    select_workspace: "选择工作区",
    theme_dark: "深色主题",
    theme_light: "浅色主题",
    collapse_rail: "收起侧栏",
    archive: "归档",
    back_to_overview: "返回概览",
    find_screen: "查找屏幕",
    no_matching_screens: "没有匹配的屏幕",
    map_options: "地图选项",
    compare_captures: "对比两次捕获",
    diff_title: "捕获差异",
    before_capture: "变更前捕获",
    after_capture: "变更后捕获",
    try_again: "重试",
    refresh: "刷新",
    workspace_empty: "~/.dui/dui.db 中暂无捕获记录。",
    widths: "宽度",
    matched: "匹配",
    unmatched: "不匹配",
    not_observed: "未观测",
    capture_verified: "捕获已验证",
    observed_heading: "观测到的标题",
    visible_match: "可见匹配",
    did_not_settle: "页面未稳定",
    screen_evidence: "页面验证",
    project_condition: "项目条件",
    default_readiness: "仅默认就绪检查",
    states_and_widths: "状态与宽度",
    links: "链接",
    no_links: "暂无已记录的链接。",
    link_back: "后退",
    link_forward: "前进",
    link_go: "前往",
    link_keys: "L 下一个，Enter 前往，Alt+点击检查",
    link_click_goes: "点击：前往",
    link_click_inspects: "点击：检查",
    link_discovered: "已发现",
    link_observed: "已观测",
    link_here: "停留在此界面",
    link_external: "外部地址，不打开",
    link_no_screen: "未解析，无对应界面",
    link_computed: "未解析，地址在运行时计算",
    link_several: "未解析，指向多个位置",
    link_ambiguous: "未解析，匹配多个界面",
    link_conflict: "元素自身的地址：",
    departure_state: "回放运行时的状态",
    no_element_tree: "无元素：步骤指向树中的位置",
    no_element_history: "无元素：步骤通过历史记录移动",
    no_element_missing: "没有元素具有步骤所指的 ID",
    no_element_several: "多个元素具有步骤所指的 ID",
    verified: "已验证",
    unverified: "未验证",
    may_be_incomplete: "页面可能不完整",
    mock_data: "模拟数据",
    not_found: "未找到",
    unrenderable: "无法渲染",
    reads_map: "正在读取保存的地图",
    waits_for_turn: "等待绘制",
    capture_evidence: "截图证据",
    review_comments: "评审评论",
    comment_placeholder: "输入评审意见…",
    post: "提交",
    resolve: "解决",
    reopen: "重新打开",
    no_comments: "此界面暂无评审评论。",
    target_screen: "界面",
    target_width: "宽度",
    target_transition: "跳转",
    before: "变更前",
    after: "变更后",
    overlay: "像素差异叠加层",
    need_two_runs: "此项目需要至少两次捕获才能对比变更。",
    no_changes: "两次捕获间全部单元格一致。",
    inspect_1x: "1:1 查看",
    close: "关闭",
    compare: "对比",
    compare_off: "关闭对比",
    changed_only: "仅看变更界面",
    diff_elements: "元素",
    diff_after: "变更后",
    diff_before: "变更前",
    diff_pixels: "像素",
    no_ui_changes: "无界面变更",
    added: "新增",
    removed: "已删除",
    changed: "已变更",
    comment_open: "待处理",
    comment_resolved: "已解决",
    overlay_short: "差异叠加",
    element_inspector: "元素检查器",
    box_model: "盒模型",
    attributes: "属性",
    expand_rail: "展开侧栏",
    zoom_in: "放大",
    zoom_out: "缩小",
    zoom_fit: "适应地图",
    zoom_full: "实际大小",
    compare_next: "与下一次捕获对比",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_card_has_room_for_every_notice_in_every_language() {
        let notices = [
            LiveNotice::Loading,
            LiveNotice::Measuring,
            LiveNotice::Partial(Vec::new()),
            LiveNotice::Unsettled(Vec::new()),
            LiveNotice::Incomplete(Vec::new()),
            LiveNotice::Opening(Vec::new()),
            LiveNotice::Computing,
            LiveNotice::Silent(Vec::new()),
            LiveNotice::Old(Vec::new()),
            LiveNotice::TimeLimit {
                seconds: 10,
                picture: StandIn::Old,
                reason: Vec::new(),
            },
            LiveNotice::Preview(Vec::new()),
            LiveNotice::NotShown(Vec::new()),
            LiveNotice::Unbuilt(Vec::new()),
            LiveNotice::NoSource(Vec::new()),
        ];
        for language in [UiLang::En, UiLang::Ko, UiLang::ZhCn] {
            for notice in &notices {
                let words = language.live_notice(notice);
                // A Korean or Chinese character takes the room of about two Latin letters.
                let letters: usize = words.chars().map(|c| 1 + usize::from(!c.is_ascii())).sum();
                assert!(letters <= 28, "{words}");
            }
            // A picture that is not final never stands on a card without a word.
            let short = language.short_notice(&LiveNotice::Measuring);
            assert_eq!(
                short,
                language.short_notice(&LiveNotice::Partial(Vec::new()))
            );
            assert!(short.is_some());
            assert_eq!(language.short_notice(&LiveNotice::Loading), None);
            let preview = LiveNotice::Preview(Vec::new());
            let short = language.short_notice(&preview).expect("words");
            assert!(
                language
                    .live_notice(&preview)
                    .to_lowercase()
                    .ends_with(&short.to_lowercase())
            );
        }
    }

    #[test]
    fn a_screen_over_the_time_limit_says_first_what_stands_there() {
        let first = |language: UiLang, picture| {
            let notice = LiveNotice::TimeLimit {
                seconds: 10,
                picture,
                reason: vec!["the words of the server".to_owned()],
            };
            language.live_reason(&notice).swap_remove(0)
        };
        let missing = LiveNotice::TimeLimit {
            seconds: 10,
            picture: StandIn::Old,
            reason: ["1", "2", "3", "4", "<x-card>"].map(str::to_owned).to_vec(),
        };
        for language in [UiLang::En, UiLang::Ko, UiLang::ZhCn] {
            let reason = language.live_reason(&missing);
            assert_eq!(reason.len(), 5);
            assert_eq!(reason[4], "<x-card>", "the missing content is named");
        }
        assert_eq!(first(UiLang::En, StandIn::Old), "the words of the server");
        assert_eq!(
            first(UiLang::Ko, StandIn::Old),
            "이전 실행의 오래된 그림입니다."
        );
        assert_eq!(
            first(UiLang::Ko, StandIn::SavedPreview),
            "저장된 미리보기이며 실행 중인 페이지가 아닙니다."
        );
        assert_eq!(
            first(UiLang::Ko, StandIn::Unfinished),
            "미완성 그림이며 일부가 빠져 있습니다."
        );
        assert_eq!(
            first(UiLang::ZhCn, StandIn::Unfinished),
            "画面未完成，缺少一部分。"
        );
        assert_eq!(
            first(UiLang::Ko, StandIn::Unsettled),
            "미완성 그림이며 크기가 서로 맞지 않습니다."
        );
        assert_eq!(
            first(UiLang::ZhCn, StandIn::Unsettled),
            "画面未完成，尺寸不一致。"
        );
        assert_eq!(
            first(UiLang::ZhCn, StandIn::Old),
            "旧画面，来自之前的运行。"
        );
        assert_eq!(
            first(UiLang::ZhCn, StandIn::SavedPreview),
            "已保存的预览，不是运行中的页面。"
        );
    }
}
