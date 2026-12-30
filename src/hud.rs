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
    Follow,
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
    actions: Actions,
    epoch: u64,
}

type Point = PhysicalPosition<f64>;

#[derive(Debug, PartialEq)]
struct Placement {
    origin: PhysicalPosition<i32>,
    edge: Position,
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
        let (x, y, edge) = match (position, cursor) {
            (Top, _) => (dx / 2, px(10.), Top),
            (Left, _) => (px(10.), dy / 2, Left),
            (Right, _) => (dx - px(10.), dy / 2, Right),
            (Cursor | Follow, Some(point)) => {
                let x = point.x.round() as i32 - self.x - px(180.);
                let y = point.y.round() as i32 - self.y;
                // The controls are the nearest thing to the pointer, with
                // captions extending away from it. Flip before reaching the dock.
                if y + px(8.) <= dy {
                    (x, y + px(8.), Top)
                } else {
                    (x, y - px(148.), Bottom)
                }
            }
            _ => (dx / 2, dy - px(12.), Bottom),
        };
        Placement {
            origin: PhysicalPosition::new(self.x + x.clamp(0, dx), self.y + y.clamp(0, dy)),
            edge,
        }
    }
}

fn placement(app: &AppHandle, position: Position, cursor: Option<Point>) -> Option<Placement> {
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

fn publish(w: &WebviewWindow, layout: Layout) {
    *w.state::<crate::Shared>().layout.lock().unwrap() = layout;
    let _ = w.emit_to("hud", "hud-layout", layout);
}

pub fn show(app: &AppHandle, epoch: u64, prefs: &crate::Preferences) {
    let Some(w) = app.get_webview_window("hud") else {
        return;
    };
    let position = prefs.hud_position;
    let cursor = app.cursor_position().ok();
    let placed = placement(app, position, cursor);
    let layout = Layout {
        epoch,
        actions: prefs.hud_actions,
        edge: placed.as_ref().map(|p| p.edge).unwrap_or_default(),
    };
    publish(&w, layout);
    if let Some(p) = &placed {
        let _ = w.set_position(p.origin);
    }
    crate::platform::present(app, &w);
    if position == Position::Follow
        || (!cfg!(target_os = "linux") && layout.actions != Actions::Hidden)
    {
        track(w, layout, position == Position::Follow, placed);
    }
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

impl Bounds {
    fn contains(self, x: f64, y: f64, pad: f64) -> bool {
        self.width > 0
            && self.height > 0
            && x >= self.x as f64 - pad
            && x < (self.x + self.width) as f64 + pad
            && y >= self.y as f64 - pad
            && y < (self.y + self.height) as f64 + pad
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
    *state.bounds.lock().unwrap() = bounds;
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

fn track(w: WebviewWindow, mut layout: Layout, follow: bool, mut placed: Option<Placement>) {
    use std::{sync::atomic::Ordering, thread, time::Duration};
    thread::spawn(move || {
        let service = w.state::<crate::Shared>();
        let mut inside = false;
        let mut anchor = None;
        loop {
            thread::sleep(Duration::from_millis(32));
            if layout.epoch != service.epoch.load(Ordering::SeqCst) {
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
            let hit = bounds.contains(x, y, 0.);
            if !cfg!(target_os = "linux")
                && hit != inside
                && w.set_ignore_cursor_events(!hit).is_ok()
            {
                inside = hit;
            }
            // Stop following while approaching the strip, so its actions can
            // be reached even with slow pointer motion.
            if !follow || bounds.contains(x, y, 10.) {
                continue;
            }
            if anchor.is_some_and(|p: Point| (p.x - cursor.x).hypot(p.y - cursor.y) < 14. * scale) {
                continue;
            }
            anchor = Some(cursor);
            let Some(next) = placement(w.app_handle(), Position::Follow, Some(cursor)) else {
                continue;
            };
            if placed.as_ref() == Some(&next)
                || service.epoch.load(Ordering::SeqCst) != layout.epoch
            {
                continue;
            }
            if layout.edge != next.edge {
                layout.edge = next.edge;
                publish(&w, layout);
            }
            let _ = w.set_position(next.origin);
            placed = Some(next);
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
                    edge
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
        for pos in [Position::Cursor, Position::Follow] {
            let below = a.place(pos, Some(Point::new(0., 20.)));
            assert_eq!(below.origin, PhysicalPosition::new(0, 28));
            assert_eq!(below.edge, Position::Top);
            let above = a.place(pos, Some(Point::new(1199., 799.)));
            assert_eq!(above.origin, PhysicalPosition::new(840, 651));
            assert_eq!(above.edge, Position::Bottom);
            assert_eq!(a.place(pos, None).edge, Position::Bottom);
        }
    }
}
