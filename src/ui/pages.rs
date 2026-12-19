//! Page layouts for the settings window, mirroring Synapse 4's mouse tabs.

#![allow(non_snake_case, unsafe_op_in_unsafe_fn)]

use crate::i18n::{Language, current_language, format_message, labels, tr};
use windows_sys::Win32::Foundation::{POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::HDC;

use super::draw::theme::*;
use super::draw::*;
use super::{FontKind, Id, Kind, Layer, Page, TileArt, TileItem, Ui, Widget};
use crate::accel::Mode;
use crate::config::{MacroConfig, parse_button};
use crate::device::{CLICK_CODES, DeviceSpec, PhysicalButton, TURBO_MAX, TURBO_MIN};
use crate::macros::{self, Playback};

/// Card padding, the label column of a settings row, and the row heights (DESIGN.md 3.3, 4.6).
const PAD: i32 = 16;
const LABEL_W: i32 = 400;
const ROW_H: i32 = 48;
const ROW_H_SUB: i32 = 64;
/// Control heights.
const BUTTON_H: i32 = 32;
const CHIP_H: i32 = 28;
/// Game tile size (2:3 cover) and the gap of the grid.
const TILE_W: i32 = 150;
const TILE_H: i32 = 212;
const TILE_GAP: i32 = 16;

/// Builds widgets top to bottom in logical pixels, grouping them in cards.
pub struct Form {
    scale: f32,
    dc: HDC,
    body: windows_sys::Win32::Graphics::Gdi::HFONT,
    x: i32,
    w: i32,
    y: i32,
    widgets: Vec<Widget>,
    card: Option<(usize, i32)>,
    /// The divider under the last settings row, removed when its card closes.
    last_divider: Option<usize>,
}

impl Form {
    pub fn new(scale: f32, dc: HDC, fonts: &Fonts, x: i32, w: i32) -> Form {
        Form {
            scale,
            dc,
            body: fonts.body,
            x: (x as f32 / scale) as i32,
            w: (w as f32 / scale) as i32,
            y: 24,
            widgets: Vec::new(),
            card: None,
            last_divider: None,
        }
    }

    /// Right edge of the content inside a card.
    fn right(&self) -> i32 {
        self.x + self.w - PAD
    }

    /// Hairline under a settings row (dropped again if it is the card's last row).
    fn divider(&mut self, y: i32) {
        let i = self.push(Id::None, self.x + PAD, y, self.w - 2 * PAD, 1, Kind::Line);
        self.last_divider = Some(i);
    }

    fn s(&self, v: i32) -> i32 {
        (v as f32 * self.scale).round() as i32
    }

    fn measure(&self, font: windows_sys::Win32::Graphics::Gdi::HFONT, t: &str) -> i32 {
        (unsafe { text_width(self.dc, font, t) } as f32 / self.scale).ceil() as i32
    }

    fn push(&mut self, id: Id, x: i32, y: i32, w: i32, h: i32, kind: Kind) -> usize {
        self.widgets.push(Widget { id, rect: rect(self.s(x), self.s(y), self.s(w), self.s(h)), kind, fixed: false });
        self.widgets.len() - 1
    }

    fn cx(&self) -> i32 {
        self.x + PAD + LABEL_W
    }

    fn cw(&self) -> i32 {
        self.w - 2 * PAD - LABEL_W
    }

    /// Start a new card with a section title; closes the previous one.
    pub fn section(&mut self, title: &str) {
        self.section_icon(title, None);
    }

    /// Card with a title (DESIGN.md 4.5): Body strong, sentence case, no icon and no rule.
    /// The icon argument is kept for the call sites but not drawn.
    pub fn section_icon(&mut self, title: &str, _icon: Option<Icon>) {
        self.close_card();
        self.card = Some((self.widgets.len(), self.y));
        self.widgets.push(Widget { id: Id::None, rect: rect(0, 0, 0, 0), kind: Kind::Card, fixed: false });
        self.y += 12;
        self.push(
            Id::None,
            self.x + PAD,
            self.y,
            self.w - 2 * PAD,
            24,
            Kind::Text { text: title.to_string(), font: FontKind::Bold, color: TEXT, flags: DT_ROW },
        );
        self.y += 28;
    }

    /// A grid of game tiles, as many per row as fit.
    pub fn tiles(&mut self, items: Vec<TileItem>) {
        if items.is_empty() {
            return;
        }
        let cols = ((self.w - 2 * PAD + TILE_GAP) / (TILE_W + TILE_GAP)).max(1) as usize;
        let n = items.len();
        self.y += 4;
        for (k, it) in items.into_iter().enumerate() {
            let col = (k % cols) as i32;
            let x = self.x + PAD + col * (TILE_W + TILE_GAP);
            self.push(it.id, x, self.y, TILE_W, TILE_H, Kind::Tile { title: it.title, sub: it.sub, badge: it.badge, art: it.art, selected: it.selected });
            if k % cols == cols - 1 || k + 1 == n {
                self.y += TILE_H + TILE_GAP;
            }
        }
    }

    fn close_card(&mut self) {
        if let Some((i, y0)) = self.card.take() {
            if let Some(d) = self.last_divider.take() {
                self.widgets[d].rect = rect(0, 0, 0, 0);
            }
            self.y += 8;
            self.widgets[i].rect = rect(self.s(self.x), self.s(y0), self.s(self.w), self.s(self.y - y0));
            self.y += 12;
        }
    }

    pub fn finish(mut self) -> (Vec<Widget>, i32) {
        self.close_card();
        let h = self.s(self.y);
        (self.widgets, h)
    }

    /// Settings row (DESIGN.md 4.6): title in Body strong, description in Caption,
    /// a divider underneath; the caller puts the control at the right. Returns the row height.
    fn label(&mut self, title: &str, sub: &str) -> i32 {
        let h = if sub.is_empty() {
            ROW_H
        } else {
            // The description wraps inside the label column; the row grows with it.
            let lines = (self.measure(self.body, sub) * 12 / 14 / (LABEL_W - 16) + 1).clamp(1, 3);
            ROW_H_SUB + 16 * (lines - 1)
        };
        if sub.is_empty() {
            self.push(
                Id::None,
                self.x + PAD,
                self.y,
                LABEL_W - 10,
                h,
                Kind::Text { text: title.to_string(), font: FontKind::Bold, color: TEXT, flags: DT_ROW },
            );
        } else {
            self.push(
                Id::None,
                self.x + PAD,
                self.y + 12,
                LABEL_W - 16,
                20,
                Kind::Text { text: title.to_string(), font: FontKind::Bold, color: TEXT, flags: DT_ROW },
            );
            self.push(
                Id::None,
                self.x + PAD,
                self.y + 32,
                LABEL_W - 16,
                h - 40,
                Kind::Text { text: sub.to_string(), font: FontKind::Small, color: MUTED, flags: DT_LEFT_ | DT_WORDBREAK_ | DT_NOPREFIX_ | DT_END_ELLIPSIS_ },
            );
        }
        self.divider(self.y + h - 1);
        h
    }

    pub fn note(&mut self, text: &str) {
        // Descriptions wrap at about 60 characters (DESIGN.md 3.2).
        let w = (self.w - 2 * PAD).min(560);
        let lines = (self.measure(self.body, text) / w.max(1) + 1).clamp(1, 4);
        let h = 16 * lines + 12;
        self.push(
            Id::None,
            self.x + PAD,
            self.y,
            w,
            h,
            Kind::Text { text: text.to_string(), font: FontKind::Small, color: MUTED, flags: DT_LEFT_ | DT_WORDBREAK_ | DT_NOPREFIX_ },
        );
        self.y += h;
    }

    pub fn info(&mut self, title: &str, value: &str) {
        self.push(Id::None, self.x + PAD, self.y, LABEL_W - 10, 36, Kind::Text { text: title.to_string(), font: FontKind::Body, color: MUTED, flags: DT_ROW });
        self.push(Id::None, self.cx(), self.y, self.cw(), 36, Kind::Text { text: value.to_string(), font: FontKind::Body, color: TEXT, flags: DT_ROW });
        self.divider(self.y + 35);
        self.y += 36;
    }

    /// An info row whose value starts with a clickable address; `rest` follows it as plain text.
    pub fn link(&mut self, title: &str, shown: &str, url: &'static str, rest: &str) {
        self.push(Id::None, self.x + PAD, self.y, LABEL_W - 10, 36, Kind::Text { text: title.to_string(), font: FontKind::Body, color: MUTED, flags: DT_ROW });
        let w = (self.measure(self.body, shown) + 2).min(self.cw());
        self.push(Id::Link(url), self.cx(), self.y, w, 36, Kind::Link { text: shown.to_string() });
        if !rest.is_empty() {
            let text = format!("  \u{b7}  {rest}");
            self.push(Id::None, self.cx() + w, self.y, self.cw() - w, 36, Kind::Text { text, font: FontKind::Body, color: TEXT, flags: DT_ROW });
        }
        self.divider(self.y + 35);
        self.y += 36;
    }

    pub fn toggle(&mut self, title: &str, sub: &str, on: bool, id: Id) {
        let h = self.label(title, sub);
        self.push(id, self.right() - 40, self.y + (h - 20) / 2, 40, 20, Kind::Toggle { on });
        self.y += h;
    }

    /// Chip spans for `options`, relative to the group's left edge; returns the spans and the total width.
    fn chip_spans(&self, options: &[String]) -> (Vec<(i32, i32)>, i32) {
        let mut xs = Vec::new();
        let mut x = 0;
        for o in options {
            let w = self.measure(self.body, o) + 24;
            xs.push((self.s(x), self.s(x + w)));
            x += w + 8;
        }
        (xs, (x - 8).max(0))
    }

    /// Chips right-aligned in a settings row.
    pub fn chips(&mut self, title: &str, sub: &str, options: &[String], selected: Option<usize>, id: Id) {
        let h = self.label(title, sub);
        let (xs, total) = self.chip_spans(options);
        let w = total.min(self.cw());
        self.push(id, self.right() - w, self.y + (h - CHIP_H) / 2, w, CHIP_H, Kind::Chips { offset: 0, options: options.to_vec(), selected, xs });
        self.y += h;
    }

    /// Chips spanning the whole card width, with the title on its own line (for long option lists).
    pub fn chips_wide(&mut self, title: &str, options: &[String], selected: Option<usize>, id: Id) {
        if !title.is_empty() {
            self.push(
                Id::None,
                self.x + PAD,
                self.y,
                self.w - 2 * PAD,
                24,
                Kind::Text { text: title.to_string(), font: FontKind::Bold, color: TEXT, flags: DT_ROW },
            );
            self.y += 28;
        }
        let available = self.w - 2 * PAD;
        let mut start = 0;
        while start < options.len() {
            let mut end = start + 1;
            while end < options.len() && self.chip_spans(&options[start..=end]).1 <= available {
                end += 1;
            }
            let (xs, _) = self.chip_spans(&options[start..end]);
            let local = selected.filter(|i| *i >= start && *i < end).map(|i| i - start);
            self.push(id, self.x + PAD, self.y, available, CHIP_H, Kind::Chips { offset: start, options: options[start..end].to_vec(), selected: local, xs });
            self.y += CHIP_H + 12;
            start = end;
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn slider(&mut self, title: &str, sub: &str, min: i32, max: i32, step: i32, value: i32, fmt: fn(i32) -> String, id: Id) {
        self.slider_opt(title, sub, min, max, step, value, fmt, id, true);
    }

    /// Slider that can be greyed out (shown, but not adjustable).
    #[allow(clippy::too_many_arguments)]
    pub fn slider_opt(&mut self, title: &str, sub: &str, min: i32, max: i32, step: i32, value: i32, fmt: fn(i32) -> String, id: Id, enabled: bool) {
        let h = self.label(title, sub);
        self.push(
            id,
            self.cx(),
            self.y,
            self.cw(),
            h,
            Kind::Slider { min, max, step, value: value.clamp(min, max), fmt, ticks: Vec::new(), show_value: true, enabled },
        );
        self.y += h;
    }

    /// Warning line in amber with its icon, e.g. why a control above is greyed out.
    pub fn warning(&mut self, text: &str) {
        self.push(Id::None, self.x + PAD, self.y + 4, 16, 16, Kind::Icon { icon: Icon::Warning, color: WARN });
        self.push(
            Id::None,
            self.x + PAD + 24,
            self.y,
            self.w - 2 * PAD - 24,
            24,
            Kind::Text { text: text.to_string(), font: FontKind::Small, color: WARN, flags: DT_ROW },
        );
        self.y += 28;
    }

    /// Discrete slider with one tick label per step.
    pub fn ticks(&mut self, title: &str, sub: &str, labels: &[String], selected: usize, id: Id) {
        let h = self.label(title, sub).max(64);
        let n = labels.len().max(1) as i32;
        self.push(
            id,
            self.cx(),
            self.y,
            self.cw(),
            h,
            Kind::Slider {
                min: 0,
                max: n - 1,
                step: 1,
                value: (selected as i32).min(n - 1),
                fmt: |v| v.to_string(),
                ticks: labels.to_vec(),
                show_value: false,
                enabled: true,
            },
        );
        self.y += h;
    }

    /// A DPI stage row: radio (active stage), slider, and a box to type the value.
    /// With `y`, a second row for the vertical DPI follows (independent X/Y).
    pub fn stage(&mut self, i: usize, dpi: u16, y: Option<u16>, active: bool, selectable: bool, dpi_max: u16) {
        let h = ROW_H;
        let title = if selectable { format_message("Stage {}", &[("0", format!("{}", i + 1))]) } else { tr("Sensitivity").to_string() };
        let title = if y.is_some() { format_message("{title}  ·  X", &[("title", title.to_string())]) } else { title };
        let title = if active && selectable { format_message("{title}  ·  Active", &[("title", title.to_string())]) } else { title };
        if selectable {
            self.push(Id::StageActive(i), self.x + PAD, self.y, LABEL_W - 10, h, Kind::Radio { on: active, text: title });
        } else {
            self.push(Id::None, self.x + PAD, self.y, LABEL_W - 10, h, Kind::Text { text: title, font: FontKind::Bold, color: TEXT, flags: DT_ROW });
        }
        self.dpi_controls(Id::StageValue(i), dpi, h, dpi_max);
        self.y += h;
        if let Some(yd) = y {
            self.push(
                Id::None,
                self.x + PAD + 28,
                self.y,
                LABEL_W - 38,
                h,
                Kind::Text { text: "Y".to_string(), font: FontKind::Body, color: MUTED, flags: DT_ROW },
            );
            self.dpi_controls(Id::StageY(i), yd, h, dpi_max);
            self.y += h;
        }
        self.divider(self.y - 1);
    }

    fn dpi_controls(&mut self, id: Id, dpi: u16, h: i32, dpi_max: u16) {
        let edit_w = 88;
        self.push(
            id,
            self.cx(),
            self.y,
            self.cw() - edit_w - 16,
            h,
            Kind::Slider {
                min: 100,
                max: dpi_max as i32,
                step: 50,
                value: dpi as i32,
                fmt: |v| v.to_string(),
                ticks: Vec::new(),
                show_value: false,
                enabled: true,
            },
        );
        self.push(id, self.right() - edit_w, self.y + (h - BUTTON_H) / 2, edit_w, BUTTON_H, Kind::Edit { text: dpi.to_string(), numeric: true });
    }

    /// Acceleration curve plot (Dynamic Sensitivity); editable curves take an id.
    pub fn curve(&mut self, points: &[(u8, f32)], editable: bool, selected: Option<usize>) {
        let h = 230;
        let samples = crate::accel::curve(points).to_vec();
        let id = if editable { Id::Curve } else { Id::None };
        self.push(id, self.x + PAD, self.y, self.w - 2 * PAD, h, Kind::Curve { points: points.to_vec(), samples, editable, selected });
        self.y += h + 8;
    }

    pub fn edit(&mut self, title: &str, sub: &str, text: &str, numeric: bool, id: Id) {
        let h = self.label(title, sub);
        let w = self.cw().min(if numeric { 88 } else { 320 });
        self.push(id, self.right() - w, self.y + (h - BUTTON_H) / 2, w, BUTTON_H, Kind::Edit { text: text.to_string(), numeric });
        self.y += h;
    }

    /// A search box with its icon, full width of the card.
    pub fn search(&mut self, text: &str, id: Id) {
        self.push(Id::None, self.x + PAD + 4, self.y + (BUTTON_H - 16) / 2, 16, 16, Kind::Icon { icon: Icon::Search, color: MUTED });
        self.push(id, self.x + PAD + 28, self.y, (self.w - 2 * PAD - 28).min(320), BUTTON_H, Kind::Edit { text: text.to_string(), numeric: false });
        self.y += BUTTON_H + 12;
    }

    pub fn buttons(&mut self, items: &[(&str, Id, bool)]) {
        let mut x = self.x + PAD;
        self.y += 4;
        for (t, id, primary) in items {
            let icon = button_icon(*id, t);
            let w = self.measure(self.body, t) + 24 + if icon.is_some() { 24 } else { 0 };
            if x > self.x + PAD && x + w > self.right() {
                x = self.x + PAD;
                self.y += BUTTON_H + 8;
            }
            self.push(*id, x, self.y, w, BUTTON_H, Kind::Button { text: t.to_string(), primary: *primary, enabled: *id != Id::None, icon });
            x += w + 8;
        }
        self.y += BUTTON_H + 8;
    }

    pub fn battery(&mut self) {
        self.push(Id::None, self.x + PAD, self.y, self.w - 2 * PAD, 72, Kind::Battery);
        self.divider(self.y + 79);
        self.y += 80;
    }

    pub fn gap(&mut self, h: i32) {
        self.y += h;
    }

    /// One feature line on the Roadmap page: status pill, name, and a muted note.
    pub fn status(&mut self, st: Status, title: &str, note: &str) {
        let h = 36;
        let badge_w = (self.measure(self.body, st.label()) + 16).max(72);
        self.push(Id::None, self.x + PAD, self.y + 4, 16, 16 + 12, Kind::Icon { icon: st.icon(), color: st.color() });
        self.push(Id::None, self.x + PAD + 24, self.y + (h - 22) / 2, badge_w, 22, Kind::Badge { text: st.label().to_string(), color: st.color() });
        let title_x = self.x + PAD + 24 + badge_w + 12;
        let title_w = LABEL_W - badge_w - 36;
        self.push(Id::None, title_x, self.y, title_w, h, Kind::Text { text: title.to_string(), font: FontKind::Bold, color: TEXT, flags: DT_ROW });
        let note_x = title_x + title_w + 12;
        self.push(
            Id::None,
            note_x,
            self.y,
            (self.x + self.w - PAD - note_x).max(40),
            h,
            Kind::Text { text: note.to_string(), font: FontKind::Small, color: MUTED, flags: DT_ROW },
        );
        self.divider(self.y + h - 1);
        self.y += h;
    }

    /// Bulleted roadmap item.
    pub fn bullet(&mut self, color: u32, text: &str) {
        let w = self.w - 2 * PAD - 24;
        let lines = (self.measure(self.body, text) / w.max(1) + 1).clamp(1, 4);
        let h = 20 * lines + 8;
        self.push(Id::None, self.x + PAD + 4, self.y + 4, 12, 20, Kind::Bullet { color });
        self.push(
            Id::None,
            self.x + PAD + 24,
            self.y + 4,
            w,
            h - 4,
            Kind::Text { text: text.to_string(), font: FontKind::Body, color: TEXT, flags: DT_LEFT_ | DT_WORDBREAK_ | DT_NOPREFIX_ },
        );
        self.y += h;
    }
}

/// Icon in front of a button's label, by what the button does.
fn button_icon(id: Id, label: &str) -> Option<Icon> {
    Some(match id {
        Id::GameScan | Id::Refresh => Icon::Refresh,
        Id::GameBrowse | Id::OpenConfig => Icon::Folder,
        Id::GameRemove | Id::MacroDelete => Icon::Trash,
        Id::GameButtons => Icon::Mouse,
        Id::MacroNew | Id::MacroRecord => Icon::Record,
        Id::MacroStop => Icon::Stop,
        Id::Reimport => Icon::Sync,
        Id::Reapply => Icon::Check,
        Id::PairStart => Icon::Link,
        Id::PairCancel | Id::Unpair => Icon::Stop,
        Id::CurveAdd => Icon::Add,
        Id::CurveRemove => Icon::Trash,
        Id::None if label.starts_with("Scanning") => Icon::Refresh,
        _ => return None,
    })
}

/// Implementation state of a Synapse feature, for the Roadmap page.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Done,
    Partial,
    Todo,
    Never,
    /// Devices page: writes confirmed by an owner.
    Verified,
    /// Devices page: partly tested by an owner, writes need allow_unverified.
    Testing,
    /// Devices page: known from the device table only.
    ReadOnly,
}

impl Status {
    fn label(self) -> &'static str {
        match self {
            Status::Done => tr("Done"),
            Status::Partial => tr("Partial"),
            Status::Todo => tr("Planned"),
            Status::Never => tr("No"),
            Status::Verified => tr("Verified"),
            Status::Testing => tr("Testing"),
            Status::ReadOnly => tr("Read-only"),
        }
    }

    /// Colour is never the only signal (DESIGN.md 6): each state has an icon too.
    fn icon(self) -> Icon {
        match self {
            Status::Done => Icon::Check,
            Status::Partial => Icon::Warning,
            Status::Todo => Icon::Flag,
            Status::Never => Icon::Stop,
            Status::Verified => Icon::Check,
            Status::Testing => Icon::Warning,
            Status::ReadOnly => Icon::Info,
        }
    }

    fn color(self) -> u32 {
        match self {
            Status::Done => ACCENT,
            Status::Partial => WARN,
            Status::Todo => BLUE,
            Status::Never => MUTED,
            Status::Verified => ACCENT,
            Status::Testing => WARN,
            Status::ReadOnly => MUTED,
        }
    }
}

// ----------------------------------------------------------------------
// Pages
// ----------------------------------------------------------------------

pub fn build(ui: &Ui, f: &mut Form) {
    if let Some(e) = ui.config_error() {
        f.section_icon(tr("Config file problem"), Some(Icon::Warning));
        f.note(&format_message("{e}. Showing defaults; fix the file or press \"Re-import from mouse\" in Settings.", &[("e", e.to_string())]));
    }
    match ui.page {
        Page::Performance => performance(ui, f),
        Page::Calibration => calibration(ui, f),
        Page::Power => power(ui, f),
        Page::Games => games(ui, f),
        Page::Customize => customize(ui, f),
        Page::Devices => devices(ui, f),
        Page::Roadmap => roadmap(f),
        Page::App => app(ui, f),
    }
}

fn hz_labels(rates: &[u16]) -> Vec<String> {
    rates.iter().map(|r| format!("{r}")).collect()
}

fn performance(ui: &Ui, f: &mut Form) {
    let cfg = &ui.cfg;
    f.section_icon(tr("Sensitivity"), Some(Icon::Speed));
    let staged = cfg.dpi.stages.len() > 1;
    f.toggle(tr("Enable DPI stages"), tr("Cycle through them with the mouse's DPI button"), staged, Id::StagesEnabled);
    let xy = !cfg.dpi.y_stages.is_empty();
    f.toggle(tr("Independent X and Y"), tr("Separate horizontal and vertical sensitivity"), xy, Id::XySplit);
    let y_of = |i: usize| if xy { cfg.dpi.y_stages.get(i).copied() } else { None };
    if staged {
        let counts: Vec<String> = (1..=5).map(|n| n.to_string()).collect();
        f.chips(tr("Number of stages"), "", &counts, Some(cfg.dpi.stages.len() - 1), Id::StageCount);
        f.gap(4);
        for (i, d) in cfg.dpi.stages.iter().enumerate() {
            f.stage(i, *d, y_of(i), cfg.dpi.active as usize == i + 1, true, ui.spec.dpi_max);
        }
        f.note(&format_message(
            "Select the stage to use now. Range 100 to {} DPI in steps of 50; type an exact value in the box.",
            &[("0", format!("{}", ui.spec.dpi_max))],
        ));
    } else {
        f.stage(0, cfg.dpi.stages[0], y_of(0), true, false, ui.spec.dpi_max);
        f.note(&format_message("Range 100 to {} DPI in steps of 50; type an exact value in the box.", &[("0", format!("{}", ui.spec.dpi_max))]));
    }

    if ui.spec.supports_acceleration {
        f.section_icon(tr("Dynamic Sensitivity"), Some(Icon::Sliders));
        let a = &cfg.acceleration;
        f.toggle(tr("Enable Dynamic Sensitivity"), tr("The mouse scales its sensitivity with how fast you move it (stored onboard)"), a.enabled, Id::AccelOn);
        if a.enabled {
            let mode = a.mode().unwrap_or(Mode::Classic);
            let modes = labels(CURVE_MODES.map(|m| m.label()));
            f.chips(tr("Curve"), "", &modes, Some(mode as usize), Id::AccelMode);
            f.gap(4);
            if mode == Mode::Custom {
                f.curve(&a.curve, true, ui.curve_sel);
                let can_remove = a.curve.len() > 2 && ui.curve_sel.is_some_and(|i| i > 0);
                let can_add = a.curve.len() < crate::accel::MAX_CONTROL_POINTS;
                f.buttons(&[
                    (tr("Add point"), if can_add { Id::CurveAdd } else { Id::None }, false),
                    (tr("Remove point"), if can_remove { Id::CurveRemove } else { Id::None }, false),
                    (tr("Start from Classic"), Id::CurveTemplate(0), false),
                    (tr("Natural"), Id::CurveTemplate(1), false),
                    (tr("Jump"), Id::CurveTemplate(2), false),
                ]);
                f.note(tr("Drag the points: horizontal is the speed of the movement, vertical the sensitivity multiplier (0.1 to 1.5). The curve stays flat after the last point. Click a point, then \"Remove point\" to delete it."));
            } else {
                f.curve(&mode.template(), false, None);
                f.note(tr("Classic, Natural and Jump are built into the mouse's firmware; the plot shows Synapse's drawing of each. Pick Custom to shape your own curve."));
            }
        }
    }
    f.section_icon(tr("Polling rate"), Some(Icon::Bolt));
    let rates: &[u16] = ui.spec.polling_rates;
    let sel = rates.iter().position(|r| *r == cfg.polling.rate).unwrap_or(0);
    let sub = if rates.iter().any(|r| *r > 1000) {
        tr("Reports per second. 4000 and 8000 need the HyperPolling dongle and use more battery")
    } else {
        tr("Reports per second")
    };
    f.ticks(tr("Polling rate (Hz)"), sub, &hz_labels(rates), sel, Id::Polling);

    f.note(tr("Games can switch to their own polling rate, DPI stage and buttons while they run: see the Games page."));

    if !ui.spec.lighting.is_empty() {
        lighting(ui, f);
    }

    if ui.spec.supports_rotation {
        f.section_icon(tr("Rotation"), Some(Icon::Sync));
        let on = cfg.sensor.rotation != 0;
        f.toggle(tr("Enable rotation"), tr("Compensate a tilted grip by rotating the sensor's axes"), on, Id::RotationOn);
        if on {
            f.slider(tr("Angle"), "", -30, 30, 1, cfg.sensor.rotation as i32, |v| format!("{v}°"), Id::Rotation);
        }
    }
}

/// Colour chips of the Lighting section: (label, rgb).
pub const LIGHT_COLORS: [(&str, [u8; 3]); 8] = [
    ("Red", [0xff, 0x00, 0x00]),
    ("Orange", [0xff, 0x60, 0x00]),
    ("Yellow", [0xff, 0xd0, 0x00]),
    ("Green", [0x00, 0xff, 0x40]),
    ("Cyan", [0x00, 0xd0, 0xff]),
    ("Blue", [0x00, 0x30, 0xff]),
    ("Purple", [0xa0, 0x00, 0xff]),
    ("White", [0xff, 0xff, 0xff]),
];

const CURVE_MODES: [Mode; 4] = [Mode::Classic, Mode::Natural, Mode::Jump, Mode::Custom];

fn lighting(ui: &Ui, f: &mut Form) {
    use crate::lighting::Effect;
    let cfg = &ui.cfg;
    f.section_icon(tr("Lighting"), Some(Icon::Bolt));
    let kinds: Vec<String> = [tr("Off"), tr("Static"), tr("Breathing"), tr("Spectrum")].iter().map(|s| s.to_string()).collect();
    for (i, (zone, _)) in ui.spec.lighting.iter().enumerate() {
        let title = match *zone {
            "logo" => tr("Logo"),
            "wheel" => tr("Scroll wheel"),
            z => z,
        };
        let e = cfg.lighting.zone(zone).and_then(|s| Effect::parse(s).ok());
        let sel = e.map(|e| match e {
            Effect::Off => 0,
            Effect::Static(_) => 1,
            Effect::Breathing(_) | Effect::BreathingRandom => 2,
            Effect::Spectrum => 3,
        });
        let sub = if e.is_none() { tr("Not set: the mouse keeps the effect it has") } else { "" };
        f.chips(title, sub, &kinds, sel, Id::LightEffect(i));
        if let Some(e @ (Effect::Static(_) | Effect::Breathing(_) | Effect::BreathingRandom)) = e {
            let mut colors: Vec<String> = labels(LIGHT_COLORS.map(|(label, _)| label)).into();
            if !matches!(e, Effect::Static(_)) {
                colors.push(tr("Random").into());
            }
            let csel = match e {
                Effect::BreathingRandom => Some(LIGHT_COLORS.len()),
                _ => e.color().and_then(|c| LIGHT_COLORS.iter().position(|(_, rgb)| *rgb == c)),
            };
            f.chips_wide("", &colors, csel, Id::LightColor(i));
        }
        f.gap(4);
    }
    f.slider(tr("Brightness"), tr("Every zone"), 0, 100, 5, cfg.lighting.brightness.unwrap_or(100) as i32, |v| format!("{v} %"), Id::Brightness);
    f.note(tr("Stored in the mouse, so the lights look the same on any computer. Other colours: set \"static:#rrggbb\" in the config's [lighting] table."));
}

/// "1600 DPI  ·  2000 Hz" for a profile's tile.
fn tile_summary(cfg: &crate::config::Config, g: &crate::config::GameConfig) -> String {
    let stage = match g.dpi_stage.and_then(|s| cfg.dpi.stages.get(s as usize - 1)) {
        Some(d) => format!("{d} DPI"),
        None => tr("DPI kept").to_owned(),
    };
    let polling = match g.polling {
        Some(p) => format_message("{p} Hz", &[("p", format!("{}", p))]),
        None => format_message("{} Hz", &[("0", format!("{}", cfg.polling.game_rate))]),
    };
    let separator = current_language().summary_separator();
    format!("{stage}{separator}{polling}")
}

/// Launcher name shown on a tile while hovering it.
fn badge_of(source: Option<&str>) -> &'static str {
    match source {
        Some("Steam") => "Steam",
        Some("Epic Games") => "Epic Games",
        Some("GOG") => "GOG",
        Some("Xbox") => "Xbox",
        Some("EA app") => "EA app",
        Some("Battle.net") => "Battle.net",
        Some("Riot") => "Riot",
        Some("Ubisoft Connect") => "Ubisoft Connect",
        Some("Rockstar") => "Rockstar",
        Some(_) => tr("Launcher"),
        None => tr("Program"),
    }
}

fn games(ui: &Ui, f: &mut Form) {
    let cfg = &ui.cfg;
    let rates: &[u16] = ui.spec.polling_rates;

    f.section_icon(tr("Game profiles"), Some(Icon::Game));
    if cfg.games.is_empty() {
        f.note(tr("No game profiles yet. Click an installed game below, or add a program, to give it its own DPI stage, polling rate and buttons. The tray app switches the mouse to them while the game is in the foreground."));
    } else {
        f.note(tr("Click a profile to change it. The tray app applies it about two seconds after the game takes the foreground and restores your normal settings when you leave it."));
    }
    let mut tiles: Vec<TileItem> = cfg
        .games
        .iter()
        .enumerate()
        .map(|(i, g)| TileItem {
            id: Id::GameRow(i),
            title: g.label(),
            sub: tile_summary(cfg, g),
            badge: badge_of(ui.game_source(g)),
            art: ui.profile_art(g),
            selected: ui.game_open && ui.sel_game == i,
        })
        .collect();
    // The last tile adds any program (games outside a launcher).
    tiles.push(TileItem {
        id: Id::GameBrowse,
        title: tr("Add a program").to_string(),
        sub: tr("Any .exe").to_string(),
        badge: "",
        art: TileArt::Add,
        selected: false,
    });
    f.tiles(tiles);

    if let Some(g) = cfg.games.get(ui.sel_game).filter(|_| ui.game_open) {
        f.section_icon(&format_message("Profile: {}", &[("0", g.label().to_string())]), Some(Icon::Sliders));
        game_settings(ui, f, g, rates);
    }

    f.section_icon(tr("Installed games"), Some(Icon::Folder));
    let free = ui.games_without_profile();
    let sources = ui.library_sources();
    if ui.scanning && ui.library.is_empty() {
        f.note(tr("Looking for installed games..."));
    } else if ui.library.is_empty() {
        f.note(tr("No games found in Steam, Epic Games, GOG, EA app, Battle.net, Riot, Ubisoft Connect, Rockstar or the Xbox app."));
    } else {
        f.note(&format_message("{} games found. Click one to create its profile.", &[("0", format!("{}", ui.library.len()))]));
    }
    // Filter chips per launcher (DESIGN.md 4.13), with counts, then the search box.
    if !sources.is_empty() {
        let mut chips = vec![format_message("All {}", &[("0", format!("{}", ui.library.len()))])];
        chips.extend(sources.iter().map(|s| format!("{s} {}", ui.library.iter().filter(|l| l.source == *s).count())));
        let sel = ui.lib_source.and_then(|s| sources.iter().position(|x| *x == s)).map(|i| i + 1).unwrap_or(0);
        f.chips_wide("", &chips, Some(sel), Id::GameSource);
    }
    if free.len() > 8 {
        f.search(&ui.game_filter, Id::GameFilter);
    }
    let filter = ui.game_filter.trim().to_lowercase();
    let shown: Vec<TileItem> = free
        .into_iter()
        .filter(|j| filter.is_empty() || ui.library[*j].name.to_lowercase().contains(&filter))
        .filter(|j| ui.lib_source.is_none_or(|s| ui.library[*j].source == s))
        .map(|j| {
            let l = &ui.library[j];
            TileItem { id: Id::GameLib(j), title: l.name.clone(), sub: String::new(), badge: badge_of(Some(l.source)), art: TileArt::Lib(j), selected: false }
        })
        .collect();
    let none = shown.is_empty();
    f.tiles(shown);
    if none && (!filter.is_empty() || ui.lib_source.is_some()) {
        f.note(tr("No game matches the search."));
    }
    f.buttons(&[(if ui.scanning { tr("Scanning...") } else { tr("Scan again") }, if ui.scanning { Id::None } else { Id::GameScan }, false)]);

    f.section_icon(tr("In-game polling rate"), Some(Icon::Bolt));
    let gsel = rates.iter().position(|r| *r == cfg.polling.game_rate).unwrap_or(0);
    f.ticks(tr("Rate while gaming (Hz)"), tr("Used by game profiles set to \"In-game rate\""), &hz_labels(rates), gsel, Id::GameRate);
    if !cfg.polling.games.is_empty() {
        f.edit(
            tr("More programs"),
            tr("Executable names, comma separated: they get the in-game rate only"),
            &cfg.polling.games.join(", "),
            false,
            Id::GamesEdit,
        );
    }
    f.note(tr("Like Synapse's in-game polling rate. Higher rates use more battery, so the rate only goes up while a game is in the foreground."));
}

/// The settings of the open game profile.
fn game_settings(ui: &Ui, f: &mut Form, g: &crate::config::GameConfig, rates: &[u16]) {
    let cfg = &ui.cfg;
    let mut stages = vec![tr("Keep").to_string()];
    stages
        .extend((1..=cfg.dpi.stages.len()).map(|i| format_message("Stage {i} ({})", &[("i", format!("{}", i)), ("0", format!("{}", cfg.dpi.stages[i - 1]))])));
    f.chips_wide(
        tr("DPI stage while playing"),
        &stages,
        Some(g.dpi_stage.map(|s| s as usize).filter(|s| *s <= cfg.dpi.stages.len()).unwrap_or(0)),
        Id::GameStage,
    );
    if cfg.dpi.stages.len() < 2 {
        f.note(tr("Only one DPI stage is set up. Enable DPI stages on the Performance page to give games their own sensitivity."));
    }
    let mut polls = vec![format_message("In-game rate ({})", &[("0", format!("{}", cfg.polling.game_rate))])];
    polls.extend(rates.iter().map(|r| format_message("{r} Hz", &[("r", format!("{}", r))])));
    let psel = g.polling.and_then(|p| rates.iter().position(|r| *r == p)).map(|i| i + 1).unwrap_or(0);
    f.chips_wide(tr("Polling rate while playing"), &polls, Some(psel), Id::GamePolling);
    f.edit(tr("Name"), tr("Shown here and in the tray tooltip. Press Enter to save"), &g.label(), false, Id::GameName);
    let exe_sub = if g.dir.is_empty() {
        tr("Executable name, e.g. cs2.exe. Press Enter to save")
    } else {
        tr("Optional: every program in the game's folder already counts")
    };
    f.edit(tr("Program"), exe_sub, &g.exe, false, Id::GameExe);
    if !g.dir.is_empty() {
        f.info(tr("Folder"), &g.dir);
    }
    let n = g.buttons.len();
    f.info(
        tr("Buttons"),
        &if n == 0 {
            tr("same as the Normal layout").to_string()
        } else {
            format_message("Custom assignments: {n}; remaining buttons use the Normal layout", &[("n", n.to_string())])
        },
    );
    f.buttons(&[(tr("Edit button layout"), Id::GameButtons, true), (tr("Remove profile"), Id::GameRemove, false)]);
}

fn calibration(ui: &Ui, f: &mut Form) {
    use crate::sensor::{ASYM_LAND_MIN, ASYM_LIFT_MAX, ASYM_LIFT_MIN};
    let s = &ui.cfg.sensor;
    f.section_icon(tr("Smart Tracking"), Some(Icon::Track));
    let modes = [tr("Smart Tracking"), tr("Keep current")].map(String::from);
    let sel = if s.tracking == "smart" { Some(0) } else { Some(1) };
    f.chips(tr("Tracking"), tr("The two lift-off modes Synapse offers for this mouse"), &modes, sel, Id::TrackMode);
    if s.tracking != "smart" {
        f.note(tr("The mouse keeps whatever lift-off setting is stored in it. Pick Smart Tracking to set it from here."));
        return;
    }
    f.toggle(tr("Asymmetric cut-off"), tr("Separate lift-off and landing levels instead of one distance"), s.asymmetric, Id::Asym);
    if s.asymmetric {
        f.slider(
            tr("Lift-off"),
            tr("Tracking stops at this level (low to high)"),
            ASYM_LIFT_MIN as i32,
            ASYM_LIFT_MAX as i32,
            1,
            s.lift as i32,
            |v| v.to_string(),
            Id::Lift,
        );
        f.slider(
            tr("Landing"),
            tr("Tracking resumes at this level, below the lift-off"),
            ASYM_LAND_MIN as i32,
            (s.lift as i32 - 1).max(ASYM_LAND_MIN as i32),
            1,
            s.land as i32,
            |v| v.to_string(),
            Id::Land,
        );
        f.note(tr("Same sliders as Synapse's Asymmetric Cut-off for this mouse (lift-off 2..26, landing 1..25, Synapse's defaults 13 / 12). The mouse accepts the values but cannot read them back, so they are rewritten on every apply."));
    } else {
        f.slider(
            tr("Lift-off distance"),
            tr("1 mm is the lowest the sensor supports"),
            1,
            3,
            1,
            s.lift as i32,
            |v| format_message("{v} mm", &[("v", format!("{}", v))]),
            Id::Lift,
        );
        f.note(tr("Smart Tracking lets the sensor adapt to the surface by itself. Synapse offers no surface calibration or mouse-mat presets for this mouse, so neither does freenapse."));
    }
}

fn power(ui: &Ui, f: &mut Form) {
    let cfg = &ui.cfg;
    f.section_icon(tr("Battery"), Some(Icon::Battery));
    f.battery();
    f.slider(
        tr("Battery notification"),
        tr("The tray app pops a notification at this level"),
        5,
        50,
        1,
        cfg.tray.notify_percent as i32,
        |v| format!("{v} %"),
        Id::NotifyPercent,
    );

    f.section_icon(tr("Power saving"), Some(Icon::Power));
    f.slider(
        tr("Idle sleep"),
        tr("Sleep after this much inactivity (wakes on the first movement)"),
        1,
        15,
        1,
        (cfg.power.idle_seconds / 60) as i32,
        |v| if v == 1 { tr("1 minute").to_string() } else { format_message("{v} minutes", &[("v", format!("{}", v))]) },
        Id::Idle,
    );
    // Same rule as Synapse: the firmware only honours low power mode at 1000 Hz or less.
    let lpm_ok = cfg.polling.rate <= 1000;
    f.slider_opt(
        tr("Low power mode"),
        tr("When wireless, the mouse enters low power mode once the battery is below this level"),
        5,
        100,
        5,
        cfg.power.low_battery_percent as i32,
        |v| format!("{v} %"),
        Id::LowBattery,
        lpm_ok,
    );
    if !lpm_ok {
        f.warning(tr("Low power mode is not supported at polling rates of 2000 Hz and above. Lower the polling rate to use it."));
    }

    if ui.wireless && ui.spec.pairing {
        f.section_icon(tr("HyperPolling wireless dongle"), Some(Icon::Wifi));
        let leds = [tr("Battery status"), tr("Polling rate"), tr("Off")].map(String::from);
        f.chips(tr("Indicator LED"), tr("What the light on the dongle shows"), &leds, Some((cfg.dongle.led as usize).clamp(1, 3) - 1), Id::DongleLed);
    }
}

pub const CATEGORIES: [&str; 11] = ["Default", "Mouse", "Keyboard", "DPI", "Multimedia", "System", "Macro", "Program", "Text", "Hypershift", "Disabled"];
pub const CAT_MOUSE: usize = 1;
pub const CAT_KEYBOARD: usize = 2;
pub const CAT_SYSTEM: usize = 5;
pub const CAT_MACRO: usize = 6;
/// Start a program: a one-step `launch:` macro played by the tray app.
pub const CAT_LAUNCH: usize = 7;
/// Type a text: a one-step `text:` macro played by the tray app.
pub const CAT_TEXT: usize = 8;
pub const CAT_HYPERSHIFT: usize = 9;
pub const CAT_DISABLED: usize = 10;

/// The single software step of a macro bound by the Program or Text function:
/// (`launch` or `text`, its value), when the assignment is exactly that.
pub fn software_step(spec: Option<&str>, macros_: &[MacroConfig]) -> Option<(&'static str, String)> {
    let (id, _) = parse_button(spec?).ok().flatten().and_then(|f| f.macro_binding())?;
    let m = macros_.iter().find(|m| m.id == id)?;
    if m.events.len() != 1 {
        return None;
    }
    if let Some(p) = m.events[0].strip_prefix("launch:") {
        return Some(("launch", p.to_string()));
    }
    if let Some(t) = m.events[0].strip_prefix("text:") {
        return Some(("text", t.to_string()));
    }
    None
}

pub fn category_of(spec: Option<&str>, macros_: &[MacroConfig]) -> usize {
    match software_step(spec, macros_) {
        Some(("launch", _)) => return CAT_LAUNCH,
        Some(("text", _)) => return CAT_TEXT,
        _ => {}
    }
    match spec {
        None | Some("default") => 0,
        Some(s) if s.starts_with("mouse:") || s.starts_with("turbo:") || s == "double-click" => CAT_MOUSE,
        Some(s) if s.starts_with("key:") || s.starts_with("turbo-key:") => CAT_KEYBOARD,
        Some(s) if s.starts_with("dpi") || s.starts_with("clutch:") => 3,
        Some(s) if s.starts_with("profile-") => CAT_SYSTEM,
        Some(s) if s.starts_with("media:") => 4,
        Some(s) if s.starts_with("system:") => CAT_SYSTEM,
        Some(s) if s.starts_with("macro") => CAT_MACRO,
        Some("hypershift") => CAT_HYPERSHIFT,
        Some("disabled") => CAT_DISABLED,
        _ => 0,
    }
}

/// Playback options in the order of the chips on the Customize page.
pub const PLAYBACKS: [&str; 5] = ["Play once", "N times", "While held", "Toggle", "Sequence"];

pub fn playback_index(p: Playback) -> usize {
    match p {
        Playback::Times(1) => 0,
        Playback::Times(_) => 1,
        Playback::Held => 2,
        Playback::Toggle => 3,
        Playback::Sequence => 4,
    }
}

/// Split a turbo assignment into its plain form and the repeat rate:
/// `turbo:left:10` -> (`mouse:left`, Some(10)); `key:c` -> (`key:c`, None).
pub fn turbo_split(spec: &str) -> (String, Option<u8>) {
    let rate = |rest: &str| rest.rsplit_once(':').map(|(base, n)| (base.to_string(), n.parse::<u8>().ok()));
    if let Some((base, n)) = spec.strip_prefix("turbo:").and_then(rate) {
        return (format!("mouse:{base}"), n);
    }
    if let Some((base, n)) = spec.strip_prefix("turbo-key:").and_then(rate) {
        return (format!("key:{base}"), n);
    }
    (spec.to_string(), None)
}

/// Inverse of [`turbo_split`]: add a repeat rate to a mouse or key assignment.
pub fn with_turbo(base: &str, rate: Option<u8>) -> String {
    let Some(n) = rate else { return base.to_string() };
    let n = n.clamp(TURBO_MIN, TURBO_MAX);
    if let Some(b) = base.strip_prefix("mouse:") {
        format!("turbo:{b}:{n}")
    } else if let Some(k) = base.strip_prefix("key:") {
        format!("turbo-key:{k}:{n}")
    } else {
        base.to_string()
    }
}

/// (label, spec) choices inside a category.
pub fn options_for(cat: usize, stages: usize) -> Vec<(String, String)> {
    match cat {
        CAT_MOUSE => {
            let mut v: Vec<(String, String)> = CLICK_CODES.iter().map(|(n, _)| (pretty_button(n), format!("mouse:{n}"))).collect();
            v.push((tr("Double click").to_string(), "double-click".to_string()));
            v
        }
        CAT_SYSTEM => {
            let mut v: Vec<(String, String)> =
                [(tr("Sleep"), "sleep"), (tr("Power"), "power"), (tr("Wake"), "wake")].iter().map(|(l, s)| (l.to_string(), format!("system:{s}"))).collect();
            v.push((tr("Profile cycle up").to_string(), "profile-cycle-up".to_string()));
            v.push((tr("Profile cycle down").to_string(), "profile-cycle-down".to_string()));
            v
        }
        3 => {
            let mut v = vec![
                (tr("Cycle stages").to_string(), "dpi-cycle".to_string()),
                (tr("Cycle up").to_string(), "dpi-up".to_string()),
                (tr("Cycle down").to_string(), "dpi-down".to_string()),
            ];
            for i in 1..=stages.clamp(1, 5) {
                v.push((format_message("Stage {i}", &[("i", format!("{}", i))]), format!("dpi-stage:{i}")));
            }
            v.push((tr("Clutch 400 DPI").to_string(), "clutch:400".to_string()));
            v.push((tr("Clutch 800 DPI").to_string(), "clutch:800".to_string()));
            v
        }
        4 => [
            (tr("Play / Pause"), "play-pause"),
            (tr("Mute"), "mute"),
            (tr("Volume up"), "vol-up"),
            (tr("Volume down"), "vol-down"),
            (tr("Next track"), "next"),
            (tr("Previous track"), "prev"),
            (tr("Stop"), "stop"),
        ]
        .iter()
        .map(|(l, s)| (l.to_string(), format!("media:{s}")))
        .collect(),
        _ => Vec::new(),
    }
}

fn pretty_button(name: &str) -> String {
    // The keys of a thumb grid (the Naga V2 HyperSpeed's twelve).
    if let Some(n) = name.strip_prefix("side-") {
        return format_message("Side button {n}", &[("n", n.to_string())]);
    }
    match name {
        "left" => tr("Left click"),
        "right" => tr("Right click"),
        "middle" => tr("Middle click"),
        "back" => tr("Back"),
        "forward" => tr("Forward"),
        "scroll-up" => tr("Scroll up"),
        "scroll-down" => tr("Scroll down"),
        "dpi" => tr("DPI button"),
        "right-front" => tr("Right front side button"),
        "right-rear" => tr("Right rear side button"),
        "dpi-up" => tr("DPI up"),
        "dpi-down" => tr("DPI down"),
        "tilt-left" => tr("Wheel tilt left"),
        "tilt-right" => tr("Wheel tilt right"),
        "clutch" => tr("Sensitivity clutch"),
        "profile" => tr("Profile button"),
        "scroll-mode" => tr("Scroll mode button"),
        other => other,
    }
    .to_string()
}

/// What a button does out of the box on the mouse whose buttons these are: a click is
/// itself, anything else is named after the function the table has for it.
fn default_label(own: &str, buttons: &[PhysicalButton], macros_: &[MacroConfig]) -> String {
    let Some(b) = buttons.iter().find(|b| b.name == own).filter(|_| crate::device::button_code(own).is_none()) else {
        return pretty_button(own);
    };
    match (crate::config::spec_for(&b.default), b.default.0) {
        (Some(spec), _) => pretty_spec(Some(&spec), own, buttons, macros_),
        // Functions the config has no value for (the Basilisk V3's scroll-mode button and tilts).
        (None, [0x12, ..]) => tr("Scroll mode").into(),
        (None, [0x0e, _, 0x68, ..]) => tr("Scroll left").into(),
        (None, [0x0e, _, 0x69, ..]) => tr("Scroll right").into(),
        (None, _) => pretty_button(own),
    }
}

/// Human description of an assignment for the button list.
pub fn pretty_spec(spec: Option<&str>, own: &str, buttons: &[PhysicalButton], macros_: &[MacroConfig]) -> String {
    if let Some(s) = spec {
        let (base, rate) = turbo_split(s);
        if let Some(n) = rate {
            return format_message("{} · turbo {n}/s", &[("0", pretty_spec(Some(&base), own, buttons, macros_)), ("n", n.to_string())]);
        }
        match software_step(spec, macros_) {
            Some(("launch", p)) => return format_message("Program: {}", &[("0", macros::launch_label(&p).to_string())]),
            Some(("text", t)) => return format_message("Text: {t}", &[("t", t.to_string())]),
            _ => {}
        }
        if let Some((id, play)) = parse_button(s).ok().flatten().and_then(|f| f.macro_binding()) {
            let name =
                macros_.iter().find(|m| m.id == id).map(|m| m.name.clone()).unwrap_or_else(|| format_message("macro {id}", &[("id", format!("{}", id))]));
            return format_message(
                "Macro: {name} ({})",
                &[
                    ("name", name.to_string()),
                    (
                        "0",
                        match play {
                            Playback::Times(1) => tr("Play once").to_string(),
                            Playback::Times(n) => format_message("Play {n} times", &[("n", n.to_string())]),
                            Playback::Held => tr("While held").to_string(),
                            Playback::Toggle => tr("Toggle").to_string(),
                            Playback::Sequence => tr("Sequence").to_string(),
                        }
                        .to_lowercase(),
                    ),
                ],
            );
        }
    }
    match spec {
        None | Some("default") => format_message("{} (default)", &[("0", default_label(own, buttons, macros_).to_string())]),
        Some("disabled") => tr("Disabled").into(),
        Some("hypershift") => "Hypershift".into(),
        Some("double-click") => tr("Double click").into(),
        Some("system:sleep") => tr("Sleep").into(),
        Some("system:power") => tr("Power").into(),
        Some("system:wake") => tr("Wake").into(),
        Some("dpi-cycle") => tr("DPI cycle").into(),
        Some("dpi-up") => tr("DPI cycle up").into(),
        Some("dpi-down") => tr("DPI cycle down").into(),
        Some(s) if s.starts_with("dpi-stage:") => format_message("DPI stage {}", &[("0", s[10..].to_string())]),
        Some(s) if s.starts_with("clutch:") => format_message("Sensitivity clutch {} DPI", &[("0", s[7..].replace(':', " x ").to_string())]),
        Some("profile-next") => tr("Next profile").into(),
        Some("profile-prev") => tr("Previous profile").into(),
        Some("profile-cycle-up") => tr("Profile cycle up").into(),
        Some("profile-cycle-down") => tr("Profile cycle down").into(),
        Some(s) if s.starts_with("mouse:") => pretty_button(&s[6..]),
        Some(s) if s.starts_with("media:") => options_for(4, 1).iter().find(|(_, v)| v == s).map(|(l, _)| l.clone()).unwrap_or_else(|| s.to_string()),
        Some("key:") => tr("Keyboard: type a key").into(),
        Some(s) if s.starts_with("key:") => {
            let parts: Vec<String> = s[4..]
                .split('+')
                .map(|p| {
                    let p = p.trim();
                    if let Some(k) = p.strip_prefix("kp-") {
                        format_message("Numpad {k}", &[("k", k.to_string())])
                    } else if p.len() == 1 {
                        p.to_uppercase()
                    } else {
                        let mut c = p.chars();
                        c.next().map(|x| x.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
                    }
                })
                .collect();
            format_message("Key: {}", &[("0", parts.join(" + ").to_string())])
        }
        // A function read from the mouse that freenapse has no name for: its bytes.
        Some(s) if s.starts_with("raw:") => format_message("Unnamed function ({})", &[("0", s[4..].to_string())]),
        Some(s) => s.to_string(),
    }
}

fn customize(ui: &Ui, f: &mut Form) {
    let cfg = &ui.cfg;
    f.section_icon(tr("Button assignment"), Some(Icon::Mouse));
    let mut layers = vec![tr("Normal").to_string(), "Hypershift".to_string()];
    layers.extend(cfg.games.iter().map(|g| {
        let l = g.label();
        if l.chars().count() > 20 { format!("{}...", l.chars().take(18).collect::<String>().trim_end()) } else { l }
    }));
    let layer_sel = match ui.layer {
        Layer::Normal => 0,
        Layer::Hypershift => 1,
        Layer::Game(i) => 2 + i.min(cfg.games.len().saturating_sub(1)),
    };
    f.chips_wide(tr("Layer"), &layers, Some(layer_sel), Id::Layer);
    f.gap(2);

    // Left: list of the physical buttons. Right: the mouse with clickable areas.
    let list_w = 300;
    let row_h = 50;
    let y0 = f.y;
    let hs = ui.layer == Layer::Hypershift;
    let layer_buttons = ui.layer_buttons();
    let buttons = ui.buttons();
    for (i, b) in buttons.iter().enumerate() {
        let name = b.name;
        let key = if hs { format!("hypershift.{name}") } else { name.to_string() };
        let mut spec = layer_buttons.get(&key).map(String::as_str);
        let mut inherited = false;
        if let Layer::Game(_) = ui.layer {
            if spec.is_none() {
                spec = cfg.buttons.get(&key).map(String::as_str);
                inherited = spec.is_some();
            }
        }
        let mut sub = pretty_spec(spec, name, buttons, &cfg.macros);
        if inherited {
            sub.push_str(tr(" · from Normal"));
        }
        f.push(Id::SelectButton(i), f.x + PAD, f.y, list_w, row_h - 4, Kind::Row { title: pretty_button(name), sub, selected: ui.sel().name == name });
        f.y += row_h;
    }
    let art_h = (row_h * buttons.len() as i32 - 4).min(row_h * 7 - 4);
    let art_x = f.x + PAD + list_w + 24;
    let art_w = f.w - 2 * PAD - list_w - 24;
    let regions = mouse_regions(f, art_x, y0, art_w, art_h, buttons);
    let sel = buttons.iter().position(|b| b.name == ui.sel().name).unwrap_or(0);
    f.push(Id::SelectButton(sel), art_x, y0, art_w, art_h, Kind::MouseArt { highlight: sel, regions });
    if hs && !cfg.buttons.values().any(|v| v == "hypershift") {
        f.gap(6);
        f.note(tr("No button is assigned to Hypershift yet, so this layer cannot be reached. Assign Hypershift to a button in the normal layer first."));
    }
    if let Layer::Game(i) = ui.layer {
        f.gap(6);
        let exe = cfg.games.get(i).map(|g| g.label()).unwrap_or_else(|| "?".into());
        f.note(&format_message("Layout used while {exe} is in the foreground: the tray app writes it to the mouse when the game starts and restores the Normal layout when it ends. Buttons set to Default keep their Normal assignment.", &[("exe", exe.to_string())]));
    }

    let name = ui.sel().name;
    let key = ui.button_key();
    let spec = layer_buttons.get(&key).map(String::as_str);
    let cat = if ui.key_mode.as_deref() == Some(key.as_str()) {
        CAT_KEYBOARD
    } else if ui.text_mode.as_deref() == Some(key.as_str()) {
        CAT_TEXT
    } else {
        category_of(spec, &cfg.macros)
    };
    let (base, rate) = spec.map(turbo_split).unwrap_or((String::new(), None));
    let layer_title = match ui.layer {
        Layer::Normal => String::new(),
        Layer::Hypershift => " (Hypershift)".to_string(),
        Layer::Game(i) => format!(" ({})", cfg.games.get(i).map(|g| g.label()).unwrap_or_default()),
    };
    let assign = tr("Assign");
    f.section_icon(&format!("{assign} {}{layer_title}", pretty_button(name)), Some(Icon::Edit));
    let cats = labels(CATEGORIES);
    // A function kept by its bytes belongs to none of the categories: no chip is lit.
    let unnamed = spec.is_some_and(|s| s.starts_with("raw:"));
    f.chips_wide(tr("Function"), &cats, if unnamed { None } else { Some(cat) }, Id::Category(0));
    match cat {
        CAT_MOUSE | 3 | 4 | CAT_SYSTEM => {
            let opts = options_for(cat, cfg.dpi.stages.len());
            let labels: Vec<String> = opts.iter().map(|(l, _)| l.clone()).collect();
            let sel = opts.iter().position(|(_, s)| *s == base);
            f.chips_wide("", &labels, sel, Id::Option(0));
            if cat == CAT_MOUSE && base.starts_with("mouse:") {
                turbo_controls(f, rate);
            }
            if cat == CAT_SYSTEM {
                f.note(tr("Sleep, Power and Wake send the system's power keys, like the keys on some keyboards. Windows decides what happens (sleep, shut down, wake)."));
            }
        }
        CAT_KEYBOARD => {
            let cur = base.strip_prefix("key:").unwrap_or("");
            f.edit(tr("Key combination"), tr("Press Enter to save"), cur, false, Id::KeyEdit);
            if base.starts_with("key:") {
                turbo_controls(f, rate);
            }
            f.note(tr("Names: a-z, 0-9, f1-f24, enter, esc, tab, space, backspace, delete, home, end, pageup, pagedown, up, down, left, right, the punctuation keys, and kp-0 to kp-9, kp-enter, kp-plus, kp-minus, kp-multiply, kp-divide, kp-dot for the keypad. Modifiers: ctrl, shift, alt, win, e.g. ctrl+shift+c."));
        }
        CAT_MACRO => {
            let bound = spec.and_then(|s| parse_button(s).ok().flatten()).and_then(|f| f.macro_binding());
            let names: Vec<String> = cfg.macros.iter().map(|m| m.name.clone()).collect();
            let sel = bound.and_then(|(id, _)| cfg.macros.iter().position(|m| m.id == id));
            f.chips_wide(tr("Macro"), &names, sel, Id::Option(0));
            let play = bound.map(|(_, p)| p).unwrap_or(Playback::Times(1));
            f.chips_wide(tr("Playback"), &labels(PLAYBACKS), Some(playback_index(play)), Id::MacroPlay);
            if let Playback::Times(n) = play {
                if n > 1 {
                    f.slider(tr("Repeat count"), "", 2, macros::TIMES_MAX as i32, 1, n as i32, |v| format!("{v} x"), Id::MacroTimes);
                }
            }
            if ui.macro_onboard == Some(true) {
                f.note(tr("The macro plays from the mouse's own memory, so it works without any software. While held repeats it until the button is released; Toggle starts and stops it; Sequence plays one step per press."));
            } else {
                f.note(tr("This mouse has no macro memory, so the tray app plays the macro when the button is pressed (Synapse does the same for such a mouse): keep the tray running. The button sends one of the keys F13 to F24, which the tray turns into the macro. While held repeats it until the button is released; Toggle starts and stops it; Sequence plays one step per press."));
            }
        }
        CAT_LAUNCH => {
            match software_step(spec, &cfg.macros) {
                Some((_, p)) => {
                    f.note(&format_message("Starts {p} when the button is pressed. Click Program again to choose another one.", &[("p", p.to_string())]))
                }
                None => f.note(tr("Choose the program in the dialog. The button then starts it, or opens the file, when pressed.")),
            }
            f.note(tr("The tray app does the starting (the mouse sends one of the keys F13 to F24, which the tray turns into the launch), so keep it running. Windows shortcuts need no program: assign them as Keyboard keys, e.g. win+d."));
        }
        CAT_TEXT => {
            let cur = software_step(spec, &cfg.macros).filter(|(k, _)| *k == "text").map(|(_, t)| t).unwrap_or_default();
            f.edit(tr("Text to type"), tr("Press Enter to save"), &cur, false, Id::TextEdit);
            f.note(tr("The tray app types the text when the button is pressed, as Unicode characters, so any keyboard layout and any character work. Keep the tray running."));
        }
        CAT_HYPERSHIFT => f.note(tr("While this button is held, the Hypershift layer is active: all other buttons use their Hypershift assignment.")),
        CAT_DISABLED => f.note(tr("The button does nothing.")),
        _ if unnamed => f.note(tr("A function read from the mouse that freenapse has no name for. It stays as it is until you pick another one; Default puts the button's own function back.")),
        _ => f.note(tr("The button's own function. Assignments are stored in the mouse (onboard profile 1), so they work without any software running.")),
    }

    macros_section(ui, f);
}

/// The macro list with the recorder.
fn macros_section(ui: &Ui, f: &mut Form) {
    let cfg = &ui.cfg;
    f.section_icon(tr("Macros"), Some(Icon::Keyboard));
    if ui.is_recording() {
        f.note(&format_message(
            "Recording for {} s: {} events so far. Press keys and mouse buttons (the delays between them are recorded too), then click Stop or press Esc.",
            &[("0", format!("{}", ui.rec_secs)), ("1", format!("{}", ui.rec_count))],
        ));
        f.buttons(&[(tr("Stop recording"), Id::MacroStop, true)]);
        return;
    }
    if cfg.macros.is_empty() {
        f.note(tr(
            "No macros yet. Record one: every key and mouse button you press, with the pauses between them, is saved and can be bound to a button above.",
        ));
    }
    for (i, m) in cfg.macros.iter().enumerate() {
        let events = m.events().unwrap_or_default();
        let bytes = macros::encode(&events).len();
        let mut sub = macros::describe(&events);
        if sub.len() > 70 {
            sub.truncate(67);
            sub.push_str("...");
        }
        if sub.is_empty() {
            sub = tr("empty").into();
        }
        f.push(
            Id::SelectMacro(i),
            f.x + PAD,
            f.y,
            f.w - 2 * PAD,
            44,
            Kind::Row {
                title: format_message("{}  ·  id {}  ·  {} bytes", &[("0", m.name.clone()), ("1", m.id.to_string()), ("2", bytes.to_string())]),
                sub,
                selected: ui.sel_macro == Some(i),
            },
        );
        f.y += 48;
    }
    f.gap(4);
    let has_sel = ui.sel_macro.is_some_and(|i| i < cfg.macros.len());
    f.buttons(&[
        (tr("Record new macro"), Id::MacroNew, true),
        (tr("Record again"), if has_sel { Id::MacroRecord } else { Id::None }, false),
        (tr("Delete"), if has_sel { Id::MacroDelete } else { Id::None }, false),
    ]);
    if let Some(m) = ui.sel_macro.and_then(|i| cfg.macros.get(i)) {
        f.edit(tr("Name"), tr("Press Enter to save"), &m.name, false, Id::MacroName);
        let steps = m.events.join(", ");
        f.note(&format_message("Steps: {steps}", &[("steps", steps.to_string())]));
    }
    match (ui.macro_onboard, ui.macro_storage) {
        (Some(true), Some(st)) => f.note(&format_message("Macro memory in the mouse: {} of {} bytes free. Steps can also be edited in the config file ([[macros]]).", &[("0", format!("{}", st.available)), ("1", format!("{}", st.total))])),
        (Some(false), _) => f.note(&format_message("This mouse has no macro memory, so macros are played by the tray app (like Synapse does for it); up to {} different bindings. Steps can also be edited in the config file ([[macros]]).", &[("0", format!("{}", macros::MAX_SOFT_SLOTS))])),
        _ => f.note(tr("Steps can also be edited in the config file ([[macros]]).")),
    }
}

/// Turbo toggle and rate slider under a mouse or keyboard assignment.
fn turbo_controls(f: &mut Form, rate: Option<u8>) {
    f.toggle(tr("Turbo"), tr("Repeat the function while the button is held"), rate.is_some(), Id::Turbo);
    if let Some(n) = rate {
        f.slider(
            tr("Repeat rate"),
            "",
            TURBO_MIN as i32,
            TURBO_MAX as i32,
            1,
            n as i32,
            |v| format_message("{v} / s", &[("v", format!("{}", v))]),
            Id::TurboRate,
        );
    }
}

fn app(ui: &Ui, f: &mut Form) {
    let cfg = &ui.cfg;
    f.section(tr("Interface language"));
    f.chips(
        tr("Language"),
        tr("Changes immediately. Saved on this computer; mouse settings are unchanged."),
        &Language::ALL.iter().map(|language| language.label().to_string()).collect::<Vec<_>>(),
        Language::ALL.iter().position(|language| *language == current_language()),
        Id::Language,
    );
    f.section_icon(tr("Tray app"), Some(Icon::Program));
    f.toggle(tr("Start at login"), tr("Run the tray app (battery icon, in-game polling) when you sign in"), ui.autostart, Id::Autostart);
    f.slider(
        tr("Battery refresh"),
        tr("How often the tray icon reads the battery while you use the mouse"),
        10,
        300,
        10,
        cfg.tray.poll_seconds as i32,
        |v| format_message("{v} s", &[("v", format!("{}", v))]),
        Id::PollSeconds,
    );
    f.gap(4);
    f.buttons(&[
        (tr("Open config file"), Id::OpenConfig, false),
        (tr("Re-import from mouse"), Id::Reimport, false),
        (tr("Re-apply everything"), Id::Reapply, false),
        (tr("Refresh"), Id::Refresh, false),
    ]);
    f.note(tr("Re-import rebuilds the config from what the mouse has stored. Re-apply writes every setting of the config to the mouse again."));

    f.section_icon(tr("Onboard profile"), Some(Icon::Layers));
    let (stored, max) = ui.profiles.unwrap_or((1, 1));
    let slots: Vec<String> = (1..=max.clamp(1, 5)).map(|n| n.to_string()).collect();
    f.chips(
        tr("Profile in use"),
        tr("Buttons and Dynamic Sensitivity are written to this onboard profile"),
        &slots,
        Some((cfg.profile.active as usize).clamp(1, slots.len()) - 1),
        Id::Profile,
    );
    if max <= 1 {
        f.note(tr("This mouse reports a single onboard profile, so there is nothing to switch to. The selector is here for Razer mice that hold several."));
    } else {
        f.note(&format_message(
            "The mouse holds {stored} of {max} profiles. Selecting an empty slot creates it and writes this config to it.",
            &[("stored", format!("{}", stored)), ("max", format!("{}", max))],
        ));
    }

    if ui.wireless && ui.spec.pairing {
        f.section_icon(tr("Dongle pairing"), Some(Icon::Link));
        match &ui.paired {
            Some(list) if !list.is_empty() => {
                for d in list {
                    let state = match d.status {
                        0 => tr("not connected"),
                        1 => tr("connected"),
                        _ => tr("state unknown"),
                    };
                    f.info(
                        tr("Paired device"),
                        &format_message("product id 0x{:04x}  ·  {state}", &[("0", format!("{:04x}", d.product_id)), ("state", state.to_string())]),
                    );
                }
            }
            Some(_) => f.info(tr("Paired device"), tr("none reported")),
            None => f.info(tr("Paired device"), "-"),
        }
        if ui.pairing_since.is_some() {
            f.note(tr("Pairing mode is on: switch the mouse off and on (or plug the dongle in next to it). A newly paired mouse shows up above."));
            f.buttons(&[(tr("Cancel pairing"), Id::PairCancel, true)]);
        } else {
            f.buttons(&[
                (tr("Pair a device"), Id::PairStart, true),
                (if ui.confirm_unpair { tr("Yes, unpair") } else { tr("Unpair this mouse") }, Id::Unpair, false),
            ]);
        }
        if let Some(on) = ui.auto_pair {
            f.toggle(tr("Auto-pairing"), tr("Let the dongle pair with a compatible mouse by itself"), on, Id::AutoPair);
        }
        f.note(tr("Same commands as Synapse's device pairing. Unpairing makes the dongle forget the mouse; it stops working until paired again, so use it only to move the mouse to another dongle."));
    }

    f.section_icon(tr("Device"), Some(Icon::Info));
    let model = ui.spec.name.split(" (").next().unwrap_or(&ui.spec.name);
    let link = if ui.wireless { tr("via its wireless dongle") } else { tr("wired") };
    let trust = if ui.spec.verified {
        ""
    } else if ui.cfg.device.allow_unverified.allows(ui.spec.product_id) {
        tr("  ·  unverified, writes allowed on the Devices page")
    } else {
        tr("  ·  unverified: read-only until writes are allowed on the Devices page")
    };
    if ui.spec.is_placeholder() {
        f.info(tr("Mouse"), tr("none opened yet"));
    } else {
        f.info(
            tr("Mouse"),
            &format_message(
                "{model}, {link} (product id 0x{:04x}){trust}",
                &[("model", model.to_string()), ("link", link.to_string()), ("0", format!("{:04x}", ui.spec.product_id)), ("trust", trust.to_string())],
            ),
        );
    }
    f.info(tr("Mouse firmware"), &ui.fw.map(|(a, b)| format!("{a}.{b}")).unwrap_or_else(|| "-".into()));
    if ui.wireless {
        f.info(tr("Dongle firmware"), &ui.dongle_fw.map(|(a, b)| format!("{a}.{b}")).unwrap_or_else(|| "-".into()));
    }
    f.info(tr("Serial"), ui.serial.as_deref().unwrap_or("-"));
    f.info(tr("Config file"), &crate::config_path().to_string_lossy());
    f.info(
        tr("State"),
        if ui.pending {
            tr("changes pending (mouse asleep)")
        } else if ui.asleep {
            tr("mouse asleep")
        } else if ui.battery.is_some() {
            tr("connected")
        } else {
            tr("not connected")
        },
    );
    f.info(tr("Version"), &format!("freenapse {}", crate::VERSION));
    f.info(
        tr("Diagnostics"),
        tr("after a crash, crash.txt in the config file's folder; freenapse --log records every exchange with the mouse in hid.log there"),
    );

    f.section_icon(tr("About"), Some(Icon::Help));
    f.note(tr("freenapse replaces Razer Synapse 4 with two small native programs and no services. Every setting is kept in the mouse's onboard memory, so it stays the same on any computer. The Devices page lists every mouse freenapse knows and how far each one goes."));
    f.link(tr("Supported mice"), "freenapse.app/devices", "https://freenapse.app/devices/", tr("every mouse and how far freenapse goes with it"));
    f.link(tr("Website"), "freenapse.app", "https://freenapse.app", tr("downloads, changelog and guides"));
    f.link(tr("Source code"), "github.com/MatthewSaintBull/freenapse", "https://github.com/MatthewSaintBull/freenapse", "");
    f.info(tr("License"), tr("MIT, by MatthewSaintbull. Not affiliated with Razer Inc."));
    f.note(tr("Esc closes this window; the tray icon stays."));
}

/// Rows an owner has partly tested (reads and some writes), short of verified.
const TESTING: &[u16] = &[0x00B6];

/// How far freenapse goes with one row of the device table.
fn device_status(d: &DeviceSpec) -> Status {
    if d.verified {
        Status::Verified
    } else if TESTING.contains(&d.product_id) {
        Status::Testing
    } else {
        Status::ReadOnly
    }
}

/// One line per model and status: wired and wireless rows of the same mouse
/// share a line when they have the same status. (model, rows)
fn device_models(st: Status) -> Vec<(&'static str, Vec<&'static DeviceSpec>)> {
    let mut out: Vec<(&'static str, Vec<&'static DeviceSpec>)> = Vec::new();
    for d in crate::device::DEVICES.iter().filter(|d| device_status(d) == st) {
        let name: &'static str = match &d.name {
            std::borrow::Cow::Borrowed(s) => s,
            std::borrow::Cow::Owned(_) => continue,
        };
        let model = name.split(" (").next().unwrap_or(name).trim_start_matches("Razer ");
        match out.iter_mut().find(|(m, _)| *m == model) {
            Some((_, rows)) => rows.push(d),
            None => out.push((model, vec![d])),
        }
    }
    out
}

/// "0x00C0 wired, 0x00C1 wireless  ·  35000 DPI  ·  125-8000 Hz  ·  7 buttons"
fn device_note(rows: &[&DeviceSpec]) -> String {
    let ids: Vec<String> = rows.iter().map(|d| format!("0x{:04X} {}", d.product_id, if d.wireless { tr("wireless") } else { tr("wired") })).collect();
    let dpi = rows.iter().map(|d| d.dpi_max).max().unwrap_or(0);
    let hz = rows.iter().flat_map(|d| d.polling_rates.iter().copied()).max().unwrap_or(1000);
    let mut parts = vec![ids.join(", "), format!("{dpi} DPI"), format_message("125-{hz} Hz", &[("hz", format!("{}", hz))])];
    if device_status(rows[0]) != Status::ReadOnly {
        parts.push(format_message("{} buttons", &[("0", format!("{}", rows[0].buttons.len()))]));
    }
    if !rows[0].lighting.is_empty() {
        parts.push(tr("lighting").into());
    }
    if !rows.iter().any(|d| d.battery) {
        parts.push(tr("no battery").into());
    }
    parts.join("  \u{b7}  ")
}

/// The device table: verified, being tested, and known but read-only.
fn devices(ui: &Ui, f: &mut Form) {
    let here = |rows: &[&DeviceSpec]| ui.battery.is_some() && rows.iter().any(|d| d.product_id == ui.spec.product_id);

    f.section_icon(tr("Connected"), Some(Icon::Mouse));
    if ui.battery.is_some() {
        let model = ui.spec.name.split(" (").next().unwrap_or(&ui.spec.name);
        let allowed = ui.cfg.device.allow_unverified.allows(ui.spec.product_id);
        let state = match (ui.spec.verified, allowed) {
            (true, _) => tr("verified, every setting is written"),
            (false, true) => tr("not verified: writes allowed by you, for testing"),
            (false, false) => tr("not verified: read-only"),
        };
        f.info(tr("Mouse"), &format!("{model} (product id 0x{:04x})  \u{b7}  {state}", ui.spec.product_id));
    } else {
        f.info(tr("Mouse"), tr("none connected"));
    }
    // The owner's opt-in, per product id ([device] allow_unverified in the config file).
    if !ui.spec.verified && !ui.spec.is_placeholder() {
        let allowed = ui.cfg.device.allow_unverified.allows(ui.spec.product_id);
        let sub = if allowed {
            tr("On: changes you make here, in the tray and with the CLI are written to this mouse")
        } else {
            tr("Off: freenapse only reads this mouse. Switch on to test writes on it, at your own risk")
        };
        f.toggle(tr("Allow writes to this mouse"), sub, allowed, Id::AllowUnverified);
        f.note(tr("This applies to this model only (its product id); any other unverified mouse stays read-only. After testing, please report what the mouse accepted and refused in a \"New mouse\" issue so it can be marked verified."));
    }

    let groups: [(&str, Icon, Status, &str); 3] = [
        (tr("Verified"), Icon::Check, Status::Verified, tr("Tested write by write on the mouse and read back. freenapse writes to these without asking.")),
        (
            tr("Being tested"),
            Icon::Warning,
            Status::Testing,
            tr("An owner has read back part of the settings. Writes need the owner's opt-in: the switch above with the mouse connected."),
        ),
        (
            tr("Read-only"),
            Icon::Info,
            Status::ReadOnly,
            tr(
                "Product id, polling command and DPI ceiling are known; status and probe work, every write is refused until its owner allows them with the switch above to test the mouse.",
            ),
        ),
    ];
    for (title, icon, st, text) in groups {
        let rows = device_models(st);
        if rows.is_empty() {
            continue;
        }
        f.section_icon(title, Some(icon));
        f.note(text);
        for (model, specs) in &rows {
            let mut note = device_note(specs);
            if here(specs) {
                note.push_str("  \u{b7}  connected");
            }
            f.status(st, model, &note);
        }
    }

    f.section_icon(tr("Any other Razer mouse"), Some(Icon::Help));
    f.note(tr("It opens read-only with the classic polling command and a 30000 DPI ceiling assumed. To add it: run freenapse probe, paste the output into a \"New mouse\" issue on GitHub, then test the writes and send its row of src/device.rs (CONTRIBUTING.md has the steps)."));
    f.link(tr("Same list online"), "freenapse.app/devices", "https://freenapse.app/devices/", "");
    f.link(tr("New mouse issue"), "github.com/MatthewSaintBull/freenapse/issues", "https://github.com/MatthewSaintBull/freenapse/issues/new/choose", "");
}

/// Feature status and release roadmap (same content as ROADMAP.md).
fn roadmap(f: &mut Form) {
    use Status::*;
    f.section_icon(tr("Feature status"), Some(Icon::Flag));
    f.note(tr("What freenapse does today compared with Razer Synapse 4. Done is verified on the mouse; Partial works with limits; Planned is on the list; No is out of scope."));

    f.section(tr("Performance"));
    f.status(Done, tr("DPI stages and active stage"), tr("up to 5 stages, CLI, config and this window"));
    f.status(Done, tr("Live DPI"), tr("from 100 up to the mouse's maximum (20000 to 45000 by model), 1 DPI steps"));
    f.status(Done, tr("Independent X/Y DPI"), tr("CLI, config (y_stages) and the X/Y toggle above"));
    f.status(Done, tr("Polling rate 125..8000 Hz"), tr("8000 needs the HyperPolling dongle"));
    f.status(Done, tr("In-game polling rate"), tr("while a game with a profile is in the foreground"));
    f.status(Done, tr("Sensor rotation"), tr("angle tune -30..30 degrees"));
    f.status(Done, tr("Dynamic Sensitivity"), tr("Classic / Natural / Jump presets and a custom curve editor, stored onboard"));
    f.status(Never, tr("Sensitivity Matcher"), tr("software-only Synapse helper; set the DPI you want"));

    f.section(tr("Calibration"));
    f.status(Done, tr("Smart Tracking 1/2/3 mm"), "");
    f.status(
        Done,
        tr("Asymmetric cut-off"),
        tr("lift-off 2..26 and landing 1..25, written in the same sequence Synapse uses; mice with the Focus Pro tracking page"),
    );
    f.status(
        Never,
        tr("Surface calibration, mouse-mat presets"),
        tr("only tried on the Viper V3 Pro, where Synapse offers none and the firmware refuses the commands"),
    );
    f.status(Partial, tr("Read back current calibration"), tr("the asymmetric levels cannot be read, so \"Keep current\" leaves them as they are"));

    f.section(tr("Power"));
    f.status(Done, tr("Battery level and charging"), tr("tray icon, window header, CLI"));
    f.status(Done, tr("Low battery notification"), tr("threshold in config and window"));
    f.status(Done, tr("Idle sleep timer"), tr("1..15 minutes"));
    f.status(Done, tr("Low power mode threshold"), tr("5..100 %; the firmware ignores it at 2000 Hz and above, like Synapse"));
    f.status(Done, tr("Dongle LED mode"), tr("HyperPolling dongle"));

    f.section(tr("Customize"));
    f.status(Done, tr("Button remapping"), tr("every button of the mouse's layout, normal and Hypershift layer, onboard"));
    f.status(Done, tr("Button functions"), tr("mouse, keyboard with modifiers, media, DPI stage / cycle, Hypershift, disabled"));
    f.status(Done, tr("Double-click, turbo, system keys"), tr("double click, turbo with a repeat rate, sleep / power / wake"));
    f.status(
        Partial,
        tr("Profile switch button"),
        tr("the profile functions can be bound to any button; they only do something on a mouse that holds several onboard profiles"),
    );
    f.status(Done, tr("Macros"), tr("record here or write steps in the config; once / N times / held / toggle / sequence. Stored onboard when the mouse has macro memory, otherwise played by the tray app, like Synapse does"));
    f.status(
        Done,
        tr("Program and Text buttons"),
        tr("start a program or open a file / URL, type a text; played by the tray app like macros. Windows shortcuts are plain Keyboard keys (win+d)"),
    );

    f.section(tr("App and device"));
    f.status(Done, tr("Settings window, immediate apply"), tr("pending while the mouse sleeps, written when it wakes"));
    f.status(Done, tr("Tray icon"), tr("battery, DPI stage, polling rate menu"));
    f.status(Done, tr("Config file, import, re-apply"), "%APPDATA%\\freenapse\\config.toml");
    f.status(Done, tr("Start at login"), tr("registry Run key"));
    f.status(Done, tr("Firmware and serial numbers"), tr("mouse and dongle"));
    f.status(Done, tr("Onboard profile selection"), tr("config, CLI and the gear page; a mouse that reports one profile accepts only 1"));
    f.status(Done, tr("Per-game profiles"), tr("DPI stage, polling rate and button layout per game, switched by the tray app"));
    f.status(Done, tr("Game library"), tr("Steam, Epic, GOG, EA app, Battle.net, Riot, Ubisoft, Rockstar, Xbox; any other program by file dialog"));
    f.status(Done, tr("Dongle pairing"), tr("pair, cancel, unpair and auto-pairing from the gear page and the CLI"));
    f.status(Todo, "Bluetooth", tr("no verified mouse uses it yet; kept for the ones that do"));
    f.status(Partial, tr("Other Razer mice"), tr("a device table decides what each model accepts: verified, being tested or read-only, see the Devices page"));
    f.status(Never, tr("Firmware update"), tr("use Razer's updater once if you need it"));
    f.status(Partial, tr("Chroma lighting"), tr("off, static, breathing and spectrum per zone on mice with LEDs (Basilisk V2); no wave or per-key frames"));
    f.status(Never, tr("Account, cloud"), tr("telemetry too; by design"));

    f.section_icon(tr("Next release: done"), Some(Icon::Checklist));
    f.bullet(ACCENT, tr("Macros: record on the Customize tab (keys, mouse buttons, wheel, delays) and bind with the five playback options. On a mouse without macro memory the tray app plays them from an F13..F24 key, as Synapse does; verified: slot key read back from the mouse, key press played the macro."));
    f.bullet(ACCENT, tr("Per-game profiles: DPI stage, polling rate and a button layout per program; verified: polling and buttons switched 2 s after Notepad took the foreground and came back after it closed."));
    f.bullet(ACCENT, tr("Dongle pairing: pair, cancel, unpair on the gear page and in the CLI; verified: paired list, pairing mode start and cancel (unpair not run on purpose; auto-pairing not supported by this dongle)."));

    f.section(tr("Previous release"));
    f.bullet(MUTED, tr("Double-click, turbo and system keys; Dynamic Sensitivity with a curve editor; independent X/Y DPI; onboard profile selection; Calibration tab rebuilt on Synapse's engine for the Focus Pro tracking page."));

    f.section_icon(tr("Later"), Some(Icon::Checklist));
    f.bullet(BLUE, tr("Program and Text buttons: start a program or type a text with a button; the tray app plays them like macros. Hot-plug and wake-up reconnect, the config file re-applied when edited, and a once-a-day update notice."));
    f.bullet(BLUE, tr("A product table so other Razer mice sharing this protocol can be added without code changes."));
    f.bullet(BLUE, tr("Single-file signed download."));
    f.bullet(MUTED, tr("Bluetooth connection support for mice that have it."));

    f.section(tr("Not planned"));
    f.note(tr("Razer account, cloud profile sync, telemetry, firmware updates and Sensitivity Matcher. The point of freenapse is to do without them."));
}

// ----------------------------------------------------------------------
// Mouse illustration (top view) with clickable button areas.
// ----------------------------------------------------------------------

/// Geometry of the drawing in logical units relative to the art box.
struct MouseGeom {
    cx: i32,
    top: i32,
    w: i32,
    h: i32,
}

fn geom(x: i32, y: i32, w: i32, h: i32) -> MouseGeom {
    let mh = (h - 20).min(300);
    let mw = (mh * 62 / 100).min(w - 140);
    MouseGeom { cx: x + w / 2 + 20, top: y + (h - mh) / 2, w: mw, h: mh }
}

/// Clickable regions (button index → scaled rect), computed with the same geometry as the drawing.
fn mouse_regions(f: &Form, x: i32, y: i32, w: i32, h: i32, buttons: &[crate::device::PhysicalButton]) -> Vec<(usize, RECT)> {
    let g = geom(x, y, w, h);
    let s = |v: i32| f.s(v);
    let l = g.cx - g.w / 2;
    let split = g.top + g.h * 42 / 100;
    let wheel_w = g.w / 6;
    let wheel_h = g.h / 7;
    let wheel_y = g.top + g.h * 12 / 100;
    let r = |x: i32, y: i32, w: i32, h: i32| RECT { left: s(x), top: s(y), right: s(x + w), bottom: s(y + h) };
    let mut v: Vec<(usize, RECT)> = extra_shapes(&g, buttons)
        .into_iter()
        .filter_map(|(name, (ex, ey, ew, eh))| buttons.iter().position(|b| b.name == name).map(|i| (i, r(ex, ey, ew, eh))))
        .collect();
    v.extend([(0, r(l, g.top, g.w / 2, split - g.top)), (1, r(g.cx, g.top, g.w / 2, split - g.top)), (2, r(g.cx - wheel_w / 2, wheel_y, wheel_w, wheel_h))]);
    // The two left side buttons, on the mice that have them.
    let (back, forward) = side_buttons(buttons);
    v.extend(back.map(|i| (i, r(l - 14, g.top + g.h * 48 / 100, 20, g.h * 12 / 100))));
    v.extend(forward.map(|i| (i, r(l - 14, g.top + g.h * 34 / 100, 20, g.h * 12 / 100))));
    // The wheel's two directions, on the mice that let them be assigned.
    let (up, down) = wheel_buttons(buttons);
    v.extend(up.map(|i| (i, r(g.cx - wheel_w / 2 - 4, wheel_y - 18, wheel_w + 8, 18))));
    v.extend(down.map(|i| (i, r(g.cx - wheel_w / 2 - 4, wheel_y + wheel_h, wheel_w + 8, 18))));
    v
}

/// The indices of scroll up and scroll down in a mouse's button list, when it has them.
fn wheel_buttons(buttons: &[crate::device::PhysicalButton]) -> (Option<usize>, Option<usize>) {
    let at = |name: &str| buttons.iter().position(|b| b.name == name);
    (at("scroll-up"), at("scroll-down"))
}

/// The indices of back and forward in a mouse's button list, when it has them
/// (a mouse with a thumb grid has neither).
fn side_buttons(buttons: &[crate::device::PhysicalButton]) -> (Option<usize>, Option<usize>) {
    let at = |name: &str| buttons.iter().position(|b| b.name == name);
    (at("back"), at("forward"))
}

/// Where the buttons beyond the seven clicks sit on the drawing, in unscaled
/// coordinates: the DPI button (or the Basilisk's DPI up and down) behind the
/// wheel, the tilts on either side of it, the clutch on the side below the
/// side buttons. On some mice (the Viper V3 Pro) the DPI button is really
/// underneath; the drawing puts it where a hand would look for it.
/// (x, y, w, h)
type Area = (i32, i32, i32, i32);

fn extra_shapes(g: &MouseGeom, buttons: &[crate::device::PhysicalButton]) -> Vec<(&'static str, Area)> {
    // A scroll-mode button sits right behind the wheel and pushes the DPI button back.
    let dpi_at = if buttons.iter().any(|b| b.name == "scroll-mode") { 37 } else { 32 };
    let l = g.cx - g.w / 2;
    let wheel_w = g.w / 6;
    let wheel_h = g.h / 7;
    let wheel_y = g.top + g.h * 12 / 100;
    let dpi_w = wheel_w - 6;
    let dpi_h = g.h * 4 / 100;
    // A thumb grid, drawn beside the left flank as that flank shows it: rows of three,
    // the first key at the top front.
    let (key_w, key_h, gap) = (18, g.h * 8 / 100, 2);
    let grid_x = l - 10 - 3 * key_w - 2 * gap;
    let grid_y = g.top + g.h * 44 / 100;
    let grid = buttons.iter().filter(|b| b.name.starts_with("side-")).enumerate().map(|(k, b)| {
        let (col, row) = ((k % 3) as i32, (k / 3) as i32);
        (b.name, (grid_x + col * (key_w + gap), grid_y + row * (key_h + gap), key_w, key_h))
    });
    // Beside a thumb grid (the Naga V2 HyperSpeed) the two DPI buttons sit on the outer edge
    // of the left click, the front one first; elsewhere they are behind the wheel.
    let edge = buttons.iter().any(|b| b.name == "side-1");
    let (edge_x, edge_w, edge_h) = (l + g.w * 7 / 100, 9, g.h * 9 / 100);
    let dpi_up = if edge { (edge_x, g.top + g.h * 17 / 100, edge_w, edge_h) } else { (g.cx - dpi_w / 2, g.top + g.h * 32 / 100, dpi_w, dpi_h) };
    let dpi_down = if edge { (edge_x, g.top + g.h * 28 / 100, edge_w, edge_h) } else { (g.cx - dpi_w / 2, g.top + g.h * 37 / 100, dpi_w, dpi_h) };
    let mut shapes = vec![
        ("tilt-left", (g.cx - wheel_w / 2 - 14, wheel_y + wheel_h / 4, 10, wheel_h / 2)),
        ("tilt-right", (g.cx + wheel_w / 2 + 4, wheel_y + wheel_h / 4, 10, wheel_h / 2)),
        ("scroll-mode", (g.cx - dpi_w / 2, g.top + g.h * 32 / 100, dpi_w, dpi_h)),
        ("dpi", (g.cx - dpi_w / 2, g.top + g.h * dpi_at / 100, dpi_w, dpi_h)),
        ("dpi-up", dpi_up),
        ("dpi-down", dpi_down),
        ("clutch", (l - 12, g.top + g.h * 62 / 100, 16, g.h * 8 / 100)),
        // The right flank of a symmetrical mouse: the mirror image of the two left side buttons.
        ("right-front", (g.cx + g.w / 2 - 6, g.top + g.h * 34 / 100, 16, g.h * 12 / 100)),
        ("right-rear", (g.cx + g.w / 2 - 6, g.top + g.h * 48 / 100, 16, g.h * 12 / 100)),
    ];
    shapes.extend(grid);
    shapes
}

pub unsafe fn draw_mouse(ui: &Ui, dc: HDC, r: &RECT, highlight: usize, regions: &[(usize, RECT)]) {
    let _ = regions;
    draw_mouse_art(ui.scale, ui.buttons(), ui.fonts(), dc, r, highlight);
}

/// The drawing itself, for the buttons of one mouse: no window needed, so a test can render it.
unsafe fn draw_mouse_art(scale: f32, buttons: &[PhysicalButton], fonts: &Fonts, dc: HDC, r: &RECT, highlight: usize) {
    let s = |v: i32| (v as f32 * scale).round() as i32;
    // Work in device pixels: regions already are; rebuild the geometry from the rect.
    let (x, y, w, h) = ((r.left as f32 / scale) as i32, 0, ((r.right - r.left) as f32 / scale) as i32, ((r.bottom - r.top) as f32 / scale) as i32);
    let g = geom(x, y, w, h);
    let oy = r.top; // device offset for the top of the art box
    let dx = |v: i32| s(v);
    let dy = |v: i32| s(v) + oy;

    let l = g.cx - g.w / 2;
    let rt = g.cx + g.w / 2;
    let split = g.top + g.h * 42 / 100;
    let body = RECT { left: dx(l), top: dy(g.top), right: dx(rt), bottom: dy(g.top + g.h) };
    let hl = |i: usize| if highlight == i { (ACCENT_HI, ACCENT) } else { (rgb(0x46, 0x47, 0x4b), rgb(0x34, 0x35, 0x38)) };

    // Body silhouette (rounded, lit from the top), then the two main buttons on top of it.
    shadow(dc, &body, s(g.w / 2), 4);
    clip_round(dc, &body, s(g.w / 2), || vgradient(dc, &body, rgb(0x3a, 0x3b, 0x3e), rgb(0x24, 0x25, 0x27)));
    let btn = |i: usize| -> RECT {
        if i == 0 {
            RECT { left: dx(l), top: dy(g.top), right: dx(g.cx), bottom: dy(split) }
        } else {
            RECT { left: dx(g.cx), top: dy(g.top), right: dx(rt), bottom: dy(split) }
        }
    };
    // Clip the button fills to the body outline.
    let rgn = windows_sys::Win32::Graphics::Gdi::CreateRoundRectRgn(body.left, body.top, body.right + 1, body.bottom + 1, s(g.w), s(g.w));
    windows_sys::Win32::Graphics::Gdi::SelectClipRgn(dc, rgn);
    for i in 0..2 {
        let (top, bot) = hl(i);
        vgradient(dc, &btn(i), top, bot);
    }
    // Light from the top left.
    reflection(dc, &body, 34);
    windows_sys::Win32::Graphics::Gdi::SelectClipRgn(dc, 0);
    windows_sys::Win32::Graphics::Gdi::DeleteObject(rgn);
    round(dc, &body, s(g.w / 2), None, Some((rgb(0x5a, 0x5b, 0x5e), s(2))));
    polyline(dc, &[POINT { x: dx(g.cx), y: dy(g.top + 6) }, POINT { x: dx(g.cx), y: dy(split) }], BG, s(2));
    polyline(dc, &[POINT { x: dx(l + 2), y: dy(split) }, POINT { x: dx(rt - 2), y: dy(split) }], BG, s(2));

    // Scroll wheel and the scroll up/down arrows.
    let wheel_w = g.w / 6;
    let wheel_h = g.h / 7;
    let wheel_y = g.top + g.h * 12 / 100;
    let wheel = RECT { left: dx(g.cx - wheel_w / 2), top: dy(wheel_y), right: dx(g.cx + wheel_w / 2), bottom: dy(wheel_y + wheel_h) };
    let (wt, wb) = hl(2);
    clip_round(dc, &wheel, s(wheel_w / 2), || vgradient(dc, &wheel, wt, wb));
    round(dc, &wheel, s(wheel_w / 2), None, Some((BG, s(2))));
    let arrow = |up: bool, col: u32| {
        let cx = dx(g.cx);
        let (y0, y1) = if up { (dy(wheel_y - 6), dy(wheel_y - 14)) } else { (dy(wheel_y + wheel_h + 6), dy(wheel_y + wheel_h + 14)) };
        polygon(dc, &[POINT { x: cx - s(6), y: y0 }, POINT { x: cx + s(6), y: y0 }, POINT { x: cx, y: y1 }], Some(col), None);
    };
    let (scroll_up, scroll_down) = wheel_buttons(buttons);
    if let Some(i) = scroll_up {
        arrow(true, if highlight == i { ACCENT } else { rgb(0x66, 0x66, 0x66) });
    }
    if let Some(i) = scroll_down {
        arrow(false, if highlight == i { ACCENT } else { rgb(0x66, 0x66, 0x66) });
    }

    // Side buttons (left side of the mouse): forward above back.
    let (back, forward) = side_buttons(buttons);
    for (i, frac) in [(forward, 34), (back, 48)] {
        let Some(i) = i else { continue };
        let sb = RECT { left: dx(l - 10), top: dy(g.top + g.h * frac / 100), right: dx(l + 6), bottom: dy(g.top + g.h * (frac + 12) / 100) };
        let (st, sbt) = hl(i);
        clip_round(dc, &sb, s(4), || vgradient(dc, &sb, st, sbt));
        round(dc, &sb, s(4), None, Some((BG, s(2))));
    }

    // Buttons only some mice have, drawn where the open mouse has them.
    for (name, (ex, ey, ew, eh)) in extra_shapes(&g, buttons) {
        let Some(i) = buttons.iter().position(|b| b.name == name) else { continue };
        let rr = RECT { left: dx(ex), top: dy(ey), right: dx(ex + ew), bottom: dy(ey + eh) };
        let (t, b) = hl(i);
        // The right-flank buttons are drawn like the left side buttons they mirror.
        let (radius, pen) = if name.starts_with("right-") { (4, 2) } else { (3, 1) };
        clip_round(dc, &rr, s(radius), || vgradient(dc, &rr, t, b));
        round(dc, &rr, s(radius), None, Some((BG, s(pen))));
        // A grid key carries its number.
        if let Some(n) = name.strip_prefix("side-") {
            text(dc, &rr, n, fonts.small, if highlight == i { ON_ACCENT } else { MUTED }, DT_MID);
        }
    }

    // Callout labels with leader lines.
    let label = |i: usize, text_: &str, anchor: POINT, left_side: bool| {
        let col = if highlight == i { ACCENT } else { MUTED };
        let tw = text_width(dc, fonts.small, text_);
        let lx = if left_side { anchor.x - s(26) - tw } else { anchor.x + s(26) };
        let end = POINT { x: if left_side { anchor.x - s(22) } else { anchor.x + s(22) }, y: anchor.y };
        polyline(dc, &[anchor, end], col, s(1));
        circle(dc, anchor.x, anchor.y, s(3), Some(col), None);
        let width = (tw + s(4)).min((r.right - lx - s(4)).max(s(20)));
        let wraps = tw > width;
        let (height, flags) = if wraps { (s(36), DT_LEFT_ | DT_WORDBREAK_ | DT_NOPREFIX_) } else { (s(18), DT_ROW) };
        text(dc, &rect(lx, anchor.y - height / 2, width, height), text_, fonts.small, col, flags);
    };
    // Left side: the left button and the two side buttons. Right side: wheel and right button.
    label(0, tr("Left click"), POINT { x: dx(l + 4), y: dy(g.top + g.h * 24 / 100) }, true);
    if let Some(i) = forward {
        label(i, tr("Forward"), POINT { x: dx(l - 4), y: dy(g.top + g.h * 40 / 100) }, true);
    }
    if let Some(i) = back {
        label(i, tr("Back"), POINT { x: dx(l - 4), y: dy(g.top + g.h * 54 / 100) }, true);
    }
    if let Some(i) = scroll_up {
        label(i, tr("Scroll up"), POINT { x: dx(g.cx + 6), y: dy(wheel_y - 10) }, false);
    }
    label(2, tr("Middle click"), POINT { x: dx(g.cx + wheel_w / 2), y: dy(wheel_y + wheel_h / 2) }, false);
    if let Some(i) = scroll_down {
        label(i, tr("Scroll down"), POINT { x: dx(g.cx + 6), y: dy(wheel_y + wheel_h + 10) }, false);
    }
    // With buttons on the right flank the right click's label moves up, level with the left click's,
    // and the flank's labels mirror Forward and Back.
    let flank = buttons.iter().any(|b| b.name == "right-front" || b.name == "right-rear");
    label(1, tr("Right click"), POINT { x: dx(rt - 6), y: dy(g.top + g.h * if flank { 24 } else { 38 } / 100) }, false);
    for (name, text_, frac) in [("right-front", tr("Right front"), 40), ("right-rear", tr("Right rear"), 54)] {
        if let Some(i) = buttons.iter().position(|b| b.name == name) {
            label(i, text_, POINT { x: dx(rt + 4), y: dy(g.top + g.h * frac / 100) }, false);
        }
    }
}

#[cfg(test)]
pub(super) fn dynamic_translation_keys() -> Vec<(&'static str, Vec<&'static str>)> {
    vec![
        ("CATEGORIES", CATEGORIES.to_vec()),
        ("PLAYBACKS", PLAYBACKS.to_vec()),
        ("LIGHT_COLORS", LIGHT_COLORS.map(|(label, _)| label).to_vec()),
        ("CURVE_MODES", CURVE_MODES.map(|mode| mode.label()).to_vec()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{BASILISK_V2_BUTTONS, BASILISK_V3_BUTTONS, BUTTONS, NAGA_V2_HYPERSPEED_BUTTONS, VIPER_V2_PRO_BUTTONS};

    #[test]
    fn a_default_is_named_after_the_mouse_that_has_the_button() {
        let label = |own: &str, buttons: &[PhysicalButton]| pretty_spec(None, own, buttons, &[]);
        assert_eq!(label("left", BUTTONS), "Left click (default)");
        assert_eq!(label("dpi", BUTTONS), "DPI cycle (default)");
        // The Basilisk V3 (issue 5): functions without a config value still get one name.
        assert_eq!(label("dpi", BASILISK_V3_BUTTONS), "DPI cycle (default)");
        assert_eq!(label("scroll-mode", BASILISK_V3_BUTTONS), "Scroll mode (default)");
        assert_eq!(label("tilt-left", BASILISK_V3_BUTTONS), "Scroll left (default)");
        assert_eq!(label("tilt-right", BASILISK_V3_BUTTONS), "Scroll right (default)");
        assert_eq!(label("clutch", BASILISK_V3_BUTTONS), "Sensitivity clutch 400 DPI (default)");
        assert_eq!(label("clutch", BASILISK_V2_BUTTONS), "Sensitivity clutch 788 DPI (default)");
        assert_eq!(pretty_spec(Some("disabled"), "dpi", BASILISK_V3_BUTTONS, &[]), "Disabled");
        // The Naga V2 HyperSpeed (issue 12): the grid types 1 to 9, 0, - and =.
        assert_eq!(pretty_button("side-12"), "Side button 12");
        assert_eq!(label("side-1", NAGA_V2_HYPERSPEED_BUTTONS), "Key: 1 (default)");
        assert_eq!(label("side-12", NAGA_V2_HYPERSPEED_BUTTONS), "Key: = (default)");
        assert_eq!(label("dpi-up", NAGA_V2_HYPERSPEED_BUTTONS), "DPI cycle up (default)");
        assert_eq!(label("tilt-left", NAGA_V2_HYPERSPEED_BUTTONS), "Scroll left (default)");
    }

    #[test]
    fn the_drawing_follows_the_buttons_a_mouse_has() {
        let g = geom(0, 0, 600, 346);
        // Back and forward where a mouse has them, by name and not by position in the list.
        assert_eq!(side_buttons(BUTTONS), (Some(3), Some(4)));
        assert_eq!(side_buttons(VIPER_V2_PRO_BUTTONS), (Some(3), Some(4)));
        assert_eq!(side_buttons(NAGA_V2_HYPERSPEED_BUTTONS), (None, None));
        assert!(extra_shapes(&g, BUTTONS).iter().all(|(n, _)| !n.starts_with("side-")));
        // The grid: twelve keys in rows of three, left of the body, none overlapping.
        let shapes = extra_shapes(&g, NAGA_V2_HYPERSPEED_BUTTONS);
        let keys: Vec<_> = shapes.iter().filter(|(n, _)| n.starts_with("side-")).collect();
        assert_eq!(keys.len(), 12);
        let body_left = g.cx - g.w / 2;
        for (i, (name, (x, y, w, h))) in keys.iter().enumerate() {
            assert!(*x >= 0 && x + w < body_left && y + h <= g.top + g.h, "{name}");
            for (_, (ox, oy, ow, oh)) in &keys[..i] {
                assert!(x + w <= *ox || ox + ow <= *x || y + h <= *oy || oy + oh <= *y, "{name} overlaps");
            }
        }
        // The two DPI buttons: on the left click's outer edge, the front one first; behind
        // the wheel on a mouse without a grid.
        let at = |list, name: &str| extra_shapes(&g, list).into_iter().find(|(n, _)| *n == name).unwrap().1;
        let (up, down) = (at(NAGA_V2_HYPERSPEED_BUTTONS, "dpi-up"), at(NAGA_V2_HYPERSPEED_BUTTONS, "dpi-down"));
        assert!(up.0 > body_left && up.0 + up.2 < g.cx - g.w / 6 && up.0 == down.0);
        assert!(up.1 + up.3 <= down.1 && down.1 + down.3 < g.top + g.h * 42 / 100);
        let behind = at(crate::device::BASILISK_V2_BUTTONS, "dpi-up");
        assert!(behind.0 < g.cx && behind.0 + behind.2 > g.cx);
        assert_eq!(pretty_spec(Some("key:kp-enter"), "side-4", NAGA_V2_HYPERSPEED_BUTTONS, &[]), "Key: Numpad enter");
        assert_eq!(pretty_spec(Some("raw:02020091000000"), "side-4", NAGA_V2_HYPERSPEED_BUTTONS, &[]), "Unnamed function (02020091000000)");
        assert_eq!((keys[0].0, keys[3].0), ("side-1", "side-4"));
        assert!(keys[1].1.0 > keys[0].1.0 && keys[3].1.1 > keys[0].1.1 && keys[3].1.0 == keys[0].1.0);
    }

    /// Renders the drawing of a few mice to BMP files in the folder `FREENAPSE_ART_OUT` names,
    /// to look at it without the mouse: `cargo test art_to_files -- --ignored`.
    #[test]
    #[ignore]
    fn art_to_files() {
        use windows_sys::Win32::Graphics::Gdi::{
            BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GdiFlush, SelectObject,
        };
        let Some(dir) = std::env::var_os("FREENAPSE_ART_OUT").map(std::path::PathBuf::from) else { return };
        let scale = 1.5f32;
        let (w, h) = (1000i32, 520i32);
        let naga = NAGA_V2_HYPERSPEED_BUTTONS;
        let at = |list: &[PhysicalButton], name: &str| list.iter().position(|b| b.name == name).unwrap();
        let shots: [(&str, &[PhysicalButton], usize); 4] = [
            ("naga-side5", naga, at(naga, "side-5")),
            ("naga-left", naga, 0),
            ("common-back", BUTTONS, 3),
            ("basilisk-v3-clutch", BASILISK_V3_BUTTONS, at(BASILISK_V3_BUTTONS, "clutch")),
        ];
        unsafe {
            let fonts = Fonts::new(scale);
            for (name, buttons, highlight) in shots {
                let mut bi: BITMAPINFO = std::mem::zeroed();
                bi.bmiHeader =
                    BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, ..std::mem::zeroed() };
                let mut bits: *mut core::ffi::c_void = std::ptr::null_mut();
                let dc = CreateCompatibleDC(0);
                let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, 0, 0);
                let old = SelectObject(dc, bmp);
                let r = rect(0, 0, w, h);
                fill(dc, &r, PANEL);
                draw_mouse_art(scale, buttons, &fonts, dc, &r, highlight);
                GdiFlush();
                let px = std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize);
                let mut file = Vec::with_capacity(54 + px.len());
                file.extend_from_slice(b"BM");
                file.extend_from_slice(&(54 + px.len() as u32).to_le_bytes());
                file.extend_from_slice(&[0; 4]);
                file.extend_from_slice(&54u32.to_le_bytes());
                file.extend_from_slice(&40u32.to_le_bytes());
                file.extend_from_slice(&w.to_le_bytes());
                file.extend_from_slice(&(-h).to_le_bytes());
                file.extend_from_slice(&1u16.to_le_bytes());
                file.extend_from_slice(&32u16.to_le_bytes());
                file.extend_from_slice(&[0; 24]);
                file.extend_from_slice(px);
                std::fs::write(dir.join(format!("{name}.bmp")), file).unwrap();
                SelectObject(dc, old);
                DeleteObject(bmp);
                DeleteDC(dc);
            }
            fonts.free();
        }
    }
}
