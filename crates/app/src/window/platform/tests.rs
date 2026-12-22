use super::windows::{
    record_original_wnd_proc, resolve_next_wnd_proc, should_block_sibling_zorder_change,
};
use std::collections::HashMap;
use windows_sys::Win32::UI::WindowsAndMessaging::{HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOZORDER};

const WIDGET_A: isize = 0x1001;
const WIDGET_B: isize = 0x1002;
const DESKTOP_HOST: isize = 0x2001;
const EXTERNAL_APP: isize = 0x3001;

fn is_widget(hwnd: isize) -> bool {
    hwnd == WIDGET_A || hwnd == WIDGET_B
}

#[test]
fn win_d_raise_desktop_allows_zorder_change() {
    assert!(!should_block_sibling_zorder_change(
        WIDGET_A,
        0,
        0,
        false,
        0,
        DESKTOP_HOST,
        false,
        is_widget,
    ));
}

#[test]
fn external_app_foreground_allows_zorder_change() {
    assert!(!should_block_sibling_zorder_change(
        WIDGET_A,
        0,
        0,
        false,
        0,
        EXTERNAL_APP,
        false,
        is_widget,
    ));
}

#[test]
fn clicking_sibling_widget_blocks_zorder_linkage() {
    assert!(should_block_sibling_zorder_change(
        WIDGET_A, 0, 0, false, WIDGET_B, WIDGET_B, false, is_widget,
    ));
}

#[test]
fn clicking_self_widget_allows_zorder_change() {
    assert!(!should_block_sibling_zorder_change(
        WIDGET_A, 0, 0, false, WIDGET_A, WIDGET_A, false, is_widget,
    ));
}

#[test]
fn stale_active_sibling_does_not_block_when_desktop_is_foreground() {
    assert!(!should_block_sibling_zorder_change(
        WIDGET_A,
        0,
        0,
        false,
        WIDGET_B,
        DESKTOP_HOST,
        false,
        is_widget,
    ));
}

#[test]
fn zero_foreground_falls_back_to_active_sibling() {
    assert!(should_block_sibling_zorder_change(
        WIDGET_A, 0, 0, false, WIDGET_B, 0, false, is_widget,
    ));
    assert!(!should_block_sibling_zorder_change(
        WIDGET_A, 0, 0, false, 0, 0, false, is_widget,
    ));
    assert!(!should_block_sibling_zorder_change(
        WIDGET_A,
        0,
        0,
        false,
        EXTERNAL_APP,
        0,
        false,
        is_widget,
    ));
}

#[test]
fn topmost_explicit_and_nozorder_flags_are_never_blocked() {
    assert!(!should_block_sibling_zorder_change(
        WIDGET_A,
        SWP_NOZORDER,
        0,
        false,
        WIDGET_B,
        WIDGET_B,
        false,
        is_widget,
    ));
    assert!(!should_block_sibling_zorder_change(
        WIDGET_A,
        0,
        HWND_TOPMOST as isize,
        false,
        WIDGET_B,
        WIDGET_B,
        false,
        is_widget,
    ));
    assert!(!should_block_sibling_zorder_change(
        WIDGET_A,
        0,
        HWND_NOTOPMOST as isize,
        false,
        WIDGET_B,
        WIDGET_B,
        false,
        is_widget,
    ));
    assert!(!should_block_sibling_zorder_change(
        WIDGET_A, 0, 0, true, WIDGET_B, WIDGET_B, false, is_widget,
    ));
    assert!(!should_block_sibling_zorder_change(
        WIDGET_A, 0, 0, false, WIDGET_B, WIDGET_B, true, is_widget,
    ));
}

#[test]
fn record_original_wnd_proc_rejects_self_and_zero() {
    let custom_proc = 0x7FF0_1234;
    let mut map = HashMap::new();

    assert!(!record_original_wnd_proc(&mut map, 0, 0x1000, custom_proc));
    assert!(!record_original_wnd_proc(
        &mut map,
        WIDGET_A,
        0,
        custom_proc
    ));
    assert!(!record_original_wnd_proc(
        &mut map,
        WIDGET_A,
        custom_proc,
        custom_proc
    ));
    assert!(map.is_empty());

    assert!(record_original_wnd_proc(
        &mut map,
        WIDGET_A,
        0x7FF0_0001,
        custom_proc
    ));
    assert_eq!(map.get(&WIDGET_A), Some(&0x7FF0_0001));
}

#[test]
fn record_original_wnd_proc_does_not_overwrite_existing_original() {
    let custom_proc = 0x7FF0_1234;
    let orig_proc = 0x7FF0_0001;
    let second_proc = 0x7FF0_9999;
    let mut map = HashMap::new();

    assert!(record_original_wnd_proc(
        &mut map,
        WIDGET_A,
        orig_proc,
        custom_proc
    ));
    assert!(record_original_wnd_proc(
        &mut map,
        WIDGET_A,
        second_proc,
        custom_proc
    ));
    assert_eq!(map.get(&WIDGET_A), Some(&orig_proc));
}

#[test]
fn resolve_next_wnd_proc_blocks_self_recursion() {
    let custom_proc = 0x7FF0_1234;
    let orig_proc = 0x7FF0_0001;
    let mut map = HashMap::new();

    assert_eq!(resolve_next_wnd_proc(&map, WIDGET_A, custom_proc), None);

    map.insert(WIDGET_A, 0);
    assert_eq!(resolve_next_wnd_proc(&map, WIDGET_A, custom_proc), None);

    map.insert(WIDGET_A, custom_proc);
    assert_eq!(resolve_next_wnd_proc(&map, WIDGET_A, custom_proc), None);

    map.insert(WIDGET_A, orig_proc);
    assert_eq!(
        resolve_next_wnd_proc(&map, WIDGET_A, custom_proc),
        Some(orig_proc)
    );
}

#[test]
fn plan_sink_widgets_skips_when_all_widgets_already_below_lowest_app() {
    use super::zorder::{plan_sink_widgets, ZOrderNode};

    let nodes = [
        ZOrderNode::NormalApp(EXTERNAL_APP),
        ZOrderNode::NormalApp(0x3002),
        ZOrderNode::NonTopmostWidget(WIDGET_A),
        ZOrderNode::NonTopmostWidget(WIDGET_B),
    ];
    assert_eq!(plan_sink_widgets(&nodes, &[WIDGET_A, WIDGET_B]), None);
}

#[test]
fn plan_sink_widgets_only_sinks_widgets_above_lowest_app() {
    use super::zorder::{plan_sink_widgets, ZOrderNode};

    // WIDGET_A 夹在两个普通应用之间，WIDGET_B 已经在最底层应用之下
    let nodes = [
        ZOrderNode::NormalApp(EXTERNAL_APP),
        ZOrderNode::NonTopmostWidget(WIDGET_A),
        ZOrderNode::NormalApp(0x3002),
        ZOrderNode::NonTopmostWidget(WIDGET_B),
    ];
    assert_eq!(
        plan_sink_widgets(&nodes, &[WIDGET_A, WIDGET_B]),
        Some((0x3002, vec![WIDGET_A]))
    );
}

#[test]
fn plan_sink_widgets_sinks_widget_floating_above_foreground_app() {
    use super::zorder::{plan_sink_widgets, ZOrderNode};

    // WIDGET_A 浮在 fg 之上（未出现在 fg 往下的链表中），WIDGET_B 已在 fg 之下
    let nodes = [
        ZOrderNode::NormalApp(EXTERNAL_APP),
        ZOrderNode::NonTopmostWidget(WIDGET_B),
    ];
    assert_eq!(
        plan_sink_widgets(&nodes, &[WIDGET_A, WIDGET_B]),
        Some((EXTERNAL_APP, vec![WIDGET_A]))
    );
}

#[test]
fn plan_sink_widgets_returns_none_without_normal_app() {
    use super::zorder::{plan_sink_widgets, ZOrderNode};

    let nodes = [ZOrderNode::NonTopmostWidget(WIDGET_A)];
    assert_eq!(plan_sink_widgets(&nodes, &[WIDGET_A]), None);
}
