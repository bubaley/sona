use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewWindow};

#[derive(Default, Debug, Copy, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Position {
    #[default]
    Bottom,
    Top,
    Left,
    Right,
    #[serde(alias = "follow")]
    Cursor,
}

#[derive(Default, Debug, Copy, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Actions {
    #[default]
    Always,
    Hover,
    Hidden,
}

#[derive(Clone, Copy, Default, PartialEq, Serialize, Debug)]
pub struct Layout {
    edge: Position,
    cursor_dx: Option<i32>,
    actions: Actions,
    epoch: u64,
}

type Point = PhysicalPosition<f64>;

#[derive(Debug, PartialEq)]
struct Placement {
    origin: PhysicalPosition<i32>,
    edge: Position,
    cursor_dx: Option<i32>,
}

struct Area {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    scale: f64,
}

impl Area {
    fn place(&self, position: Position, cursor: Option<Point>) -> Placement {
        use Position::*;
        let px = |n: f64| (n * self.scale).round() as i32;
        // The entire transparent 360 x 140 surface must fit in the work area.
        let dx = (self.width - px(360.)).max(0);
        let dy = (self.height - px(140.)).max(0);
        let mut cursor_dx = None;
        let (x, y, edge) = match (position, cursor) {
            (Top, _) => (dx / 2, px(10.), Top),
            (Left, _) => (px(10.), dy / 2, Left),
            (Right, _) => (dx - px(10.), dy / 2, Right),
            (Cursor, Some(point)) => {
                let x = point.x.round() as i32 - self.x - px(180.);
                let y = point.y.round() as i32 - self.y;
                // Keep the entire surface on screen. Within it, align the
                // visible pill with the pointer even near the left/right edge.
                cursor_dx = Some(((x - x.clamp(0, dx)) as f64 / self.scale).round() as i32);
                // The only gap is the small inset in the webview.
                if y <= dy {
                    (x, y, Top)
                } else {
                    (x, y - px(140.), Bottom)
                }
            }
            _ => (dx / 2, dy - px(12.), Bottom),
        };
        Placement {
            origin: PhysicalPosition::new(self.x + x.clamp(0, dx), self.y + y.clamp(0, dy)),
            edge,
            cursor_dx,
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn placement(app: &AppHandle, position: Position) -> Option<Placement> {
    let cursor = app.cursor_position().ok();
    let screen = cursor
        .and_then(|p| app.monitor_from_point(p.x, p.y).ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten())?;
    let area = screen.work_area();
    Some(
        Area {
            x: area.position.x,
            y: area.position.y,
            width: area.size.width as i32,
            height: area.size.height as i32,
            scale: screen.scale_factor(),
        }
        .place(position, cursor),
    )
}

// GTK pointer, monitor, work area and window motion all use the same
// logical coordinates. Mixing in physical pixels selects the wrong monitor
// with GDK_SCALE=2, especially when the window was on another display.
#[cfg(target_os = "linux")]
fn placement(_app: &AppHandle, position: Position) -> Option<Placement> {
    use gtk::gdk::{Display, prelude::*};
    let display = Display::default()?;
    // A native Wayland toplevel cannot read global pointer coordinates.
    // Avoid treating the dummy (0,0) as a real pointer on display one.
    let cursor = if display.backend().is_x11() {
        display.default_seat().and_then(|s| s.pointer()).map(|p| {
            let (_, x, y) = p.position_double();
            Point::new(x, y)
        })
    } else {
        None
    };
    let monitor = cursor
        .and_then(|p| display.monitor_at_point(p.x as i32, p.y as i32))
        .or_else(|| display.primary_monitor())
        .or_else(|| display.monitor(0))?;
    let r = monitor.workarea();
    Some(
        Area {
            x: r.x(),
            y: r.y(),
            width: r.width(),
            height: r.height(),
            scale: 1.,
        }
        .place(position, cursor),
    )
}

fn publish(w: &WebviewWindow, layout: Layout) {
    *w.state::<crate::Shared>().layout.lock().unwrap() = layout;
    let _ = w.emit_to("hud", "hud-layout", layout);
}

pub fn show(app: &AppHandle, epoch: u64, prefs: &crate::Preferences) {
    let Some(w) = app.get_webview_window("hud") else {
        return;
    };
    let (position, actions) = (prefs.hud_position, prefs.hud_actions);
    let _ = app.run_on_main_thread(move || {
        if w.state::<crate::Shared>()
            .epoch
            .load(std::sync::atomic::Ordering::SeqCst)
            != epoch
        {
            return;
        }
        let placed = placement(w.app_handle(), position);
        let layout = Layout {
            epoch,
            actions,
            edge: placed.as_ref().map(|p| p.edge).unwrap_or_default(),
            cursor_dx: placed.as_ref().and_then(|p| p.cursor_dx),
        };
        publish(&w, layout);
        if let Some(p) = placed {
            #[cfg(target_os = "linux")]
            if let Ok(win) = w.gtk_window() {
                use gtk::prelude::*;
                win.move_(p.origin.x, p.origin.y);
            }
            #[cfg(not(target_os = "linux"))]
            let _ = w.set_position(p.origin);
        }
        crate::platform::present(&w);
        #[cfg(target_os = "windows")]
        if actions != Actions::Hidden {
            track_hits(w, epoch);
        }
    });
}

// JS measures the actual control strip, including its hover animation. Leave
// the transcript and every transparent part click-through.
#[derive(Copy, Clone, Default, Deserialize)]
pub struct Bounds {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

#[cfg(target_os = "windows")]
impl Bounds {
    fn contains(self, x: f64, y: f64) -> bool {
        self.width > 0
            && self.height > 0
            && x >= self.x as f64
            && x < (self.x + self.width) as f64
            && y >= self.y as f64
            && y < (self.y + self.height) as f64
    }
}

#[tauri::command]
pub fn hud_bounds(
    window: WebviewWindow,
    state: tauri::State<crate::Shared>,
    epoch: u64,
    bounds: Bounds,
) {
    if window.label() != "hud"
        || epoch != state.epoch.load(std::sync::atomic::Ordering::SeqCst)
        || bounds.width < 0
        || bounds.height < 0
        || bounds.x < 0
        || bounds.y < 0
        || bounds.x.saturating_add(bounds.width) > 360
        || bounds.y.saturating_add(bounds.height) > 140
    {
        return;
    }
    #[cfg(target_os = "windows")]
    {
        *state.bounds.lock().unwrap() = bounds;
    }
    #[cfg(target_os = "macos")]
    crate::platform::hud_bounds(&window, bounds.x, bounds.y, bounds.width, bounds.height);
    #[cfg(target_os = "linux")]
    if let Ok(win) = window.gtk_window() {
        use gtk::{
            cairo::{RectangleInt, Region},
            prelude::*,
        };
        win.input_shape_combine_region(Some(&Region::create_rectangle(&RectangleInt::new(
            bounds.x,
            bounds.y,
            bounds.width,
            bounds.height,
        ))));
    }
}

#[cfg(target_os = "windows")]
fn track_hits(w: WebviewWindow, epoch: u64) {
    use std::{sync::atomic::Ordering, thread, time::Duration};
    thread::spawn(move || {
        let service = w.state::<crate::Shared>();
        let mut inside = false;
        loop {
            thread::sleep(Duration::from_millis(32));
            if epoch != service.epoch.load(Ordering::SeqCst) {
                break;
            }
            if !matches!(
                service.status.lock().unwrap().phase,
                "starting" | "recording"
            ) {
                if inside {
                    let _ = w.set_ignore_cursor_events(true);
                }
                break;
            }
            let (Ok(cursor), Ok(origin), Ok(scale)) =
                (w.cursor_position(), w.inner_position(), w.scale_factor())
            else {
                continue;
            };
            let (x, y) = (
                (cursor.x - origin.x as f64) / scale,
                (cursor.y - origin.y as f64) / scale,
            );
            let bounds = *service.bounds.lock().unwrap();
            let hit = bounds.contains(x, y);
            if hit != inside && w.set_ignore_cursor_events(!hit).is_ok() {
                inside = hit;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edges_use_physical_work_area_including_negative_origins() {
        let a = Area {
            x: -2000,
            y: 50,
            width: 2000,
            height: 1200,
            scale: 2.,
        };
        for (edge, x, y) in [
            (Position::Bottom, -1360, 946),
            (Position::Top, -1360, 70),
            (Position::Left, -1980, 510),
            (Position::Right, -740, 510),
        ] {
            assert_eq!(
                a.place(edge, None),
                Placement {
                    origin: PhysicalPosition::new(x, y),
                    edge,
                    cursor_dx: None
                }
            );
        }
    }

    #[test]
    fn pointer_positions_flip_and_clamp() {
        let a = Area {
            x: 0,
            y: 20,
            width: 1200,
            height: 780,
            scale: 1.,
        };
        let below = a.place(Position::Cursor, Some(Point::new(0., 20.)));
        assert_eq!(below.origin, PhysicalPosition::new(0, 20));
        assert_eq!(below.edge, Position::Top);
        assert_eq!(below.cursor_dx, Some(-180));
        let above = a.place(Position::Cursor, Some(Point::new(1199., 799.)));
        assert_eq!(above.origin, PhysicalPosition::new(840, 659));
        assert_eq!(above.edge, Position::Bottom);
        assert_eq!(above.cursor_dx, Some(179));
        assert_eq!(a.place(Position::Cursor, None).edge, Position::Bottom);
    }

    #[test]
    fn cursor_offset_is_logical_on_a_scaled_secondary_display() {
        let a = Area {
            x: -2000,
            y: 50,
            width: 2000,
            height: 1200,
            scale: 2.,
        };
        let center = a.place(Position::Cursor, Some(Point::new(-1400., 300.)));
        assert_eq!(center.origin, PhysicalPosition::new(-1760, 300));
        assert_eq!(center.cursor_dx, Some(0));
        let right = a.place(Position::Cursor, Some(Point::new(-30., 1100.)));
        assert_eq!(right.origin, PhysicalPosition::new(-720, 820));
        assert_eq!(right.cursor_dx, Some(165));
    }
}
