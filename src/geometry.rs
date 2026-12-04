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
    fn split_covers_target() {
        let a = area();
        let (x, y) = split(a, (0., 100.));
        assert!(!intersects(x, y));
        assert_eq!(x.w * x.h + y.w * y.h, a.w * a.h);
    }
}
