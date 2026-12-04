#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Place(Region),
    Arrange,
    Swap,
    Undo,
    Save(String),
    Restore(String),
    Focus,
    Tidy,
    Fill,
    Merge,
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Region {
    Left,
    Right,
    Top,
    Bottom,
    Full,
    Center,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Command {
    pub action: Action,
    pub apps: Vec<String>,
}
pub fn parse(text: &str) -> Result<Command, String> {
    let t = text.trim().to_lowercase();
    if t.is_empty() {
        return Err("Type a command first.".into());
    }
    for (prefix, save) in [("save layout ", true), ("restore layout ", false)] {
        if let Some(name) = t.strip_prefix(prefix) {
            if name.trim().is_empty() {
                return Err("Give the layout a name.".into());
            }
            return Ok(Command {
                action: if save {
                    Action::Save(name.trim().into())
                } else {
                    Action::Restore(name.trim().into())
                },
                apps: vec![],
            });
        }
    }
    if ["tidy", "tidy up", "tidy windows", "arrange my windows"].contains(&t.as_str()) {
        return Ok(Command {
            action: Action::Tidy,
            apps: vec![],
        });
    }
    if ["fill", "fill free space", "fill available space"].contains(&t.as_str()) {
        return Ok(Command {
            action: Action::Fill,
            apps: vec![],
        });
    }
    if let Some(app) = t.strip_prefix("merge ") {
        return Ok(Command {
            action: Action::Merge,
            apps: vec![app.strip_suffix(" windows").unwrap_or(app).trim().into()],
        });
    }
    if t == "undo" {
        return Ok(Command {
            action: Action::Undo,
            apps: vec![],
        });
    }
    let (action, rest) = if let Some(s) = t.strip_prefix("focus ") {
        (Action::Focus, s)
    } else if let Some(s) = t.strip_prefix("swap ") {
        (Action::Swap, s)
    } else if let Some(s) = t
        .strip_prefix("arrange ")
        .or_else(|| t.strip_prefix("tile "))
    {
        (Action::Arrange, s)
    } else {
        let regions = [
            (" left", Region::Left),
            (" right", Region::Right),
            (" top", Region::Top),
            (" bottom", Region::Bottom),
            (" fullscreen", Region::Full),
            (" maximize", Region::Full),
            (" center", Region::Center),
        ];
        let mut found = None;
        for (suffix, r) in regions {
            if let Some(s) = t.strip_suffix(suffix) {
                found = Some((Action::Place(r), s));
                break;
            }
        }
        found.ok_or("Try: Safari left, arrange Safari and Terminal, swap Safari and Terminal, save layout work, or undo.")?
    };
    let rest = rest
        .strip_prefix("move ")
        .or_else(|| rest.strip_prefix("put "))
        .unwrap_or(rest)
        .trim();
    let apps: Vec<String> = rest.split(" and ").map(|s| s.trim().to_string()).collect();
    if apps.iter().any(|s| s.is_empty()) {
        return Err("Include an app name, or use 'this' for the previous app.".into());
    }
    if matches!(action, Action::Swap) && apps.len() != 2 {
        return Err("Swap needs two apps: swap Safari and Terminal.".into());
    }
    if matches!(action, Action::Place(_) | Action::Focus) && apps.len() != 1 {
        return Err("This command needs one app.".into());
    }
    Ok(Command { action, apps })
}
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}
pub fn region_rect(s: Rect, r: Region) -> Rect {
    let gap = 8.;
    let mut o = s;
    match r {
        Region::Left => o.w /= 2.,
        Region::Right => {
            o.x += o.w / 2.;
            o.w /= 2.;
        }
        Region::Top => o.h /= 2.,
        Region::Bottom => {
            o.y += o.h / 2.;
            o.h /= 2.;
        }
        Region::Full => {}
        Region::Center => {
            o.x += o.w * 0.15;
            o.y += o.h * 0.15;
            o.w *= 0.7;
            o.h *= 0.7;
        }
    }
    Rect {
        x: o.x + gap,
        y: o.y + gap,
        w: o.w - 2. * gap,
        h: o.h - 2. * gap,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_requests() {
        assert_eq!(
            parse("move Safari left").unwrap().action,
            Action::Place(Region::Left)
        );
        assert_eq!(
            parse("arrange Safari and Terminal").unwrap().apps,
            vec!["safari", "terminal"]
        );
        assert!(parse("swap Safari").is_err());
        assert!(parse("delete my files").is_err());
        assert!(parse("save layout ").is_err());
    }
    #[test]
    fn geometry_respects_display_origin() {
        let s = Rect {
            x: -1440.,
            y: 25.,
            w: 1440.,
            h: 875.,
        };
        let r = region_rect(s, Region::Right);
        assert_eq!(r.x, -712.);
        assert_eq!(r.y, 33.);
        assert_eq!(r.w, 704.);
        assert_eq!(r.h, 859.);
    }
}

/// Pick a readable layout from screen shape and window count.
/// Main app gets more space for three windows; larger groups use a grid.
pub fn automatic_layout(area: Rect, count: usize) -> Vec<Rect> {
    if count == 0 {
        return vec![];
    }
    let cells = if count == 1 {
        vec![area]
    } else if count == 2 {
        if area.w >= area.h {
            (0..2)
                .map(|i| Rect {
                    x: area.x + i as f64 * area.w / 2.,
                    w: area.w / 2.,
                    ..area
                })
                .collect()
        } else {
            (0..2)
                .map(|i| Rect {
                    y: area.y + i as f64 * area.h / 2.,
                    h: area.h / 2.,
                    ..area
                })
                .collect()
        }
    } else if count == 3 && area.w / area.h > 1.3 {
        vec![
            Rect {
                w: area.w * 0.6,
                ..area
            },
            Rect {
                x: area.x + area.w * 0.6,
                w: area.w * 0.4,
                h: area.h / 2.,
                ..area
            },
            Rect {
                x: area.x + area.w * 0.6,
                y: area.y + area.h / 2.,
                w: area.w * 0.4,
                h: area.h / 2.,
            },
        ]
    } else {
        let cols = ((count as f64 * area.w / area.h).sqrt().round() as usize).clamp(1, count);
        let rows = count.div_ceil(cols);
        (0..count)
            .map(|i| {
                let row = i / cols;
                let columns = if row == rows - 1 {
                    count - row * cols
                } else {
                    cols
                };
                Rect {
                    x: area.x + (i % cols) as f64 * area.w / columns as f64,
                    y: area.y + row as f64 * area.h / rows as f64,
                    w: area.w / columns as f64,
                    h: area.h / rows as f64,
                }
            })
            .collect()
    };
    cells
        .into_iter()
        .map(|r| Rect {
            x: r.x + 8.,
            y: r.y + 8.,
            w: (r.w - 16.).max(1.),
            h: (r.h - 16.).max(1.),
        })
        .collect()
}
#[cfg(test)]
mod auto_tests {
    use super::*;
    #[test]
    fn automatic_slots_fit_and_do_not_overlap() {
        for n in 1..16 {
            for (w, h) in [(1440., 900.), (900., 1440.)] {
                let area = Rect {
                    x: -1440.,
                    y: 30.,
                    w,
                    h,
                };
                let slots = automatic_layout(area, n);
                assert_eq!(slots.len(), n);
                for (i, a) in slots.iter().enumerate() {
                    assert!(
                        a.x >= area.x
                            && a.y >= area.y
                            && a.x + a.w <= area.x + w + 0.001
                            && a.y + a.h <= area.y + h + 0.001
                    );
                    for b in slots.iter().skip(i + 1) {
                        assert!(
                            a.x + a.w <= b.x
                                || b.x + b.w <= a.x
                                || a.y + a.h <= b.y
                                || b.y + b.h <= a.y
                        );
                    }
                }
            }
        }
    }
}

pub fn changed(a: Rect, b: Rect) -> bool {
    (a.x - b.x).abs() > 3.
        || (a.y - b.y).abs() > 3.
        || (a.w - b.w).abs() > 3.
        || (a.h - b.h).abs() > 3.
}
/// Keep the user's resized window and divide the remaining space among its peers.
#[cfg(test)]
pub fn reflow_around(area: Rect, anchor: Rect, count: usize) -> Vec<Rect> {
    if count == 0 {
        return vec![];
    }
    let left = (anchor.x - 8.).clamp(area.x, area.x + area.w);
    let right = (anchor.x + anchor.w + 8.).clamp(area.x, area.x + area.w);
    let top = (anchor.y - 8.).clamp(area.y, area.y + area.h);
    let bottom = (anchor.y + anchor.h + 8.).clamp(area.y, area.y + area.h);
    let mut free = vec![
        Rect {
            x: area.x,
            y: area.y,
            w: left - area.x,
            h: area.h,
        },
        Rect {
            x: right,
            y: area.y,
            w: area.x + area.w - right,
            h: area.h,
        },
        Rect {
            x: left,
            y: area.y,
            w: right - left,
            h: top - area.y,
        },
        Rect {
            x: left,
            y: bottom,
            w: right - left,
            h: area.y + area.h - bottom,
        },
    ];
    free.retain(|r| r.w >= 120. && r.h >= 100.);
    if free.is_empty() {
        return vec![];
    }
    free.sort_by(|a, b| (b.w * b.h).total_cmp(&(a.w * a.h)));
    free.truncate(count);
    while free.len() < count {
        let (i, _) = free
            .iter()
            .enumerate()
            .max_by(|a, b| (a.1.w * a.1.h).total_cmp(&(b.1.w * b.1.h)))
            .unwrap();
        let mut a = free.remove(i);
        let mut b = a;
        if a.w >= a.h {
            a.w /= 2.;
            b.x += a.w;
            b.w = a.w;
        } else {
            a.h /= 2.;
            b.y += a.h;
            b.h = a.h;
        }
        free.push(a);
        free.push(b);
    }
    free.into_iter()
        .map(|r| Rect {
            x: r.x + 8.,
            y: r.y + 8.,
            w: (r.w - 16.).max(1.),
            h: (r.h - 16.).max(1.),
        })
        .collect()
}
#[cfg(test)]
mod reflow_tests {
    use super::*;
    #[test]
    fn preserve_anchor_space() {
        let a = Rect {
            x: 0.,
            y: 0.,
            w: 1600.,
            h: 1000.,
        };
        let anchor = Rect {
            x: 8.,
            y: 8.,
            w: 980.,
            h: 984.,
        };
        for r in reflow_around(a, anchor, 3) {
            assert!(r.x >= anchor.x + anchor.w);
            assert!(r.x + r.w <= 1600.);
            assert!(r.y + r.h <= 1000.);
        }
    }
}
