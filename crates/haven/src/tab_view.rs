//! Rendering and keyboard handling for a tab's content area.

use haven_core::state::ViewMode;
use haven_ui::{
    AppContext, Context, DragMoveEvent, Empty, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, Render, StatefulInteractiveElement, Styled, Window, div, prelude::FluentBuilder,
    px,
};

use crate::actions::*;
use crate::hemlock_views::Panel;
use crate::store::Store;
use crate::tab::Tab;
use crate::theme::theme;
use crate::ui::empty_state;
use crate::views::{columns, grid, list, preview, start};

/// Drag marker for the preview splitter.
#[derive(Clone)]
pub struct PreviewSplitter;

impl Render for Tab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = theme(cx).clone();
        let state = Store::get(cx);
        let panel = Panel::for_tab(self, state.preview_visible);
        let preview_w = state.preview_width;
        // Blood chooses the surface, the placeholder and whether a sibling
        // preview is appropriate. Keep user text and entry data in the host.
        let placeholder = match panel.placeholder {
            0 => None,
            1 => Some(empty_state("folder-open", "This folder is empty", cx)),
            2 => Some(empty_state("folder-open", "No items with this tag", cx)),
            3 => Some(empty_state(
                "folder-open",
                format!("No items match “{}”", self.filter),
                cx,
            )),
            4 => Some(empty_state(
                "triangle-alert",
                self.error.clone().expect("error state"),
                cx,
            )),
            _ => unreachable!("unknown Haven placeholder"),
        };
        let content = match panel.surface {
            1 => list::render(self, placeholder, cx),
            2 => grid::render(self, placeholder, cx),
            3 => columns::render(self, window, cx),
            4 => start::render(self, window, cx),
            _ => unreachable!("unknown Haven surface"),
        };

        div()
            .id("file-view")
            .key_context(FILE_VIEW)
            .track_focus(&self.focus)
            .size_full()
            .flex()
            // Up/Down move by rows (a whole grid row in grid view).
            .on_action(cx.listener(|tab, _: &SelectNext, _, cx| tab.move_rows(1, false, cx)))
            .on_action(cx.listener(|tab, _: &SelectPrev, _, cx| tab.move_rows(-1, false, cx)))
            .on_action(cx.listener(|tab, _: &SelectNextExtend, _, cx| tab.move_rows(1, true, cx)))
            .on_action(cx.listener(|tab, _: &SelectPrevExtend, _, cx| tab.move_rows(-1, true, cx)))
            .on_action(cx.listener(|tab, _: &SelectLeft, _, cx| match tab.view {
                ViewMode::Grid => tab.move_cursor(-1, false, cx),
                ViewMode::Columns => tab.column_left(cx),
                ViewMode::List => {}
            }))
            .on_action(cx.listener(|tab, _: &SelectRight, _, cx| match tab.view {
                ViewMode::Grid => tab.move_cursor(1, false, cx),
                ViewMode::Columns => tab.column_right(cx),
                ViewMode::List => {}
            }))
            .on_action(cx.listener(|tab, _: &SelectFirst, _, cx| tab.move_to_edge(false, cx)))
            .on_action(cx.listener(|tab, _: &SelectLast, _, cx| tab.move_to_edge(true, cx)))
            .on_action(
                cx.listener(|tab, _: &PageDown, _, cx| tab.move_rows(tab.page_rows(), false, cx)),
            )
            .on_action(
                cx.listener(|tab, _: &PageUp, _, cx| tab.move_rows(-tab.page_rows(), false, cx)),
            )
            .on_action(cx.listener(|tab, _: &SelectAllItems, _, cx| tab.select_all(cx)))
            .on_action(cx.listener(|tab, _: &ClearSelection, _, cx| tab.clear_selection(cx)))
            .on_action(
                cx.listener(|tab, _: &OpenSelected, window, cx| tab.open_selected(window, cx)),
            )
            .on_action(cx.listener(|tab, _: &OpenInNewTab, _, cx| tab.open_in_new_tab(cx)))
            .on_action(cx.listener(|tab, _: &GoBack, _, cx| tab.go_back(cx)))
            // Bindings run before on_key_down, so the Space key comes here as
            // an action: a type-to-select in progress takes the space,
            // otherwise it toggles the preview (menu / ⌥⌘P stay unaffected).
            .on_action(cx.listener(|tab, _: &SpaceKey, window, cx| {
                if !tab.type_select(" ", cx) {
                    window.dispatch_action(Box::new(TogglePreview), cx);
                }
            }))
            .on_key_down(cx.listener(|tab, ev: &KeyDownEvent, _, cx| {
                let m = ev.keystroke.modifiers;
                if m.platform || m.control || m.alt || m.function {
                    return;
                }
                if let Some(ch) = ev.keystroke.key_char.as_deref()
                    && ch.chars().all(|c| !c.is_control())
                    && tab.type_select(ch, cx)
                {
                    cx.stop_propagation();
                }
            }))
            .on_drag_move(
                cx.listener(|_, ev: &DragMoveEvent<PreviewSplitter>, _, cx| {
                    let w = f32::from(ev.bounds.right() - ev.event.position.x).clamp(220., 900.);
                    Store::update(cx, |s| s.preview_width = w);
                    cx.notify();
                }),
            )
            .child(div().flex_1().min_w_0().h_full().child(content))
            .when(panel.preview != 0, |d| {
                d.child(
                    div()
                        .id("preview-splitter")
                        .w(px(panel.splitter))
                        .h_full()
                        .flex_none()
                        .cursor_col_resize()
                        .flex()
                        .justify_center()
                        .child(div().w(px(1.)).h_full().bg(t.divider))
                        .on_drag(PreviewSplitter, |_, _, _, cx| cx.new(|_| Empty)),
                )
                .child(
                    div()
                        .w(px(preview_w))
                        .flex_none()
                        .h_full()
                        .child(preview::render(self, window, cx)),
                )
            })
    }
}
