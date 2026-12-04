use crate::command::Rect;
pub fn intersects(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.w - 1. && b.x < a.x + a.w - 1. && a.y < b.y + b.h - 1. && b.y < a.y + a.h - 1.
}
pub fn contains(a: Rect, b: Rect) -> bool {
    b.x >= a.x - 1. && b.y >= a.y - 1. && b.x + b.w <= a.x + a.w + 1. && b.y + b.h <= a.y + a.h + 1.
}
pub fn inset(r: Rect, g: f64) -> Rect {
    Rect {
        x: r.x + g,
        y: r.y + g,
        w: (r.w - 2. * g).max(1.),
        h: (r.h - 2. * g).max(1.),
    }
}
pub fn expand(r: Rect, g: f64) -> Rect {
    Rect {
        x: r.x - g,
        y: r.y - g,
        w: r.w + 2. * g,
        h: r.h + 2. * g,
    }
}
pub fn free_rects(area: Rect, obstacles: &[Rect]) -> Vec<Rect> {
    let mut free = vec![area];
    for b in obstacles {
        let mut next = vec![];
        for a in free {
            if !intersects(a, *b) {
                next.push(a);
                continue;
            }
            let x = b.x.clamp(a.x, a.x + a.w);
            let right = (b.x + b.w).clamp(a.x, a.x + a.w);
            let y = b.y.clamp(a.y, a.y + a.h);
            let bottom = (b.y + b.h).clamp(a.y, a.y + a.h);
            for r in [
                Rect {
                    x: a.x,
                    y: a.y,
                    w: x - a.x,
                    h: a.h,
                },
                Rect {
                    x: right,
                    y: a.y,
                    w: a.x + a.w - right,
                    h: a.h,
                },
                Rect {
                    x,
                    y: a.y,
                    w: right - x,
                    h: y - a.y,
                },
                Rect {
                    x,
                    y: bottom,
                    w: right - x,
                    h: a.y + a.h - bottom,
                },
            ] {
                if r.w > 1. && r.h > 1. {
                    next.push(r);
                }
            }
        }
        free = next;
    }
    free.sort_by(|a, b| (b.w * b.h).total_cmp(&(a.w * a.h)));
    free
}
/// Largest axis-aligned empty rectangle containing an existing frame when possible.
pub fn fill(area: Rect, current: Rect, obstacles: &[Rect], gap: f64) -> Option<Rect> {
    let obstacles: Vec<_> = obstacles.iter().map(|r| expand(*r, gap)).collect();
    let mut xs = vec![area.x, area.x + area.w];
    let mut ys = vec![area.y, area.y + area.h];
    for r in &obstacles {
        xs.extend([
            r.x.clamp(area.x, area.x + area.w),
            (r.x + r.w).clamp(area.x, area.x + area.w),
        ]);
        ys.extend([
            r.y.clamp(area.y, area.y + area.h),
            (r.y + r.h).clamp(area.y, area.y + area.h),
        ]);
    }
    xs.sort_by(f64::total_cmp);
    xs.dedup();
    ys.sort_by(f64::total_cmp);
    ys.dedup();
    let mut best = None;
    let mut score = 0.;
    for (i, x) in xs.iter().enumerate() {
        for right in xs.iter().skip(i + 1) {
            for (j, y) in ys.iter().enumerate() {
                for bottom in ys.iter().skip(j + 1) {
                    let r = Rect {
                        x: *x,
                        y: *y,
                        w: right - x,
                        h: bottom - y,
                    };
                    if r.w < 100. || r.h < 80. || obstacles.iter().any(|b| intersects(r, *b)) {
                        continue;
                    }
                    let keep = contains(r, current);
                    let center = current.x + current.w / 2. >= r.x
                        && current.x + current.w / 2. <= r.x + r.w
                        && current.y + current.h / 2. >= r.y
                        && current.y + current.h / 2. <= r.y + r.h;
                    let value = r.w
                        * r.h
                        * (if keep {
                            1e6
                        } else if center {
                            1e3
                        } else {
                            1.
                        });
                    if value > score {
                        best = Some(r);
                        score = value;
                    }
                }
            }
        }
    }
    best.map(|r| inset(r, gap))
}
pub fn split(r: Rect, point: (f64, f64)) -> (Rect, Rect) {
    if r.w >= r.h {
        let left = Rect { w: r.w / 2., ..r };
        let right = Rect {
            x: r.x + r.w / 2.,
            w: r.w / 2.,
            ..r
        };
        if point.0 < r.x + r.w / 2. {
            (left, right)
        } else {
            (right, left)
        }
    } else {
        let top = Rect { h: r.h / 2., ..r };
        let bottom = Rect {
            y: r.y + r.h / 2.,
            h: r.h / 2.,
            ..r
        };
        if point.1 < r.y + r.h / 2. {
            (top, bottom)
        } else {
            (bottom, top)
        }
    }
}
/// Split a target for a drop: a third when the pointer is near an edge, otherwise a half.
pub fn split_drop(r: Rect, point: (f64, f64), gap: f64) -> (Rect, Rect) {
    let mut third: Option<Rect> = None;
    let horizontal = r.w >= r.h;
    if horizontal && r.w >= 600. {
        let rel = (point.0 - r.x) / r.w.max(1.);
        if rel <= 0.34 {
            third = Some(Rect { w: r.w / 3., ..r });
        } else if rel >= 0.66 {
            third = Some(Rect {
                x: r.x + r.w * 2. / 3.,
                w: r.w / 3.,
                ..r
            });
        }
    } else if !horizontal && r.h >= 500. {
        let rel = (point.1 - r.y) / r.h.max(1.);
        if rel <= 0.34 {
            third = Some(Rect { h: r.h / 3., ..r });
        } else if rel >= 0.66 {
            third = Some(Rect {
                y: r.y + r.h * 2. / 3.,
                h: r.h / 3.,
                ..r
            });
        }
    }
    let Some(t) = third else {
        return split(r, point);
    };
    let rest = if horizontal {
        Rect {
            x: if t.x > r.x { r.x } else { t.x + t.w },
            y: r.y,
            w: r.w - t.w,
            h: r.h,
        }
    } else {
        Rect {
            x: r.x,
            y: if t.y > r.y { r.y } else { t.y + t.h },
            w: r.w,
            h: r.h - t.h,
        }
    };
    (inset(t, gap), inset(rest, gap))
}

/// Offset a window in a stack so every member shows an edge.
pub fn cascade(base: Rect, index: usize, step: f64, area: Rect) -> Rect {
    let d = index as f64 * step;
    Rect {
        x: (base.x + d).clamp(area.x, (area.x + area.w - base.w).max(area.x)),
        y: (base.y + d).clamp(area.y, (area.y + area.h - base.h).max(area.y)),
        w: base.w,
        h: base.h,
    }
}

/// How much of the smaller rectangle the overlap covers, from 0 to 1.
pub fn overlap_fraction(a: Rect, b: Rect) -> f64 {
    let x = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
    let y = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
    if x <= 0. || y <= 0. {
        return 0.;
    }
    let smaller = (a.w * a.h).min(b.w * b.h);
    if smaller <= 0. {
        0.
    } else {
        x * y / smaller
    }
}

pub fn snap(area: Rect, r: Rect, others: &[Rect]) -> Rect {
    let mut xs = vec![
        area.x,
        area.x + area.w / 2.,
        area.x + area.w / 3.,
        area.x + area.w * 2. / 3.,
        area.x + area.w,
    ];
    let mut ys = vec![area.y, area.y + area.h / 2., area.y + area.h];
    for o in others {
        xs.extend([o.x, o.x + o.w]);
        ys.extend([o.y, o.y + o.h]);
    }
    let near = |v: f64, edges: &[f64]| {
        edges
            .iter()
            .filter(|e| (**e - v).abs() < 18.)
            .min_by(|a, b| (**a - v).abs().total_cmp(&(**b - v).abs()))
            .copied()
            .unwrap_or(v)
    };
    let x = near(r.x, &xs);
    let y = near(r.y, &ys);
    let right = near(r.x + r.w, &xs);
    let bottom = near(r.y + r.h, &ys);
    Rect {
        x,
        y,
        w: (right - x).max(100.),
        h: (bottom - y).max(80.),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn area() -> Rect {
        Rect {
            x: -100.,
            y: 30.,
            w: 1500.,
            h: 900.,
        }
    }
    #[test]
    fn obstacles_never_covered() {
        let b = Rect {
            x: 400.,
            y: 30.,
            w: 500.,
            h: 900.,
        };
        for r in free_rects(area(), &[b]) {
            assert!(!intersects(r, b));
            assert!(contains(area(), r));
        }
    }
    #[test]
    fn fills_gap_without_moving_neighbor() {
        let neighbor = Rect {
            x: 650.,
            y: 30.,
            w: 750.,
            h: 900.,
        };
        let r = fill(
            area(),
            Rect {
                x: 0.,
                y: 100.,
                w: 300.,
                h: 300.,
            },
            &[neighbor],
            0.,
        )
        .unwrap();
        assert_eq!(r.x, -100.);
        assert_eq!(r.w, 750.);
        assert!(!intersects(r, neighbor));
    }
    #[test]
    fn drop_third_keeps_the_rest() {
        let a = area();
        let (third, rest) = split_drop(a, (a.x + 10., a.y + 40.), 8.);
        assert!(!intersects(third, rest));
        assert!(third.w < rest.w);
        assert!(contains(a, third) && contains(a, rest));
        let (half, other) = split_drop(a, (a.x + a.w / 2., a.y + a.h / 2.), 8.);
        assert!((half.w - other.w).abs() < 1.);
    }

    #[test]
    fn cascade_stays_on_screen() {
        let a = area();
        let base = Rect {
            x: a.x + a.w - 420.,
            y: a.y + a.h - 320.,
            w: 420.,
            h: 320.,
        };
        for i in 0..6 {
            let r = cascade(base, i, 24., a);
            assert!(contains(a, r));
            assert_eq!(r.w, base.w);
        }
    }

    #[test]
    fn split_covers_target() {
        let a = area();
        let (x, y) = split(a, (0., 100.));
        assert!(!intersects(x, y));
        assert_eq!(x.w * x.h + y.w * y.h, a.w * a.h);
    }
}
