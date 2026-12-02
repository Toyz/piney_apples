//! The window's own frame, drawn flat in the launcher's look: a slim title
//! bar (the drag area; a double click maximises), minimise, maximise and
//! close as line icons, a 1px border, and resizing from the edges. On Linux
//! it is drawn when the compositor grants client-side decorations, else the
//! system's bar stays and this one is not drawn. On Windows and macOS the
//! system's bar is made transparent and this one drawn under it (macOS
//! keeps its own three buttons). Fullscreen, as under gamescope, has none.

use gpui::{
    AnyElement, Bounds, CursorStyle, Decorations, HitboxBehavior, Hsla, IntoElement, MouseButton, PathBuilder, Pixels,
    Point, ResizeEdge, Size, Window, WindowControlArea, canvas, div, point, prelude::*, px,
};

use crate::theme;

/// The title bar's height, and the band along the edges that resizes.
pub const BAR: f32 = 32.;
const EDGE: f32 = 5.;
/// A button's width; minimise, maximise and close sit at the bar's right.
const BUTTON: f32 = 46.;
const BUTTONS: f32 = 3. * BUTTON;

/// Whether this window draws its own frame.
pub fn drawn(window: &Window) -> bool {
    if window.is_fullscreen() {
        return false;
    }
    if cfg!(any(target_os = "windows", target_os = "macos")) {
        return true;
    }
    matches!(window.window_decorations(), Decorations::Client { .. })
}

/// The edge or corner at `pos` in a window of `size`, within `band`.
pub fn edge_at(pos: Point<Pixels>, size: Size<Pixels>, band: f32) -> Option<ResizeEdge> {
    let (x, y) = (f32::from(pos.x), f32::from(pos.y));
    let (w, h) = (f32::from(size.width), f32::from(size.height));
    let (left, right, top, bottom) = (x < band, x > w - band, y < band, y > h - band);
    Some(match (top, bottom, left, right) {
        (true, _, true, _) => ResizeEdge::TopLeft,
        (true, _, _, true) => ResizeEdge::TopRight,
        (_, true, true, _) => ResizeEdge::BottomLeft,
        (_, true, _, true) => ResizeEdge::BottomRight,
        (true, ..) => ResizeEdge::Top,
        (_, true, ..) => ResizeEdge::Bottom,
        (_, _, true, _) => ResizeEdge::Left,
        (_, _, _, true) => ResizeEdge::Right,
        _ => return None,
    })
}

/// Whether `pos` is on the bar's buttons, which take the press whole: the
/// resize band and the drag area give way there, so the close button reaches
/// the window's corner (no buttons are drawn on macOS).
pub fn on_buttons(pos: Point<Pixels>, size: Size<Pixels>) -> bool {
    !cfg!(target_os = "macos") && f32::from(pos.y) < BAR && f32::from(pos.x) >= f32::from(size.width) - BUTTONS
}

fn cursor(edge: ResizeEdge) -> CursorStyle {
    match edge {
        ResizeEdge::Top | ResizeEdge::Bottom => CursorStyle::ResizeUpDown,
        ResizeEdge::Left | ResizeEdge::Right => CursorStyle::ResizeLeftRight,
        ResizeEdge::TopLeft | ResizeEdge::BottomRight => CursorStyle::ResizeUpLeftDownRight,
        ResizeEdge::TopRight | ResizeEdge::BottomLeft => CursorStyle::ResizeUpRightDownLeft,
    }
}

/// The resize band: the cursor shown over it, a press starting a resize.
/// Only where the window manager does not (Linux with client decorations).
pub fn resize_band() -> AnyElement {
    canvas(
        |_, window, _| {
            let size = window.window_bounds().get_bounds().size;
            window.insert_hitbox(Bounds::new(point(px(0.), px(0.)), size), HitboxBehavior::Normal)
        },
        |_, hitbox, window, _| {
            let size = window.window_bounds().get_bounds().size;
            let pos = window.mouse_position();
            if let Some(edge) = edge_at(pos, size, EDGE).filter(|_| !on_buttons(pos, size)) {
                window.set_cursor_style(cursor(edge), &hitbox);
            }
        },
    )
    .absolute()
    .size_full()
    .into_any_element()
}

/// A press on the window: a resize from its edge band, or nothing.
pub fn press(pos: Point<Pixels>, window: &mut Window) -> bool {
    let size = window.window_bounds().get_bounds().size;
    if on_buttons(pos, size) {
        return false;
    }
    match edge_at(pos, size, EDGE) {
        Some(edge) if cfg!(target_os = "linux") || cfg!(target_os = "freebsd") => {
            window.start_window_resize(edge);
            true
        }
        _ => false,
    }
}

/// The three buttons' icons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Icon {
    Minimise,
    Maximise,
    Restore,
    Close,
}

fn icon(kind: Icon) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, (), window: &mut Window, _| {
            let c = b.center();
            let at = |x: f32, y: f32| point(c.x + px(x), c.y + px(y));
            let lines: Vec<Vec<Point<Pixels>>> = match kind {
                Icon::Minimise => vec![vec![at(-5., 0.5), at(5., 0.5)]],
                Icon::Maximise => vec![vec![at(-5., -5.), at(5., -5.), at(5., 5.), at(-5., 5.), at(-5., -5.)]],
                Icon::Restore => vec![
                    vec![at(-5., -2.), at(3., -2.), at(3., 6.), at(-5., 6.), at(-5., -2.)],
                    vec![at(-2., -2.), at(-2., -5.), at(6., -5.), at(6., 3.), at(3., 3.)],
                ],
                Icon::Close => vec![vec![at(-5., -5.), at(5., 5.)], vec![at(5., -5.), at(-5., 5.)]],
            };
            for l in lines {
                let mut p = PathBuilder::stroke(px(1.));
                p.add_polygon(&l, false);
                if let Ok(path) = p.build() {
                    window.paint_path(path, Hsla::from(theme::ink_light()));
                }
            }
        },
    )
    .size(px(16.))
}

fn control(id: &'static str, kind: Icon, area: WindowControlArea) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .w(px(BUTTON))
        .h_full()
        .flex()
        .items_center()
        .justify_center()
        .window_control_area(area)
        .hover(move |s| s.bg(if kind == Icon::Close { theme::bad() } else { theme::hover() }))
        .child(icon(kind))
}

/// The title bar. `on_close` is the launcher's close, which asks first
/// while a build runs.
pub fn title_bar(window: &Window, on_close: impl Fn(&mut Window, &mut gpui::App) + 'static) -> AnyElement {
    let mac = cfg!(target_os = "macos");
    let max_icon = if window.is_maximized() { Icon::Restore } else { Icon::Maximise };
    let controls = (!mac).then(|| {
        div()
            .flex()
            .h_full()
            .child(control("frame-min", Icon::Minimise, WindowControlArea::Min).on_click(|_, w, _| w.minimize_window()))
            .child(control("frame-max", max_icon, WindowControlArea::Max).on_click(|_, w, _| w.zoom_window()))
            .child(
                control("frame-close", Icon::Close, WindowControlArea::Close).on_click(move |_, w, cx| on_close(w, cx)),
            )
    });
    div()
        .id("frame-bar")
        .flex_none()
        .h(px(BAR))
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .bg(theme::column())
        .border_b_1()
        .border_color(theme::line())
        .window_control_area(WindowControlArea::Drag)
        .on_mouse_down(MouseButton::Left, |e, window, cx| {
            // A press on a button is its click's, not a move's.
            if on_buttons(e.position, window.window_bounds().get_bounds().size) {
                return;
            }
            if e.click_count == 2 {
                window.titlebar_double_click();
            } else if !press(e.position, window) {
                window.start_window_move();
            }
            cx.stop_propagation();
        })
        .on_click(|e, window, _| {
            if e.is_right_click() {
                window.show_window_menu(e.position());
            }
        })
        .child(
            div()
                .pl(px(if mac { 80. } else { 12. }))
                .text_size(px(12.))
                .text_color(theme::muted_light())
                .child("piney apples"),
        )
        .children(controls)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;

    #[test]
    fn the_edges_and_corners() {
        let s = size(px(800.), px(600.));
        let at = |x: f32, y: f32| edge_at(point(px(x), px(y)), s, 5.);
        assert_eq!(at(400., 300.), None);
        assert_eq!(at(2., 300.), Some(ResizeEdge::Left));
        assert_eq!(at(798., 300.), Some(ResizeEdge::Right));
        assert_eq!(at(400., 1.), Some(ResizeEdge::Top));
        assert_eq!(at(400., 599.), Some(ResizeEdge::Bottom));
        assert_eq!(at(1., 1.), Some(ResizeEdge::TopLeft));
        assert_eq!(at(799., 2.), Some(ResizeEdge::TopRight));
        assert_eq!(at(3., 598.), Some(ResizeEdge::BottomLeft));
        assert_eq!(at(797., 597.), Some(ResizeEdge::BottomRight));
    }

    #[test]
    fn the_buttons_take_the_corner() {
        let s = size(px(800.), px(600.));
        let on = |x: f32, y: f32| on_buttons(point(px(x), px(y)), s);
        let expect = !cfg!(target_os = "macos");
        // The close button's corner pixels, its middle, and minimise's left edge.
        assert_eq!(on(799., 0.), expect);
        assert_eq!(on(777., 16.), expect);
        assert_eq!(on(800. - 138., 31.), expect);
        assert!(!on(800. - 139., 16.));
        assert!(!on(799., 32.));
    }
}
