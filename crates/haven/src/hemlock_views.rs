//! Safe Rust interface to Haven's Blood views. The generated C declarations
//! live in OUT_DIR/haven_views.h. Plans contain no pointers or owned memory.
use std::ops::Range;

#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct Chrome {
    first: u32,
    end: u32,
    pub lead: f32,
    pub tail: f32,
    pub tab_width: f32,
    pub viewport: f32,
    pub offset: f32,
    pub filter_width: f32,
    pub left_pad: f32,
    pub right_pad: f32,
    pub gap: f32,
    pub splitter: f32,
    pub card_pad: f32,
    pub strip_height: f32,
    pub tab_height: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(C)]
pub struct ListLayout {
    pub date: f32,
    pub size: f32,
    pub kind: f32,
    pub row: f32,
    pub header: f32,
    pub inset: f32,
    pub row_pad: f32,
}

#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub struct GridLayout {
    pub rows: u64,
    pub columns: u64,
    pub tile_width: f32,
    pub tile_height: f32,
    pub labels: [f32; 4],
    pub pad: f32,
    pub gap: f32,
    pub dot: f32,
    pub inset: f32,
}

#[derive(Clone, Copy)]
#[repr(C)]
pub struct Panel {
    pub surface: u32,
    pub placeholder: u32,
    pub preview: u32,
    pub splitter: f32,
}

const _: () = {
    assert!(size_of::<Chrome>() == 60);
    assert!(size_of::<ListLayout>() == 28);
    assert!(size_of::<GridLayout>() == 56);
    assert!(size_of::<Panel>() == 16);
};

unsafe extern "C" {
    fn haven_chrome(
        width: f32,
        sidebar: bool,
        sidebar_width: f32,
        count: u32,
        active: u32,
        previous_viewport: f32,
        offset: f32,
        reveal: bool,
    ) -> Chrome;
    fn haven_crumbs(widths: *const f32, len: usize, sep: f32, more: f32, space: f32) -> u64;
    fn haven_list(width: f32) -> ListLayout;
    fn haven_grid(count: u64, measured_columns: u64, icon: f32) -> GridLayout;
    fn haven_grid_columns(width: f32, inset: f32, tile: f32) -> u64;
    fn haven_panel(
        requested: u32,
        home: bool,
        tag: bool,
        preview: bool,
        empty: bool,
        loading: bool,
        filtered: bool,
        error: bool,
    ) -> Panel;
    fn haven_ui_last_trap_code() -> i32;
}

impl Chrome {
    pub fn layout(
        width: f32,
        sidebar: Option<f32>,
        count: usize,
        active: usize,
        previous_viewport: f32,
        offset: f32,
        reveal: bool,
    ) -> Self {
        // SAFETY: scalars only. The output is the C layout checked above.
        let plan = unsafe {
            haven_chrome(
                width,
                sidebar.is_some(),
                sidebar.unwrap_or_default(),
                count.try_into().expect("tab count exceeds u32"),
                active.try_into().expect("tab index exceeds u32"),
                previous_viewport,
                offset,
                reveal,
            )
        };
        assert!(plan.tab_width > 0. && plan.first <= plan.end && plan.end as usize <= count);
        plan
    }

    pub fn tabs(self) -> Range<usize> {
        self.first as usize..self.end as usize
    }
}

pub fn crumbs(widths: &[f32], sep: f32, more: f32, space: f32) -> Range<usize> {
    // SAFETY: Blood borrows the immutable slice only for the duration of this call.
    let end = unsafe { haven_crumbs(widths.as_ptr(), widths.len(), sep, more, space) };
    if end == 0 {
        // SAFETY: a zero return can also indicate a trap on this thread.
        assert_eq!(unsafe { haven_ui_last_trap_code() }, 0, "Blood UI trap");
    }
    0..end as usize
}

pub fn list(width: f32) -> ListLayout {
    // SAFETY: one scalar input, returning a plain C value.
    let plan = unsafe { haven_list(width) };
    assert!(plan.row > 0.);
    plan
}

impl GridLayout {
    pub fn new(count: usize, columns: usize, icon: f32) -> Self {
        // SAFETY: scalars only. Both sizes fit the C ABI on macOS.
        let plan = unsafe { haven_grid(count as u64, columns as u64, icon) };
        assert_ne!(plan.columns, 0);
        plan
    }

    pub fn measure(&self, width: f32) -> usize {
        // SAFETY: no references cross the boundary.
        let columns = unsafe { haven_grid_columns(width, self.inset, self.tile_width) };
        assert_ne!(columns, 0);
        columns as usize
    }
}

impl Panel {
    pub fn for_tab(tab: &crate::tab::Tab, preview: bool) -> Self {
        use crate::tab::Location;
        use haven_core::state::ViewMode;
        let requested = match tab.view {
            ViewMode::List => 1,
            ViewMode::Grid => 2,
            ViewMode::Columns => 3,
        };
        // SAFETY: convert the Rust enums to the integer and boolean ABI explicitly.
        unsafe {
            haven_panel(
                requested,
                matches!(tab.location, Location::Start),
                matches!(tab.location, Location::Tag(_)),
                preview,
                tab.entries.is_empty(),
                tab.loading,
                !tab.filter.is_empty(),
                tab.error.is_some(),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use haven_core::tabstrip;

    #[test]
    fn chrome_preserves_strip_geometry_and_bounds_mounted_tabs() {
        for width in [500., 900., 1000., 1240., 3000.] {
            for side in [None, Some(160.), Some(220.), Some(360.)] {
                let inner = width
                    - side.map_or(6., |s| s + 4.)
                    - 8.
                    - if side.is_some() { 16. } else { 88. };
                for n in [1, 3, 5, 9, 20, 10000] {
                    let free = inner - 26. - (n as f32 + 1.) * 4.;
                    let w = tabstrip::tab_width(free, n, 100., 200.);
                    let viewport = tabstrip::viewport_width(inner, n, w, 4., 26.);
                    for active in [0, n / 2, n - 1] {
                        for scroll in [0., -300., -9000.] {
                            let plan =
                                Chrome::layout(width, side, n, active, viewport, scroll, true);
                            assert_eq!(plan.tab_width, w);
                            assert_eq!(plan.viewport, viewport);
                            assert_eq!(
                                plan.offset,
                                tabstrip::reveal_offset(scroll, active, n, w, 4., viewport)
                            );
                            assert!(plan.tabs().contains(&active));
                            assert!(plan.tabs().len() <= (viewport / w).ceil() as usize + 3);
                            let pad = |x: f32| if x > 0. { x + plan.gap } else { 0. };
                            let extent = pad(plan.lead)
                                + pad(plan.tail)
                                + tabstrip::content_width(plan.tabs().len(), w, plan.gap);
                            assert!(
                                (extent - tabstrip::content_width(n, w, plan.gap)).abs() < 0.01
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn fractional_crumbs_hide_the_same_ancestors() {
        let widths = [17.125, 205.25, 155., 11.5, 321.75, 1.625, 49.125];
        for n in 0..=widths.len() {
            let row = &widths[..n];
            for i in 0..2000 {
                let space = i as f32 / 2.;
                assert_eq!(
                    crumbs(row, 14., 23.125, space),
                    haven_core::crumbs::fit(row, 14., 23.125, space)
                );
            }
        }
    }
}
