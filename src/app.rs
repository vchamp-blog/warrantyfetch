//! WarrantyFetch user interface.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

use egui::{
    Align, Button, Color32, CornerRadius, Frame, Id, Key, Layout, Margin, RichText, Sense, Stroke, TextEdit,
    TextStyle, Ui, Vec2,
};
use egui_extras::{Column, TableBuilder};
use log::{error, info, warn};
use secrecy::{ExposeSecret, SecretString};
use zeroize::Zeroize;

use crate::dell::{Credentials, DellClient};
use crate::model::{Bucket, WarrantyRecord, WarrantyStatus};
use crate::parse::parse_tags;
use crate::theme::{self, Palette};
use crate::{config, creds, export};

pub const APP_NAME: &str = "WarrantyFetch";
/// Hover/open fill for header menu buttons in light mode (header is dark).
const MENU_HIGHLIGHT_LIGHT: Color32 = Color32::from_rgb(0x4D, 0x4D, 0x4D);
pub const WEBSITE_URL: &str = "https://vchamp.net/?utm_source=Github&utm_medium=Referral&utm_campaign=warrantyfetch&utm_content=Repository";
pub const REPO_URL: &str = "https://github.com/vchamp-blog/warrantyfetch";
pub const APP_TAGLINE: &str = "Warranty and service-level lookup for Dell assets";
const MAX_IMPORT_BYTES: u64 = 10 * 1024 * 1024;

enum WorkerMsg {
    Lookup { requested: usize, result: Result<Vec<WarrantyRecord>, String> },
    Test(Result<(), String>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SortCol {
    Tag,
    Model,
    Status,
    Start,
    End,
    Days,
    Level,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Notice {
    Info,
    Success,
    Warn,
    Error,
}

#[derive(Default)]
struct SettingsForm {
    open: bool,
    client_id: String,
    secret: String,
    show_secret: bool,
    message: Option<(Notice, String)>,
}

impl SettingsForm {
    fn wipe(&mut self) {
        self.secret.zeroize();
        self.client_id.zeroize();
        self.show_secret = false;
        self.message = None;
    }
}

pub struct WarrantyFetchApp {
    prefs: config::Prefs,
    palette: Palette,
    creds: Option<Credentials>,
    keychain_ok: bool,
    client: Arc<Mutex<Option<DellClient>>>,
    tx: Sender<WorkerMsg>,
    rx: Receiver<WorkerMsg>,
    busy: Option<String>,

    input: String,
    records: Vec<WarrantyRecord>,
    next_id: u64,
    filter_text: String,
    filter_bucket: Option<Bucket>,
    sort: (SortCol, bool),

    status: Option<(Notice, String)>,
    settings: SettingsForm,
    about_open: bool,
    confirm_clear: bool,
    raw_view: Option<(String, String)>,
    /// Record ids whose service-level rows are expanded.
    expanded: std::collections::HashSet<u64>,
    logo: egui::TextureHandle,
    log_path: Option<PathBuf>,
}

impl WarrantyFetchApp {
    pub fn new(cc: &eframe::CreationContext<'_>, log_path: Option<PathBuf>) -> Self {
        let prefs = config::load();
        crate::logging::set_debug(prefs.debug_logging || cfg!(debug_assertions));
        let palette = theme::palette(prefs.dark_mode);
        theme::apply(&cc.egui_ctx, &palette);
        let creds = creds::load();
        let (tx, rx) = channel();
        let status = if creds.is_none() {
            Some((Notice::Info, "Welcome. Add your Dell API Client ID and Secret in Settings to get started.".into()))
        } else {
            Some((Notice::Info, "Ready.".into()))
        };
        #[allow(unused_mut)]
        let mut app = Self {
            prefs,
            palette,
            creds,
            keychain_ok: true,
            client: Arc::new(Mutex::new(None)),
            tx,
            rx,
            busy: None,
            input: String::new(),
            records: Vec::new(),
            next_id: 1,
            filter_text: String::new(),
            filter_bucket: None,
            sort: (SortCol::End, true),
            status,
            settings: SettingsForm::default(),
            about_open: false,
            confirm_clear: false,
            raw_view: None,
            expanded: Default::default(),
            logo: load_logo(&cc.egui_ctx),
            log_path,
        };
        #[cfg(debug_assertions)]
        if std::env::var_os("WARRANTYFETCH_DEMO").is_some() {
            app.load_demo();
            theme::apply(&cc.egui_ctx, &app.palette);
        }
        app
    }

    /// Debug builds only: sample rows for UI screenshots (`WARRANTYFETCH_DEMO=1`).
    #[cfg(debug_assertions)]
    fn load_demo(&mut self) {
        use chrono::Duration;
        let t = WarrantyRecord::today();
        let rows = [
            ("7XK2Q93", "PowerEdge R760", -1100, 700, "ProSupport Plus 4HR Mission Critical"),
            ("4BJ8LM2", "PowerEdge R750xs", -900, 45, "ProSupport Next Business Day"),
            ("HZ1R0C3", "PowerEdge R740", -1900, -60, "ProSupport 4HR Mission Critical"),
            ("9QW3T72", "Precision 7680", -300, 795, "ProSupport Plus for Client"),
            ("2MN7P41", "PowerEdge R650", -1400, 12, "Basic Hardware Service"),
            ("C8D4J11", "Latitude 7440", -800, -5, "ProSupport Next Business Day Onsite"),
        ];
        for (tag, model, s, e, lvl) in rows {
            self.records.push(WarrantyRecord {
                id: self.next_id,
                service_tag: tag.into(),
                model: model.into(),
                start_date: Some(t + Duration::days(s)),
                end_date: Some(t + Duration::days(e)),
                service_level: lvl.into(),
                entitlements: {
                    let mk = |code: &str, desc: &str, kind: &str, a: i64, b: i64| crate::model::Entitlement {
                        code: code.into(),
                        description: desc.into(),
                        kind: kind.into(),
                        start_date: Some(t + Duration::days(a)),
                        end_date: Some(t + Duration::days(b)),
                        periods: Vec::new(),
                    };
                    let main_code = if lvl.contains("Plus") { "P+" } else if lvl.contains("4HR") { "S9" } else { "ND" };
                    let split = s + 1 + 1095;
                    let mut v = if e > split {
                        vec![mk(main_code, lvl, "INITIAL", s + 1, split - 1), mk(main_code, lvl, "EXTENDED", split, e)]
                    } else {
                        vec![mk(main_code, lvl, "INITIAL", s + 1, e)]
                    };
                    v.extend([
                        mk("ON", "Onsite Diagnosis Service", "INITIAL", s, (s + 365).min(e)),
                        mk("KK", "Keep Your Hard Drive Service", "EXTENDED", s + 1, e),
                    ]);
                    if model.starts_with("PowerEdge") {
                        v.push(mk("PROSUPIT", "ProSupport 24x7 Technical Support", "EXTENDED", s + 1, e));
                    }
                    v
                },
                primary: None,
                ship_date: Some(t + Duration::days(s - 3)),
                country: "US".into(),
                error: None,
                raw_json: Some(format!(
                    "{{\n  \"serviceTag\": \"{tag}\",\n  \"productLineDescription\": \"{}\",\n  \"invalid\": false,\n  \"countryCode\": \"US\",\n  \"entitlements\": [\n    {{\n      \"serviceLevelDescription\": \"{lvl}\",\n      \"startDate\": \"{}T05:00:00Z\",\n      \"endDate\": \"{}T04:59:59.999Z\",\n      \"entitlementType\": \"INITIAL\"\n    }}\n  ]\n}}",
                    model.to_uppercase(),
                    t + Duration::days(s),
                    t + Duration::days(e)
                )),
                queried_at: chrono::Local::now(),
            });
            self.next_id += 1;
        }
        // Derive the main-row values from the hierarchy, like real lookups do.
        for r in &mut self.records {
            r.entitlements.sort_by_key(|e| (crate::service_levels::precedence(&e.code), e.start_date));
            r.primary = crate::dell::primary_term(&r.entitlements);
            if let Some(p) = &r.primary {
                r.start_date = p.start_date;
                r.end_date = p.end_date;
                r.service_level = p.description.clone();
            }
        }
        self.creds = Some(Credentials { client_id: "demo".into(), client_secret: SecretString::from("demo") });
        self.input = "J7RT2X4, 5VNB8K1".into();
        match std::env::var("WARRANTYFETCH_SHOW").as_deref() {
            Ok("about") => self.about_open = true,
            Ok("settings") => self.open_settings(),
            Ok("levels") => self.expanded = self.records.iter().take(3).map(|r| r.id).collect(),
            Ok("raw") => self.raw_view = self.records.first().and_then(|r| r.raw_json.clone().map(|j| (r.service_tag.clone(), j))),
            _ => {}
        }
        if std::env::var_os("WARRANTYFETCH_LIGHT").is_some() {
            self.prefs.dark_mode = false;
            self.palette = theme::palette(false);
        }
    }

    fn set_status(&mut self, kind: Notice, msg: impl Into<String>) {
        let msg = msg.into();
        match kind {
            Notice::Error => error!("{msg}"),
            Notice::Warn => warn!("{msg}"),
            _ => info!("{msg}"),
        }
        self.status = Some((kind, msg));
    }

    fn notice_color(&self, n: Notice) -> Color32 {
        match n {
            Notice::Info => self.palette.text_muted,
            Notice::Success => self.palette.success,
            Notice::Warn => self.palette.warning,
            Notice::Error => self.palette.danger,
        }
    }

    fn toggle_theme(&mut self, ctx: &egui::Context) {
        self.palette = theme::palette(self.prefs.dark_mode);
        theme::apply(ctx, &self.palette);
        config::save(&self.prefs);
    }

    // ------------------------------------------------------------------ work

    fn poll_worker(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            self.busy = None;
            match msg {
                WorkerMsg::Lookup { requested, result: Ok(recs) } => {
                    let errors = recs.iter().filter(|r| r.error.is_some()).count();
                    for mut r in recs {
                        r.id = self.next_id;
                        self.next_id += 1;
                        // A re-query replaces the earlier result for the same tag.
                        self.records.retain(|x| x.service_tag != r.service_tag);
                        self.records.push(r);
                    }
                    let msg = format!(
                        "Lookup complete: {requested} tag(s) queried{}.",
                        if errors > 0 { format!(", {errors} returned no warranty data") } else { String::new() }
                    );
                    self.set_status(if errors > 0 { Notice::Warn } else { Notice::Success }, msg);
                }
                WorkerMsg::Lookup { result: Err(e), .. } => self.set_status(Notice::Error, e),
                WorkerMsg::Test(Ok(())) => {
                    self.settings.message = Some((Notice::Success, "Connection successful. Token issued by Dell.".into()));
                    info!("Credential test succeeded");
                }
                WorkerMsg::Test(Err(e)) => {
                    warn!("Credential test failed: {e}");
                    self.settings.message = Some((Notice::Error, e));
                }
            }
        }
    }

    fn start_lookup(&mut self, ctx: &egui::Context, tags: Vec<String>) {
        if self.busy.is_some() || tags.is_empty() {
            return;
        }
        let Some(creds) = self.creds.clone().filter(|c| c.is_complete()) else {
            self.set_status(Notice::Warn, "Add your Dell API credentials in Settings first.");
            self.open_settings();
            return;
        };
        self.busy = Some(format!("Querying Dell for {} service tag(s)…", tags.len()));
        info!("Starting lookup for {} tag(s)", tags.len());
        let (tx, ctx, client) = (self.tx.clone(), ctx.clone(), self.client.clone());
        std::thread::spawn(move || {
            let requested = tags.len();
            let result = (|| {
                let mut guard = client.lock().map_err(|_| "Internal error: client lock poisoned".to_string())?;
                if guard.is_none() {
                    *guard = Some(DellClient::new(creds).map_err(|e| e.to_string())?);
                }
                guard.as_mut().unwrap().lookup(&tags).map_err(|e| e.to_string())
            })();
            let _ = tx.send(WorkerMsg::Lookup { requested, result });
            ctx.request_repaint();
        });
    }

    fn submit_input(&mut self, ctx: &egui::Context) {
        let parsed = parse_tags(&self.input);
        if parsed.tags.is_empty() {
            self.set_status(Notice::Warn, "No valid service tags found. Tags are 5 to 7 letters/digits.");
            return;
        }
        if !parsed.rejected.is_empty() || parsed.duplicates > 0 {
            let mut parts = Vec::new();
            if !parsed.rejected.is_empty() {
                let shown: Vec<_> = parsed.rejected.iter().take(5).cloned().collect();
                parts.push(format!("skipped {} invalid ({}{})", parsed.rejected.len(), shown.join(", "), if parsed.rejected.len() > 5 { ", …" } else { "" }));
            }
            if parsed.duplicates > 0 {
                parts.push(format!("removed {} duplicate(s)", parsed.duplicates));
            }
            warn!("Input cleanup: {}", parts.join("; "));
        }
        self.input.clear();
        self.start_lookup(ctx, parsed.tags);
    }

    fn import_file(&mut self, path: &Path) {
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        match std::fs::metadata(path) {
            Ok(m) if m.len() > MAX_IMPORT_BYTES => {
                self.set_status(Notice::Error, format!("{name} is larger than 10 MB and was not imported."));
                return;
            }
            Err(e) => {
                self.set_status(Notice::Error, format!("Could not read {name}: {e}"));
                return;
            }
            _ => {}
        }
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) => return self.set_status(Notice::Error, format!("Could not read {name}: {e}")),
        };
        let text = decode_text(&bytes);
        let parsed = parse_tags(&text);
        if parsed.tags.is_empty() {
            self.set_status(Notice::Warn, format!("No valid service tags found in {name}."));
            return;
        }
        if !self.input.trim().is_empty() {
            self.input.push('\n');
        }
        self.input.push_str(&parsed.tags.join(", "));
        self.set_status(
            Notice::Success,
            format!(
                "Loaded {} tag(s) from {name}{}. Review and press Look Up.",
                parsed.tags.len(),
                if parsed.rejected.is_empty() { String::new() } else { format!(" ({} non-tag value(s) ignored)", parsed.rejected.len()) }
            ),
        );
    }

    fn pick_import(&mut self) {
        if let Some(p) = rfd::FileDialog::new()
            .set_title("Import service tags")
            .add_filter("Tag lists", &["txt", "csv", "tsv", "list"])
            .add_filter("All files", &["*"])
            .pick_file()
        {
            self.import_file(&p);
        }
    }

    fn export(&mut self, kind: ExportKind) {
        if self.records.is_empty() {
            self.set_status(Notice::Warn, "There are no results to export yet.");
            return;
        }
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M");
        let (ext, label, name) = match kind {
            ExportKind::Csv => ("csv", "CSV", "warranty"),
            ExportKind::LevelsCsv => ("csv", "CSV", "service-levels"),
            ExportKind::Text => ("txt", "Text", "warranty"),
        };
        let Some(path) = rfd::FileDialog::new()
            .set_title(format!("Export results as {label}"))
            .set_file_name(format!("warrantyfetch-{name}-{stamp}.{ext}"))
            .add_filter(label, &[ext])
            .save_file()
        else {
            return;
        };
        let view: Vec<WarrantyRecord> = self.view_indices().into_iter().map(|i| self.records[i].clone()).collect();
        let res = match kind {
            ExportKind::Csv => export::to_csv(&view, &path),
            ExportKind::LevelsCsv => export::levels_to_csv(&view, &path),
            ExportKind::Text => export::to_text(&view, &path),
        };
        match res {
            Ok(()) => self.set_status(Notice::Success, format!("Exported {} record(s) to {}", view.len(), path.display())),
            Err(e) => self.set_status(Notice::Error, format!("Export failed: {e}")),
        }
    }

    fn open_settings(&mut self) {
        self.settings.wipe();
        self.settings.client_id = self.creds.as_ref().map(|c| c.client_id.clone()).unwrap_or_default();
        self.settings.open = true;
    }

    /// Indices into `records` after filter + sort.
    fn view_indices(&self) -> Vec<usize> {
        let needle = self.filter_text.trim().to_lowercase();
        let mut idx: Vec<usize> = (0..self.records.len())
            .filter(|&i| {
                let r = &self.records[i];
                self.filter_bucket.is_none_or(|b| r.bucket() == b)
                    && (needle.is_empty()
                        || r.service_tag.to_lowercase().contains(&needle)
                        || r.model.to_lowercase().contains(&needle)
                        || r.service_level.to_lowercase().contains(&needle)
                        || r.entitlements.iter().any(|e| e.description.to_lowercase().contains(&needle) || e.code.eq_ignore_ascii_case(&needle)))
            })
            .collect();
        let (col, asc) = self.sort;
        idx.sort_by(|&a, &b| {
            let (a, b) = (&self.records[a], &self.records[b]);
            let o = match col {
                SortCol::Tag => a.service_tag.cmp(&b.service_tag),
                SortCol::Model => a.model.cmp(&b.model),
                SortCol::Status => a.status().label().cmp(b.status().label()),
                SortCol::Start => a.start_date.cmp(&b.start_date),
                SortCol::End | SortCol::Days => a.end_date.cmp(&b.end_date),
                SortCol::Level => a.service_level.cmp(&b.service_level),
            };
            if asc { o } else { o.reverse() }
        });
        idx
    }

    // -------------------------------------------------------------------- UI

    fn header(&mut self, ui: &mut Ui) {
        let p = self.palette;
        let logo_tex = self.logo.clone();
        let ctx = ui.ctx().clone();
        egui::Panel::top("header")
            .frame(Frame::new().fill(p.header_bg).inner_margin(Margin::symmetric(16, 8)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    logo(ui, 26.0, &logo_tex);
                    ui.label(RichText::new(APP_NAME).size(18.0).strong().color(p.header_text));
                    ui.label(RichText::new("for Dell assets").size(13.0).color(Color32::from_gray(170)));
                    ui.add_space(18.0);
                    ui.visuals_mut().override_text_color = Some(p.header_text);
                    ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                    ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
                    // Light mode: the header stays dark, so the hovered/open menu
                    // buttons need a dark fill too (the light theme's near-white
                    // fill made the white labels unreadable). Dark mode is unchanged.
                    let popup_visuals = ui.visuals().clone();
                    if !p.dark {
                        let w = &mut ui.visuals_mut().widgets;
                        for state in [&mut w.hovered, &mut w.active, &mut w.open] {
                            state.bg_fill = MENU_HIGHLIGHT_LIGHT;
                            state.weak_bg_fill = MENU_HIGHLIGHT_LIGHT;
                            state.fg_stroke = Stroke::new(1.0, p.header_text);
                        }
                    }
                    egui::MenuBar::new().ui(ui, |ui| {
                        ui.menu_button("File", |ui| {
                            *ui.visuals_mut() = popup_visuals.clone();
                            ui.visuals_mut().override_text_color = Some(p.text);
                            if ui.button("📂  Import tags from file…").clicked() {
                                ui.close();
                                self.pick_import();
                            }
                            ui.separator();
                            if ui.button("💾  Export results to CSV…").clicked() {
                                ui.close();
                                self.export(ExportKind::Csv);
                            }
                            if ui.button("💾  Export service levels to CSV…").on_hover_text("One row per service level per tag").clicked() {
                                ui.close();
                                self.export(ExportKind::LevelsCsv);
                            }
                            if ui.button("📝  Export results to text…").clicked() {
                                ui.close();
                                self.export(ExportKind::Text);
                            }
                            ui.separator();
                            if ui.button("Quit").clicked() {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        });
                        ui.menu_button("Settings", |ui| {
                            *ui.visuals_mut() = popup_visuals.clone();
                            ui.visuals_mut().override_text_color = Some(p.text);
                            if ui.button("⚙  API credentials…").clicked() {
                                ui.close();
                                self.open_settings();
                            }
                        });
                        ui.menu_button("Help", |ui| {
                            *ui.visuals_mut() = popup_visuals.clone();
                            ui.visuals_mut().override_text_color = Some(p.text);
                            if ui.button("ℹ  About WarrantyFetch").clicked() {
                                ui.close();
                                self.about_open = true;
                            }
                            if let Some(lp) = self.log_path.clone() {
                                if ui.button("📄  Open log folder").clicked() {
                                    ui.close();
                                    if let Some(dir) = lp.parent() {
                                        open_folder(dir);
                                    }
                                }
                            }
                        });
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let mut dark = self.prefs.dark_mode;
                        if toggle_switch(ui, &mut dark, p.primary).on_hover_text("Toggle dark / light mode").changed() {
                            self.prefs.dark_mode = dark;
                            self.toggle_theme(&ctx);
                        }
                        ui.label(RichText::new(if dark { "🌙 Dark" } else { "☀ Light" }).color(p.header_text));
                        ui.add_space(12.0);
                        let (txt, col) = match &self.creds {
                            Some(c) if c.is_complete() => ("• API configured", theme::DARK.success),
                            _ => ("• API not configured", theme::DARK.warning),
                        };
                        if ui
                            .add(Button::new(RichText::new(txt).color(col).size(12.0)).frame(false))
                            .on_hover_text("Open Settings")
                            .clicked()
                        {
                            self.open_settings();
                        }
                    });
                });
            });
    }

    fn status_bar(&mut self, ui: &mut Ui) {
        let p = self.palette;
        egui::Panel::bottom("status")
            .frame(Frame::new().fill(p.card_bg).stroke(Stroke::new(1.0, p.card_border)).inner_margin(Margin::symmetric(14, 5)))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    if let Some(b) = &self.busy {
                        ui.spinner();
                        ui.label(RichText::new(b).color(p.text));
                    } else if let Some((k, m)) = &self.status {
                        ui.label(RichText::new(m).color(self.notice_color(*k)));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!("{} v{}  ·  {} result(s) this session", APP_NAME, env!("CARGO_PKG_VERSION"), self.records.len()))
                                .small()
                                .color(p.text_muted),
                        );
                    });
                });
            });
    }

    fn summary_cards(&mut self, ui: &mut Ui) {
        let p = self.palette;
        let (mut active, mut soon, mut expired) = (0usize, 0usize, 0usize);
        for r in &self.records {
            match r.bucket() {
                Bucket::Active => active += 1,
                Bucket::ExpiringSoon => soon += 1,
                Bucket::Expired => expired += 1,
                Bucket::None => {}
            }
        }
        let cards = [
            (Bucket::Active, "ACTIVE", active, "More than 90 days of coverage", p.success),
            (Bucket::ExpiringSoon, "EXPIRING SOON", soon, "Ends within the next 90 days", p.warning),
            (Bucket::Expired, "EXPIRED", expired, "Coverage has ended", p.danger),
        ];
        ui.columns(3, |cols| {
            for (ui, (bucket, title, n, caption, color)) in cols.iter_mut().zip(cards) {
                let selected = self.filter_bucket == Some(bucket);
                // Dark mode: flat cards (unchanged). Light mode: a soft status tint and drop shadow for legibility.
                let (fill, stroke, shadow) = if p.dark {
                    (
                        if selected { color.gamma_multiply(0.12) } else { p.card_bg },
                        if selected { color } else { p.card_border },
                        egui::epaint::Shadow::NONE,
                    )
                } else {
                    (
                        blend(Color32::WHITE, color, if selected { 0.16 } else { 0.07 }),
                        if selected { color } else { blend(p.card_border, color, 0.35) },
                        egui::epaint::Shadow { offset: [0, 2], blur: 8, spread: 0, color: Color32::from_black_alpha(28) },
                    )
                };
                let resp = Frame::new()
                    .fill(fill)
                    .stroke(Stroke::new(1.0, stroke))
                    .shadow(shadow)
                    .corner_radius(4)
                    .inner_margin(Margin { left: 20, right: 16, top: 12, bottom: 12 })
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new(title).size(12.0).strong().color(p.text_muted));
                                ui.label(RichText::new(n.to_string()).size(40.0).strong().color(color));
                                ui.label(RichText::new(caption).small().color(p.text_muted));
                            });
                        });
                    })
                    .response;
                ui.painter().rect_filled(
                    egui::Rect::from_min_max(resp.rect.min, egui::pos2(resp.rect.min.x + 5.0, resp.rect.max.y)),
                    CornerRadius { nw: 4, sw: 4, ne: 0, se: 0 },
                    color,
                );
                let click = ui.interact(resp.rect, Id::unique(("card", title)), Sense::click());
                if click.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Click to filter the results table").clicked() {
                    self.filter_bucket = if selected { None } else { Some(bucket) };
                }
            }
        });
    }

    fn input_card(&mut self, ui: &mut Ui) {
        let p = self.palette;
        let ctx = ui.ctx().clone();
        card(ui, &p, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Service Tags").size(15.0).strong());
                ui.label(RichText::new("Paste or type tags separated by commas, tabs, spaces or new lines, or import a TXT/CSV file (drag & drop works too).").small().color(p.text_muted));
            });
            ui.horizontal(|ui| {
                let btn_w = 150.0;
                let edit = TextEdit::multiline(&mut self.input)
                    .hint_text("e.g.  7XK2Q93, 4BJ8LM2, HZ1R0C3")
                    .font(TextStyle::Monospace)
                    .desired_rows(3)
                    .desired_width(ui.available_width() - btn_w - 12.0);
                let r = ui.add(edit);
                let submit = r.has_focus() && ui.input(|i| i.modifiers.command && i.key_pressed(Key::Enter));
                ui.vertical(|ui| {
                    ui.set_width(btn_w);
                    let busy = self.busy.is_some();
                    let look = ui
                        .add_enabled(
                            !busy && !self.input.trim().is_empty(),
                            Button::new(RichText::new("🔍  Look Up").color(p.on_primary).strong()).fill(p.primary).min_size(Vec2::new(btn_w, 30.0)),
                        )
                        .on_hover_text("Query Dell (Ctrl/⌘ + Enter)");
                    if look.clicked() || (submit && !busy) {
                        self.submit_input(&ctx);
                    }
                    if ui.add(Button::new("📂  Import File…").min_size(Vec2::new(btn_w, 26.0))).clicked() {
                        self.pick_import();
                    }
                    let n = parse_tags(&self.input).tags.len();
                    ui.label(RichText::new(format!("{n} valid tag(s) ready")).small().color(if n > 0 { p.success } else { p.text_muted }));
                });
            });
        });
    }

    fn results_card(&mut self, ui: &mut Ui) {
        let p = self.palette;
        let logo_tex = self.logo.clone();
        let ctx = ui.ctx().clone();
        card(ui, &p, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("Results").size(15.0).strong());
                if let Some(b) = self.filter_bucket {
                    let label = match b {
                        Bucket::Active => "Active",
                        Bucket::ExpiringSoon => "Expiring Soon",
                        Bucket::Expired => "Expired",
                        Bucket::None => "Unknown",
                    };
                    if ui.small_button(format!("Filter: {label}  ✖")).clicked() {
                        self.filter_bucket = None;
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let has = !self.records.is_empty();
                    if ui.add_enabled(has, Button::new("🗑  Clear All")).clicked() {
                        self.confirm_clear = true;
                    }
                    if ui.add_enabled(has && self.busy.is_none(), Button::new("🔄  Refresh All")).on_hover_text("Re-query every tag in the table").clicked() {
                        let tags = self.records.iter().map(|r| r.service_tag.clone()).collect();
                        self.start_lookup(&ctx, tags);
                    }
                    let any_levels = self.records.iter().any(|r| !r.entitlements.is_empty());
                    let all_open = any_levels && self.records.iter().filter(|r| !r.entitlements.is_empty()).all(|r| self.expanded.contains(&r.id));
                    let (lbl, tip) = if all_open { ("⊟  Collapse All", "Hide service levels") } else { ("⊞  Expand All", "Show every service level for every tag") };
                    if ui.add_enabled(any_levels, Button::new(lbl)).on_hover_text(tip).clicked() {
                        if all_open {
                            self.expanded.clear();
                        } else {
                            self.expanded = self.records.iter().filter(|r| !r.entitlements.is_empty()).map(|r| r.id).collect();
                        }
                    }
                    ui.add_enabled_ui(has, |ui| {
                        ui.menu_button("💾  Export ⏷", |ui| {
                            if ui.button("Results (CSV)").on_hover_text("One row per service tag").clicked() {
                                ui.close();
                                self.export(ExportKind::Csv);
                            }
                            if ui.button("Service levels (CSV)").on_hover_text("One row per service level per tag").clicked() {
                                ui.close();
                                self.export(ExportKind::LevelsCsv);
                            }
                            if ui.button("Report (TXT)").on_hover_text("Readable report including service levels").clicked() {
                                ui.close();
                                self.export(ExportKind::Text);
                            }
                        });
                    });
                    ui.add(TextEdit::singleline(&mut self.filter_text).hint_text("🔎 Filter tag, model, service level").desired_width(230.0));
                });
            });
            ui.add_space(4.0);

            if self.records.is_empty() {
                ui.add_space(40.0);
                ui.vertical_centered(|ui| {
                    logo(ui, 46.0, &logo_tex);
                    ui.add_space(6.0);
                    ui.label(RichText::new("No lookups yet this session").size(16.0).color(p.text_muted));
                    ui.label(RichText::new("Results stay here until you close WarrantyFetch.").small().color(p.text_muted));
                });
                ui.add_space(40.0);
                return;
            }

            let view = self.view_indices();
            let display: Vec<DisplayRow> = view
                .iter()
                .flat_map(|&i| {
                    let r = &self.records[i];
                    let open = self.expanded.contains(&r.id);
                    std::iter::once(DisplayRow::Asset(i))
                        .chain((0..if open { r.entitlements.len() } else { 0 }).map(move |li| DisplayRow::Level(i, li)))
                })
                .collect();
            let mut toggle: Option<u64> = None;
            let child_h = 28.0;
            let mut remove: Option<u64> = None;
            let mut view_raw: Option<u64> = None;
            let mut sort = self.sort;
            let row_h = 30.0;

            TableBuilder::new(ui)
                .striped(true)
                .resizable(true)
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(Column::initial(150.0).at_least(130.0))
                .column(Column::initial(190.0).at_least(120.0).clip(true))
                .column(Column::initial(105.0).at_least(95.0))
                .column(Column::initial(100.0).at_least(90.0))
                .column(Column::initial(100.0).at_least(90.0))
                .column(Column::initial(85.0).at_least(70.0))
                .column(Column::remainder().at_least(140.0).clip(true))
                .column(Column::exact(74.0))
                .min_scrolled_height(120.0)
                .header(30.0, |mut h| {
                    for (label, col) in [
                        ("Service Tag", SortCol::Tag),
                        ("Model", SortCol::Model),
                        ("Status", SortCol::Status),
                        ("Start Date", SortCol::Start),
                        ("End Date", SortCol::End),
                        ("Days Left", SortCol::Days),
                        ("Service Level", SortCol::Level),
                    ] {
                        h.col(|ui| {
                            let arrow = if sort.0 == col { if sort.1 { " ⏶" } else { " ⏷" } } else { "" };
                            let txt = RichText::new(format!("{label}{arrow}")).strong().color(p.text_muted);
                            if ui.add(Button::new(txt).frame(false)).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                sort = if sort.0 == col { (col, !sort.1) } else { (col, true) };
                            }
                        });
                    }
                    h.col(|_| {});
                })
                .body(|body| {
                    let heights = display.iter().map(|d| if matches!(d, DisplayRow::Level(..)) { child_h } else { row_h });
                    body.heterogeneous_rows(heights, |mut row| {
                        let (ri, li) = match display[row.index()] {
                            DisplayRow::Asset(ri) => (ri, None),
                            DisplayRow::Level(ri, li) => (ri, Some(li)),
                        };
                        let r = &self.records[ri];
                        if let Some(li) = li {
                            level_row(&mut row, &r.entitlements[li], li + 1 == r.entitlements.len(), &p);
                            return;
                        }
                        row.col(|ui| {
                            let n = r.entitlements.len();
                            if n > 0 {
                                let open = self.expanded.contains(&r.id);
                                let arrow = RichText::new(if open { "⏷" } else { "⏵" }).size(14.0).color(p.primary_hover);
                                if ui
                                    .add(Button::new(arrow).frame(false).min_size(Vec2::new(16.0, 16.0)))
                                    .on_hover_text(if open { "Hide service levels" } else { "Show service levels" })
                                    .clicked()
                                {
                                    toggle = Some(r.id);
                                }
                            } else {
                                ui.add_space(20.0);
                            }
                            ui.label(RichText::new(&r.service_tag).monospace().strong());
                            if n > 0 {
                                Frame::new()
                                    .fill(p.primary.gamma_multiply(0.25))
                                    .corner_radius(8)
                                    .inner_margin(Margin::symmetric(6, 0))
                                    .show(ui, |ui| ui.label(RichText::new(n.to_string()).small().color(p.text)))
                                    .response
                                    .on_hover_text(format!("{n} service level(s)"));
                            }
                        });
                        row.col(|ui| {
                            let m = if r.model.is_empty() { "—" } else { &r.model };
                            ui.label(m).on_hover_text(m);
                        });
                        row.col(|ui| status_pill(ui, r.status(), &p));
                        row.col(|ui| {
                            ui.label(RichText::new(r.start_str()).monospace());
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(r.end_str()).monospace());
                        });
                        row.col(|ui| {
                            let (txt, col) = match (r.days_remaining(), r.bucket()) {
                                (Some(d), Bucket::ExpiringSoon) => (d.to_string(), p.warning),
                                (Some(d), Bucket::Expired) => (d.to_string(), p.danger),
                                (Some(d), _) => (d.to_string(), p.text),
                                (None, _) => ("—".into(), p.text_muted),
                            };
                            ui.label(RichText::new(txt).monospace().color(col));
                        });
                        row.col(|ui| {
                            let mut tip = String::new();
                            if let Some(pr) = &r.primary {
                                let code = if pr.code.is_empty() { "?" } else { pr.code.as_str() };
                                tip.push_str(&format!("Primary service level: {code}"));
                                if let Some(s) = crate::service_levels::lookup(code) {
                                    tip.push_str(&format!(" ({}, rank {})", s.category, s.rank.map(|x| x.to_string()).unwrap_or_else(|| "N/A".into())));
                                }
                                if pr.periods.len() > 1 {
                                    tip.push_str("\nContinuous term made up of:");
                                    for (k, s, e) in &pr.periods {
                                        tip.push_str(&format!("\n  {:<9} {} – {}", if k.is_empty() { "—" } else { k }, WarrantyRecord::fmt_date(*s), WarrantyRecord::fmt_date(*e)));
                                    }
                                }
                                tip.push_str("\n\n");
                            }
                            tip.push_str(&format!(
                                "Ship date: {}\nCountry: {}\nQueried: {}",
                                WarrantyRecord::fmt_date(r.ship_date),
                                if r.country.is_empty() { "—" } else { &r.country },
                                r.queried_at.format("%Y/%m/%d %H:%M:%S")
                            ));
                            match &r.error {
                                Some(e) if r.end_date.is_none() => ui.label(RichText::new(e).italics().color(p.text_muted)),
                                _ => ui.label(&r.service_level),
                            }
                            .on_hover_text(tip);
                        });
                        row.col(|ui| {
                            let has_raw = r.raw_json.is_some();
                            let v = ui
                                .add_enabled(has_raw, Button::new(RichText::new("{ }").monospace().strong().color(p.primary_hover)).frame(false))
                                .on_hover_text("View the API response for this asset")
                                .on_disabled_hover_text("No API data for this tag");
                            if v.clicked() {
                                view_raw = Some(r.id);
                            }
                            let b = ui.add(Button::new(RichText::new("✖").color(p.danger)).frame(false)).on_hover_text("Remove this result");
                            if b.clicked() {
                                remove = Some(r.id);
                            }
                        });
                    });
                });

            self.sort = sort;
            if let Some(id) = toggle {
                if !self.expanded.remove(&id) {
                    self.expanded.insert(id);
                }
            }
            if let Some(id) = view_raw {
                if let Some(r) = self.records.iter().find(|r| r.id == id) {
                    self.raw_view = r.raw_json.clone().map(|j| (r.service_tag.clone(), j));
                }
            }
            if let Some(id) = remove {
                if let Some(r) = self.records.iter().find(|r| r.id == id) {
                    let tag = r.service_tag.clone();
                    self.records.retain(|r| r.id != id);
                    self.set_status(Notice::Info, format!("Removed {tag} from results."));
                }
            }
        });
    }

    fn settings_modal(&mut self, ctx: &egui::Context) {
        if !self.settings.open {
            return;
        }
        let p = self.palette;
        let mut close = false;
        let modal = egui::Modal::new(Id::unique("settings_modal")).show(ctx, |ui| {
            ui.set_width(560.0);
            ui.label(RichText::new("⚙  Settings").heading().strong());
            ui.label(RichText::new("Dell API Platform credentials (TechDirect > APIs). Stored in your operating system's secure keychain, never in plain text.").small().color(p.text_muted));
            ui.add_space(10.0);

            egui::Grid::new("creds_grid").num_columns(2).spacing([12.0, 10.0]).show(ui, |ui| {
                ui.label("Client ID");
                ui.horizontal(|ui| {
                    ui.add(TextEdit::singleline(&mut self.settings.client_id).desired_width(290.0).hint_text("API key / client_id"));
                    if ui.button("📋 Paste").on_hover_text("Paste Client ID from clipboard (or ⌘/Ctrl + V)").clicked() {
                        match clipboard_text() {
                            Some(t) => self.settings.client_id = t,
                            None => self.settings.message = Some((Notice::Warn, "Clipboard is empty or unavailable.".into())),
                        }
                    }
                });
                ui.end_row();

                ui.label("Shared Secret");
                ui.horizontal(|ui| {
                    let stored = self.creds.as_ref().is_some_and(|c| !c.client_secret.expose_secret().is_empty());
                    let hint = if stored { "•••••••• stored (leave blank to keep)" } else { "client_secret" };
                    ui.add(TextEdit::singleline(&mut self.settings.secret).password(!self.settings.show_secret).desired_width(290.0).hint_text(hint));
                    if ui.button("📋 Paste").on_hover_text("Paste Shared Secret from clipboard (or ⌘/Ctrl + V)").clicked() {
                        match clipboard_text() {
                            Some(mut t) => {
                                self.settings.secret.zeroize();
                                self.settings.secret = std::mem::take(&mut t);
                            }
                            None => self.settings.message = Some((Notice::Warn, "Clipboard is empty or unavailable.".into())),
                        }
                    }
                    let eye = if self.settings.show_secret { "🙈" } else { "👁" };
                    if ui.button(eye).on_hover_text("Show / hide").clicked() {
                        self.settings.show_secret = !self.settings.show_secret;
                    }
                });
                ui.end_row();
            });

            if let Some((k, m)) = &self.settings.message {
                ui.add_space(6.0);
                ui.label(RichText::new(m).color(self.notice_color(*k)));
            }
            ui.add_space(10.0);
            ui.separator();
            ui.label(RichText::new("Diagnostics").strong());
            let mut dbg = self.prefs.debug_logging;
            if ui
                .checkbox(&mut dbg, "Enable debug logging")
                .on_hover_text("Verbose request/response logging. Client secret, tokens and auth headers are always redacted.")
                .changed()
            {
                self.prefs.debug_logging = dbg;
                crate::logging::set_debug(dbg);
                config::save(&self.prefs);
            }
            ui.label(
                RichText::new("Writes full API request and response details to the log file (applies immediately). Secrets, tokens and authorization headers are redacted.")
                    .small()
                    .color(p.text_muted),
            );
            if let Some(lp) = self.log_path.clone() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(lp.display().to_string()).small().monospace().color(p.text_muted));
                    if ui.small_button("Open folder").clicked() {
                        if let Some(dir) = lp.parent() {
                            open_folder(dir);
                        }
                    }
                });
            }
            if !self.keychain_ok {
                ui.label(RichText::new("OS keychain unavailable: credentials are kept for this session only.").small().color(p.warning));
            }
            ui.add_space(12.0);
            ui.separator();
            ui.horizontal(|ui| {
                let testing = self.busy.is_some();
                if ui.add_enabled(!testing, Button::new("Test Connection")).clicked() {
                    if let Some(c) = self.form_credentials() {
                        self.settings.message = Some((Notice::Info, "Contacting Dell…".into()));
                        self.busy = Some("Testing Dell API credentials…".into());
                        let (tx, ctx2) = (self.tx.clone(), ui.ctx().clone());
                        std::thread::spawn(move || {
                            let r = DellClient::new(c).and_then(|mut cl| cl.test_connection()).map_err(|e| e.to_string());
                            let _ = tx.send(WorkerMsg::Test(r));
                            ctx2.request_repaint();
                        });
                    } else {
                        self.settings.message = Some((Notice::Warn, "Enter both a Client ID and a Shared Secret.".into()));
                    }
                }
                if ui.add(Button::new(RichText::new("Remove Stored").color(p.danger))).on_hover_text("Delete credentials from the OS keychain").clicked() {
                    match creds::delete() {
                        Ok(()) => {
                            self.creds = None;
                            *self.client.lock().unwrap_or_else(|e| e.into_inner()) = None;
                            self.settings.wipe();
                            self.settings.message = Some((Notice::Success, "Credentials removed.".into()));
                        }
                        Err(e) => self.settings.message = Some((Notice::Error, e)),
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add(Button::new(RichText::new("Save").color(p.on_primary).strong()).fill(p.primary).min_size(Vec2::new(80.0, 28.0))).clicked() {
                        match self.form_credentials() {
                            Some(c) => {
                                self.keychain_ok = creds::save(&c, self.creds.as_ref()).is_ok();
                                self.creds = Some(c);
                                *self.client.lock().unwrap_or_else(|e| e.into_inner()) = None;
                                close = true;
                                self.set_status(
                                    if self.keychain_ok { Notice::Success } else { Notice::Warn },
                                    if self.keychain_ok { "Credentials saved to the OS keychain." } else { "Keychain unavailable: credentials kept for this session only." },
                                );
                            }
                            None => self.settings.message = Some((Notice::Warn, "Enter both a Client ID and a Shared Secret.".into())),
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                });
            });
        });
        if close || modal.should_close() {
            self.settings.wipe();
            self.settings.open = false;
        }
    }

    /// Credentials from the form; a blank secret keeps the stored one.
    fn form_credentials(&self) -> Option<Credentials> {
        let id = self.settings.client_id.trim().to_string();
        let secret = if self.settings.secret.trim().is_empty() {
            self.creds.as_ref().map(|c| c.client_secret.clone())?
        } else {
            SecretString::from(self.settings.secret.trim().to_string())
        };
        let c = Credentials { client_id: id, client_secret: secret };
        c.is_complete().then_some(c)
    }

    fn about_modal(&mut self, ctx: &egui::Context) {
        if !self.about_open {
            return;
        }
        let logo_tex = self.logo.clone();
        let p = self.palette;
        let mut close = false;
        let m = egui::Modal::new(Id::unique("about_modal")).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.vertical_centered(|ui| {
                logo(ui, 64.0, &logo_tex);
                ui.add_space(6.0);
                ui.label(RichText::new(APP_NAME).size(26.0).strong());
                ui.label(RichText::new(format!("Version {}", env!("CARGO_PKG_VERSION"))).color(p.text_muted));
                ui.add_space(4.0);
                ui.label(RichText::new(APP_TAGLINE).italics());
                ui.add_space(10.0);
                ui.label(RichText::new("Queries the Dell Asset Entitlements API (v5) for warranty start/end dates, status and service levels.").small().color(p.text_muted));
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(4.0);
                ui.label(RichText::new("Author").small().strong().color(p.text_muted));
                ui.label(RichText::new("Don Horrox").strong());
                ui.horizontal(|ui| {
                    // Center the two links on the row.
                    let w = 330.0;
                    ui.add_space(((ui.available_width() - w) / 2.0).max(0.0));
                    ui.hyperlink_to("🌐 vChamp", WEBSITE_URL);
                    ui.label(RichText::new("·").color(p.text_muted));
                    ui.hyperlink_to("🐙 github.com/vchamp-blog/warrantyfetch", REPO_URL);
                });
                ui.add_space(6.0);
                ui.label(RichText::new("Developed with Claude Opus 5.5 (Anthropic)").small().italics().color(p.text_muted));
                ui.label(RichText::new("Built with Rust · egui · rustls").small().color(p.text_muted));
                if let Some(lp) = &self.log_path {
                    ui.label(RichText::new(format!("Log: {}", lp.display())).small().color(p.text_muted));
                }
                ui.add_space(12.0);
                if ui.add(Button::new(RichText::new("Close").color(p.on_primary)).fill(p.primary).min_size(Vec2::new(90.0, 28.0))).clicked() {
                    close = true;
                }
            });
        });
        if close || m.should_close() {
            self.about_open = false;
        }
    }

    fn raw_view_modal(&mut self, ctx: &egui::Context) {
        let Some((tag, json)) = self.raw_view.clone() else { return };
        let p = self.palette;
        let mut close = false;
        let m = egui::Modal::new(Id::unique("raw_view")).show(ctx, |ui| {
            ui.set_width(760.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("{ }").monospace().strong().size(18.0).color(p.primary_hover));
                ui.label(RichText::new(format!("API Response — {tag}")).heading().strong());
            });
            ui.label(RichText::new("Asset record exactly as returned by Dell's asset-entitlements v5 endpoint.").small().color(p.text_muted));
            ui.add_space(6.0);
            Frame::new().fill(p.input_bg).stroke(Stroke::new(1.0, p.card_border)).corner_radius(3).inner_margin(Margin::same(8)).show(ui, |ui| {
                egui::ScrollArea::both().max_height(460.0).auto_shrink([false, false]).show(ui, |ui| {
                    let mut text = json.as_str();
                    ui.add(TextEdit::multiline(&mut text).font(TextStyle::Monospace).desired_width(f32::INFINITY).frame(Frame::NONE));
                });
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("📋  Copy").clicked() {
                    ui.ctx().copy_text(json.clone());
                    self.set_status(Notice::Success, format!("Copied API response for {tag} to the clipboard."));
                }
                if ui.button("💾  Save JSON…").clicked() {
                    if let Some(path) = rfd::FileDialog::new().set_file_name(format!("warrantyfetch-{tag}.json")).add_filter("JSON", &["json"]).save_file() {
                        match std::fs::write(&path, &json) {
                            Ok(()) => self.set_status(Notice::Success, format!("Saved {}", path.display())),
                            Err(e) => self.set_status(Notice::Error, format!("Save failed: {e}")),
                        }
                    }
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add(Button::new(RichText::new("Close").color(p.on_primary)).fill(p.primary).min_size(Vec2::new(80.0, 28.0))).clicked() {
                        close = true;
                    }
                });
            });
        });
        if close || m.should_close() {
            self.raw_view = None;
        }
    }

    fn confirm_clear_modal(&mut self, ctx: &egui::Context) {
        if !self.confirm_clear {
            return;
        }
        let p = self.palette;
        let mut close = false;
        let m = egui::Modal::new(Id::unique("confirm_clear")).show(ctx, |ui| {
            ui.set_width(340.0);
            ui.label(RichText::new("Clear all results?").heading());
            ui.label(format!("This removes all {} result(s) from this session.", self.records.len()));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if ui.add(Button::new(RichText::new("Clear All").color(Color32::WHITE)).fill(p.danger)).clicked() {
                    let n = self.records.len();
                    self.records.clear();
                    self.filter_bucket = None;
                    self.set_status(Notice::Info, format!("Cleared {n} result(s)."));
                    close = true;
                }
                if ui.button("Cancel").clicked() {
                    close = true;
                }
            });
        });
        if close || m.should_close() {
            self.confirm_clear = false;
        }
    }
}

impl eframe::App for WarrantyFetchApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_worker();

        // Drag-and-drop import.
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).collect());
        for path in dropped {
            self.import_file(&path);
        }

        self.header(ui);
        self.status_bar(ui);
        let p = self.palette;
        egui::CentralPanel::default()
            .frame(Frame::new().fill(p.app_bg).inner_margin(Margin::same(16)))
            .show(ui, |ui| {
                self.summary_cards(ui);
                ui.add_space(12.0);
                self.input_card(ui);
                ui.add_space(12.0);
                self.results_card(ui);
            });

        self.settings_modal(&ctx);
        self.about_modal(&ctx);
        self.confirm_clear_modal(&ctx);
        self.raw_view_modal(&ctx);

        if ctx.input(|i| i.raw.hovered_files.len()) > 0 {
            let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("drop")));
            let rect = ctx.content_rect();
            painter.rect_filled(rect, 0, Color32::from_black_alpha(160));
            painter.text(rect.center(), egui::Align2::CENTER_CENTER, "Drop a TXT or CSV file to import tags", egui::FontId::proportional(22.0), Color32::WHITE);
        }
        // Keep the "days left"/bucket math honest if the app is left open past midnight.
        ctx.request_repaint_after(std::time::Duration::from_secs(60));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.settings.wipe();
        info!("WarrantyFetch closing; {} session result(s) discarded", self.records.len());
    }
}

// ------------------------------------------------------------------- helpers

/// Linear blend of two opaque colors: `t` = 0 → `a`, 1 → `b`.
fn blend(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}

fn card<R>(ui: &mut Ui, p: &Palette, add: impl FnOnce(&mut Ui) -> R) -> R {
    Frame::new()
        .fill(p.card_bg)
        .stroke(Stroke::new(1.0, p.card_border))
        .corner_radius(4)
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add(ui)
        })
        .inner
}

#[derive(Clone, Copy)]
enum ExportKind {
    Csv,
    LevelsCsv,
    Text,
}

#[derive(Clone, Copy)]
enum DisplayRow {
    Asset(usize),
    /// (record index, entitlement index)
    Level(usize, usize),
}

/// A child row showing one service level of an asset.
fn level_row(row: &mut egui_extras::TableRow<'_, '_>, e: &crate::model::Entitlement, last: bool, p: &Palette) {
    let periods_tip = || -> Option<String> {
        if e.periods.is_empty() {
            return None;
        }
        let lines: Vec<String> = e
            .periods
            .iter()
            .map(|(k, s, en)| format!("{:<9} {} – {}", if k.is_empty() { "—" } else { k }, WarrantyRecord::fmt_date(*s), WarrantyRecord::fmt_date(*en)))
            .collect();
        Some(format!("Combined from consecutive periods:\n{}", lines.join("\n")))
    };
    row.col(|ui| {
        ui.add_space(22.0);
        ui.label(RichText::new(if last { "└" } else { "├" }).monospace().color(p.text_muted));
        let code = if e.code.is_empty() { "?" } else { e.code.as_str() };
        let chip = Frame::new()
            .fill(p.input_bg)
            .stroke(Stroke::new(1.0, p.card_border))
            .corner_radius(3)
            .inner_margin(Margin::symmetric(6, 0))
            .show(ui, |ui| ui.label(RichText::new(code).monospace().small().strong().color(p.text)))
            .response;
        let tip = match crate::service_levels::lookup(code) {
            Some(s) => format!(
                "Service level code {}\n{}\nCategory: {}\nRank: {}",
                s.code,
                s.description,
                s.category,
                s.rank.map(|r| r.to_string()).unwrap_or_else(|| "N/A".into())
            ),
            None => format!("Service level code {code}\nNot in WarrantyFetch's reference table"),
        };
        chip.on_hover_text(tip);
    });
    row.col(|ui| {
        let kind = if e.kind.is_empty() { "—" } else { e.kind.as_str() };
        let r = ui.label(RichText::new(kind).small().color(p.text_muted));
        if let Some(t) = periods_tip() {
            r.on_hover_text(t);
        }
    });
    row.col(|ui| status_pill(ui, e.status(), p));
    row.col(|ui| {
        ui.label(RichText::new(WarrantyRecord::fmt_date(e.start_date)).monospace().color(p.text_muted));
    });
    row.col(|ui| {
        ui.label(RichText::new(WarrantyRecord::fmt_date(e.end_date)).monospace().color(p.text_muted));
    });
    row.col(|ui| {
        let (txt, col) = match (e.days_remaining(), e.bucket()) {
            (Some(d), Bucket::ExpiringSoon) => (d.to_string(), p.warning),
            (Some(d), Bucket::Expired) => (d.to_string(), p.danger),
            (Some(d), _) => (d.to_string(), p.text_muted),
            (None, _) => ("—".into(), p.text_muted),
        };
        ui.label(RichText::new(txt).monospace().color(col));
    });
    row.col(|ui| {
        let r = ui.label(RichText::new(&e.description).color(p.text));
        match periods_tip() {
            Some(t) => r.on_hover_text(t),
            None => r.on_hover_text(&e.description),
        };
    });
    row.col(|_| {});
}

fn status_pill(ui: &mut Ui, status: WarrantyStatus, p: &Palette) {
    let (txt, col) = match status {
        WarrantyStatus::Active => ("Active", p.success),
        WarrantyStatus::Expired => ("Expired", p.danger),
        WarrantyStatus::Unknown => ("Unknown", p.neutral),
    };
    Frame::new()
        .fill(col.gamma_multiply(0.16))
        .stroke(Stroke::new(1.0, col))
        .corner_radius(10)
        .inner_margin(Margin::symmetric(9, 1))
        .show(ui, |ui| {
            ui.label(RichText::new(format!("• {txt}")).color(col).strong().size(12.5));
        });
}

/// iOS-style toggle switch.
fn toggle_switch(ui: &mut Ui, on: &mut bool, accent: Color32) -> egui::Response {
    let size = egui::vec2(40.0, 20.0);
    let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let t = ui.ctx().animate_bool(resp.id, *on);
        let radius = rect.height() / 2.0;
        let bg = if *on { accent } else { Color32::from_gray(120) };
        ui.painter().rect_filled(rect, radius, bg);
        let x = egui::lerp((rect.left() + radius)..=(rect.right() - radius), t);
        ui.painter().circle_filled(egui::pos2(x, rect.center().y), radius - 3.0, Color32::WHITE);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// App logo (WarrantyFetch icon), drawn from the embedded texture.
pub fn logo(ui: &mut Ui, size: f32, tex: &egui::TextureHandle) {
    ui.add(egui::Image::new((tex.id(), Vec2::splat(size))));
}

pub fn load_logo(ctx: &egui::Context) -> egui::TextureHandle {
    let img = egui::ColorImage::from_rgba_unmultiplied([256, 256], include_bytes!("../assets/logo_256.rgba"));
    let opts = egui::TextureOptions { mipmap_mode: Some(egui::TextureFilter::Linear), ..egui::TextureOptions::LINEAR };
    ctx.load_texture("warrantyfetch-logo", img, opts)
}

/// Decode a tag file: UTF-8 (with/without BOM) or UTF-16 LE/BE with BOM, which
/// is what Windows PowerShell 5.1 `Out-File` and Excel "Unicode Text" produce.
fn decode_text(bytes: &[u8]) -> String {
    let utf16 = |be: bool| -> String {
        let units: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| if be { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) })
            .collect();
        String::from_utf16_lossy(&units)
    };
    match bytes {
        [0xFF, 0xFE, ..] => utf16(false),
        [0xFE, 0xFF, ..] => utf16(true),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// Read text from the system clipboard, trimmed of surrounding whitespace/newlines
/// (credentials copied from a web portal often carry a trailing newline).
fn clipboard_text() -> Option<String> {
    let mut cb = arboard::Clipboard::new().map_err(|e| warn!("Clipboard unavailable: {e}")).ok()?;
    let mut raw = cb.get_text().ok()?;
    let t = raw.trim().to_string();
    raw.zeroize();
    (!t.is_empty()).then_some(t)
}

fn open_folder(dir: &Path) {
    let cmd = if cfg!(target_os = "windows") {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    if let Err(e) = std::process::Command::new(cmd).arg(dir).spawn() {
        warn!("Could not open folder {}: {e}", dir.display());
    }
}

#[cfg(test)]
mod tests {
    use super::decode_text;
    #[test]
    fn decodes_utf16() {
        let mut b = vec![0xFF, 0xFE];
        for u in "ABC1234\r\n".encode_utf16() {
            b.extend_from_slice(&u.to_le_bytes());
        }
        assert_eq!(decode_text(&b), "ABC1234\r\n");
    }
}
