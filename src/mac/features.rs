use super::*;
use crate::{
    geometry as geo,
    model::{Candidate, Minimum, Spot, Store},
};
use std::collections::{BTreeMap, BTreeSet};
pub(super) struct Features {
    pub store: Store,
    pub delegate: Id,
    pub menu: Id,
    pub status_item: Id,
    pub window_locks: BTreeSet<usize>,
    pub stacks: Vec<Vec<usize>>,
    pub panels: Vec<Id>,
    pub preview: Id,
    pub focus: String,
    pub focus_id: usize,
    pub topology: String,
    pub ticks: u64,
    pub last_tick: std::time::Instant,
    pub last_counts: [u32; 3],
    pub drag: Option<(usize, Rect)>,
    pub mouse_down: bool,
    pub own_until: std::time::Instant,
    pub ai_checked: std::time::Instant,
    pub last_error: String,
    pub merge_history: BTreeMap<usize, String>,
    pub touched: BTreeMap<usize, std::time::Instant>,
    pub constrained: bool,
    pub prompt: Id,
    pub prompt_app: String,
    pub prompt_key: String,
}
impl Features {
    pub fn new() -> Self {
        Self {
            store: Store::load(),
            delegate: ptr::null_mut(),
            menu: ptr::null_mut(),
            status_item: ptr::null_mut(),
            window_locks: BTreeSet::new(),
            stacks: vec![],
            panels: vec![],
            preview: ptr::null_mut(),
            focus: String::new(),
            focus_id: 0,
            topology: String::new(),
            ticks: 0,
            last_tick: std::time::Instant::now(),
            last_counts: [0; 3],
            drag: None,
            mouse_down: false,
            own_until: std::time::Instant::now(),
            ai_checked: std::time::Instant::now(),
            last_error: String::new(),
            merge_history: BTreeMap::new(),
            touched: BTreeMap::new(),
            constrained: false,
            prompt: ptr::null_mut(),
            prompt_app: String::new(),
            prompt_key: String::new(),
        }
    }
}

/// A window the user placed by hand is left alone for this long.
const GRACE: f64 = 120.;
/// Consistent manual placements needed before PanePilot offers to remember one.
const SUGGEST_AFTER: u32 = 3;
const CASCADE_STEP: f64 = 24.;

#[derive(Clone, Copy, PartialEq)]
enum Profile {
    Laptop,
    Large,
    Ultrawide,
}

/// Classify a display so each size is arranged its own way.
fn profile(area: Rect) -> Profile {
    let aspect = area.w / area.h.max(1.);
    if aspect >= 2.2 || area.w >= 3000. {
        Profile::Ultrawide
    } else if area.w >= 2000. {
        Profile::Large
    } else {
        Profile::Laptop
    }
}

unsafe fn held(s: &State, resting: &BTreeSet<usize>, w: &Window) -> bool {
    locked(s, w) || resting.contains(&CFHash(w.element))
}

/// Windows touched by hand within the grace period, or locked apps.
unsafe fn recently_touched(s: &State) -> BTreeSet<usize> {
    let now = std::time::Instant::now();
    s.features
        .touched
        .iter()
        .filter(|(_, at)| now.duration_since(**at).as_secs_f64() < GRACE)
        .map(|(id, _)| *id)
        .collect()
}

/// Group windows that share a spot, cascaded by a small offset.
fn stack_groups(frames: &[Saved]) -> Vec<Vec<usize>> {
    let mut groups: Vec<Vec<usize>> = vec![];
    for f in frames {
        let mut joined = false;
        for group in groups.iter_mut() {
            let Some(base) = frames.iter().find(|x| x.id == group[0]) else {
                continue;
            };
            let same_size =
                (base.rect.w - f.rect.w).abs() < 6. && (base.rect.h - f.rect.h).abs() < 6.;
            let near = (base.rect.x - f.rect.x).abs() <= 48. && (base.rect.y - f.rect.y).abs() <= 48.;
            if same_size && near && geo::overlap_fraction(base.rect, f.rect) > 0.75 {
                group.push(f.id);
                joined = true;
                break;
            }
        }
        if !joined {
            groups.push(vec![f.id]);
        }
    }
    groups.into_iter().filter(|g| g.len() > 1).collect()
}
pub(super) fn log(message: &str) {
    use std::io::Write;
    let dir = crate::model::directory();
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("panepilot.log");
    if std::fs::metadata(&path)
        .map(|m| m.len() > 1_000_000)
        .unwrap_or(false)
    {
        let _ = std::fs::rename(&path, dir.join("panepilot.previous.log"));
    }
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(
            f,
            "{} {message}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs()
        );
    }
}
pub(super) fn save(s: &mut State) {
    s.features.store.original = s.original.clone();
    if let Err(e) = s.features.store.save() {
        s.features.last_error = e.clone();
        log(&format!("Save failed: {e}"));
    }
}
pub(super) unsafe fn status(s: &mut State, message: &str) {
    let _: () = msg1(s.status, "setStringValue:", ns(message));
    log(message);
}
pub(super) unsafe fn locked(s: &State, w: &Window) -> bool {
    s.features.store.locked.contains(&w.app) || s.features.window_locks.contains(&CFHash(w.element))
}
pub(super) unsafe fn checkpoint(s: &mut State, ws: &[Window]) {
    capture_original(s, ws);
    s.undo.push(snapshot(ws));
    if s.undo.len() > 50 {
        s.undo.remove(0);
    }
    s.features.own_until = std::time::Instant::now() + std::time::Duration::from_millis(1200);
}
pub(super) unsafe fn finish(s: &mut State, automatic: bool) {
    s.features.store.actions += u64::from(automatic);
    s.observed = snapshot(&windows());
    s.features.stacks = stack_groups(&s.observed);
    s.settling = s.observed.clone();
    s.known = identities(&windows());
    s.pending = s.known.clone();
    s.features.own_until = std::time::Instant::now() + std::time::Duration::from_millis(900);
    save(s);
    badges(s);
}
pub(super) unsafe fn topology() -> String {
    let list = array(msg(cls("NSScreen"), "screens"));
    list.iter()
        .map(|s| {
            let r: NSRect = msg(*s, "frame");
            format!("{},{},{},{}", r.origin.x, r.origin.y, r.size.w, r.size.h)
        })
        .collect::<Vec<_>>()
        .join(";")
}
pub(super) unsafe fn focused<'a>(s: &State, ws: &'a [Window]) -> Option<&'a Window> {
    ws.iter()
        .find(|w| CFHash(w.element) == s.features.focus_id)
        .or_else(|| ws.iter().find(|w| w.app == s.previous))
        .or_else(|| ws.first())
}
unsafe fn app_focus() -> (String, usize) {
    let workspace: Id = msg(cls("NSWorkspace"), "sharedWorkspace");
    let a: Id = msg(workspace, "frontmostApplication");
    let name = string(msg(a, "localizedName"));
    if name == "PanePilot" {
        return (name, 0);
    }
    let pid: i32 = msg(a, "processIdentifier");
    let root = AXUIElementCreateApplication(pid);
    let id = attr(root, "AXFocusedWindow")
        .map(|v| {
            let id = CFHash(v);
            CFRelease(v);
            id
        })
        .unwrap_or(0);
    CFRelease(root);
    (name, id)
}
pub(super) unsafe fn day() -> String {
    let f: Id = msg(cls("NSDateFormatter"), "new");
    let _: () = msg1(f, "setDateFormat:", ns("yyyy-MM-dd"));
    let value = string(msg1(f, "stringFromDate:", msg::<Id>(cls("NSDate"), "date")));
    let _: () = msg(f, "release");
    value
}
pub(super) unsafe fn sample(s: &mut State) {
    let now = std::time::Instant::now();
    let elapsed = now.duration_since(s.features.last_tick).as_secs_f64();
    if elapsed < 0.95 {
        return;
    }
    s.features.last_tick = now;
    s.features.ticks += 1;
    let (name, id) = app_focus();
    if name != "PanePilot" && !name.is_empty() {
        if s.features.store.settings.learn_usage {
            let counts = [
                CGEventSourceCounterForEventType(0, 1),
                CGEventSourceCounterForEventType(0, 10),
                CGEventSourceCounterForEventType(0, 22),
            ];
            let u = s
                .features
                .store
                .usage
                .entry(day())
                .or_default()
                .entry(name.clone())
                .or_default();
            u.seconds += elapsed.min(5.).round() as u64;
            if name != s.features.focus {
                u.activations += 1;
            }
            if s.features.last_counts != [0; 3] {
                u.clicks += counts[0].wrapping_sub(s.features.last_counts[0]) as u64;
                u.keys += counts[1].wrapping_sub(s.features.last_counts[1]) as u64;
                u.scrolls += counts[2].wrapping_sub(s.features.last_counts[2]) as u64;
            }
            s.features.last_counts = counts;
        }
        s.features.focus = name.clone();
        s.previous = name;
        s.features.focus_id = id;
    }
    let ws = windows_mode(true);
    let live = identities(&ws);
    s.features.window_locks.retain(|id| live.contains(id));
    if s.features.ticks.is_multiple_of(10) {
        save(s);
    }
    // Refresh availability automatically while no inference is pending.
    if !s.ai_ready && s.ai_result.is_none() && s.features.ai_checked.elapsed().as_secs() > 20 {
        let (tx, rx) = std::sync::mpsc::channel();
        s.ai_result = Some(rx);
        s.ai_status_only = true;
        s.features.ai_checked = now;
        std::thread::spawn(move || {
            let _ = tx.send(ai_request(None));
        });
    }
}
unsafe fn frame_of(w: &Window) -> Rect {
    let mut r = w.rect;
    if let Ok(v) = attr(w.element, "AXPosition") {
        let mut p = Point { x: r.x, y: r.y };
        AXValueGetValue(v, 1, &mut p as *mut _ as *mut c_void);
        CFRelease(v);
        r.x = p.x;
        r.y = p.y;
    }
    if let Ok(v) = attr(w.element, "AXSize") {
        let mut z = Size { w: r.w, h: r.h };
        AXValueGetValue(v, 2, &mut z as *mut _ as *mut c_void);
        CFRelease(v);
        r.w = z.w;
        r.h = z.h;
    }
    r
}
pub(super) unsafe fn apply(s: &mut State, w: &Window, r: Rect) -> Result<(), String> {
    let result = set_rect(w, r);
    let actual = frame_of(w);
    s.features.constrained = command::changed(actual, r);
    let m = s.features.store.minimum.entry(w.app.clone()).or_default();
    if actual.w > r.w + 3. {
        m.w = m.w.max(actual.w);
    }
    if actual.h > r.h + 3. {
        m.h = m.h.max(actual.h);
    }
    result?;
    if command::changed(actual, r) {
        log(&format!(
            "{} constrained requested frame to {} x {}",
            w.app, actual.w, actual.h
        ));
    }
    Ok(())
}
unsafe fn usage_score(s: &State, w: &Window) -> u64 {
    s.features
        .store
        .usage
        .get(&day())
        .and_then(|u| u.get(&w.app))
        .map(|u| u.seconds)
        .unwrap_or(0)
}
unsafe fn split_slots(mut free: Vec<Rect>, n: usize) -> Vec<Rect> {
    free.retain(|r| r.w > 100. && r.h > 80.);
    while free.len() < n {
        let Some((i, r)) = free
            .iter()
            .enumerate()
            .max_by(|a, b| (a.1.w * a.1.h).total_cmp(&(b.1.w * b.1.h)))
        else {
            break;
        };
        let r = *r;
        let (a, b) = geo::split(r, (r.x, r.y));
        if a.w < 100. || a.h < 80. {
            break;
        }
        free.remove(i);
        free.extend([a, b]);
    }
    free.sort_by(|a, b| (b.w * b.h).total_cmp(&(a.w * a.h)));
    free.truncate(n);
    free
}
pub(super) unsafe fn arrange(
    s: &mut State,
    ws: &[Window],
    ignore_spots: bool,
) -> Result<String, String> {
    checkpoint(s, ws);
    let before = serde_json::to_string(&s.features.store.minimum).unwrap_or_default();
    let result = arrange_once(s, ws, ignore_spots)?;
    if serde_json::to_string(&s.features.store.minimum).unwrap_or_default() != before {
        arrange_once(s, &windows(), ignore_spots)
    } else {
        Ok(result)
    }
}
unsafe fn arrange_once(s: &mut State, ws: &[Window], ignore_spots: bool) -> Result<String, String> {
    if !AXIsProcessTrusted() {
        return Err("Allow PanePilot in Accessibility Settings.".into());
    }
    if ws.is_empty() {
        return Err("Open an app window first.".into());
    }
    clear_panels(s);
    s.features.stacks.clear();
    let topo = topology();
    let mut assigned = BTreeSet::new();
    let resting = recently_touched(s);
    let mut obstacles: Vec<(Rect, Rect)> = ws
        .iter()
        .filter(|w| held(s, &resting, w))
        .map(|w| (screen(w), w.rect))
        .collect();
    if s.features.store.settings.spots_enabled && !ignore_spots {
        let spots = s.features.store.spots.clone();
        for spot in spots.iter().filter(|p| p.enabled && p.displays == topo) {
            if let Some(w) = ws.iter().filter(|w| w.app == spot.app).nth(spot.ordinal) {
                if !held(s, &resting, w) {
                    apply(s, w, spot.rect)?;
                    assigned.insert(CFHash(w.element));
                    obstacles.push((screen(w), spot.rect));
                }
            }
        }
    }
    let mut groups: Vec<(Rect, Vec<&Window>)> = vec![];
    for w in ws
        .iter()
        .filter(|w| !held(s, &resting, w) && !assigned.contains(&CFHash(w.element)))
    {
        let mut a = screen(w);
        if s.features.store.settings.other_display && !s.known.contains(&CFHash(w.element)) {
            let screens = array(msg(cls("NSScreen"), "screens"));
            let main: NSRect = msg(screens[0], "frame");
            let mut areas = vec![];
            for screen in screens {
                let v: NSRect = msg(screen, "visibleFrame");
                areas.push(Rect {
                    x: v.origin.x,
                    y: main.size.h - v.origin.y - v.size.h,
                    w: v.size.w,
                    h: v.size.h,
                });
            }
            if let Some(best) = areas
                .into_iter()
                .min_by_key(|a| ws.iter().filter(|o| super::screen(o) == *a).count())
            {
                a = best;
            }
        }
        if let Some(g) = groups.iter_mut().find(|g| g.0 == a) {
            g.1.push(w);
        } else {
            groups.push((a, vec![w]));
        }
    }
    let mut moved = assigned.len();
    let mut placed: Vec<(usize, Rect, bool)> = vec![];
    let gap = s.features.store.settings.gap;
    for (area, mut group) in groups {
        group.sort_by_key(|w| {
            (
                std::cmp::Reverse(if s.features.store.settings.learn_usage {
                    usage_score(s, w)
                } else {
                    0
                }),
                w.app.clone(),
                CFHash(w.element),
            )
        });
        if let Some(i) = group
            .iter()
            .position(|w| CFHash(w.element) == s.features.focus_id)
        {
            group.swap(0, i);
        }
        let obs: Vec<_> = obstacles
            .iter()
            .filter(|(a, _)| *a == area)
            .map(|(_, r)| geo::expand(*r, gap))
            .collect();
        let minw = group
            .iter()
            .map(|w| {
                s.features
                    .store
                    .minimum
                    .get(&w.app)
                    .map(|m| m.w)
                    .unwrap_or(350.)
            })
            .fold(350., f64::max);
        let minh = group
            .iter()
            .map(|w| {
                s.features
                    .store
                    .minimum
                    .get(&w.app)
                    .map(|m| m.h)
                    .unwrap_or(240.)
            })
            .fold(240., f64::max);
        let shrink = match profile(area) {
            Profile::Laptop => 1.,
            Profile::Large => 0.85,
            Profile::Ultrawide => 0.8,
        };
        let effw = (minw * shrink).max(220.);
        let effh = (minh * shrink).max(160.);
        let capacity = ((area.w / (effw + gap)).floor() as usize).max(1)
            * ((area.h / (effh + gap)).floor() as usize).max(1);
        let laptop = s.features.store.settings.laptop_stacks
            && array(msg(cls("NSScreen"), "screens")).len() == 1;
        let count = if laptop {
            2.min(group.len())
        } else if s.features.store.settings.stack_least {
            capacity.min(group.len()).max(1)
        } else {
            group.len()
        };
        let slots = if !obs.is_empty() {
            split_slots(geo::free_rects(area, &obs), count)
                .into_iter()
                .map(|r| geo::inset(r, gap))
                .collect()
        } else {
            fit_slots(
                area,
                count,
                &s.features.store.settings.layout,
                gap,
                effw,
                effh,
            )
        };
        if slots.is_empty() {
            continue;
        }
        let mut stacks: Vec<Vec<usize>> = vec![vec![]; slots.len()];
        for (i, w) in group.iter().enumerate() {
            let index = if laptop {
                i % slots.len()
            } else {
                i.min(slots.len() - 1)
            };
            let slot = slots[index];
            let target = fit_preferred(s, w, slot);
            if apply(s, w, target).is_ok() {
                placed.push((CFHash(w.element), slot, s.features.constrained));
                stacks[index].push(CFHash(w.element));
                moved += 1;
            }
        }
        for stack in stacks.into_iter().filter(|g| g.len() > 1) {
            if let Some(w) = group.iter().find(|w| CFHash(w.element) == stack[0]) {
                AXUIElementPerformAction(w.element, ns("AXRaise"));
            }
            s.features.stacks.push(stack);
        }
    }
    if let Some(problem) = verify_placement(&placed) {
        if let Some(frames) = s.undo.last().cloned() {
            let _ = restore(&windows_mode(true), &frames);
            finish(s, false);
            return Err(problem);
        }
    }
    finish(s, false);
    Ok(format!(
        "Arranged {moved} windows. {} left alone.",
        ws.iter().filter(|w| held(s, &resting, w)).count()
    ))
}
fn fit_slots(area: Rect, n: usize, kind: &str, gap: f64, minw: f64, minh: f64) -> Vec<Rect> {
    let preferred = layout_slots(area, n, kind, gap);
    if preferred.iter().all(|r| r.w >= minw && r.h >= minh) {
        return preferred;
    }
    for cols in 1..=n {
        let rows = n.div_ceil(cols);
        if area.w / cols as f64 - 2. * gap >= minw && area.h / rows as f64 - 2. * gap >= minh {
            return (0..n)
                .map(|i| {
                    let row = i / cols;
                    let columns = if row == rows - 1 {
                        n - row * cols
                    } else {
                        cols
                    };
                    geo::inset(
                        Rect {
                            x: area.x + (i % cols) as f64 * area.w / columns as f64,
                            y: area.y + row as f64 * area.h / rows as f64,
                            w: area.w / columns as f64,
                            h: area.h / rows as f64,
                        },
                        gap,
                    )
                })
                .collect();
        }
    }
    preferred
}
fn layout_slots(area: Rect, n: usize, kind: &str, gap: f64) -> Vec<Rect> {
    let raw = match kind {
        "columns" => (0..n)
            .map(|i| Rect {
                x: area.x + i as f64 * area.w / n as f64,
                w: area.w / n as f64,
                ..area
            })
            .collect(),
        "rows" => (0..n)
            .map(|i| Rect {
                y: area.y + i as f64 * area.h / n as f64,
                h: area.h / n as f64,
                ..area
            })
            .collect(),
        "master" if n > 1 => {
            let mut out = vec![Rect {
                w: area.w * 0.6,
                ..area
            }];
            out.extend((0..n - 1).map(|i| Rect {
                x: area.x + area.w * 0.6,
                y: area.y + i as f64 * area.h / (n - 1) as f64,
                w: area.w * 0.4,
                h: area.h / (n - 1) as f64,
            }));
            out
        }
        _ => {
            return command::automatic_layout(area, n)
                .into_iter()
                .map(|r| geo::inset(geo::expand(r, 8.), gap))
                .collect()
        }
    };
    raw.into_iter().map(|r| geo::inset(r, gap)).collect()
}
pub(super) unsafe fn fill_window(
    s: &mut State,
    ws: &[Window],
    w: &Window,
) -> Result<String, String> {
    if locked(s, w) {
        return Err("The focused window is locked. Unlock it first.".into());
    }
    let a = screen(w);
    let obs: Vec<_> = ws
        .iter()
        .filter(|o| {
            CFHash(o.element) != CFHash(w.element)
                && screen(o) == a
                && command::changed(o.rect, w.rect)
        })
        .map(|o| o.rect)
        .collect();
    let r = geo::fill(a, w.rect, &obs, s.features.store.settings.gap)
        .ok_or("No free space around this window.")?;
    checkpoint(s, ws);
    let mates: Vec<_> = ws
        .iter()
        .filter(|o| !command::changed(o.rect, w.rect) && !locked(s, o))
        .collect();
    for mate in mates {
        apply(s, mate, r)?;
    }
    finish(s, false);
    Ok(format!("Filled available space with {}.", w.app))
}
pub(super) unsafe fn close_gaps(s: &mut State, ws: &[Window]) -> Result<String, String> {
    checkpoint(s, ws);
    let mut rects: Vec<_> = ws.iter().map(|w| w.rect).collect();
    for (i, w) in ws.iter().enumerate() {
        if locked(s, w) {
            continue;
        }
        let obs: Vec<_> = rects
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != i && screen(&ws[*j]) == screen(w))
            .map(|(_, r)| *r)
            .collect();
        if let Some(r) = geo::fill(screen(w), rects[i], &obs, 0.) {
            apply(s, w, r)?;
            rects[i] = frame_of(w);
        }
    }
    finish(s, false);
    Ok("Closed gaps, including screen edges.".into())
}
pub(super) unsafe fn reflow(s: &mut State, ws: &[Window], anchor: &Window) -> String {
    if locked(s, anchor) {
        return "Protected window moved; other windows were left alone.".into();
    }
    checkpoint(s, ws);
    let area = screen(anchor);
    let settings = s.features.store.settings.clone();
    let mut r = anchor.rect;
    if settings.snap_resize {
        let others: Vec<_> = ws
            .iter()
            .filter(|w| CFHash(w.element) != CFHash(anchor.element))
            .map(|w| w.rect)
            .collect();
        r = geo::snap(area, r, &others);
        let _ = apply(s, anchor, r);
    }
    let peers: Vec<_> = ws
        .iter()
        .filter(|w| {
            CFHash(w.element) != CFHash(anchor.element) && screen(w) == area && !locked(s, w)
        })
        .collect();
    let mut obs = vec![geo::expand(r, settings.gap)];
    obs.extend(
        ws.iter()
            .filter(|w| screen(w) == area && locked(s, w))
            .map(|w| geo::expand(w.rect, settings.gap)),
    );
    let minw = peers
        .iter()
        .map(|w| {
            s.features
                .store
                .minimum
                .get(&w.app)
                .map(|m| m.w)
                .unwrap_or(300.)
        })
        .fold(300., f64::max);
    let minh = peers
        .iter()
        .map(|w| {
            s.features
                .store
                .minimum
                .get(&w.app)
                .map(|m| m.h)
                .unwrap_or(220.)
        })
        .fold(220., f64::max);
    let mut slots = vec![];
    for free in geo::free_rects(area, &obs) {
        let cap = ((free.w / (minw + 2. * settings.gap)).floor() as usize)
            * ((free.h / (minh + 2. * settings.gap)).floor() as usize);
        let n = cap.min(peers.len().saturating_sub(slots.len()));
        if n > 0 {
            slots.extend(fit_slots(free, n, "adaptive", settings.gap, minw, minh));
        }
    }
    if slots.is_empty() || (!settings.stack_least && slots.len() < peers.len()) {
        finish(s, false);
        return "Your resize was kept; neighboring windows are already at their minimum sizes."
            .into();
    }
    let mut peers = peers;
    peers.sort_by_key(|w| std::cmp::Reverse(usage_score(s, w)));
    let mut count = 0;
    for (i, w) in peers.iter().enumerate() {
        if apply(s, w, slots[i.min(slots.len() - 1)]).is_ok() {
            count += 1;
        }
    }
    finish(s, true);
    format!("Kept your resize and reflowed {count} neighboring windows.")
}
pub(super) unsafe fn undo_step(s: &mut State) -> String {
    auto_enabled(s, false);
    s.ai_result = None;
    let Some(frames) = s.undo.last().cloned() else {
        return "Nothing to undo.".into();
    };
    if let Some(name) = s.features.merge_history.get(&s.undo.len()).cloned() {
        if !unmerge_app(s, &name) {
            return format!(
                "{name} did not detach all tabs. Retry Undo; the recovery snapshot is kept."
            );
        }
        s.features.merge_history.remove(&s.undo.len());
    }
    match restore(&windows_mode(true), &frames) {
        Ok(m) => {
            s.undo.pop();
            s.features.store.overridden += 1;
            finish(s, false);
            m
        }
        Err(e) => e,
    }
}
unsafe fn item(
    menu: Id,
    target: Id,
    title: &str,
    command: &str,
    checked: Option<bool>,
    enabled: bool,
) -> Id {
    let i = menu_item(menu, target, title, "feature:", "");
    let _: () = msg1(i, "setRepresentedObject:", ns(command));
    let _: () = msg1(i, "setEnabled:", enabled);
    if let Some(v) = checked {
        let _: () = msg1(i, "setState:", if v { 1isize } else { 0isize });
    }
    i
}
unsafe fn separator(menu: Id) {
    let i: Id = msg(cls("NSMenuItem"), "separatorItem");
    let _: () = msg1(menu, "addItem:", i);
}
unsafe fn submenu(menu: Id, target: Id, title: &str) -> Id {
    let i = item(menu, target, title, "", None, true);
    let sub: Id = msg(cls("NSMenu"), "new");
    let _: () = msg1(sub, "setAutoenablesItems:", false);
    let _: () = msg1(i, "setSubmenu:", sub);
    let _: () = msg1(i, "setAction:", ptr::null_mut::<c_void>());
    let _: () = msg(sub, "release");
    sub
}
pub(super) unsafe extern "C" fn menu_open(_: Id, _: Sel, menu: Id) {
    if STATE.is_null() {
        return;
    }
    let s = &mut *STATE;
    let (name, id) = app_focus();
    if name != "PanePilot" && !name.is_empty() {
        s.previous = name;
        s.features.focus_id = id;
    }
    rebuild_menu(s, menu);
}
pub(super) unsafe fn rebuild_menu(s: &mut State, menu: Id) {
    let _: () = msg(menu, "removeAllItems");
    let d = s.features.delegate;
    let ws = windows();
    item(
        menu,
        d,
        if !AXIsProcessTrusted() {
            "Accessibility access required"
        } else if s.automatic {
            "Watching windows"
        } else {
            "Automation paused"
        },
        "",
        None,
        false,
    );
    separator(menu);
    item(menu, d, "Tidy Windows", "tidy", None, true);
    item(
        menu,
        d,
        "Tidy Windows, Ignoring Spots",
        "tidy_ignore",
        None,
        true,
    );
    let focus = focused(s, &ws);
    let name = focus.map(|w| w.app.as_str()).unwrap_or("Focused App");
    item(
        menu,
        d,
        &format!("Merge {name}'s Windows into One"),
        "merge",
        None,
        focus.is_some_and(|w| can_merge(w, &ws)),
    );
    item(
        menu,
        d,
        "Fill Free Space with Focused Window  (⌃⌥Return)",
        "fill",
        None,
        focus.is_some(),
    );
    item(
        menu,
        d,
        "Close Gaps Now (including screen edges)",
        "gaps",
        None,
        !ws.is_empty(),
    );
    item(
        menu,
        d,
        "Forget Learned Minimum Sizes",
        "forget_min",
        None,
        true,
    );
    item(
        menu,
        d,
        "Undo Last Action",
        "undo_step",
        None,
        !s.undo.is_empty(),
    );
    item(
        menu,
        d,
        "Restore Original Layout and Pause",
        "restore_original",
        None,
        !s.original.is_empty(),
    );
    separator(menu);
    let locks = submenu(menu, d, "Locked Apps (never moved automatically)");
    let apps: BTreeSet<_> = ws
        .iter()
        .map(|w| w.app.clone())
        .chain(s.features.store.locked.iter().cloned())
        .collect();
    for app in apps {
        item(
            locks,
            d,
            &app,
            &format!("lockapp:{app}"),
            Some(s.features.store.locked.contains(&app)),
            true,
        );
    }
    item(
        menu,
        d,
        "Lock Focused Window (until it closes)",
        "lockwindow",
        focus.map(|w| s.features.window_locks.contains(&CFHash(w.element))),
        focus.is_some(),
    );
    let spots = submenu(
        menu,
        d,
        &format!("Spots ({})", s.features.store.spots.len()),
    );
    item(
        spots,
        d,
        "Keep Every App Where It Is Now",
        "keep_spots",
        None,
        !ws.is_empty(),
    );
    item(
        spots,
        d,
        "Make Focused Window's Current Position Its Spot",
        "spot_focus",
        None,
        focus.is_some(),
    );
    item(
        spots,
        d,
        "Use Saved Spots",
        "use_spots",
        Some(s.features.store.settings.spots_enabled),
        true,
    );
    item(
        spots,
        d,
        "Restore These Spots",
        "restore_spots",
        None,
        !s.features.store.spots.is_empty(),
    );
    item(
        spots,
        d,
        "Restore Earlier Spots",
        "earlier_spots",
        None,
        !s.features.store.earlier_spots.is_empty(),
    );
    for (i, spot) in s.features.store.spots.iter().enumerate() {
        let sub = submenu(
            spots,
            d,
            &format!("{} · window {}", spot.app, spot.ordinal + 1),
        );
        item(
            sub,
            d,
            "Use This Spot",
            &format!("spot_toggle:{i}"),
            Some(spot.enabled),
            true,
        );
        item(
            sub,
            d,
            "Forget This Spot",
            &format!("spot_delete:{i}"),
            None,
            true,
        );
    }
    let layouts = submenu(menu, d, "Saved Layouts");
    item(
        layouts,
        d,
        "Save Current Layout…",
        "save_layout",
        None,
        !ws.is_empty(),
    );
    for name in s.features.store.layouts.keys() {
        let sub = submenu(layouts, d, name);
        item(sub, d, "Restore", &format!("layout:{name}"), None, true);
        item(
            sub,
            d,
            "Delete",
            &format!("delete_layout:{name}"),
            None,
            true,
        );
    }
    item(
        spots,
        d,
        "Forget All Spots…",
        "clear_spots",
        None,
        !s.features.store.spots.is_empty(),
    );
    let usage = submenu(menu, d, "Usage Today");
    if let Some(apps) = s.features.store.usage.get(&day()) {
        let mut values: Vec<_> = apps.iter().collect();
        values.sort_by_key(|(_, u)| std::cmp::Reverse(u.seconds));
        for (app, u) in values {
            item(
                usage,
                d,
                &format!(
                    "{app}: {}m {}s · {} switches · {} clicks · {} keys · {} scrolls",
                    u.seconds / 60,
                    u.seconds % 60,
                    u.activations,
                    u.clicks,
                    u.keys,
                    u.scrolls
                ),
                "",
                None,
                false,
            );
        }
    } else {
        item(usage, d, "Nothing measured yet today", "", None, false);
    }
    item(
        usage,
        d,
        "Counts only; screen and typed content are never recorded",
        "",
        None,
        false,
    );
    item(usage, d, "Clear Usage Data", "clear_usage", None, true);
    separator(menu);
    for (title, key, v) in [
        (
            "Place New Windows Automatically",
            "place_new",
            s.features.store.settings.place_new,
        ),
        (
            "Grow Windows into Space That Opens Up",
            "grow",
            s.features.store.settings.grow,
        ),
        (
            "Rearrange Unlocked Windows if Needed",
            "rearrange",
            s.features.store.settings.rearrange,
        ),
    ] {
        item(menu, d, title, &format!("setting:{key}"), Some(v), true);
    }
    item(
        menu,
        d,
        "Pause All Automation",
        "pause",
        Some(!s.automatic),
        true,
    );
    let behavior = submenu(menu, d, "Behaviour");
    let c = &s.features.store.settings;
    for (title, key, v) in [
        (
            "Drag a Window over Empty Space to Fill It",
            "fill_drop",
            c.fill_drop,
        ),
        (
            "Drop onto a Window to Split It (Shift swaps)",
            "split_drop",
            c.split_drop,
        ),
        (
            "Highlight Where a Dragged Window Will Go",
            "preview",
            c.preview,
        ),
        (
            "Neighbouring Windows Follow When You Resize",
            "push_resize",
            c.push_resize,
        ),
        (
            "Snap Resized Edges to Neighbors, Halves and Thirds",
            "snap_resize",
            c.snap_resize,
        ),
        ("Flash New Windows Once Placed", "flash", c.flash),
        (
            "Give Space to the Windows I Use (Learn Usage)",
            "learn_usage",
            c.learn_usage,
        ),
        (
            "Stack Least-Used Windows to Make Room",
            "stack_least",
            c.stack_least,
        ),
        (
            "Single Display: Two Big Stacks Side by Side",
            "laptop_stacks",
            c.laptop_stacks,
        ),
        ("Show Icons for Windows Stacked Behind", "badges", c.badges),
        (
            "Allow Moving New Windows to Another Display",
            "other_display",
            c.other_display,
        ),
        (
            "Put Windows Back When a Monitor Returns",
            "restore_display",
            c.restore_display,
        ),
    ] {
        item(behavior, d, title, &format!("setting:{key}"), Some(v), true);
    }
    let layout = submenu(behavior, d, "Layout");
    for (title, key) in [
        ("Adaptive", "adaptive"),
        ("Columns", "columns"),
        ("Rows", "rows"),
        ("Main Window and Stack", "master"),
    ] {
        item(
            layout,
            d,
            title,
            &format!("layout_mode:{key}"),
            Some(c.layout == key),
            true,
        );
    }
    let gaps = submenu(behavior, d, "Window Gaps");
    for gap in [0, 4, 8, 12, 16] {
        item(
            gaps,
            d,
            &format!("{gap} points"),
            &format!("gap:{gap}"),
            Some(c.gap == gap as f64),
            true,
        );
    }
    separator(menu);
    let actions = s.features.store.actions;
    let percent = if actions > 0 {
        100. * s.features.store.overridden as f64 / actions as f64
    } else {
        0.
    };
    item(
        menu,
        d,
        &format!(
            "Automatic actions: {actions} · undone or overridden: {:.0}%",
            percent.min(100.)
        ),
        "",
        None,
        false,
    );
    item(
        menu,
        d,
        "Open PanePilot at Login",
        "login",
        Some(login_status()),
        true,
    );
    item(menu, d, "Check for Updates…", "updates", None, true);
    item(menu, d, "Show Log", "log", None, true);
    item(menu, d, "Open PanePilot", "open", None, true);
    item(menu, d, "Accessibility Settings", "permission", None, true);
    item(menu, d, "Quit PanePilot", "quit", None, true);
}
unsafe fn ask(title: &str, detail: &str, initial: Option<&str>) -> Option<String> {
    let app: Id = msg(cls("NSApplication"), "sharedApplication");
    let _: () = msg1(app, "activateIgnoringOtherApps:", true);
    let a: Id = msg(cls("NSAlert"), "new");
    let _: () = msg1(a, "setMessageText:", ns(title));
    let _: () = msg1(a, "setInformativeText:", ns(detail));
    let _: Id = msg1(a, "addButtonWithTitle:", ns("OK"));
    let field = if let Some(text) = initial {
        let f: Id = msg(cls("NSTextField"), "alloc");
        let f: Id = msg1(f, "initWithFrame:", frame(0., 0., 350., 26.));
        let _: () = msg1(f, "setStringValue:", ns(text));
        let _: () = msg1(a, "setAccessoryView:", f);
        let _: Id = msg1(a, "addButtonWithTitle:", ns("Cancel"));
        f
    } else {
        ptr::null_mut()
    };
    let result: isize = msg(a, "runModal");
    let value = if result == 1000 {
        Some(if field.is_null() {
            String::new()
        } else {
            string(msg(field, "stringValue"))
        })
    } else {
        None
    };
    if !field.is_null() {
        let _: () = msg(field, "release");
    }
    let _: () = msg(a, "release");
    value
}
unsafe fn open_path(path: &std::path::Path) {
    let ws: Id = msg(cls("NSWorkspace"), "sharedWorkspace");
    let url: Id = msg1(
        cls("NSURL"),
        "fileURLWithPath:",
        ns(&path.to_string_lossy()),
    );
    let _: bool = msg1(ws, "openURL:", url);
}
fn helper(arg: &str) -> String {
    let p = std::env::current_exe()
        .unwrap_or_default()
        .with_file_name("AppleAI");
    std::process::Command::new(p)
        .arg(arg)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().into())
        .unwrap_or_else(|e| e.to_string())
}
pub(super) fn login_status() -> bool {
    helper("--login-status").contains("enabled")
}
unsafe fn menu_action(pid: i32, title: &str) -> Option<Id> {
    unsafe fn find(node: Id, title: &str, depth: usize) -> Option<Id> {
        if depth > 8 {
            return None;
        }
        if let Ok(v) = attr(node, "AXTitle") {
            let same = string(v) == title;
            CFRelease(v);
            if same {
                return Some(CFRetain(node));
            }
        }
        if let Ok(children) = attr(node, "AXChildren") {
            for child in array(children) {
                if let Some(found) = find(child, title, depth + 1) {
                    CFRelease(children);
                    return Some(found);
                }
            }
            CFRelease(children);
        }
        None
    }
    let root = AXUIElementCreateApplication(pid);
    let found = attr(root, "AXMenuBar").ok().and_then(|menu| {
        let a = find(menu, title, 0);
        CFRelease(menu);
        a
    });
    CFRelease(root);
    found
}
unsafe fn can_merge(w: &Window, ws: &[Window]) -> bool {
    if ws.iter().filter(|o| o.pid == w.pid).count() < 2 {
        return false;
    }
    menu_action(w.pid, "Merge All Windows")
        .map(|a| {
            CFRelease(a);
            true
        })
        .unwrap_or(false)
}
pub(super) unsafe fn merge(s: &mut State, ws: &[Window]) -> Result<String, String> {
    let w = focused(s, ws).ok_or("Focus an app first.")?;
    let action = menu_action(w.pid, "Merge All Windows")
        .ok_or(format!("{} does not offer Merge All Windows.", w.app))?;
    checkpoint(s, ws);
    let app: Id = msg1(
        cls("NSRunningApplication"),
        "runningApplicationWithProcessIdentifier:",
        w.pid,
    );
    let _: bool = msg1(app, "activateWithOptions:", 2usize);
    let result = AXUIElementPerformAction(action, ns("AXPress"));
    CFRelease(action);
    if result != 0 {
        s.undo.pop();
        return Err(format!("{} could not merge its windows.", w.app));
    }
    s.features
        .store
        .merged
        .insert(w.app.clone(), ws.iter().filter(|o| o.pid == w.pid).count());
    s.features.merge_history.insert(s.undo.len(), w.app.clone());
    save(s);
    Ok(format!("Merged {} windows into tabs.", w.app))
}
unsafe fn unmerge_app(s: &mut State, name: &str) -> bool {
    let target = s.features.store.merged.get(name).copied().unwrap_or(0);
    let titles: BTreeSet<_> = s
        .original
        .iter()
        .filter(|f| f.app == name)
        .map(|f| f.title.clone())
        .collect();
    for title in titles {
        let ws = windows_mode(true);
        if ws.iter().filter(|w| w.app == name).count() >= target {
            break;
        }
        let Some(w) = ws.iter().find(|w| w.app == name) else {
            break;
        };
        let app: Id = msg1(
            cls("NSRunningApplication"),
            "runningApplicationWithProcessIdentifier:",
            w.pid,
        );
        let _: bool = msg1(app, "activateWithOptions:", 2usize);
        // Select each named tab through the app's Window menu; the newly detached singleton is not the group to split next.
        if let Some(select) = menu_action(w.pid, &title) {
            AXUIElementPerformAction(select, ns("AXPress"));
            CFRelease(select);
            std::thread::sleep(std::time::Duration::from_millis(150));
        }
        if let Some(action) = menu_action(w.pid, "Move Tab to New Window") {
            AXUIElementPerformAction(action, ns("AXPress"));
            CFRelease(action);
            std::thread::sleep(std::time::Duration::from_millis(180));
        }
    }
    let done = windows_mode(true).iter().filter(|w| w.app == name).count() >= target;
    if done {
        s.features.store.merged.remove(name);
    }
    done
}
pub(super) unsafe fn unmerge_for_restore(s: &mut State) -> Result<(), String> {
    let apps: Vec<_> = s.features.store.merged.keys().cloned().collect();
    for name in apps {
        if !unmerge_app(s, &name) {
            return Err(format!("{name} did not detach its remaining tabs. Recovery positions were kept; retry Restore Original."));
        }
    }
    s.features.merge_history.clear();
    Ok(())
}
pub(super) unsafe extern "C" fn dispatch(_: Id, _: Sel, sender: Id) {
    let s = &mut *STATE;
    let has: bool = msg1(sender, "respondsToSelector:", sel("representedObject"));
    let value: Id = msg(
        sender,
        if has {
            "representedObject"
        } else {
            "identifier"
        },
    );
    let cmd = string(value);
    let ws = windows();
    let result: Result<String, String> = (|| match cmd.as_str() {
        "tidy" => {
            let r = arrange(s, &ws, false);
            auto_enabled(s, true);
            r
        }
        "tidy_ignore" => arrange(s, &ws, true),
        "fill" => {
            let w = focused(s, &ws).ok_or("Focus a window first.")?;
            fill_window(s, &ws, w)
        }
        "gaps" => close_gaps(s, &ws),
        "merge" => merge(s, &ws),
        "undo_step" => Ok(undo_step(s)),
        "restore_original" => {
            undo_original(s);
            Ok(string(msg(s.status, "stringValue")))
        }
        "pause" => {
            toggle_impl(s);
            Ok(string(msg(s.status, "stringValue")))
        }
        "forget_min" => {
            s.features.store.minimum.clear();
            save(s);
            Ok("Minimum sizes cleared; constraints will be learned again.".into())
        }
        "lockwindow" => {
            let w = focused(s, &ws).ok_or("Focus a window first.")?;
            let id = CFHash(w.element);
            if !s.features.window_locks.remove(&id) {
                s.features.window_locks.insert(id);
            }
            finish(s, false);
            Ok(format!("Window protection updated for {}.", w.app))
        }
        "keep_spots" | "spot_focus" => {
            s.features.store.earlier_spots = s.features.store.spots.clone();
            let topo = topology();
            let mut counts: BTreeMap<String, usize> = BTreeMap::new();
            let focused_id = focused(s, &ws).map(|w| CFHash(w.element));
            for w in &ws {
                let ordinal = counts.entry(w.app.clone()).or_default();
                if cmd == "keep_spots" || focused_id == Some(CFHash(w.element)) {
                    s.features.store.spots.retain(|p| {
                        !(p.app == w.app && p.ordinal == *ordinal && p.displays == topo)
                    });
                    s.features.store.spots.push(Spot {
                        app: w.app.clone(),
                        ordinal: *ordinal,
                        displays: topo.clone(),
                        rect: w.rect,
                        enabled: true,
                    });
                }
                *ordinal += 1;
            }
            save(s);
            Ok("Saved current window positions as spots for this monitor setup.".into())
        }
        "use_spots" => {
            s.features.store.settings.spots_enabled = !s.features.store.settings.spots_enabled;
            save(s);
            Ok("Spot preferences updated.".into())
        }
        "restore_spots" => arrange(s, &ws, false),
        "earlier_spots" => {
            std::mem::swap(
                &mut s.features.store.spots,
                &mut s.features.store.earlier_spots,
            );
            save(s);
            arrange(s, &ws, false)
        }
        "save_layout" => {
            if let Some(name) = ask(
                "Save Layout",
                "Choose a name for the current arrangement.",
                Some("Work"),
            ) {
                let name = name.trim();
                if !name.is_empty() {
                    s.features.store.layouts.insert(name.into(), snapshot(&ws));
                    save(s);
                }
            }
            Ok("Layout saved.".into())
        }
        "clear_spots" => {
            if ask(
                "Forget All Spots?",
                "This removes saved positions and earlier spot history. Type FORGET to confirm.",
                Some(""),
            ) == Some("FORGET".into())
            {
                s.features.store.spots.clear();
                s.features.store.earlier_spots.clear();
                save(s);
                Ok("All saved spots cleared.".into())
            } else {
                Ok("Spots were kept.".into())
            }
        }
        "clear_usage" => {
            s.features.store.usage.clear();
            s.features.last_counts = [0; 3];
            save(s);
            Ok("Usage data cleared.".into())
        }
        "login" => {
            let output = helper(if login_status() {
                "--login-off"
            } else {
                "--login-on"
            });
            Ok(output)
        }
        "updates" => {
            check_updates(s);
            Ok("Update check completed.".into())
        }
        "log" => {
            log("Log opened");
            open_path(&crate::model::directory().join("panepilot.log"));
            Ok("Opened PanePilot log.".into())
        }
        "open" => {
            show_impl(s);
            Ok("Ready.".into())
        }
        "permission" => {
            permission(ptr::null_mut(), ptr::null_mut(), ptr::null_mut());
            Ok("Accessibility Settings opened.".into())
        }
        "quit" => {
            save(s);
            quit(ptr::null_mut(), ptr::null_mut(), ptr::null_mut());
            Ok(String::new())
        }
        _ => {
            if let Some(app) = cmd.strip_prefix("lockapp:") {
                if !s.features.store.locked.remove(app) {
                    s.features.store.locked.insert(app.into());
                }
                finish(s, false);
                return Ok(format!("Updated protection for {app}."));
            }
            if let Some(key) = cmd.strip_prefix("setting:") {
                let c = &mut s.features.store.settings;
                let v = match key {
                    "place_new" => &mut c.place_new,
                    "grow" => &mut c.grow,
                    "rearrange" => &mut c.rearrange,
                    "fill_drop" => &mut c.fill_drop,
                    "split_drop" => &mut c.split_drop,
                    "preview" => &mut c.preview,
                    "push_resize" => &mut c.push_resize,
                    "snap_resize" => &mut c.snap_resize,
                    "flash" => &mut c.flash,
                    "learn_usage" => &mut c.learn_usage,
                    "stack_least" => &mut c.stack_least,
                    "laptop_stacks" => &mut c.laptop_stacks,
                    "badges" => &mut c.badges,
                    "other_display" => &mut c.other_display,
                    "restore_display" => &mut c.restore_display,
                    _ => return Err("Unknown setting.".into()),
                };
                *v = !*v;
                save(s);
                badges(s);
                return Ok("Behaviour setting saved.".into());
            }
            if let Some(key) = cmd.strip_prefix("layout_mode:") {
                s.features.store.settings.layout = key.into();
                save(s);
                return Ok("Layout preference saved. Choose Tidy to apply.".into());
            }
            if let Some(n) = cmd.strip_prefix("gap:") {
                s.features.store.settings.gap = n.parse().map_err(|_| "Invalid gap")?;
                save(s);
                return Ok("Window spacing saved.".into());
            }
            if let Some(n) = cmd.strip_prefix("spot_toggle:") {
                let i: usize = n.parse().map_err(|_| "Invalid spot")?;
                if let Some(p) = s.features.store.spots.get_mut(i) {
                    p.enabled = !p.enabled;
                }
                save(s);
                return Ok("Spot updated.".into());
            }
            if let Some(n) = cmd.strip_prefix("spot_delete:") {
                let i: usize = n.parse().map_err(|_| "Invalid spot")?;
                if i < s.features.store.spots.len() {
                    s.features.store.spots.remove(i);
                }
                save(s);
                return Ok("Spot removed.".into());
            }
            if let Some(name) = cmd.strip_prefix("layout:") {
                let saved = s
                    .features
                    .store
                    .layouts
                    .get(name)
                    .ok_or("Layout not found")?
                    .clone();
                checkpoint(s, &ws);
                let result = restore(&ws, &saved);
                finish(s, false);
                return result;
            }
            if let Some(name) = cmd.strip_prefix("delete_layout:") {
                s.features.store.layouts.remove(name);
                save(s);
                return Ok("Layout removed.".into());
            }
            if let Some(id) = cmd
                .strip_prefix("raise:")
                .and_then(|n| n.parse::<usize>().ok())
            {
                if let Some(w) = ws.iter().find(|w| CFHash(w.element) == id) {
                    let a: Id = msg1(
                        cls("NSRunningApplication"),
                        "runningApplicationWithProcessIdentifier:",
                        w.pid,
                    );
                    let _: bool = msg1(a, "activateWithOptions:", 2usize);
                    AXUIElementPerformAction(w.element, ns("AXRaise"));
                    return Ok(format!("Focused {}.", w.app));
                }
            }
            Err("Unknown action.".into())
        }
    })();
    status(s, &result.unwrap_or_else(|e| e));
}
unsafe fn panel(rect: Rect) -> Id {
    let p: Id = msg(cls("NSPanel"), "alloc");
    let f: unsafe extern "C" fn(Id, Sel, NSRect, usize, usize, bool) -> Id =
        std::mem::transmute(objc_msgSend as *const ());
    let screens = array(msg(cls("NSScreen"), "screens"));
    let main: NSRect = msg(screens[0], "frame");
    let p = f(
        p,
        sel("initWithContentRect:styleMask:backing:defer:"),
        frame(rect.x, main.size.h - rect.y - rect.h, rect.w, rect.h),
        128,
        2,
        false,
    );
    let _: () = msg1(p, "setReleasedWhenClosed:", false);
    let _: () = msg1(p, "setHidesOnDeactivate:", false);
    let _: () = msg1(p, "setLevel:", 3isize);
    p
}
pub(super) unsafe fn clear_panels(s: &mut State) {
    for p in s.features.panels.drain(..) {
        let _: () = msg1(p, "orderOut:", ptr::null_mut::<c_void>());
        let _: () = msg(p, "release");
    }
}
pub(super) unsafe fn hide_preview(s: &mut State) {
    if !s.features.preview.is_null() {
        let _: () = msg1(s.features.preview, "orderOut:", ptr::null_mut::<c_void>());
        let _: () = msg(s.features.preview, "release");
        s.features.preview = ptr::null_mut();
    }
}
unsafe fn preview(s: &mut State, r: Rect) {
    hide_preview(s);
    let p = panel(r);
    let color: Id = msg(cls("NSColor"), "systemBlueColor");
    let color: Id = msg1(color, "colorWithAlphaComponent:", 0.22f64);
    let _: () = msg1(p, "setBackgroundColor:", color);
    let _: () = msg1(p, "setOpaque:", false);
    let _: () = msg1(p, "setIgnoresMouseEvents:", true);
    let _: () = msg(p, "orderFrontRegardless");
    s.features.preview = p;
}
pub(super) unsafe fn badges(s: &mut State) {
    clear_panels(s);
    if !s.features.store.settings.badges || !s.automatic {
        return;
    }
    let ws = windows();
    for stack in &s.features.stacks {
        let Some(w) = ws.iter().find(|w| CFHash(w.element) == stack[0]) else {
            continue;
        };
        let p = panel(Rect {
            x: w.rect.x + 5.,
            y: w.rect.y + 30.,
            w: (stack.len() as f64 * 35.).min(w.rect.w - 10.),
            h: 30.,
        });
        let content: Id = msg(p, "contentView");
        for (i, id) in stack.iter().enumerate() {
            if let Some(w) = ws.iter().find(|w| CFHash(w.element) == *id) {
                let b: Id = msg(cls("NSButton"), "alloc");
                let b: Id = msg1(b, "initWithFrame:", frame(i as f64 * 35., 0., 34., 30.));
                let a: Id = msg1(
                    cls("NSRunningApplication"),
                    "runningApplicationWithProcessIdentifier:",
                    w.pid,
                );
                let image: Id = msg(a, "icon");
                let _: () = msg1(b, "setImage:", image);
                let _: () = msg1(b, "setImagePosition:", 1isize);
                let _: () = msg1(b, "setToolTip:", ns(&format!("{} — {}", w.app, w.title)));
                let _: () = msg1(b, "setTarget:", s.features.delegate);
                let _: () = msg1(b, "setAction:", sel("badge:"));
                let _: () = msg1(b, "setTag:", *id as isize);
                let _: () = msg1(content, "addSubview:", b);
                let _: () = msg(b, "release");
            }
        }
        let _: () = msg(p, "orderFrontRegardless");
        s.features.panels.push(p);
    }
}
pub(super) unsafe fn drag_tick(s: &mut State, ws: &[Window]) -> bool {
    let down = CGEventSourceButtonState(0, 0);
    let was = s.features.mouse_down;
    s.features.mouse_down = down;
    if down && !was {
        if let Some(w) = focused(s, ws) {
            s.features.drag = Some((CFHash(w.element), w.rect));
        }
    }
    if down {
        if let Some((id, old)) = s.features.drag {
            if let Some(w) = ws.iter().find(|w| CFHash(w.element) == id) {
                if ((old.x - w.rect.x).abs() > 4. || (old.y - w.rect.y).abs() > 4.)
                    && s.features.store.settings.preview
                {
                    let pointer = pointer_point();
                    let target = ws.iter().find(|o| {
                        CFHash(o.element) != id
                            && !locked(s, o)
                            && pointer.0 >= o.rect.x
                            && pointer.0 <= o.rect.x + o.rect.w
                            && pointer.1 >= o.rect.y
                            && pointer.1 <= o.rect.y + o.rect.h
                    });
                    if let Some(target) = target.filter(|_| s.features.store.settings.split_drop) {
                        let (a, _) =
                            geo::split_drop(target.rect, pointer, s.features.store.settings.gap);
                        preview(s, a);
                    } else if s.features.store.settings.fill_drop {
                        let obs: Vec<_> = ws
                            .iter()
                            .filter(|o| CFHash(o.element) != id)
                            .map(|o| o.rect)
                            .collect();
                        if let Some(r) =
                            geo::fill(screen(w), w.rect, &obs, s.features.store.settings.gap)
                        {
                            preview(s, r);
                        }
                    }
                }
            }
        }
        return true;
    }
    if was && !down {
        hide_preview(s);
        if let Some((id, old)) = s.features.drag.take() {
            if let Some(w) = ws.iter().find(|w| CFHash(w.element) == id) {
                if locked(s, w) {
                    return false;
                }
                if (old.x - w.rect.x).abs() > 4. || (old.y - w.rect.y).abs() > 4. {
                    let pointer = pointer_point();
                    let target = ws.iter().find(|o| {
                        CFHash(o.element) != id
                            && !locked(s, o)
                            && pointer.0 >= o.rect.x
                            && pointer.0 <= o.rect.x + o.rect.w
                            && pointer.1 >= o.rect.y
                            && pointer.1 <= o.rect.y + o.rect.h
                    });
                    let flags = CGEventSourceFlagsState(0);
                    let shift = flags & (1 << 17) != 0;
                    let command = flags & (1 << 20) != 0;
                    if command {
                        if let Some(target) = target {
                            let message = stack_onto(s, w, target, ws);
                            status(s, &message);
                            return true;
                        }
                    }
                    if let Some(target) = target.filter(|_| s.features.store.settings.split_drop) {
                        checkpoint(s, ws);
                        let gap = s.features.store.settings.gap;
                        if shift {
                            let _ = apply(s, w, target.rect);
                            let _ = apply(s, target, old);
                        } else {
                            let (a, b) = geo::split_drop(target.rect, pointer, gap);
                            let _ = apply(s, w, a);
                            let _ = apply(s, target, b);
                        }
                        close_stack_edges(s, ws, id, old);
                        finish(s, true);
                        status(s, "Placed dropped window; neighboring window adjusted.");
                        return true;
                    }
                    if s.features.store.settings.fill_drop {
                        let result = fill_window(s, ws, w).unwrap_or_else(|e| e);
                        status(s, &result);
                        return true;
                    }
                }
            }
        }
    }
    false
}
#[repr(C)]
struct HotKeyID {
    signature: u32,
    id: u32,
}
#[repr(C)]
struct EventType {
    class: u32,
    kind: u32,
}
#[link(name = "Carbon", kind = "framework")]
extern "C" {
    fn RegisterEventHotKey(
        key: u32,
        modifiers: u32,
        id: HotKeyID,
        target: Id,
        options: u32,
        out: *mut Id,
    ) -> i32;
    fn GetApplicationEventTarget() -> Id;
    fn InstallEventHandler(
        target: Id,
        handler: unsafe extern "C" fn(Id, Id, Id) -> i32,
        count: u32,
        types: *const EventType,
        user: Id,
        out: *mut Id,
    ) -> i32;
    fn GetEventParameter(
        event: Id,
        name: u32,
        kind: u32,
        actual: *mut u32,
        size: usize,
        actual_size: *mut usize,
        data: *mut c_void,
    ) -> i32;
}
unsafe extern "C" fn hotkey(_: Id, event: Id, _: Id) -> i32 {
    let mut key = HotKeyID {
        signature: 0,
        id: 0,
    };
    if GetEventParameter(
        event,
        u32::from_be_bytes(*b"----"),
        u32::from_be_bytes(*b"hkid"),
        ptr::null_mut(),
        std::mem::size_of::<HotKeyID>(),
        ptr::null_mut(),
        &mut key as *mut _ as *mut c_void,
    ) != 0
    {
        return -9874;
    }
    let s = &mut *STATE;
    if key.id == 1 {
        let ws = windows();
        if let Some(w) = focused(s, &ws) {
            let result = fill_window(s, &ws, w).unwrap_or_else(|e| e);
            status(s, &result);
        }
    } else {
        let (name, id) = app_focus();
        if name != "PanePilot" {
            s.previous = name;
            s.features.focus_id = id;
        }
        rebuild_menu(s, s.features.menu);
        let _: () = msg1(
            s.features.status_item,
            "popUpStatusItemMenu:",
            s.features.menu,
        );
    }
    0
}
pub(super) unsafe fn hotkeys(s: &mut State) {
    let target = GetApplicationEventTarget();
    let mut reference = ptr::null_mut();
    let ty = EventType {
        class: u32::from_be_bytes(*b"keyb"),
        kind: 6,
    };
    InstallEventHandler(target, hotkey, 1, &ty, ptr::null_mut(), &mut reference);
    for (key, id) in [(36, 1), (49, 2)] {
        let mut r = ptr::null_mut();
        let code = RegisterEventHotKey(
            key,
            4096 | 2048,
            HotKeyID {
                signature: u32::from_be_bytes(*b"WnCr"),
                id,
            },
            target,
            0,
            &mut r,
        );
        if code != 0 {
            status(
                s,
                "A global shortcut is already in use. Use the menu bar controls.",
            );
        }
    }
}
unsafe fn check_updates(s: &mut State) {
    // Local distribution: discover signed newer bundles alongside the delivered release.
    let current = std::env::current_exe().unwrap_or_default();
    let root = current
        .parent()
        .and_then(|p| p.parent())
        .and_then(|p| p.parent())
        .and_then(|p| p.parent())
        .unwrap_or(std::path::Path::new("."));
    let releases = root.join("releases");
    let mut candidates = vec![];
    if let Ok(entries) = std::fs::read_dir(&releases) {
        for e in entries.flatten() {
            let app = e.path();
            if app.extension().is_some_and(|x| x == "app") {
                let b: Id = msg1(
                    cls("NSBundle"),
                    "bundleWithPath:",
                    ns(&app.to_string_lossy()),
                );
                let id = string(msg1(
                    b,
                    "objectForInfoDictionaryKey:",
                    ns("CFBundleIdentifier"),
                ));
                let version = string(msg1(
                    b,
                    "objectForInfoDictionaryKey:",
                    ns("CFBundleShortVersionString"),
                ));
                if id == "local.windowcraft.desktop"
                    && version_key(&version) > version_key(env!("CARGO_PKG_VERSION"))
                {
                    candidates.push((version, app));
                }
            }
        }
    }
    candidates.sort_by_key(|(v, _)| version_key(v));
    if let Some((v, path)) = candidates.last() {
        let valid = std::process::Command::new("codesign")
            .args(["--verify", "--deep", "--strict"])
            .arg(path)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if valid {
            ask("PanePilot Update Available",&format!("Version {v} is available in local releases. Quit PanePilot and replace the app with this signed bundle. Its folder will open now."),None);
            open_path(&releases);
        } else {
            ask(
                "Update Could Not Be Verified",
                "The newer local app has an invalid signature. It was not opened or installed.",
                None,
            );
        }
    } else {
        ask("PanePilot Is Up to Date",&format!("Version {} is the latest locally available release. New signed builds are checked in {}. This local edition does not contact a hosted update service.",env!("CARGO_PKG_VERSION"),releases.display()),None);
    }
    status(s, "Checked local signed releases.");
}
fn version_key(v: &str) -> Vec<u64> {
    v.split('.').map(|p| p.parse().unwrap_or(0)).collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numeric_versions() {
        assert!(version_key("1.10.0") > version_key("1.9.0"));
    }

    fn frame_at(id: usize, x: f64) -> Saved {
        Saved {
            id,
            app: "Safari".into(),
            title: String::new(),
            rect: Rect {
                x,
                y: 40.,
                w: 600.,
                h: 400.,
            },
        }
    }

    #[test]
    fn cascaded_windows_form_one_stack() {
        let frames = vec![frame_at(1, 100.), frame_at(2, 148.), frame_at(3, 900.)];
        let groups = stack_groups(&frames);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0], vec![1, 2]);
    }

    #[test]
    fn displays_are_classified_by_size() {
        let area = |w: f64, h: f64| Rect {
            x: 0.,
            y: 0.,
            w,
            h,
        };
        assert!(matches!(profile(area(1440., 900.)), Profile::Laptop));
        assert!(matches!(profile(area(1728., 1117.)), Profile::Laptop));
        assert!(matches!(profile(area(2560., 1440.)), Profile::Large));
        assert!(matches!(profile(area(3440., 1440.)), Profile::Ultrawide));
    }
    #[test]
    fn custom_layout_spacing() {
        let a = Rect {
            x: 0.,
            y: 0.,
            w: 1600.,
            h: 1000.,
        };
        for mode in ["adaptive", "columns", "rows", "master"] {
            let slots = layout_slots(a, 3, mode, 12.);
            assert_eq!(slots.len(), 3);
            for r in slots {
                assert!(geo::contains(a, r));
            }
        }
    }
}
pub(super) unsafe fn place_without_rearrange(s: &mut State, ws: &[Window], opened: bool) -> String {
    checkpoint(s, ws);
    let mut count = 0;
    let mut occupied: Vec<_> = ws.iter().map(|w| w.rect).collect();
    for (index, w) in ws.iter().enumerate() {
        if locked(s, w) {
            continue;
        }
        if opened && s.known.contains(&CFHash(w.element)) {
            continue;
        }
        let mut areas = vec![screen(w)];
        if s.features.store.settings.other_display {
            for other in ws {
                let a = screen(other);
                if !areas.contains(&a) {
                    areas.push(a);
                }
            }
        }
        for a in areas {
            let obs: Vec<_> = occupied
                .iter()
                .enumerate()
                .filter(|(i, r)| *i != index && geo::intersects(**r, a))
                .map(|(_, r)| *r)
                .collect();
            if let Some(r) = geo::fill(a, w.rect, &obs, s.features.store.settings.gap) {
                if apply(s, w, r).is_ok() {
                    occupied[index] = frame_of(w);
                    count += 1;
                    break;
                }
            }
        }
    }
    finish(s, false);
    format!("Placed or expanded {count} windows without rearranging neighbors.")
}

pub(super) unsafe fn flash_new(s: &mut State, ws: &[Window], before: &[usize]) {
    if s.features.store.settings.flash {
        if let Some(w) = ws.iter().find(|w| !before.contains(&CFHash(w.element))) {
            preview(s, w.rect);
        }
    }
}

#[cfg(test)]
mod fitting_tests {
    use super::*;
    #[test]
    fn adaptive_honors_wide_app_minimum() {
        let slots = fit_slots(
            Rect {
                x: 0.,
                y: 30.,
                w: 1710.,
                h: 998.,
            },
            3,
            "adaptive",
            8.,
            720.,
            450.,
        );
        assert_eq!(slots.len(), 3);
        for s in slots {
            assert!(s.w >= 720. && s.h >= 450.);
        }
    }
}

pub(super) unsafe extern "C" fn raise_badge(_: Id, _: Sel, sender: Id) {
    let id = msg::<isize>(sender, "tag") as usize;
    let s = &mut *STATE;
    let ws = windows_mode(true);
    if let Some(w) = ws.iter().find(|w| CFHash(w.element) == id) {
        let a: Id = msg1(
            cls("NSRunningApplication"),
            "runningApplicationWithProcessIdentifier:",
            w.pid,
        );
        let _: bool = msg1(a, "activateWithOptions:", 2usize);
        let code = AXUIElementPerformAction(w.element, ns("AXRaise"));
        if code == 0 {
            status(s, &format!("Focused {}.", w.app));
        } else {
            status(s, "macOS could not raise this window.");
        }
    } else {
        status(s, "That stacked window has closed.");
        badges(s);
    }
}

unsafe fn pointer_point() -> (f64, f64) {
    let pos: Point = msg(cls("NSEvent"), "mouseLocation");
    let screens = array(msg(cls("NSScreen"), "screens"));
    let main: NSRect = msg(screens[0], "frame");
    (pos.x, main.size.h - pos.y)
}

/// Keep a new window near the size the user usually gives that app.
unsafe fn fit_preferred(s: &State, w: &Window, slot: Rect) -> Rect {
    let Some(p) = s.features.store.preferred.get(&w.app) else {
        return slot;
    };
    if p.w < 220. || p.h < 160. || p.w >= slot.w || p.h >= slot.h {
        return slot;
    }
    Rect {
        w: p.w,
        h: p.h,
        ..slot
    }
}

/// If an app refused its size and now covers a neighbour, the layout is rolled back.
unsafe fn verify_placement(placed: &[(usize, Rect, bool)]) -> Option<String> {
    let actual = windows();
    for (i, (a, slot_a, constrained_a)) in placed.iter().enumerate() {
        for (b, slot_b, constrained_b) in placed.iter().skip(i + 1) {
            if !constrained_a && !constrained_b {
                continue;
            }
            if !command::changed(*slot_a, *slot_b) {
                continue;
            }
            let fa = actual.iter().find(|w| CFHash(w.element) == *a);
            let fb = actual.iter().find(|w| CFHash(w.element) == *b);
            let (Some(fa), Some(fb)) = (fa, fb) else {
                continue;
            };
            if geo::overlap_fraction(frame_of(fa), frame_of(fb)) > 0.4 {
                return Some(format!(
                    "{} would not take its size and covered another window, so the previous layout was restored. Its real limit was remembered.",
                    fa.app
                ));
            }
        }
    }
    None
}

/// Remember a manual placement: grace period, preferred size, and a candidate spot.
pub(super) unsafe fn note_manual(s: &mut State, ws: &[Window], before: &[Saved]) {
    let topo = topology();
    let now = std::time::Instant::now();
    let mut changed: Vec<(usize, String, Rect)> = vec![];
    for w in ws {
        let id = CFHash(w.element);
        let Some(old) = before.iter().find(|o| o.id == id) else {
            continue;
        };
        let rect = frame_of(w);
        if !command::changed(old.rect, rect) {
            continue;
        }
        changed.push((id, w.app.clone(), rect));
    }
    for (id, app, rect) in changed {
        s.features.touched.insert(id, now);
        if rect.w >= 300. && rect.h >= 200. {
            s.features.store.preferred.insert(
                app.clone(),
                Minimum {
                    w: rect.w,
                    h: rect.h,
                },
            );
        }
        let key = format!("{app}|{topo}");
        let entry = s
            .features
            .store
            .candidates
            .entry(key)
            .or_insert(Candidate {
                displays: topo.clone(),
                rect,
                count: 0,
            });
        if command::changed(entry.rect, rect) {
            entry.rect = rect;
            entry.count = 1;
        } else {
            entry.count = entry.count.saturating_add(1);
        }
    }
    s.features
        .touched
        .retain(|_, at| now.duration_since(*at).as_secs_f64() < GRACE * 2.);
}

/// Offer to remember a placement the user has now repeated.
pub(super) unsafe fn suggest(s: &mut State, ws: &[Window]) {
    if !s.features.prompt.is_null() || s.features.mouse_down {
        return;
    }
    let topo = topology();
    let mut pick: Option<(String, String, Rect)> = None;
    for (key, c) in s.features.store.candidates.iter() {
        if c.count < SUGGEST_AFTER || c.displays != topo || s.features.store.declined.contains(key) {
            continue;
        }
        let app = key.rsplit_once('|').map(|(a, _)| a).unwrap_or(key);
        if s.features
            .store
            .spots
            .iter()
            .any(|p| p.app == app && p.displays == topo)
        {
            continue;
        }
        if s.features.store.locked.contains(app) || ws.iter().filter(|w| w.app == app).count() != 1 {
            continue;
        }
        pick = Some((app.to_string(), key.clone(), c.rect));
        break;
    }
    if let Some((app, key, rect)) = pick {
        show_prompt(s, &app, &key, rect);
    }
}

unsafe fn show_prompt(s: &mut State, app: &str, key: &str, rect: Rect) {
    hide_prompt(s);
    let width = 336.;
    let x = (rect.x + rect.w - width - 12.).max(rect.x + 12.);
    let p = panel(Rect {
        x,
        y: rect.y + 14.,
        w: width,
        h: 92.,
    });
    let _: () = msg1(p, "setBackgroundColor:", color(0.07, 0.08, 0.09));
    let content: Id = msg(p, "contentView");
    let d = s.features.delegate;
    ui_label(
        content,
        &format!("Always put {app} here?"),
        frame(16., 52., width - 32., 22.),
        15.,
        true,
        false,
    );
    ui_label(
        content,
        "With this monitor setup.",
        frame(16., 33., width - 32., 18.),
        12.,
        false,
        true,
    );
    ui_button(
        content,
        d,
        "Yes, make that its spot",
        "promptYes:",
        frame(16., 6., 190., 26.),
        true,
    );
    ui_button(
        content,
        d,
        "No thanks",
        "promptNo:",
        frame(214., 6., 106., 26.),
        false,
    );
    let _: () = msg(p, "orderFrontRegardless");
    s.features.prompt = p;
    s.features.prompt_app = app.into();
    s.features.prompt_key = key.into();
}

pub(super) unsafe fn hide_prompt(s: &mut State) {
    if !s.features.prompt.is_null() {
        let _: () = msg1(s.features.prompt, "orderOut:", ptr::null_mut::<c_void>());
        let _: () = msg(s.features.prompt, "release");
        s.features.prompt = ptr::null_mut();
    }
    s.features.prompt_app.clear();
    s.features.prompt_key.clear();
}

pub(super) unsafe extern "C" fn prompt_yes(_: Id, _: Sel, _: Id) {
    let s = &mut *STATE;
    let app = s.features.prompt_app.clone();
    let key = s.features.prompt_key.clone();
    hide_prompt(s);
    let topo = topology();
    let ws = windows();
    let Some(w) = ws.iter().find(|w| w.app == app) else {
        status(s, "That app is no longer open.");
        return;
    };
    s.features.store.earlier_spots = s.features.store.spots.clone();
    s.features
        .store
        .spots
        .retain(|p| !(p.app == w.app && p.ordinal == 0 && p.displays == topo));
    s.features.store.spots.push(Spot {
        app: w.app.clone(),
        ordinal: 0,
        displays: topo,
        rect: w.rect,
        enabled: true,
    });
    s.features.store.settings.spots_enabled = true;
    if let Some(c) = s.features.store.candidates.get_mut(&key) {
        c.count = 0;
    }
    save(s);
    status(s, &format!("Saved a spot for {}.", w.app));
}

pub(super) unsafe extern "C" fn prompt_no(_: Id, _: Sel, _: Id) {
    let s = &mut *STATE;
    let key = s.features.prompt_key.clone();
    hide_prompt(s);
    if !key.is_empty() {
        s.features.store.declined.insert(key);
        save(s);
    }
    status(s, "Kept your windows where they are.");
}

/// Grow the neighbour that lines up with a spot that just emptied.
unsafe fn absorb_gap(s: &mut State, ws: &[Window], target: Rect, exclude: &[usize]) -> bool {
    let mut best: Option<(usize, Rect)> = None;
    let mut gain = 0.;
    for (i, o) in ws.iter().enumerate() {
        if exclude.contains(&CFHash(o.element)) || locked(s, o) {
            continue;
        }
        if !geo::intersects(geo::expand(o.rect, 1.), geo::expand(target, 1.)) {
            continue;
        }
        let obs: Vec<_> = ws
            .iter()
            .enumerate()
            .filter(|(j, p)| *j != i && !exclude.contains(&CFHash(p.element)))
            .map(|(_, p)| p.rect)
            .collect();
        let Some(r) = geo::fill(screen(o), o.rect, &obs, s.features.store.settings.gap) else {
            continue;
        };
        let grew = r.w * r.h - o.rect.w * o.rect.h;
        if grew > gain {
            gain = grew;
            best = Some((i, r));
        }
    }
    match best {
        Some((i, r)) => apply(s, &ws[i], r).is_ok(),
        None => false,
    }
}

/// Command-drop: several windows share one spot, cascaded so each shows an edge.
unsafe fn stack_onto(s: &mut State, w: &Window, target: &Window, ws: &[Window]) -> String {
    checkpoint(s, ws);
    let base = target.rect;
    let vacated = w.rect;
    let me = CFHash(w.element);
    let mut mates: Vec<&Window> = ws
        .iter()
        .filter(|o| CFHash(o.element) != me && !locked(s, o) && !command::changed(o.rect, base))
        .collect();
    mates.sort_by_key(|o| CFHash(o.element));
    if let Some(i) = mates
        .iter()
        .position(|o| CFHash(o.element) == CFHash(target.element))
    {
        mates.swap(0, i);
    }
    let count = mates.len() + 1;
    for (i, mate) in mates.iter().enumerate() {
        let _ = apply(s, mate, geo::cascade(base, i, CASCADE_STEP, screen(mate)));
    }
    let _ = apply(s, w, geo::cascade(base, count - 1, CASCADE_STEP, screen(w)));
    let after = windows();
    let absorbed = absorb_gap(s, &after, vacated, &[me]);
    finish(s, true);
    let mut message = format!("Stacked {count} windows on {}'s spot.", target.app);
    if absorbed {
        message.push_str(" Its old spot was filled.");
    }
    message
}

/// Dropping a window out of a stack closes the edges the others left behind.
unsafe fn close_stack_edges(s: &mut State, ws: &[Window], moved: usize, old: Rect) {
    let mut mates: Vec<&Window> = ws
        .iter()
        .filter(|o| CFHash(o.element) != moved && !command::changed(o.rect, old) && !locked(s, o))
        .collect();
    if mates.len() < 2 {
        return;
    }
    mates.sort_by_key(|o| CFHash(o.element));
    for (i, mate) in mates.iter().enumerate() {
        let _ = apply(s, mate, geo::cascade(old, i, CASCADE_STEP, screen(mate)));
    }
}
