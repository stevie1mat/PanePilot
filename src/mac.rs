mod features;
mod pages;
use crate::command::{self, Action, Rect};
use std::{
    collections::HashMap,
    ffi::{c_char, c_void, CStr, CString},
    ptr,
};
type Id = *mut c_void;
type Sel = *mut c_void;
#[repr(C)]
#[derive(Clone, Copy)]
struct Point {
    x: f64,
    y: f64,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct Size {
    w: f64,
    h: f64,
}
#[repr(C)]
#[derive(Clone, Copy)]
struct NSRect {
    origin: Point,
    size: Size,
}
#[link(name = "objc")]
extern "C" {
    fn objc_getClass(n: *const c_char) -> Id;
    fn sel_registerName(n: *const c_char) -> Sel;
    fn objc_msgSend();
    fn objc_allocateClassPair(c: Id, n: *const c_char, e: usize) -> Id;
    fn objc_registerClassPair(c: Id);
    fn class_addMethod(
        c: Id,
        s: Sel,
        f: unsafe extern "C" fn(Id, Sel, Id),
        t: *const c_char,
    ) -> bool;
}
#[link(name = "AppKit", kind = "framework")]
extern "C" {}
#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AXUIElementPerformAction(e: Id, action: Id) -> i32;
    fn CGEventSourceCounterForEventType(state: i32, kind: u32) -> u32;
    fn CGEventSourceButtonState(state: i32, button: u32) -> bool;
    fn CGEventSourceFlagsState(state: i32) -> u64;
    fn CGWindowListCopyWindowInfo(options: u32, relative: u32) -> Id;
    fn CGWindowListCreateImage(bounds: NSRect, options: u32, window: u32, flags: u32) -> Id;
    fn CGRectMakeWithDictionaryRepresentation(dictionary: Id, rect: *mut NSRect) -> bool;
    fn AXUIElementCreateApplication(pid: i32) -> Id;
    fn AXUIElementCopyAttributeValue(e: Id, a: Id, v: *mut Id) -> i32;
    fn AXUIElementSetAttributeValue(e: Id, a: Id, v: Id) -> i32;
    fn AXValueCreate(t: i32, p: *const c_void) -> Id;
    fn AXValueGetValue(v: Id, t: i32, p: *mut c_void) -> bool;
}
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(v: Id);
    fn CFHash(v: Id) -> usize;
    fn CFRetain(v: Id) -> Id;
    fn CFArrayGetCount(a: Id) -> isize;
    fn CFArrayGetValueAtIndex(a: Id, i: isize) -> Id;
}
unsafe fn sel(n: &str) -> Sel {
    sel_registerName(CString::new(n).unwrap().as_ptr())
}
unsafe fn cls(n: &str) -> Id {
    objc_getClass(CString::new(n).unwrap().as_ptr())
}
unsafe fn msg<T>(o: Id, n: &str) -> T {
    let f: unsafe extern "C" fn(Id, Sel) -> T = std::mem::transmute(objc_msgSend as *const ());
    f(o, sel(n))
}
unsafe fn msg1<A, T>(o: Id, n: &str, a: A) -> T {
    let f: unsafe extern "C" fn(Id, Sel, A) -> T = std::mem::transmute(objc_msgSend as *const ());
    f(o, sel(n), a)
}
unsafe fn ns(s: &str) -> Id {
    msg1(
        cls("NSString"),
        "stringWithUTF8String:",
        CString::new(s).unwrap().as_ptr(),
    )
}
unsafe fn string(o: Id) -> String {
    if o.is_null() {
        return String::new();
    }
    let p: *const c_char = msg(o, "UTF8String");
    if p.is_null() {
        String::new()
    } else {
        CStr::from_ptr(p).to_string_lossy().into_owned()
    }
}
unsafe fn array(a: Id) -> Vec<Id> {
    if a.is_null() {
        return vec![];
    }
    (0..CFArrayGetCount(a))
        .map(|i| CFArrayGetValueAtIndex(a, i))
        .collect()
}
unsafe fn attr(e: Id, key: &str) -> Result<Id, String> {
    let mut v = ptr::null_mut();
    let code = AXUIElementCopyAttributeValue(e, ns(key), &mut v);
    if code != 0 || v.is_null() {
        Err(format!("Cannot read {key} (Accessibility error {code})."))
    } else {
        Ok(v)
    }
}
struct Window {
    element: Id,
    app: String,
    title: String,
    rect: Rect,
    pid: i32,
}
impl Drop for Window {
    fn drop(&mut self) {
        unsafe { CFRelease(self.element) }
    }
}
type Saved = crate::model::Frame;
struct State {
    app: Id,
    window: Id,
    input: Id,
    status: Id,
    previous: String,
    undo: Vec<Vec<Saved>>,
    layouts: HashMap<String, Vec<Saved>>,
    automatic: bool,
    known: Vec<usize>,
    pending: Vec<usize>,
    toggle: Id,
    original: Vec<Saved>,
    observed: Vec<Saved>,
    settling: Vec<Saved>,
    ai_result: Option<std::sync::mpsc::Receiver<Result<String, String>>>,
    ai_status: Id,
    ai_status_only: bool,
    ai_ready: bool,
    features: features::Features,
    pages: pages::Pages,
}
static mut STATE: *mut State = ptr::null_mut();
unsafe fn windows() -> Vec<Window> {
    windows_mode(false)
}
unsafe fn windows_mode(include_hidden: bool) -> Vec<Window> {
    let workspace: Id = msg(cls("NSWorkspace"), "sharedWorkspace");
    let apps: Id = msg(workspace, "runningApplications");
    let mut out = vec![];
    for app in array(apps) {
        let policy: isize = msg(app, "activationPolicy");
        if policy != 0 {
            continue;
        }
        let hidden: bool = msg(app, "isHidden");
        if hidden && !include_hidden {
            continue;
        }
        let name = string(msg(app, "localizedName"));
        if name == "PanePilot" {
            continue;
        }
        let pid: i32 = msg(app, "processIdentifier");
        let ax = AXUIElementCreateApplication(pid);
        if let Ok(list) = attr(ax, "AXWindows") {
            for e in array(list) {
                let standard = attr(e, "AXSubrole")
                    .map(|v| {
                        let yes = string(v) == "AXStandardWindow";
                        CFRelease(v);
                        yes
                    })
                    .unwrap_or(false);
                let fullscreen = attr(e, "AXFullScreen")
                    .map(|v| {
                        let yes: bool = msg(v, "boolValue");
                        CFRelease(v);
                        yes
                    })
                    .unwrap_or(false);
                if !standard || fullscreen {
                    continue;
                }

                let minimized = attr(e, "AXMinimized")
                    .map(|v| {
                        let b: bool = msg(v, "boolValue");
                        CFRelease(v);
                        b
                    })
                    .unwrap_or(false);
                if minimized && !include_hidden {
                    continue;
                }
                if let (Ok(p), Ok(s)) = (attr(e, "AXPosition"), attr(e, "AXSize")) {
                    let mut point = Point { x: 0., y: 0. };
                    let mut size = Size { w: 0., h: 0. };
                    let ok = AXValueGetValue(p, 1, &mut point as *mut _ as *mut c_void)
                        && AXValueGetValue(s, 2, &mut size as *mut _ as *mut c_void);
                    CFRelease(p);
                    CFRelease(s);
                    if !ok || size.w < 100. || size.h < 80. {
                        continue;
                    }
                    let title = attr(e, "AXTitle")
                        .map(|v| {
                            let s = string(v);
                            CFRelease(v);
                            s
                        })
                        .unwrap_or_default();
                    out.push(Window {
                        element: CFRetain(e),
                        pid,
                        app: name.clone(),
                        title,
                        rect: Rect {
                            x: point.x,
                            y: point.y,
                            w: size.w,
                            h: size.h,
                        },
                    });
                }
            }
            CFRelease(list);
        }
        CFRelease(ax);
    }
    if !include_hidden {
        // WindowServer order makes drop targeting follow the visible topmost window and excludes other Spaces.
        let info = CGWindowListCopyWindowInfo(17, 0);
        if !info.is_null() {
            let mut order = vec![];
            for entry in array(info) {
                let layer: Id = msg1(entry, "objectForKey:", ns("kCGWindowLayer"));
                if layer.is_null() || msg::<i32>(layer, "intValue") != 0 {
                    continue;
                }
                let owner: Id = msg1(entry, "objectForKey:", ns("kCGWindowOwnerPID"));
                let bounds: Id = msg1(entry, "objectForKey:", ns("kCGWindowBounds"));
                if owner.is_null() || bounds.is_null() {
                    continue;
                }
                let mut r = frame(0., 0., 0., 0.);
                if CGRectMakeWithDictionaryRepresentation(bounds, &mut r) {
                    order.push((
                        msg::<i32>(owner, "intValue"),
                        Rect {
                            x: r.origin.x,
                            y: r.origin.y,
                            w: r.size.w,
                            h: r.size.h,
                        },
                    ));
                }
            }
            let rank = |w: &Window| {
                order
                    .iter()
                    .position(|(pid, r)| *pid == w.pid && !command::changed(*r, w.rect))
            };
            out.retain(|w| rank(w).is_some());
            out.sort_by_key(|w| rank(w).unwrap_or(usize::MAX));
            CFRelease(info);
        }
    }
    out
}
unsafe fn set_rect(w: &Window, r: Rect) -> Result<(), String> {
    let p = Point { x: r.x, y: r.y };
    let s = Size { w: r.w, h: r.h };
    let pv = AXValueCreate(1, &p as *const _ as *const c_void);
    let sv = AXValueCreate(2, &s as *const _ as *const c_void);
    // Some apps clamp size against their OLD display edge. Apply it again after moving.
    AXUIElementSetAttributeValue(w.element, ns("AXSize"), sv);
    let b = AXUIElementSetAttributeValue(w.element, ns("AXPosition"), pv);
    let a = AXUIElementSetAttributeValue(w.element, ns("AXSize"), sv);
    AXUIElementSetAttributeValue(w.element, ns("AXPosition"), pv);
    CFRelease(pv);
    CFRelease(sv);
    if a != 0 || b != 0 {
        Err(format!("{} refused the move/resize ({a}, {b}).", w.app))
    } else {
        Ok(())
    }
}
fn snapshot(ws: &[Window]) -> Vec<Saved> {
    ws.iter()
        .map(|w| Saved {
            id: unsafe { CFHash(w.element) },
            app: w.app.clone(),
            title: w.title.clone(),
            rect: w.rect,
        })
        .collect()
}
unsafe fn screen(w: &Window) -> Rect {
    let screens: Id = msg(cls("NSScreen"), "screens");
    let list = array(screens);
    let primary: NSRect = msg(list[0], "frame");
    for s in &list {
        let f: NSRect = msg(*s, "frame");
        let top = primary.size.h - f.origin.y - f.size.h;
        let cx = w.rect.x + w.rect.w / 2.;
        let cy = w.rect.y + w.rect.h / 2.;
        if cx >= f.origin.x && cx < f.origin.x + f.size.w && cy >= top && cy < top + f.size.h {
            let v: NSRect = msg(*s, "visibleFrame");
            return Rect {
                x: v.origin.x,
                y: primary.size.h - v.origin.y - v.size.h,
                w: v.size.w,
                h: v.size.h,
            };
        }
    }
    let v: NSRect = msg(list[0], "visibleFrame");
    Rect {
        x: v.origin.x,
        y: primary.size.h - v.origin.y - v.size.h,
        w: v.size.w,
        h: v.size.h,
    }
}
fn resolve<'a>(ws: &'a [Window], name: &str, previous: &str) -> Result<&'a Window, String> {
    let name = if ["this", "it", "frontmost"].contains(&name) {
        previous.to_lowercase()
    } else {
        name.to_lowercase()
    };
    let mut exact = ws.iter().filter(|w| w.app.to_lowercase() == name);
    if let Some(w) = exact.next() {
        return Ok(w);
    }
    let found: Vec<_> = ws
        .iter()
        .filter(|w| w.app.to_lowercase().contains(&name))
        .collect();
    let names: std::collections::HashSet<_> = found.iter().map(|w| &w.app).collect();
    if names.len() == 1 {
        return Ok(found[0]);
    }
    Err(format!(
        "No unique visible app matching '{name}'. Use its full name."
    ))
}
fn layout_path() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default())
        .join("Library/Application Support/Windowcraft/layouts.tsv")
}
fn safe(s: &str) -> String {
    s.replace(['\t', '\n', '\r'], " ")
}
fn load() -> HashMap<String, Vec<Saved>> {
    let mut m: HashMap<String, Vec<Saved>> = HashMap::new();
    if let Ok(t) = std::fs::read_to_string(layout_path()) {
        for line in t.lines() {
            let p: Vec<_> = line.split('\t').collect();
            if p.len() != 7 {
                continue;
            }
            if let (Ok(x), Ok(y), Ok(w), Ok(h)) = (
                p[3].parse::<f64>(),
                p[4].parse::<f64>(),
                p[5].parse::<f64>(),
                p[6].parse::<f64>(),
            ) {
                if [x, y, w, h].iter().all(|x| x.is_finite()) && w > 0. && h > 0. {
                    m.entry(p[0].into()).or_default().push(Saved {
                        id: 0,
                        app: p[1].into(),
                        title: p[2].into(),
                        rect: Rect { x, y, w, h },
                    });
                }
            }
        }
    }
    m
}
unsafe fn restore(ws: &[Window], saved: &[Saved]) -> Result<String, String> {
    let mut used = std::collections::HashSet::new();
    let mut count = 0;
    for s in saved {
        let matching = ws
            .iter()
            .enumerate()
            .find(|(i, w)| !used.contains(i) && s.id != 0 && CFHash(w.element) == s.id)
            .or_else(|| {
                ws.iter()
                    .enumerate()
                    .find(|(i, w)| !used.contains(i) && w.app == s.app && w.title == s.title)
            })
            .or_else(|| {
                ws.iter()
                    .enumerate()
                    .find(|(i, w)| !used.contains(i) && w.app == s.app)
            });
        if let Some((i, w)) = matching {
            set_rect(w, s.rect)?;
            used.insert(i);
            count += 1;
        }
    }
    if count == 0 {
        Err("None of the saved windows are currently open.".into())
    } else {
        Ok(format!("Restored {count} windows ({} saved).", saved.len()))
    }
}
unsafe fn execute(s: &mut State, text: &str) -> Result<String, String> {
    let c = command::parse(text)?;
    if !AXIsProcessTrusted() {
        return Err(
            "Enable PanePilot in System Settings → Privacy & Security → Accessibility, then retry."
                .into(),
        );
    }
    let ws = windows();
    match c.action {
        Action::Focus => {
            let requested = c.apps.first().ok_or("Name an app to focus.")?;
            let name = if ["this", "it", "frontmost"].contains(&requested.as_str()) {
                s.previous.to_lowercase()
            } else {
                requested.to_lowercase()
            };
            let workspace: Id = msg(cls("NSWorkspace"), "sharedWorkspace");
            let apps = array(msg(workspace, "runningApplications"));
            let matches: Vec<_> = apps
                .iter()
                .filter(|a| {
                    let n = string(msg(**a, "localizedName")).to_lowercase();
                    n == name
                })
                .copied()
                .collect();
            let a = matches
                .first()
                .copied()
                .ok_or(format!("No running app named '{name}'."))?;
            let ok: bool = msg1(a, "activateWithOptions:", 2usize);
            if ok {
                Ok(format!("Focused {}.", string(msg(a, "localizedName"))))
            } else {
                Err("macOS could not focus that app.".into())
            }
        }
        Action::Tidy => {
            let result = features::arrange(s, &ws, false);
            auto_enabled(s, true);
            result
        }
        Action::Fill => {
            let w = features::focused(s, &ws).ok_or("Focus a window first.")?;
            features::fill_window(s, &ws, w)
        }
        Action::Merge => {
            if let Some(app) = c.apps.first() {
                let w = resolve(&ws, app, &s.previous)?;
                s.features.focus_id = CFHash(w.element);
            }
            features::merge(s, &ws)
        }
        Action::Save(name) => {
            if ws.is_empty() {
                return Err("No visible windows to save.".into());
            }
            s.features.store.layouts.insert(name.clone(), snapshot(&ws));
            features::save(s);
            Ok(format!("Saved layout '{name}' with {} windows.", ws.len()))
        }
        Action::Restore(name) => {
            let saved = s
                .features
                .store
                .layouts
                .get(&name)
                .ok_or(format!("No saved layout named '{name}'."))?
                .clone();
            s.undo.push(snapshot(&ws));
            restore(&ws, &saved)
        }
        Action::Undo => {
            let saved = s
                .undo
                .last()
                .ok_or("Nothing to undo this session.")?
                .clone();
            let result = restore(&ws, &saved);
            if result.is_ok() {
                s.undo.pop();
            }
            result
        }
        _ => {
            let selected: Vec<&Window> = c
                .apps
                .iter()
                .map(|n| resolve(&ws, n, &s.previous))
                .collect::<Result<_, _>>()?;
            if selected.is_empty() {
                return Err("No windows selected.".into());
            }
            if selected
                .iter()
                .map(|w| w.element as usize)
                .collect::<std::collections::HashSet<_>>()
                .len()
                != selected.len()
            {
                return Err("Choose different apps for each position.".into());
            }
            s.undo.push(snapshot(&ws));
            if s.undo.len() > 20 {
                s.undo.remove(0);
            }
            match c.action {
                Action::Place(r) => {
                    set_rect(selected[0], command::region_rect(screen(selected[0]), r))?
                }
                Action::Swap => {
                    set_rect(selected[0], selected[1].rect)?;
                    set_rect(selected[1], selected[0].rect)?;
                }
                Action::Arrange => {
                    let area = screen(selected[0]);
                    let width = area.w / selected.len() as f64;
                    for (i, w) in selected.iter().enumerate() {
                        set_rect(
                            w,
                            Rect {
                                x: area.x + i as f64 * width + 8.,
                                y: area.y + 8.,
                                w: width - 16.,
                                h: area.h - 16.,
                            },
                        )?;
                    }
                }
                _ => {}
            }
            Ok(format!(
                "Updated {} window(s). Type undo to restore.",
                selected.len()
            ))
        }
    }
}
unsafe fn identities(ws: &[Window]) -> Vec<usize> {
    let mut ids: Vec<_> = ws.iter().map(|w| CFHash(w.element)).collect();
    ids.sort_unstable();
    ids
}
unsafe fn auto_enabled(s: &mut State, enabled: bool) {
    s.automatic = enabled;
    let _: () = msg1(s.toggle, "setState:", if enabled { 1isize } else { 0isize });
    let defaults: Id = msg(cls("NSUserDefaults"), "standardUserDefaults");
    let f: unsafe extern "C" fn(Id, Sel, bool, Id) = std::mem::transmute(objc_msgSend as *const ());
    f(
        defaults,
        sel("setBool:forKey:"),
        enabled,
        ns("automaticPlacement"),
    );
    if !enabled {
        features::clear_panels(s);
        features::hide_preview(s);
        features::hide_prompt(s);
    }
}
unsafe fn tidy_windows(s: &mut State, ws: &[Window]) -> Result<String, String> {
    features::arrange(s, ws, false)
}
unsafe extern "C" fn tidy(_: Id, _: Sel, _: Id) {
    let s = &mut *STATE;
    if !AXIsProcessTrusted() {
        let _: () = msg1(
            s.status,
            "setStringValue:",
            ns("macOS has not granted this build access. Toggle PanePilot off/on in Accessibility Settings, then reopen the app."),
        );
        return;
    }
    let ws = windows();
    let result = tidy_windows(s, &ws);
    if result.is_ok() {
        auto_enabled(s, true);
        s.known = identities(&ws);
        s.pending = s.known.clone();
        s.observed = snapshot(&windows());
        s.settling.clear();
    }
    let _: () = msg1(
        s.status,
        "setStringValue:",
        ns(&result.unwrap_or_else(|e| e)),
    );
}
unsafe extern "C" fn toggle_auto(_: Id, _: Sel, _: Id) {
    toggle_impl(&mut *STATE);
}
unsafe fn toggle_impl(s: &mut State) {
    let enabled = !s.automatic;
    auto_enabled(s, enabled);
    let ws = windows();
    if enabled {
        capture_original(s, &ws);
    }
    s.observed = snapshot(&ws);
    s.known = identities(&ws);
    s.pending = s.known.clone();
    let _: () = msg1(
        s.status,
        "setStringValue:",
        ns(if enabled {
            "Automatic reflow on. Resize a window to make room around it."
        } else {
            "Automatic placement paused. Your windows stay as they are."
        }),
    );
}
unsafe extern "C" fn undo_auto(_: Id, _: Sel, _: Id) {
    undo_original(&mut *STATE);
}
unsafe fn undo_original(s: &mut State) {
    auto_enabled(s, false);
    if let Err(e) = features::unmerge_for_restore(s) {
        features::status(s, &e);
        return;
    }
    let ws = windows_mode(true);
    s.ai_result = None;
    let original = s.original.clone();
    let result = if original.is_empty() {
        Err("No original layout recorded yet.".into())
    } else {
        restore(&ws, &original)
    };
    let succeeded = result.is_ok();
    let mut message = result.unwrap_or_else(|e| e);
    let actual = windows_mode(true);
    let mismatches = original
        .iter()
        .filter(|saved| {
            actual
                .iter()
                .find(|w| CFHash(w.element) == saved.id)
                .is_some_and(|w| command::changed(w.rect, saved.rect))
        })
        .count();
    if mismatches > 0 {
        message.push_str(&format!(
            " {mismatches} windows did not return exactly; retry Restore Original."
        ));
    } else if succeeded && !original.is_empty() {
        s.original.clear();
        save_original(&s.original);
    }
    s.observed.clear();
    s.settling.clear();
    s.undo.clear();
    features::save(s);
    features::clear_panels(s);
    let _: () = msg1(
        s.status,
        "setStringValue:",
        ns(&format!("{message} Automatic reflow paused.")),
    );
}
unsafe fn reflow_resize(s: &mut State, ws: &[Window], anchor: &Window) -> String {
    features::reflow(s, ws, anchor)
}
unsafe extern "C" fn tick(_: Id, _: Sel, _: Id) {
    let pool: Id = msg(cls("NSAutoreleasePool"), "new");
    {
        let s = &mut *STATE;
        features::sample(s);
        pages::refresh(s);
        if let Some(rx) = s.ai_result.as_ref() {
            if let Ok(result) = rx.try_recv() {
                s.ai_result = None;
                let checking = s.ai_status_only;
                s.ai_status_only = false;
                let message = match result {
                    Ok(text) => {
                        let ws = windows();
                        features::checkpoint(s, &ws);
                        execute(s, &text).unwrap_or_else(|e| e)
                    }
                    Err(e) => e,
                };
                if checking {
                    s.ai_ready = message.contains("AI ready");
                }
                features::finish(s, false);
                let _: () = msg1(s.ai_status, "setStringValue:", ns(&message));
            }
        }
        if !s.features.preview.is_null()
            && !s.features.mouse_down
            && std::time::Instant::now() > s.features.own_until
        {
            features::hide_preview(s);
        }
        if s.automatic && AXIsProcessTrusted() {
            let ws = windows();
            let ids = identities(&ws);
            let current = snapshot(&ws);
            let topo = features::topology();
            if s.features.topology.is_empty() {
                s.features.topology = topo.clone();
            }
            if topo != s.features.topology {
                let previous = s.features.topology.clone();
                s.features
                    .store
                    .monitor_layouts
                    .insert(previous, s.observed.clone());
                s.features.topology = topo.clone();
                if s.features.store.settings.restore_display {
                    if let Some(saved) = s.features.store.monitor_layouts.get(&topo).cloned() {
                        features::checkpoint(s, &ws);
                        let result = restore(&ws, &saved).unwrap_or_else(|e| e);
                        features::status(s, &result);
                        features::finish(s, true);
                    }
                }
            }
            if features::drag_tick(s, &ws) {
                let _: () = msg(pool, "drain");
                return;
            }
            if std::time::Instant::now() >= s.features.own_until {
                let stable = frames_equal(&current, &s.settling);
                if ids != s.known {
                    if ids == s.pending && stable {
                        let opened = ids.iter().any(|id| !s.known.contains(id));
                        let before = s.known.clone();
                        let c = s.features.store.settings.clone();
                        if (opened && c.place_new) || (!opened && c.grow) {
                            let result = if c.rearrange {
                                tidy_windows(s, &ws).unwrap_or_else(|e| e)
                            } else {
                                features::place_without_rearrange(s, &ws, opened)
                            };
                            features::status(s, &result);
                            features::finish(s, true);
                        }
                        features::flash_new(s, &windows(), &before);
                        s.known = ids;
                        s.observed = snapshot(&windows());
                        s.settling = s.observed.clone();
                    } else {
                        s.pending = ids;
                        s.settling = current;
                    }
                } else if !frames_equal(&current, &s.observed) {
                    if stable {
                        s.features.store.overridden += 1;
                        let before = s.observed.clone();
                        features::note_manual(s, &ws, &before);
                        if s.features.store.settings.push_resize
                            || s.features.store.settings.snap_resize
                        {
                            if let Some(anchor) = ws.iter().find(|w| {
                                s.observed
                                    .iter()
                                    .find(|o| o.id == CFHash(w.element))
                                    .is_some_and(|o| command::changed(w.rect, o.rect))
                            }) {
                                if s.features.store.settings.push_resize {
                                    let result = reflow_resize(s, &ws, anchor);
                                    features::status(s, &result);
                                } else {
                                    let peers: Vec<_> = ws
                                        .iter()
                                        .filter(|w| CFHash(w.element) != CFHash(anchor.element))
                                        .map(|w| w.rect)
                                        .collect();
                                    let r =
                                        crate::geometry::snap(screen(anchor), anchor.rect, &peers);
                                    features::checkpoint(s, &ws);
                                    let _ = features::apply(s, anchor, r);
                                    features::finish(s, true);
                                }
                            }
                        }
                        s.observed = snapshot(&windows());
                        s.settling = s.observed.clone();
                        let live = windows();
                        features::suggest(s, &live);
                    } else {
                        s.settling = current;
                    }
                } else {
                    s.settling = current;
                }
            }
        } else {
            features::hide_preview(s);
        }
    }
    let _: () = msg(pool, "drain");
}
fn frames_equal(a: &[Saved], b: &[Saved]) -> bool {
    a.len() == b.len()
        && a.iter().all(|x| {
            b.iter()
                .find(|y| y.id == x.id)
                .is_some_and(|y| !command::changed(x.rect, y.rect))
        })
}
fn original_path() -> std::path::PathBuf {
    layout_path().with_file_name("original.tsv")
}
fn save_original(original: &[Saved]) {
    let p = original_path();
    let _ = std::fs::create_dir_all(p.parent().unwrap());
    let text = original
        .iter()
        .map(|w| {
            format!(
                "{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                w.id,
                safe(&w.app),
                safe(&w.title),
                w.rect.x,
                w.rect.y,
                w.rect.w,
                w.rect.h
            )
        })
        .collect::<String>();
    let tmp = p.with_extension("tmp");
    if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(tmp, p);
    }
}
fn load_original() -> Vec<Saved> {
    std::fs::read_to_string(original_path())
        .unwrap_or_default()
        .lines()
        .filter_map(|line| {
            let p: Vec<_> = line.split('\t').collect();
            if p.len() != 7 {
                return None;
            }
            Some(Saved {
                id: p[0].parse().ok()?,
                app: p[1].into(),
                title: p[2].into(),
                rect: Rect {
                    x: p[3].parse().ok()?,
                    y: p[4].parse().ok()?,
                    w: p[5].parse().ok()?,
                    h: p[6].parse().ok()?,
                },
            })
        })
        .collect()
}
unsafe fn capture_original(s: &mut State, ws: &[Window]) {
    for w in snapshot(ws) {
        if !s.original.iter().any(|o| o.id == w.id) {
            s.original.push(w);
        }
    }
    save_original(&s.original);
    features::save(s);
}
fn ai_request(prompt: Option<String>) -> Result<String, String> {
    use std::io::Write;
    let path = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .with_file_name("AppleAI");
    let mut cmd = std::process::Command::new(path);
    if prompt.is_none() {
        cmd.arg("--status");
    }
    let mut child = cmd
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| {
            if e.raw_os_error() == Some(86) || e.to_string().contains("Exec format") {
                "Apple Intelligence needs macOS 26 or later. Every window control still works."
                    .to_string()
            } else {
                format!("Apple AI bridge unavailable: {e}")
            }
        })?;
    if let Some(p) = prompt {
        child
            .stdin
            .take()
            .ok_or("AI input unavailable")?
            .write_all(p.as_bytes())
            .map_err(|e| e.to_string())?;
    } else {
        drop(child.stdin.take());
    }
    // Bound inference time without blocking the UI.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    loop {
        if child.try_wait().map_err(|e| e.to_string())?.is_some() {
            break;
        }
        if std::time::Instant::now() > deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Apple AI timed out. Try again.".into());
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if let Some(command) = text.strip_prefix("OK\t") {
        command::parse(command)?;
        Ok(command.into())
    } else {
        Err(text
            .strip_prefix("ERROR\t")
            .or_else(|| text.strip_prefix("STATUS\t"))
            .unwrap_or(if text.is_empty() {
                "Apple AI helper failed to start."
            } else {
                &text
            })
            .to_string())
    }
}
unsafe extern "C" fn ask_ai(_: Id, _: Sel, _: Id) {
    let s = &mut *STATE;
    if s.ai_result.is_some() && !s.ai_status_only {
        let _: () = msg1(
            s.ai_status,
            "setStringValue:",
            ns("A request is already running. Please wait."),
        );
        return;
    }
    s.ai_result = None;
    s.ai_status_only = false;
    let request = string(msg(s.input, "stringValue"));
    if request.trim().is_empty() {
        return;
    }
    if command::parse(&request).is_ok() {
        let ws = windows();
        features::checkpoint(s, &ws);
        let message = execute(s, &request).unwrap_or_else(|e| e);
        features::finish(s, false);
        let _: () = msg1(s.ai_status, "setStringValue:", ns(&message));
        return;
    }
    let ws = windows();
    let _ = ws;
    let workspace: Id = msg(cls("NSWorkspace"), "sharedWorkspace");
    let apps = array(msg(workspace, "runningApplications"))
        .iter()
        .filter(|a| msg::<isize>(**a, "activationPolicy") == 0)
        .map(|a| string(msg(*a, "localizedName")))
        .filter(|n| n != "PanePilot")
        .collect::<Vec<_>>()
        .join(", ");
    let prompt = format!(
        "Running apps: {apps}. Frontmost app: {}. Request: {request}",
        s.previous
    );
    let (tx, rx) = std::sync::mpsc::channel();
    s.ai_result = Some(rx);
    let _: () = msg1(
        s.ai_status,
        "setStringValue:",
        ns("Thinking with Apple's on-device model…"),
    );
    std::thread::spawn(move || {
        let _ = tx.send(ai_request(Some(prompt)));
    });
}
unsafe fn label(parent: Id, text: &str, rect: NSRect, size: f64) -> Id {
    let l: Id = msg1(cls("NSTextField"), "labelWithString:", ns(text));
    let _: () = msg1(l, "setFrame:", rect);
    let _: () = msg1(l, "setMaximumNumberOfLines:", 0isize);
    let cell: Id = msg(l, "cell");
    let _: () = msg1(cell, "setWraps:", true);
    let _: () = msg1(cell, "setScrollable:", false);
    let f: Id = msg1(cls("NSFont"), "systemFontOfSize:", size);
    let _: () = msg1(l, "setFont:", f);
    let _: () = msg1(parent, "addSubview:", l);
    l
}
fn frame(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect {
        origin: Point { x, y },
        size: Size { w, h },
    }
}
unsafe extern "C" fn submit(_: Id, _: Sel, _: Id) {
    let s = &mut *STATE;
    let text = string(msg(s.input, "stringValue"));
    let result = execute(s, &text).unwrap_or_else(|e| e);
    let _: () = msg1(s.status, "setStringValue:", ns(&result));
}
unsafe extern "C" fn show(_: Id, _: Sel, _: Id) {
    show_impl(&mut *STATE);
}
unsafe fn show_impl(s: &mut State) {
    let workspace: Id = msg(cls("NSWorkspace"), "sharedWorkspace");
    let front: Id = msg(workspace, "frontmostApplication");
    let name = string(msg(front, "localizedName"));
    if name != "PanePilot" {
        s.previous = name;
    }
    let _: () = msg1(s.app, "activateIgnoringOtherApps:", true);
    let _: () = msg1(s.window, "makeKeyAndOrderFront:", ptr::null_mut::<c_void>());
    if !s.input.is_null() {
        let _: bool = msg1(s.window, "makeFirstResponder:", s.input);
    }
}
unsafe extern "C" fn permission(_: Id, _: Sel, _: Id) {
    let url: Id = msg1(
        cls("NSURL"),
        "URLWithString:",
        ns("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"),
    );
    let workspace: Id = msg(cls("NSWorkspace"), "sharedWorkspace");
    let _: bool = msg1(workspace, "openURL:", url);
}
unsafe extern "C" fn quit(_: Id, _: Sel, _: Id) {
    if !STATE.is_null() {
        features::save(&mut *STATE);
    }
    let _: () = msg1((*STATE).app, "terminate:", ptr::null_mut::<c_void>());
}
unsafe fn menu_item(menu: Id, delegate: Id, title: &str, action: &str, key: &str) -> Id {
    let item: Id = msg(cls("NSMenuItem"), "alloc");
    let f: unsafe extern "C" fn(Id, Sel, Id, Sel, Id) -> Id =
        std::mem::transmute(objc_msgSend as *const ());
    let item = f(
        item,
        sel("initWithTitle:action:keyEquivalent:"),
        ns(title),
        sel(action),
        ns(key),
    );
    let _: () = msg1(item, "setTarget:", delegate);
    let _: () = msg1(menu, "addItem:", item);
    let _: () = msg(item, "release");
    item
}
unsafe extern "C" fn reopen(_: Id, _: Sel, _: Id, _: bool) -> bool {
    if !STATE.is_null() {
        show_impl(&mut *STATE);
    }
    true
}
unsafe fn color(r: f64, g: f64, b: f64) -> Id {
    let f: unsafe extern "C" fn(Id, Sel, f64, f64, f64, f64) -> Id =
        std::mem::transmute(objc_msgSend as *const ());
    f(
        cls("NSColor"),
        sel("colorWithSRGBRed:green:blue:alpha:"),
        r,
        g,
        b,
        1.,
    )
}
unsafe fn ui_label(parent: Id, text: &str, r: NSRect, size: f64, bold: bool, muted: bool) -> Id {
    let l = label(parent, text, r, size);
    let _: () = msg1(
        l,
        "setAutoresizingMask:",
        if r.origin.y < 110. {
            0usize
        } else if r.origin.x < 220. {
            8usize
        } else {
            10usize
        },
    );
    let f: unsafe extern "C" fn(Id, Sel, f64, f64) -> Id =
        std::mem::transmute(objc_msgSend as *const ());
    let _: () = msg1(
        l,
        "setFont:",
        f(
            cls("NSFont"),
            sel("systemFontOfSize:weight:"),
            size,
            if bold { 0.3 } else { 0. },
        ),
    );
    let _: () = msg1(
        l,
        "setTextColor:",
        if muted {
            color(0.58, 0.61, 0.62)
        } else {
            color(0.93, 0.95, 0.98)
        },
    );
    l
}
unsafe fn card(parent: Id, r: NSRect, background: Id, radius: f64) {
    let box_: Id = msg(cls("NSBox"), "alloc");
    let box_: Id = msg1(box_, "initWithFrame:", r);
    let _: () = msg1(box_, "setBoxType:", 4usize);
    let _: () = msg1(box_, "setBorderType:", 0usize);
    let _: () = msg1(box_, "setTitlePosition:", 0usize);
    let _: () = msg1(box_, "setTransparent:", false);
    let _: () = msg1(box_, "setFillColor:", background);
    let _: () = msg1(box_, "setCornerRadius:", radius);
    let _: () = msg1(
        box_,
        "setAutoresizingMask:",
        if r.origin.x < 220. && r.size.h > 600. {
            16usize
        } else if r.origin.x >= 220. && r.origin.y < 100. {
            2usize
        } else if r.origin.x >= 220. {
            10usize
        } else {
            8usize
        },
    );
    let _: () = msg1(parent, "addSubview:", box_);
    let _: () = msg(box_, "release");
}
unsafe fn ui_button(parent: Id, target: Id, title: &str, action: &str, r: NSRect, primary: bool) {
    let b: Id = msg(cls("NSButton"), "alloc");
    let b: Id = msg1(b, "initWithFrame:", r);
    let _: () = msg1(b, "setTitle:", ns(title));
    let _: () = msg1(b, "setBezelStyle:", 1usize);
    let _: () = msg1(b, "setControlSize:", 3usize);
    let _: () = msg1(
        b,
        "setFont:",
        msg1::<f64, Id>(cls("NSFont"), "systemFontOfSize:", 14.),
    );
    if primary {
        let _: () = msg1(b, "setBordered:", false);
        let _: () = msg1(b, "setWantsLayer:", true);
        let layer: Id = msg(b, "layer");
        let tint = color(0.98, 0.12, 0.30);
        let cg: Id = msg(tint, "CGColor");
        let _: () = msg1(layer, "setBackgroundColor:", cg);
        let _: () = msg1(layer, "setCornerRadius:", 10f64);
        let _: () = msg1(b, "setBezelColor:", color(0.98, 0.12, 0.30));
        let _: () = msg1(
            b,
            "setContentTintColor:",
            msg::<Id>(cls("NSColor"), "whiteColor"),
        );
    }
    let _: () = msg1(b, "setTarget:", target);
    let _: () = msg1(b, "setAction:", sel(action));
    let _: () = msg1(
        b,
        "setAutoresizingMask:",
        if r.origin.y < 100. {
            1usize
        } else if r.origin.x > 800. {
            9usize
        } else {
            13usize
        },
    );
    let _: () = msg1(parent, "addSubview:", b);
    let _: () = msg(b, "release");
}
unsafe extern "C" fn all_controls(_: Id, _: Sel, _: Id) {
    let s = &mut *STATE;
    features::rebuild_menu(s, s.features.menu);
    let _: () = msg1(
        s.features.status_item,
        "popUpStatusItemMenu:",
        s.features.menu,
    );
}
unsafe fn symbol(name: &str, size: f64) -> Id {
    let f: unsafe extern "C" fn(Id, Sel, Id, Id) -> Id =
        std::mem::transmute(objc_msgSend as *const ());
    let image = f(
        cls("NSImage"),
        sel("imageWithSystemSymbolName:accessibilityDescription:"),
        ns(name),
        ns(name),
    );
    let _: () = msg1(image, "setSize:", Size { w: size, h: size });
    image
}
unsafe fn nav_button(
    parent: Id,
    target: Id,
    title: &str,
    icon: &str,
    tag: isize,
    y: f64,
    selected: bool,
) {
    let b: Id = msg(cls("NSButton"), "alloc");
    let b: Id = msg1(b, "initWithFrame:", frame(22., y, 174., 32.));
    let _: () = msg1(b, "setTitle:", ns(&format!("  {title}")));
    let _: () = msg1(b, "setBordered:", false);
    let _: () = msg1(b, "setAlignment:", 0isize);
    let _: () = msg1(b, "setImage:", symbol(icon, 19.));
    let _: () = msg1(b, "setImagePosition:", 2usize);
    let _: () = msg1(
        b,
        "setFont:",
        msg1::<f64, Id>(cls("NSFont"), "systemFontOfSize:", 14.),
    );
    let _: () = msg1(
        b,
        "setContentTintColor:",
        if selected {
            color(0.98, 0.12, 0.30)
        } else {
            color(0.91, 0.92, 0.92)
        },
    );
    let _: () = msg1(b, "setTarget:", target);
    let _: () = msg1(b, "setTag:", tag);
    let _: () = msg1(b, "setIdentifier:", ns(&format!("navigation-{tag}")));
    let _: () = msg1(b, "setAction:", sel("nav:"));
    let _: () = msg1(
        b,
        "setAutoresizingMask:",
        if y > 130. { 8usize } else { 0usize },
    );
    let _: () = msg1(parent, "addSubview:", b);
    let _: () = msg(b, "release");
}
unsafe extern "C" fn navigate(_: Id, _: Sel, sender: Id) {
    let tag: isize = msg(sender, "tag");
    pages::show(&mut *STATE, tag);
}
pub unsafe fn run() {
    let _pool: Id = msg(cls("NSAutoreleasePool"), "new");
    let app: Id = msg(cls("NSApplication"), "sharedApplication");
    let _: () = msg1(app, "setActivationPolicy:", 1isize);
    let delegate_cls = objc_allocateClassPair(
        cls("NSObject"),
        CString::new("PanePilotDelegate").unwrap().as_ptr(),
        0,
    );
    for (name, fun) in [
        ("submit:", submit as unsafe extern "C" fn(Id, Sel, Id)),
        ("show:", show),
        ("permission:", permission),
        ("quit:", quit),
        ("tidy:", tidy),
        ("toggle:", toggle_auto),
        ("undo:", undo_auto),
        ("tick:", tick),
        ("askAI:", ask_ai),
        ("feature:", features::dispatch),
        ("badge:", features::raise_badge),
        ("promptYes:", features::prompt_yes),
        ("promptNo:", features::prompt_no),
        ("menuWillOpen:", features::menu_open),
        ("controls:", all_controls),
        ("nav:", navigate),
        ("pageAction:", pages::action_clicked),
    ] {
        class_addMethod(
            delegate_cls,
            sel(name),
            fun,
            CString::new("v@:@").unwrap().as_ptr(),
        );
    }
    objc_registerClassPair(delegate_cls);
    let reopen_fn: unsafe extern "C" fn(Id, Sel, Id, bool) -> bool = reopen;
    class_addMethod(
        delegate_cls,
        sel("applicationShouldHandleReopen:hasVisibleWindows:"),
        std::mem::transmute::<
            unsafe extern "C" fn(Id, Sel, Id, bool) -> bool,
            unsafe extern "C" fn(Id, Sel, Id),
        >(reopen_fn),
        CString::new("B@:@B").unwrap().as_ptr(),
    );
    let delegate: Id = msg(delegate_cls, "new");
    let _: () = msg1(app, "setDelegate:", delegate);

    let main_menu: Id = msg(cls("NSMenu"), "new");
    for (title, entries) in [
        ("PanePilot", vec![("Quit PanePilot", "quit:", "q")]),
        (
            "Edit",
            vec![
                ("Undo", "undo:", "z"),
                ("Cut", "cut:", "x"),
                ("Copy", "copy:", "c"),
                ("Paste", "paste:", "v"),
                ("Select All", "selectAll:", "a"),
            ],
        ),
    ] {
        let root: Id = msg(cls("NSMenuItem"), "new");
        let _: () = msg1(root, "setTitle:", ns(title));
        let sub: Id = msg(cls("NSMenu"), "new");
        for (label, action, key) in entries {
            menu_item(
                sub,
                if action == "quit:" {
                    delegate
                } else {
                    ptr::null_mut()
                },
                label,
                action,
                key,
            );
        }
        let _: () = msg1(root, "setSubmenu:", sub);
        let _: () = msg1(main_menu, "addItem:", root);
    }
    let _: () = msg1(app, "setMainMenu:", main_menu);
    let window: Id = msg(cls("NSWindow"), "alloc");
    let init: unsafe extern "C" fn(Id, Sel, NSRect, usize, usize, bool) -> Id =
        std::mem::transmute(objc_msgSend as *const ());
    let window = init(
        window,
        sel("initWithContentRect:styleMask:backing:defer:"),
        frame(0., 0., 1000., 760.),
        1 | 2 | 4 | 8 | 32768,
        2,
        false,
    );
    let _: () = msg1(window, "setTitle:", ns("PanePilot"));
    let _: () = msg1(window, "setReleasedWhenClosed:", false);
    let _: () = msg(window, "center");
    let content: Id = msg(window, "contentView");
    let appearance: Id = msg1(
        cls("NSAppearance"),
        "appearanceNamed:",
        ns("NSAppearanceNameDarkAqua"),
    );
    let _: () = msg1(window, "setAppearance:", appearance);
    let _: () = msg1(window, "setBackgroundColor:", color(0.135, 0.15, 0.155));
    let _: () = msg1(window, "setTitlebarAppearsTransparent:", true);
    let _: () = msg1(window, "setTitleVisibility:", 1isize);
    let _: () = msg1(window, "setMinSize:", Size { w: 1000., h: 760. });
    card(
        content,
        frame(8., 8., 204., 744.),
        color(0.20, 0.23, 0.24),
        19.,
    );
    card(
        content,
        frame(9., 9., 202., 742.),
        color(0.073, 0.086, 0.09),
        18.,
    );
    nav_button(
        content,
        delegate,
        "Search",
        "magnifyingglass",
        1,
        650.,
        false,
    );
    card(
        content,
        frame(18., 606., 184., 34.),
        color(0.14, 0.155, 0.16),
        9.,
    );
    nav_button(content, delegate, "Home", "house", 0, 607., true);
    ui_label(
        content,
        "Workspace",
        frame(24., 552., 170., 20.),
        12.,
        true,
        true,
    );
    nav_button(
        content,
        delegate,
        "Layouts",
        "rectangle.3.group",
        2,
        508.,
        false,
    );
    nav_button(
        content,
        delegate,
        "Saved spots",
        "square.dashed",
        4,
        466.,
        false,
    );
    nav_button(content, delegate, "Protected apps", "lock", 3, 424., false);
    ui_label(
        content,
        "Tools",
        frame(24., 369., 170., 20.),
        12.,
        true,
        true,
    );
    nav_button(
        content,
        delegate,
        "Usage today",
        "chart.bar",
        5,
        325.,
        false,
    );
    nav_button(
        content,
        delegate,
        "Behaviour",
        "slider.horizontal.3",
        6,
        283.,
        false,
    );
    nav_button(content, delegate, "Show log", "doc.text", 8, 241., false);
    nav_button(
        content,
        delegate,
        "Permissions",
        "hand.raised",
        7,
        72.,
        false,
    );
    ui_label(
        content,
        "PanePilot",
        frame(32., 38., 164., 25.),
        15.,
        true,
        false,
    );
    ui_label(
        content,
        "On this Mac",
        frame(32., 18., 164., 20.),
        12.,
        false,
        true,
    );
    card(
        content,
        frame(250., 426., 710., 286.),
        color(0.055, 0.061, 0.065),
        10.,
    );
    let caption = ui_label(
        content,
        "Give every window a place.",
        frame(282., 651., 646., 30.),
        19.,
        true,
        false,
    );
    let _: () = msg1(caption, "setAlignment:", 1isize);
    let resource = std::env::current_exe()
        .unwrap_or_default()
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("Resources/Brand.pdf");
    let logo: Id = msg(cls("NSImageView"), "alloc");
    let logo: Id = msg1(logo, "initWithFrame:", frame(385., 536., 440., 100.));
    let image: Id = msg(cls("NSImage"), "alloc");
    let image: Id = msg1(
        image,
        "initWithContentsOfFile:",
        ns(&resource.to_string_lossy()),
    );
    let _: () = msg1(logo, "setImage:", image);
    let _: () = msg1(logo, "setImageScaling:", 0usize);
    let _: () = msg1(logo, "setAutoresizingMask:", 13usize);
    let _: () = msg1(
        logo,
        "setAccessibilityLabel:",
        ns("PanePilot logo — window panes and pointer"),
    );
    let _: () = msg1(content, "addSubview:", logo);
    let _: () = msg(image, "release");
    let _: () = msg(logo, "release");
    let sub = ui_label(
        content,
        "A clear workspace. A calmer day.",
        frame(282., 504., 646., 26.),
        15.,
        false,
        true,
    );
    let _: () = msg1(sub, "setAlignment:", 1isize);
    ui_button(
        content,
        delegate,
        "Tidy Windows",
        "tidy:",
        frame(410., 446., 188., 38.),
        true,
    );
    ui_button(
        content,
        delegate,
        "Restore Original",
        "undo:",
        frame(610., 446., 188., 38.),
        false,
    );
    ui_label(
        content,
        "Ask PanePilot",
        frame(250., 372., 710., 27.),
        18.,
        true,
        false,
    );
    let input: Id = msg(cls("NSTextField"), "alloc");
    let input: Id = msg1(input, "initWithFrame:", frame(250., 326., 584., 36.));
    let _: () = msg1(
        input,
        "setPlaceholderString:",
        ns("Describe how you want to work…"),
    );
    let _: () = msg1(
        input,
        "setFont:",
        msg1::<f64, Id>(cls("NSFont"), "systemFontOfSize:", 14.),
    );
    let _: () = msg1(input, "setFocusRingType:", 1usize);
    let _: () = msg1(input, "setAutoresizingMask:", 10usize);
    let _: () = msg1(input, "setTarget:", delegate);
    let _: () = msg1(input, "setAction:", sel("askAI:"));
    let _: () = msg1(content, "addSubview:", input);
    ui_button(
        content,
        delegate,
        "Ask AI",
        "askAI:",
        frame(846., 325., 114., 38.),
        true,
    );
    let ai_status = ui_label(
        content,
        "Checking Apple Intelligence…",
        frame(250., 281., 710., 34.),
        12.,
        false,
        true,
    );
    let status = ui_label(
        content,
        if AXIsProcessTrusted() {
            "Ready. Tidy your open windows to get started."
        } else {
            "Allow Accessibility access in Permissions to arrange windows."
        },
        frame(250., 118., 710., 40.),
        13.,
        false,
        true,
    );
    let _: () = msg1(status, "setAutoresizingMask:", 2usize);
    card(
        content,
        frame(246., 24., 718., 64.),
        color(0.19, 0.215, 0.22),
        30.,
    );
    card(
        content,
        frame(247., 25., 716., 62.),
        color(0.095, 0.108, 0.112),
        29.,
    );
    let toggle: Id = msg(cls("NSButton"), "alloc");
    let toggle: Id = msg1(toggle, "initWithFrame:", frame(266., 40., 386., 30.));
    let _: () = msg1(toggle, "setButtonType:", 3usize);
    let _: () = msg1(toggle, "setTitle:", ns("Automatically arrange windows"));
    let _: () = msg1(
        toggle,
        "setFont:",
        msg1::<f64, Id>(cls("NSFont"), "systemFontOfSize:", 13.),
    );
    let _: () = msg1(toggle, "setTarget:", delegate);
    let _: () = msg1(toggle, "setAction:", sel("toggle:"));
    let _: () = msg1(content, "addSubview:", toggle);
    ui_button(
        content,
        delegate,
        "All controls",
        "controls:",
        frame(780., 36., 164., 38.),
        false,
    );

    let statusbar: Id = msg(cls("NSStatusBar"), "systemStatusBar");
    let item: Id = msg1(statusbar, "statusItemWithLength:", -1f64);
    let _: Id = CFRetain(item);
    let statusbutton: Id = msg(item, "button");
    let image_fn: unsafe extern "C" fn(Id, Sel, Id, Id) -> Id =
        std::mem::transmute(objc_msgSend as *const ());
    let symbol = image_fn(
        cls("NSImage"),
        sel("imageWithSystemSymbolName:accessibilityDescription:"),
        ns("rectangle.3.group"),
        ns("PanePilot"),
    );
    let _: () = msg1(statusbutton, "setImage:", symbol);
    let menu: Id = msg(cls("NSMenu"), "new");
    let _: () = msg1(menu, "setAutoenablesItems:", false);
    let _: () = msg1(menu, "setDelegate:", delegate);
    let _: () = msg1(item, "setMenu:", menu);
    STATE = Box::into_raw(Box::new(State {
        app,
        window,
        input,
        status,
        previous: String::new(),
        undo: vec![],
        layouts: load(),
        automatic: false,
        known: vec![],
        pending: vec![],
        toggle,
        original: load_original(),
        observed: vec![],
        settling: vec![],
        ai_result: None,
        ai_status,
        ai_status_only: true,
        ai_ready: false,
        features: features::Features::new(),
        pages: pages::Pages::default(),
    }));
    (*STATE).features.delegate = delegate;
    pages::initialize(&mut *STATE);
    (*STATE).features.menu = menu;
    (*STATE).features.status_item = item;
    if !(*STATE).features.store.original.is_empty() {
        (*STATE).original = (*STATE).features.store.original.clone();
    }
    for (name, frames) in (*STATE).layouts.clone() {
        (*STATE)
            .features
            .store
            .layouts
            .entry(name)
            .or_insert(frames);
    }
    if !std::env::args().any(|a| a == "--render-preview" || a == "--smoke-test") {
        features::hotkeys(&mut *STATE);
    }
    features::rebuild_menu(&mut *STATE, menu);
    let (tx, rx) = std::sync::mpsc::channel();
    (*STATE).ai_result = Some(rx);
    std::thread::spawn(move || {
        let _ = tx.send(ai_request(None));
    });
    let defaults: Id = msg(cls("NSUserDefaults"), "standardUserDefaults");
    let enabled: bool = msg1(defaults, "boolForKey:", ns("automaticPlacement"));
    (*STATE).automatic = enabled;
    (*STATE).observed = snapshot(&windows());
    (*STATE).known = identities(&windows());
    let _: () = msg1(toggle, "setState:", if enabled { 1isize } else { 0isize });
    let timer_fn: unsafe extern "C" fn(Id, Sel, f64, Id, Sel, Id, bool) -> Id =
        std::mem::transmute(objc_msgSend as *const ());
    timer_fn(
        cls("NSTimer"),
        sel("scheduledTimerWithTimeInterval:target:selector:userInfo:repeats:"),
        0.15,
        delegate,
        sel("tick:"),
        ptr::null_mut(),
        true,
    );
    show(delegate, sel("show:"), ptr::null_mut());
    let arguments: Vec<_> = std::env::args().collect();
    if let Some(i) = arguments.iter().position(|a| a == "--render-preview") {
        (*STATE).automatic = false;
        if let Some(n) = arguments
            .iter()
            .position(|a| a == "--page")
            .and_then(|j| arguments.get(j + 1))
            .and_then(|n| n.parse::<isize>().ok())
        {
            pages::show(&mut *STATE, n);
        }
        if let Some(path) = arguments.get(i + 1) {
            let until: Id = msg1(cls("NSDate"), "dateWithTimeIntervalSinceNow:", 0.4f64);
            let _: () = msg1(
                msg::<Id>(cls("NSRunLoop"), "currentRunLoop"),
                "runUntilDate:",
                until,
            );
            let number: isize = msg(window, "windowNumber");
            let image = CGWindowListCreateImage(
                frame(f64::INFINITY, f64::INFINITY, 0., 0.),
                8,
                number as u32,
                1,
            );
            let bitmap: Id = if !image.is_null() {
                let b: Id = msg(cls("NSBitmapImageRep"), "alloc");
                let b: Id = msg1(b, "initWithCGImage:", image);
                CFRelease(image);
                b
            } else {
                let bounds: NSRect = msg(content, "bounds");
                let b: Id = msg1(content, "bitmapImageRepForCachingDisplayInRect:", bounds);
                let cache: unsafe extern "C" fn(Id, Sel, NSRect, Id) =
                    std::mem::transmute(objc_msgSend as *const ());
                cache(
                    content,
                    sel("cacheDisplayInRect:toBitmapImageRep:"),
                    bounds,
                    b,
                );
                b
            };
            let repr: unsafe extern "C" fn(Id, Sel, usize, Id) -> Id =
                std::mem::transmute(objc_msgSend as *const ());
            let data = repr(
                bitmap,
                sel("representationUsingType:properties:"),
                4,
                msg(cls("NSDictionary"), "dictionary"),
            );
            let write: unsafe extern "C" fn(Id, Sel, Id, bool) -> bool =
                std::mem::transmute(objc_msgSend as *const ());
            println!(
                "Preview rendered: {}",
                write(data, sel("writeToFile:atomically:"), ns(path), true)
            );
        }
        return;
    }
    if std::env::args().any(|a| a == "--smoke-test") {
        let ws = if AXIsProcessTrusted() {
            windows()
        } else {
            vec![]
        };
        println!(
            "Native UI created. Accessibility: {}. Eligible windows: {}. Automation: {}.",
            AXIsProcessTrusted(),
            ws.len(),
            (*STATE).automatic
        );
        return;
    }
    let _: () = msg(app, "run");
}
