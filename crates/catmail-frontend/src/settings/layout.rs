//! Persisted window layout: pane widths and main-window placement.
//!
//! Kept independent of the GUI toolkit's geometry types so `catmail-frontend`
//! stays free of Native Shell dependencies.

use serde::{Deserialize, Serialize};

/// Allowed sidebar width range in points (12–24 rem).
pub const SIDEBAR_WIDTHS: (f32, f32) = (192.0, 384.0);
/// Allowed message-list width range in points (16–40 rem).
pub const LIST_WIDTHS: (f32, f32) = (256.0, 640.0);
pub const DEFAULT_SIDEBAR_WIDTH: f32 = 240.0;
pub const DEFAULT_LIST_WIDTH: f32 = 368.0;

/// User-adjusted sidebar and message-list widths in points.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PaneWidths {
    pub sidebar: f32,
    pub list: f32,
}

impl Default for PaneWidths {
    fn default() -> Self {
        Self {
            sidebar: DEFAULT_SIDEBAR_WIDTH,
            list: DEFAULT_LIST_WIDTH,
        }
    }
}

impl PaneWidths {
    /// Holds both widths within their allowed ranges, falling back to defaults for
    /// non-finite values from a hand-edited file.
    pub fn clamped(self) -> Self {
        let clamp = |value: f32, default: f32, (min, max): (f32, f32)| {
            if value.is_finite() {
                value.clamp(min, max)
            } else {
                default
            }
        };
        Self {
            sidebar: clamp(self.sidebar, DEFAULT_SIDEBAR_WIDTH, SIDEBAR_WIDTHS),
            list: clamp(self.list, DEFAULT_LIST_WIDTH, LIST_WIDTHS),
        }
    }
}

/// Main-window mode, matching the shell's persisted placement shape.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WindowMode {
    #[default]
    Normal,
    Maximized,
    FullScreen,
}

/// Top-left corner of a window in screen points.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowPoint {
    pub x: f32,
    pub y: f32,
}

/// Width and height of a window in points.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowSize {
    pub width: f32,
    pub height: f32,
}

/// Window bounds in screen points.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowBounds {
    pub origin: WindowPoint,
    pub size: WindowSize,
}

/// Main-window mode and normal bounds, so it reopens where the user left it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindowPlacement {
    #[serde(default)]
    pub mode: WindowMode,
    pub bounds: WindowBounds,
}

impl WindowPlacement {
    /// Reports whether the bounds can be handed to the platform as a placement.
    pub fn is_valid(&self) -> bool {
        let finite = |value: f32| value.is_finite();
        let WindowBounds { origin, size } = self.bounds;
        finite(origin.x)
            && finite(origin.y)
            && finite(size.width)
            && finite(size.height)
            && size.width > 0.0
            && size.height > 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pane_widths_clamp_to_their_ranges() {
        let defaults = PaneWidths::default();
        assert_eq!(
            PaneWidths {
                sidebar: 10.0,
                list: 1000.0,
            }
            .clamped(),
            PaneWidths {
                sidebar: SIDEBAR_WIDTHS.0,
                list: LIST_WIDTHS.1,
            }
        );
        assert_eq!(
            PaneWidths {
                sidebar: f32::NAN,
                list: f32::INFINITY,
            }
            .clamped(),
            defaults
        );
        assert_eq!(defaults.clamped(), defaults);
    }

    #[test]
    fn placements_require_finite_positive_bounds() {
        let bounds = |width, height| WindowPlacement {
            mode: WindowMode::Normal,
            bounds: WindowBounds {
                origin: WindowPoint { x: 20.0, y: 30.0 },
                size: WindowSize { width, height },
            },
        };
        assert!(bounds(800.0, 600.0).is_valid());
        assert!(!bounds(0.0, 600.0).is_valid());
        assert!(!bounds(800.0, -1.0).is_valid());
        assert!(!bounds(f32::NAN, 600.0).is_valid());
    }

    #[test]
    fn placement_json_matches_the_shell_shape() {
        let placement = WindowPlacement {
            mode: WindowMode::Maximized,
            bounds: WindowBounds {
                origin: WindowPoint { x: 12.0, y: 34.0 },
                size: WindowSize {
                    width: 800.0,
                    height: 600.0,
                },
            },
        };
        let json = serde_json::to_value(placement).unwrap();
        assert_eq!(
            json,
            serde_json::json!({
                "mode": "maximized",
                "bounds": {
                    "origin": {"x": 12.0, "y": 34.0},
                    "size": {"width": 800.0, "height": 600.0}
                }
            })
        );
        assert_eq!(
            serde_json::from_value::<WindowPlacement>(json).unwrap(),
            placement
        );
        assert_eq!(
            serde_json::from_value::<WindowPlacement>(serde_json::json!({
                "bounds": {
                    "origin": {"x": 0.0, "y": 0.0},
                    "size": {"width": 640.0, "height": 480.0}
                }
            }))
            .unwrap()
            .mode,
            WindowMode::Normal
        );
    }
}
