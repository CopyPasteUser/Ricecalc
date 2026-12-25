//! The egui front end for RiceCalc: five genuinely distinct skins.
//!
//! * Windows 10: Calculator app style (flat grid, memory row, blue `=`, History panel).
//! * Luna: XP calc.exe style (beige chrome, menu bar, sunken display, 3D bevel buttons).
//! * Meridian (Mac): macOS Calculator style (round buttons, orange operators, pill `0`).
//! * Phantom: noir-comic style (own frame, slanted keys, cut display card).
use crate::{
    calc::{CalcEngine, Op, SciFn},
    config::{self, AngleUnit, Appearance, CalcMode, Language, Settings, Theme},
    i18n::{Lang, shortcut_label, tr},
    phantom::{self, Tone},
    skin::{self, Palette, rgb},
    system_scheme,
};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Key, Margin, Modifiers, Pos2, Rect,
    RichText, Sense, Stroke, StrokeKind, Vec2, WidgetInfo, WidgetType,
};
use std::{
    process::Command,
    sync::mpsc,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum WinBtnRole {
    Digit,
    Func,
    Accent,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum MacBtnRole {
    Digit,
    Util,
    Op,
    Sci,
}

enum Dialog {
    About,
    Shortcuts,
}

pub struct RicecalcApp {
    pub settings: Settings,
    pub lang: Lang,
    pub skin: Theme,
    pub dark: bool,
    system_dark: Option<bool>,
    initial_scheme_rx: Option<mpsc::Receiver<Option<bool>>>,
    _scheme_watcher: system_scheme::Watcher,
    active_theme: Option<crate::active_theme::ActiveTheme>,
    theme_watcher: Option<crate::active_theme::Watcher>,
    was_focused: bool,

    pub calc: CalcEngine,
    dialog: Option<Dialog>,
    toast: Option<(String, Instant)>,
    icon_tex: Option<egui::TextureHandle>,
    bench_started: Option<Instant>,
}

pub fn app_icon() -> Option<egui::IconData> {
    eframe::icon_data::from_png_bytes(include_bytes!("../assets/icons/ricecalc-128.png")).ok()
}

impl RicecalcApp {
    pub fn new(ctx: &egui::Context, settings: Settings) -> Self {
        let lang = Lang::resolve(settings.language);
        let skin = settings.theme.resolve(config::detect_rice());
        ctx.options_mut(|o| o.zoom_with_keyboard = false);
        skin::load_fonts_async(ctx.clone(), skin);
        let system_dark = config::env_prefers_dark(|k| std::env::var(k).ok());
        let (scheme_tx, initial_scheme_rx) = mpsc::channel();
        let scheme_ctx = ctx.clone();
        std::thread::spawn(move || {
            let detected = system_scheme::current();
            let _ = scheme_tx.send(detected);
            scheme_ctx.request_repaint();
        });
        let dark = Self::compute_dark(skin, settings.appearance, system_dark, ctx);
        skin::apply_visuals(ctx, skin, dark);
        let calc = CalcEngine::new(settings.mode, settings.angle);
        Self {
            settings,
            lang,
            skin,
            dark,
            system_dark,
            initial_scheme_rx: Some(initial_scheme_rx),
            _scheme_watcher: system_scheme::Watcher::start(ctx.clone()),
            active_theme: crate::active_theme::load(),
            theme_watcher: crate::active_theme::Watcher::start(ctx.clone()),
            was_focused: true,
            calc,
            dialog: None,
            toast: None,
            icon_tex: None,
            bench_started: None,
        }
    }

    pub fn enable_first_frame_bench(&mut self, started_at: Instant) {
        self.bench_started = Some(started_at);
    }

    fn compute_dark(
        skin: Theme,
        appearance: Appearance,
        system_dark: Option<bool>,
        ctx: &egui::Context,
    ) -> bool {
        if !skin::supports_dark(skin) {
            return false;
        }
        config::resolve_dark(appearance, system_dark, || {
            ctx.system_theme().is_some_and(|t| t == egui::Theme::Dark)
        })
    }

    fn t(&self, key: &'static str) -> &'static str {
        tr(self.lang, key)
    }

    fn sc(&self, shortcut: &str) -> String {
        shortcut_label(shortcut, self.lang == Lang::De)
    }

    fn save_settings(&self) {
        let _ = self.settings.save();
    }

    fn show_toast(&mut self, key: &'static str) {
        self.toast = Some((
            self.t(key).to_owned(),
            Instant::now() + Duration::from_secs(2),
        ));
    }

    fn apply_theme_and_dark(&mut self, ctx: &egui::Context) {
        self.dark = Self::compute_dark(self.skin, self.settings.appearance, self.system_dark, ctx);
        skin::load_fonts_async(ctx.clone(), self.skin);
        let custom = (self.settings.theme == Theme::System)
            .then_some(self.active_theme.as_ref())
            .flatten();
        skin::apply_visuals_with_palette(
            ctx,
            self.skin,
            skin::palette_with_override(self.skin, self.dark, custom),
        );
    }

    /// Re-run rice detection for the `System` skin; repaint only if the skin changed.
    fn refresh_skin(&mut self, ctx: &egui::Context) {
        if self.settings.theme != Theme::System {
            return;
        }
        let next_active = crate::active_theme::load();
        let next = self.settings.theme.resolve(config::detect_rice());
        if next != self.skin || next_active != self.active_theme {
            self.active_theme = next_active;
            self.skin = next;
            self.apply_theme_and_dark(ctx);
            ctx.request_repaint();
        }
    }

    /// Returns true when the desktop colour scheme watcher reported a change.
    fn poll_system_scheme(&mut self, ctx: &egui::Context) -> bool {
        if let Some(rx) = &self.initial_scheme_rx {
            match rx.try_recv() {
                Ok(detected) => {
                    self.initial_scheme_rx = None;
                    if let Some(dark) = detected {
                        self.system_dark = Some(dark);
                        let next = Self::compute_dark(
                            self.skin,
                            self.settings.appearance,
                            self.system_dark,
                            ctx,
                        );
                        if next != self.dark {
                            self.dark = next;
                            skin::apply_visuals(ctx, self.skin, self.dark);
                        }
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => self.initial_scheme_rx = None,
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if self.theme_watcher.as_ref().is_some_and(|w| w.take_changed()) {
            self.refresh_skin(ctx);
        }
        if let Some(dark) = self._scheme_watcher.take_change() {
            self.system_dark = Some(dark);
            let next =
                Self::compute_dark(self.skin, self.settings.appearance, self.system_dark, ctx);
            if next != self.dark {
                self.dark = next;
                skin::apply_visuals(ctx, self.skin, self.dark);
            }
            return true;
        }
        false
    }

    fn copy_display(&mut self, ctx: &egui::Context) {
        ctx.copy_text(self.calc.display_number());
        self.show_toast("Copied to clipboard.");
    }

    fn paste_clipboard(&mut self) {
        let text = read_clipboard();
        if let Some(t) = text
            && self.calc.paste_number(&t)
        {
            return;
        }
        self.show_toast("Nothing numeric in clipboard.");
    }

    fn set_mode(&mut self, mode: CalcMode) {
        self.settings.mode = mode;
        self.calc.set_mode(mode);
        self.save_settings();
    }

    fn toggle_angle(&mut self) {
        let next = match self.calc.angle {
            AngleUnit::Deg => AngleUnit::Rad,
            AngleUnit::Rad => AngleUnit::Deg,
        };
        self.settings.angle = next;
        self.calc.set_angle(next);
        self.save_settings();
    }

    fn handle_keyboard(&mut self, ctx: &egui::Context) {
        if self.dialog.is_some() {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                self.dialog = None;
            }
            return;
        }
        let mut do_copy = false;
        let mut do_paste = false;
        let mut events_copy = Vec::new();
        ctx.input_mut(|i| {
            if i.consume_key(Modifiers::CTRL, Key::Q) {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            if i.consume_key(Modifiers::CTRL, Key::C) {
                do_copy = true;
            }
            if i.consume_key(Modifiers::CTRL, Key::V) {
                do_paste = true;
            }
            if i.consume_key(Modifiers::CTRL, Key::Num1) {
                self.set_mode(CalcMode::Standard);
            }
            if i.consume_key(Modifiers::CTRL, Key::Num2) {
                self.set_mode(CalcMode::Scientific);
            }
            if i.consume_key(Modifiers::CTRL, Key::H) {
                self.settings.show_history = !self.settings.show_history;
                self.save_settings();
            }
            if i.consume_key(Modifiers::NONE, Key::F1) {
                self.dialog = Some(Dialog::Shortcuts);
            }
            if i.consume_key(Modifiers::NONE, Key::Escape) {
                self.calc.clear_all();
            }
            if i.consume_key(Modifiers::NONE, Key::Delete) {
                self.calc.clear_entry();
            }
            if i.consume_key(Modifiers::NONE, Key::Backspace) {
                self.calc.backspace();
            }
            if i.consume_key(Modifiers::NONE, Key::Enter) {
                self.calc.equals();
            }
            events_copy = i.events.clone();
        });
        for ev in events_copy {
            if let egui::Event::Text(text) = ev {
                for ch in text.chars() {
                    match ch {
                        '0'..='9' => self.calc.push_digit(ch),
                        '.' | ',' => self.calc.push_decimal(),
                        '+' => self.calc.push_op(Op::Add),
                        '-' => self.calc.push_op(Op::Sub),
                        '*' | 'x' | 'X' | '×' => self.calc.push_op(Op::Mul),
                        '/' | '÷' => self.calc.push_op(Op::Div),
                        '%' => self.calc.percent(),
                        '=' => self.calc.equals(),
                        '(' | ')' => self.calc.push_paren(ch),
                        '^' => self.calc.push_power(),
                        _ => {}
                    }
                }
            } else if let egui::Event::Paste(text) = ev {
                if !self.calc.paste_number(&text) {
                    self.show_toast("Nothing numeric in clipboard.");
                }
                do_paste = false;
            }
        }
        if do_copy {
            self.copy_display(ctx);
        }
        if do_paste {
            self.paste_clipboard();
        }
    }

    fn settings_menu_contents(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        if ui
            .selectable_label(
                self.calc.mode == CalcMode::Standard,
                format!("{}   {}", self.t("Standard"), self.sc("Ctrl+1")),
            )
            .clicked()
        {
            self.set_mode(CalcMode::Standard);
            ui.close();
        }
        if ui
            .selectable_label(
                self.calc.mode == CalcMode::Scientific,
                format!("{}   {}", self.t("Scientific"), self.sc("Ctrl+2")),
            )
            .clicked()
        {
            self.set_mode(CalcMode::Scientific);
            ui.close();
        }
        ui.separator();
        ui.menu_button(self.t("Skin"), |ui| {
            for theme in Theme::OFFERED {
                if ui
                    .selectable_label(self.settings.theme == theme, self.t(theme.label()))
                    .clicked()
                {
                    self.settings.theme = theme;
                    self.skin = theme.resolve(config::detect_rice());
                    self.apply_theme_and_dark(ctx);
                    self.save_settings();
                    ui.close();
                }
            }
        });
        ui.menu_button(self.t("Appearance"), |ui| {
            let luna = !skin::supports_dark(self.skin);
            for (app, key) in [
                (Appearance::Auto, "Automatic (follow desktop)"),
                (Appearance::Light, "Light"),
                (Appearance::Dark, "Dark"),
            ] {
                let disabled = luna && app == Appearance::Dark;
                let resp = ui.add_enabled(
                    !disabled,
                    egui::Button::selectable(self.settings.appearance == app, self.t(key)),
                );
                if disabled {
                    resp.on_disabled_hover_text(
                        self.t("The Luna skin has no dark variant, like Windows XP."),
                    );
                } else if resp.clicked() {
                    self.settings.appearance = app;
                    self.apply_theme_and_dark(ctx);
                    self.save_settings();
                    ui.close();
                }
            }
        });
        ui.menu_button(self.t("Language"), |ui| {
            for (lang, key) in [
                (Language::Auto, "Automatic"),
                (Language::English, "English"),
                (Language::German, "German"),
            ] {
                if ui
                    .selectable_label(self.settings.language == lang, self.t(key))
                    .clicked()
                {
                    self.settings.language = lang;
                    self.lang = Lang::resolve(lang);
                    self.save_settings();
                    ui.close();
                }
            }
        });
        ui.separator();
        if ui
            .button(format!("{}   {}", self.t("Copy"), self.sc("Ctrl+C")))
            .clicked()
        {
            self.copy_display(ctx);
            ui.close();
        }
        if ui
            .button(format!("{}   {}", self.t("Paste"), self.sc("Ctrl+V")))
            .clicked()
        {
            self.paste_clipboard();
            ui.close();
        }
        ui.separator();
        if ui
            .button(format!(
                "{}   {}",
                self.t("Keyboard shortcuts"),
                self.sc("F1")
            ))
            .clicked()
        {
            self.dialog = Some(Dialog::Shortcuts);
            ui.close();
        }
        if ui.button(self.t("About RiceCalc")).clicked() {
            self.dialog = Some(Dialog::About);
            ui.close();
        }
        ui.separator();
        if ui
            .button(format!("{}   {}", self.t("Quit"), self.sc("Ctrl+Q")))
            .clicked()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            ui.close();
        }
    }

    fn localized_display(&self) -> String {
        if let Some(err) = self.calc.error {
            self.t(err.message_key()).to_owned()
        } else {
            let s = self.calc.display_text();
            if self.lang == Lang::De {
                s.replace('.', ",")
            } else {
                s
            }
        }
    }

    fn show_history_panel(&mut self, ctx: &egui::Context, p: Palette) {
        egui::SidePanel::right("history-panel")
            .exact_width(240.0)
            .resizable(false)
            .frame(
                egui::Frame::NONE
                    .fill(p.panel_bg)
                    .inner_margin(Margin::symmetric(12, 10))
                    .stroke(Stroke::new(1.0_f32, p.border)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let title = skin::heading_text(self.skin, self.t("History"));
                    let title = RichText::new(title).color(p.text).strong();
                    ui.label(if p.phantom {
                        title.font(phantom::font(ctx, 18.0))
                    } else {
                        title
                    });
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        let clear_resp = ui.add_enabled(
                            !self.calc.history.is_empty(),
                            egui::Button::new(RichText::new(self.t("Clear history")).small()),
                        );
                        clear_resp.widget_info(|| {
                            WidgetInfo::labeled(
                                WidgetType::Button,
                                !self.calc.history.is_empty(),
                                self.t("Clear history").to_owned(),
                            )
                        });
                        if clear_resp.clicked() {
                            self.calc.clear_history();
                        }
                    });
                });
                ui.add_space(6.0);
                ui.separator();
                ui.add_space(6.0);
                if self.calc.history.is_empty() {
                    ui.label(RichText::new(self.t("No history yet.")).color(p.subtle));
                } else {
                    let mut recall = None;
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for (idx, entry) in self.calc.history.iter().enumerate() {
                            let (rect, resp) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), 48.0),
                                Sense::click(),
                            );
                            let label = format!("{} = {}", entry.expr, entry.result);
                            resp.widget_info(|| {
                                WidgetInfo::labeled(WidgetType::Button, true, label.clone())
                            });
                            if resp.hovered() {
                                ui.painter().rect_filled(
                                    rect,
                                    CornerRadius::same(if p.phantom { 0 } else { 4 }),
                                    p.hover,
                                );
                            }
                            ui.painter().text(
                                Pos2::new(rect.right() - 8.0, rect.top() + 14.0),
                                Align2::RIGHT_CENTER,
                                format!("{} =", entry.expr),
                                FontId::proportional(11.5),
                                p.subtle,
                            );
                            let res_text = if self.lang == Lang::De {
                                entry.result.replace('.', ",")
                            } else {
                                entry.result.clone()
                            };
                            ui.painter().text(
                                Pos2::new(rect.right() - 8.0, rect.bottom() - 15.0),
                                Align2::RIGHT_CENTER,
                                res_text,
                                if p.phantom {
                                    phantom::font(ctx, 20.0)
                                } else {
                                    FontId::proportional(18.0)
                                },
                                p.text,
                            );
                            if resp.clicked() {
                                recall = Some(idx);
                            }
                            ui.add_space(2.0);
                        }
                    });
                    if let Some(idx) = recall {
                        self.calc.recall_history(idx);
                    }
                }
            });
    }

    fn show_win10(&mut self, ctx: &egui::Context, p: Palette) {
        egui::TopBottomPanel::top("win10-top")
            .exact_height(40.0)
            .frame(
                egui::Frame::NONE
                    .fill(p.menu_bar)
                    .inner_margin(Margin::symmetric(10, 4))
                    .stroke(Stroke::new(1.0_f32, p.border)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let std_sel = self.calc.mode == CalcMode::Standard;
                    let std_btn = ui.selectable_label(std_sel, self.t("Standard"));
                    std_btn.widget_info(|| {
                        WidgetInfo::labeled(
                            WidgetType::Button,
                            true,
                            self.t("Standard mode").to_owned(),
                        )
                    });
                    if std_btn.clicked() {
                        self.set_mode(CalcMode::Standard);
                    }
                    let sci_btn = ui.selectable_label(!std_sel, self.t("Scientific"));
                    sci_btn.widget_info(|| {
                        WidgetInfo::labeled(
                            WidgetType::Button,
                            true,
                            self.t("Scientific mode").to_owned(),
                        )
                    });
                    if sci_btn.clicked() {
                        self.set_mode(CalcMode::Scientific);
                    }
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        let more = ui.button("•••");
                        more.widget_info(|| {
                            WidgetInfo::labeled(WidgetType::Button, true, self.t("More").to_owned())
                        });
                        let pop_mod = skin::menu_popup_style(self.skin, self.dark);
                        egui::Popup::menu(&more).show(|ui| {
                            pop_mod.apply(ui.style_mut());
                            self.settings_menu_contents(ctx, ui);
                        });
                        let hist =
                            ui.selectable_label(self.settings.show_history, self.t("History"));
                        hist.widget_info(|| {
                            WidgetInfo::labeled(
                                WidgetType::Button,
                                true,
                                self.t("Toggle history").to_owned(),
                            )
                        });
                        if hist.clicked() {
                            self.settings.show_history = !self.settings.show_history;
                            self.save_settings();
                        }
                    });
                });
            });

        if self.settings.show_history {
            self.show_history_panel(ctx, p);
        }

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(p.chrome)
                    .inner_margin(Margin::same(10)),
            )
            .show(ctx, |ui| {
                // Display
                let avail_w = ui.available_width();
                let (expr_rect, _) =
                    ui.allocate_exact_size(Vec2::new(avail_w, 22.0), Sense::hover());
                ui.painter().text(
                    Pos2::new(expr_rect.right() - 8.0, expr_rect.center().y),
                    Align2::RIGHT_CENTER,
                    &self.calc.expr_line,
                    FontId::proportional(13.0),
                    p.subtle,
                );
                let display = self.localized_display();
                let font_size = display_font_size(&display, avail_w, 46.0);
                let (disp_rect, _) =
                    ui.allocate_exact_size(Vec2::new(avail_w, 64.0), Sense::hover());
                ui.painter().text(
                    Pos2::new(disp_rect.right() - 8.0, disp_rect.center().y),
                    Align2::RIGHT_CENTER,
                    display,
                    FontId::proportional(font_size),
                    if self.calc.error.is_some() {
                        p.error
                    } else {
                        p.text
                    },
                );
                self.keypad(ui, p);
            });
    }

    /// Memory row and key grid, shared by the Windows 10 and Phantom skins.
    fn keypad(&mut self, ui: &mut egui::Ui, p: Palette) {
        ui.add_space(6.0);

        // Memory row
        let avail_w = ui.available_width();
        let has_mem = self.calc.has_memory();
        let mem_w = (avail_w - 20.0) / 5.0;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 5.0;
            for (label, enabled, key, action) in [
                ("MC", has_mem, "Memory clear", 0),
                ("MR", has_mem, "Memory recall", 1),
                ("M+", true, "Memory add", 2),
                ("M−", true, "Memory subtract", 3),
                ("MS", true, "Memory store", 4),
            ] {
                let resp = win_flat_btn(
                    ui,
                    Vec2::new(mem_w, 28.0),
                    label,
                    WinBtnRole::Func,
                    enabled,
                    p,
                    self.t(key),
                    if enabled {
                        None
                    } else {
                        Some(self.t("Memory is empty"))
                    },
                );
                if resp.clicked() {
                    match action {
                        0 => self.calc.memory_clear(),
                        1 => self.calc.memory_recall(),
                        2 => self.calc.memory_add(),
                        3 => self.calc.memory_sub(),
                        _ => self.calc.memory_store(),
                    }
                }
            }
        });
        ui.add_space(6.0);

        let gap = 5.0;
        let sci = self.calc.mode == CalcMode::Scientific;
        let cols = if sci { 5 } else { 4 };
        let rows = if sci { 7 } else { 6 };
        let cell_w = (ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32;
        let cell_h = ((ui.available_height() - gap * (rows as f32 - 1.0)) / rows as f32).max(38.0);
        let sz = Vec2::new(cell_w, cell_h);

        if sci {
            let angle_lbl = if self.calc.angle == AngleUnit::Deg {
                "DEG"
            } else {
                "RAD"
            };
            let grid: Vec<Vec<(&str, WinBtnRole)>> = vec![
                vec![
                    (angle_lbl, WinBtnRole::Func),
                    ("π", WinBtnRole::Func),
                    ("e", WinBtnRole::Func),
                    ("C", WinBtnRole::Func),
                    ("⌫", WinBtnRole::Func),
                ],
                vec![
                    ("sin", WinBtnRole::Func),
                    ("cos", WinBtnRole::Func),
                    ("tan", WinBtnRole::Func),
                    ("(", WinBtnRole::Func),
                    (")", WinBtnRole::Func),
                ],
                vec![
                    ("ln", WinBtnRole::Func),
                    ("log", WinBtnRole::Func),
                    ("x²", WinBtnRole::Func),
                    ("√", WinBtnRole::Func),
                    ("÷", WinBtnRole::Func),
                ],
                vec![
                    ("x^y", WinBtnRole::Func),
                    ("7", WinBtnRole::Digit),
                    ("8", WinBtnRole::Digit),
                    ("9", WinBtnRole::Digit),
                    ("×", WinBtnRole::Func),
                ],
                vec![
                    ("10^x", WinBtnRole::Func),
                    ("4", WinBtnRole::Digit),
                    ("5", WinBtnRole::Digit),
                    ("6", WinBtnRole::Digit),
                    ("−", WinBtnRole::Func),
                ],
                vec![
                    ("e^x", WinBtnRole::Func),
                    ("1", WinBtnRole::Digit),
                    ("2", WinBtnRole::Digit),
                    ("3", WinBtnRole::Digit),
                    ("+", WinBtnRole::Func),
                ],
                vec![
                    ("n!", WinBtnRole::Func),
                    ("±", WinBtnRole::Digit),
                    ("0", WinBtnRole::Digit),
                    (".", WinBtnRole::Digit),
                    ("=", WinBtnRole::Accent),
                ],
            ];
            self.render_win_grid(ui, &grid, sz, gap, p);
        } else {
            let grid: Vec<Vec<(&str, WinBtnRole)>> = vec![
                vec![
                    ("%", WinBtnRole::Func),
                    ("CE", WinBtnRole::Func),
                    ("C", WinBtnRole::Func),
                    ("⌫", WinBtnRole::Func),
                ],
                vec![
                    ("1/x", WinBtnRole::Func),
                    ("x²", WinBtnRole::Func),
                    ("√", WinBtnRole::Func),
                    ("÷", WinBtnRole::Func),
                ],
                vec![
                    ("7", WinBtnRole::Digit),
                    ("8", WinBtnRole::Digit),
                    ("9", WinBtnRole::Digit),
                    ("×", WinBtnRole::Func),
                ],
                vec![
                    ("4", WinBtnRole::Digit),
                    ("5", WinBtnRole::Digit),
                    ("6", WinBtnRole::Digit),
                    ("−", WinBtnRole::Func),
                ],
                vec![
                    ("1", WinBtnRole::Digit),
                    ("2", WinBtnRole::Digit),
                    ("3", WinBtnRole::Digit),
                    ("+", WinBtnRole::Func),
                ],
                vec![
                    ("±", WinBtnRole::Digit),
                    ("0", WinBtnRole::Digit),
                    (".", WinBtnRole::Digit),
                    ("=", WinBtnRole::Accent),
                ],
            ];
            self.render_win_grid(ui, &grid, sz, gap, p);
        }
    }

    fn show_phantom(&mut self, ctx: &egui::Context, p: Palette) {
        let sci = self.calc.mode == CalcMode::Scientific;
        let mode = if sci { "Scientific" } else { "Standard" };
        phantom::caption(
            ctx,
            "RiceCalc",
            &self.t(mode).to_uppercase(),
            self.lang == Lang::De,
        );
        egui::TopBottomPanel::top("phantom-modes")
            .exact_height(42.0)
            .frame(
                egui::Frame::NONE
                    .fill(phantom::INK)
                    .inner_margin(Margin::symmetric(14, 7)),
            )
            .show_separator_line(false)
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    for (label, name, target) in [
                        ("Standard", "Standard mode", CalcMode::Standard),
                        ("Scientific", "Scientific mode", CalcMode::Scientific),
                    ] {
                        let tone = if self.calc.mode == target {
                            Tone::Main
                        } else {
                            Tone::Light
                        };
                        if phantom::button(ui, self.t(label), self.t(name), tone, true).clicked() {
                            self.set_mode(target);
                        }
                    }
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        let more = phantom::button(ui, "•••", self.t("More"), Tone::Dark, true);
                        let pop_mod = skin::menu_popup_style(self.skin, self.dark);
                        egui::Popup::menu(&more).show(|ui| {
                            pop_mod.apply(ui.style_mut());
                            self.settings_menu_contents(ctx, ui);
                        });
                        let tone = if self.settings.show_history {
                            Tone::Main
                        } else {
                            Tone::Dark
                        };
                        let name = self.t("Toggle history");
                        if phantom::button(ui, self.t("History"), name, tone, true).clicked() {
                            self.settings.show_history = !self.settings.show_history;
                            self.save_settings();
                        }
                    });
                });
            });
        if self.settings.show_history {
            self.show_history_panel(ctx, p);
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.inner_margin(Margin::symmetric(14, 12)))
            .show(ctx, |ui| {
                phantom::backdrop(
                    ui.painter(),
                    ui.max_rect().expand2(Vec2::new(14.0, 12.0)),
                    p.dark,
                );
                let (rect, _) =
                    ui.allocate_exact_size(Vec2::new(ui.available_width(), 112.0), Sense::hover());
                let painter = ui.painter();
                let sheet = Rect::from_min_max(rect.min + Vec2::new(0.0, 8.0), rect.max);
                phantom::card(painter, sheet, phantom::INK, phantom::PAPER);
                let corner = sheet.right_top() + Vec2::new(-10.0, 4.0);
                phantom::star(
                    painter,
                    corner,
                    13.0,
                    phantom::PAPER,
                    Stroke::new(2.0_f32, phantom::INK),
                );
                phantom::star(painter, corner, 6.0, phantom::RED, Stroke::NONE);
                let right = sheet.right() - 24.0;
                let width = sheet.width() - 44.0;
                let at = Pos2::new(sheet.left() + 12.0, rect.top() + 11.0);
                let tag = phantom::tag(
                    painter,
                    at,
                    self.t("Result"),
                    11.0,
                    phantom::PAPER,
                    phantom::INK,
                );
                phantom::text(
                    painter,
                    Pos2::new(right, sheet.top() + 24.0),
                    Align2::RIGHT_CENTER,
                    &self.calc.expr_line,
                    FontId::proportional(13.0),
                    Color32::from_gray(0xB8),
                    right - tag.right() - 10.0,
                );
                let display = self.localized_display();
                let color = if self.calc.error.is_some() {
                    phantom::RED_HOT
                } else {
                    phantom::PAPER
                };
                phantom::text(
                    painter,
                    Pos2::new(right, sheet.top() + 61.0),
                    Align2::RIGHT_CENTER,
                    &display,
                    phantom::fitted(ctx, &display, 50.0, width),
                    color,
                    width,
                );
                self.keypad(ui, p);
            });
        phantom::edges(ctx);
    }

    fn render_win_grid(
        &mut self,
        ui: &mut egui::Ui,
        grid: &[Vec<(&str, WinBtnRole)>],
        sz: Vec2,
        gap: f32,
        p: Palette,
    ) {
        ui.spacing_mut().item_spacing = Vec2::splat(gap);
        for row in grid {
            ui.horizontal(|ui| {
                for &(lbl, role) in row {
                    let shown = if lbl == "." && self.lang == Lang::De {
                        ","
                    } else {
                        lbl
                    };
                    let a11y = self.key_a11y(lbl);
                    if win_flat_btn(ui, sz, shown, role, true, p, a11y, None).clicked() {
                        self.press_key_label(lbl);
                    }
                }
            });
        }
    }

    fn show_luna(&mut self, ctx: &egui::Context, p: Palette) {
        egui::TopBottomPanel::top("luna-menu")
            .exact_height(24.0)
            .frame(
                egui::Frame::NONE
                    .fill(p.menu_bar)
                    .inner_margin(Margin::symmetric(4, 1))
                    .stroke(Stroke::new(1.0_f32, rgb(0xACA899))),
            )
            .show(ctx, |ui| {
                let bar_mod = skin::menu_bar_style(self.skin, self.dark);
                let pop_mod = skin::menu_popup_style(self.skin, self.dark);
                egui::MenuBar::new().ui(ui, |ui| {
                    bar_mod.apply(ui.style_mut());
                    ui.menu_button(self.t("Edit"), |ui| {
                        pop_mod.apply(ui.style_mut());
                        if ui
                            .button(format!("{}   {}", self.t("Copy"), self.sc("Ctrl+C")))
                            .clicked()
                        {
                            self.copy_display(ctx);
                            ui.close();
                        }
                        if ui
                            .button(format!("{}   {}", self.t("Paste"), self.sc("Ctrl+V")))
                            .clicked()
                        {
                            self.paste_clipboard();
                            ui.close();
                        }
                    });
                    ui.menu_button(self.t("View"), |ui| {
                        pop_mod.apply(ui.style_mut());
                        if ui
                            .selectable_label(
                                self.calc.mode == CalcMode::Standard,
                                self.t("Standard"),
                            )
                            .clicked()
                        {
                            self.set_mode(CalcMode::Standard);
                            ui.close();
                        }
                        if ui
                            .selectable_label(
                                self.calc.mode == CalcMode::Scientific,
                                self.t("Scientific"),
                            )
                            .clicked()
                        {
                            self.set_mode(CalcMode::Scientific);
                            ui.close();
                        }
                        ui.separator();
                        if ui
                            .selectable_label(self.settings.show_history, self.t("History"))
                            .clicked()
                        {
                            self.settings.show_history = !self.settings.show_history;
                            self.save_settings();
                            ui.close();
                        }
                        ui.separator();
                        self.settings_menu_contents(ctx, ui);
                    });
                    ui.menu_button(self.t("Help"), |ui| {
                        pop_mod.apply(ui.style_mut());
                        if ui
                            .button(format!(
                                "{}   {}",
                                self.t("Keyboard shortcuts"),
                                self.sc("F1")
                            ))
                            .clicked()
                        {
                            self.dialog = Some(Dialog::Shortcuts);
                            ui.close();
                        }
                        if ui.button(self.t("About RiceCalc")).clicked() {
                            self.dialog = Some(Dialog::About);
                            ui.close();
                        }
                    });
                });
            });

        if self.settings.show_history {
            self.show_history_panel(ctx, p);
        }

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(p.chrome)
                    .inner_margin(Margin::same(12)),
            )
            .show(ctx, |ui| {
                // Classic XP sunken white display box
                let avail_w = ui.available_width();
                let (disp_box, _) =
                    ui.allocate_exact_size(Vec2::new(avail_w, 56.0), Sense::hover());
                let painter = ui.painter();
                painter.rect_filled(disp_box, CornerRadius::same(1), Color32::WHITE);
                painter.rect_stroke(
                    disp_box,
                    CornerRadius::same(1),
                    Stroke::new(1.0_f32, rgb(0x7F9DB9)),
                    StrokeKind::Inside,
                );
                if !self.calc.expr_line.is_empty() {
                    painter.text(
                        Pos2::new(disp_box.right() - 10.0, disp_box.top() + 13.0),
                        Align2::RIGHT_CENTER,
                        &self.calc.expr_line,
                        FontId::proportional(11.0),
                        rgb(0x555555),
                    );
                }
                let display = self.localized_display();
                let fs = display_font_size(&display, avail_w - 20.0, 28.0);
                painter.text(
                    Pos2::new(disp_box.right() - 10.0, disp_box.bottom() - 20.0),
                    Align2::RIGHT_CENTER,
                    display,
                    FontId::monospace(fs),
                    if self.calc.error.is_some() {
                        rgb(0xA00000)
                    } else {
                        Color32::BLACK
                    },
                );
                ui.add_space(10.0);

                let gap = 6.0;
                let has_mem = self.calc.has_memory();
                let sci = self.calc.mode == CalcMode::Scientific;
                let total_w = ui.available_width();

                // Top XP row: sunken [M] box + Backspace / CE / C
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    let (m_rect, m_resp) =
                        ui.allocate_exact_size(Vec2::new(50.0, 32.0), Sense::hover());
                    m_resp.widget_info(|| {
                        WidgetInfo::labeled(
                            WidgetType::Label,
                            true,
                            if has_mem {
                                "M"
                            } else {
                                self.t("Memory is empty")
                            }
                            .to_owned(),
                        )
                    });
                    ui.painter()
                        .rect_filled(m_rect, CornerRadius::same(0), p.chrome);
                    ui.painter().rect_stroke(
                        m_rect,
                        CornerRadius::same(0),
                        Stroke::new(1.0_f32, rgb(0x808080)),
                        StrokeKind::Inside,
                    );
                    if has_mem {
                        ui.painter().text(
                            m_rect.center(),
                            Align2::CENTER_CENTER,
                            "M",
                            FontId::proportional(13.0),
                            Color32::BLACK,
                        );
                    }
                    let bw = (total_w - 50.0 - gap * 3.0) / 3.0;
                    for (lbl, key) in [
                        ("Backspace", "Backspace"),
                        ("CE", "Clear entry"),
                        ("C", "Clear all"),
                    ] {
                        if luna_3d_btn(
                            ui,
                            Vec2::new(bw, 32.0),
                            lbl,
                            rgb(0xA00000),
                            true,
                            self.t(key),
                            None,
                        )
                        .clicked()
                        {
                            self.press_key_label(lbl);
                        }
                    }
                });
                ui.add_space(8.0);

                let rows = 4;
                let cell_h =
                    ((ui.available_height() - gap * (rows as f32 - 1.0)) / rows as f32).max(40.0);
                let mem_col = ["MC", "MR", "MS", "M+"];
                let num_cols = if sci { 7 } else { 5 };
                let cw = (total_w - gap * (num_cols as f32)) / (num_cols as f32 + 1.0);
                let std_rows = [
                    ["7", "8", "9", "÷", "√"],
                    ["4", "5", "6", "×", "%"],
                    ["1", "2", "3", "−", "1/x"],
                    ["0", "±", ".", "+", "="],
                ];
                let angle_lbl = if self.calc.angle == AngleUnit::Deg {
                    "DEG"
                } else {
                    "RAD"
                };
                let sci_extra = [
                    [angle_lbl, "sin"],
                    ["cos", "tan"],
                    ["ln", "log"],
                    ["x^y", "n!"],
                ];

                ui.spacing_mut().item_spacing = Vec2::splat(gap);
                for r in 0..4 {
                    ui.horizontal(|ui| {
                        if sci {
                            for &sl in &sci_extra[r] {
                                if luna_3d_btn(
                                    ui,
                                    Vec2::new(cw, cell_h),
                                    sl,
                                    rgb(0x5B2C83),
                                    true,
                                    self.key_a11y(sl),
                                    None,
                                )
                                .clicked()
                                {
                                    self.press_key_label(sl);
                                }
                            }
                        }
                        let ml = mem_col[r];
                        let m_enabled = match ml {
                            "MC" | "MR" => has_mem,
                            _ => true,
                        };
                        let m_tip = if m_enabled {
                            None
                        } else {
                            Some(self.t("Memory is empty"))
                        };
                        if luna_3d_btn(
                            ui,
                            Vec2::new(cw, cell_h),
                            ml,
                            rgb(0xA00000),
                            m_enabled,
                            self.key_a11y(ml),
                            m_tip,
                        )
                        .clicked()
                        {
                            self.press_key_label(ml);
                        }
                        for &lbl in &std_rows[r] {
                            let fg = match lbl {
                                "÷" | "×" | "−" | "+" | "=" => rgb(0xA00000),
                                _ => rgb(0x0000B0),
                            };
                            let shown = if lbl == "." && self.lang == Lang::De {
                                ","
                            } else {
                                lbl
                            };
                            if luna_3d_btn(
                                ui,
                                Vec2::new(cw, cell_h),
                                shown,
                                fg,
                                true,
                                self.key_a11y(lbl),
                                None,
                            )
                            .clicked()
                            {
                                self.press_key_label(lbl);
                            }
                        }
                    });
                }
            });
    }

    fn show_meridian(&mut self, ctx: &egui::Context, p: Palette) {
        egui::TopBottomPanel::top("mac-top")
            .exact_height(40.0)
            .frame(
                egui::Frame::NONE
                    .fill(p.menu_bar)
                    .inner_margin(Margin::symmetric(12, 6))
                    .stroke(Stroke::new(1.0_f32, p.border)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    let std_sel = self.calc.mode == CalcMode::Standard;
                    if ui.selectable_label(std_sel, self.t("Standard")).clicked() {
                        self.set_mode(CalcMode::Standard);
                    }
                    if ui
                        .selectable_label(!std_sel, self.t("Scientific"))
                        .clicked()
                    {
                        self.set_mode(CalcMode::Scientific);
                    }
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        let more = ui.button("•••");
                        more.widget_info(|| {
                            WidgetInfo::labeled(WidgetType::Button, true, self.t("More").to_owned())
                        });
                        let pop_mod = skin::menu_popup_style(self.skin, self.dark);
                        egui::Popup::menu(&more).show(|ui| {
                            pop_mod.apply(ui.style_mut());
                            self.settings_menu_contents(ctx, ui);
                        });
                        if ui
                            .selectable_label(self.settings.show_history, self.t("History"))
                            .clicked()
                        {
                            self.settings.show_history = !self.settings.show_history;
                            self.save_settings();
                        }
                    });
                });
            });

        if self.settings.show_history {
            self.show_history_panel(ctx, p);
        }

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(p.chrome)
                    .inner_margin(Margin::same(16)),
            )
            .show(ctx, |ui| {
                let avail_w = ui.available_width();
                let gap = 10.0;
                let sci = self.calc.mode == CalcMode::Scientific;
                let cols = if sci { 7 } else { 4 };
                let rows = 5;
                let disp_reserved = 102.0;
                let max_d_w = (avail_w - gap * (cols as f32 - 1.0)) / cols as f32;
                let max_d_h = (ui.available_height() - disp_reserved - gap * (rows as f32 - 1.0))
                    / rows as f32;
                let d = max_d_w.min(max_d_h).max(40.0);
                let grid_w = d * cols as f32 + gap * (cols as f32 - 1.0);
                let left_pad = ((avail_w - grid_w) * 0.5).max(0.0);

                let (expr_rect, _) =
                    ui.allocate_exact_size(Vec2::new(avail_w, 20.0), Sense::hover());
                let right_x = expr_rect.left() + left_pad + grid_w - 8.0;
                ui.painter().text(
                    Pos2::new(right_x, expr_rect.center().y),
                    Align2::RIGHT_CENTER,
                    &self.calc.expr_line,
                    FontId::proportional(14.0),
                    p.subtle,
                );
                let display = self.localized_display();
                let fs = display_font_size(&display, grid_w, 56.0);
                let (disp_rect, _) =
                    ui.allocate_exact_size(Vec2::new(avail_w, 72.0), Sense::hover());
                ui.painter().text(
                    Pos2::new(right_x, disp_rect.center().y),
                    Align2::RIGHT_CENTER,
                    display,
                    FontId::proportional(fs),
                    if self.calc.error.is_some() {
                        p.error
                    } else {
                        p.text
                    },
                );
                ui.add_space(10.0);

                let angle_lbl = if self.calc.angle == AngleUnit::Deg {
                    "DEG"
                } else {
                    "RAD"
                };
                let clear_lbl = if self.calc.input == "0" && self.calc.expr_line.is_empty() {
                    "AC"
                } else {
                    "C"
                };
                let pending = self.calc.pending_op();
                let sci_cols = [
                    [
                        ("(", MacBtnRole::Sci),
                        (")", MacBtnRole::Sci),
                        (angle_lbl, MacBtnRole::Sci),
                    ],
                    [
                        ("sin", MacBtnRole::Sci),
                        ("cos", MacBtnRole::Sci),
                        ("tan", MacBtnRole::Sci),
                    ],
                    [
                        ("ln", MacBtnRole::Sci),
                        ("log", MacBtnRole::Sci),
                        ("x^y", MacBtnRole::Sci),
                    ],
                    [
                        ("π", MacBtnRole::Sci),
                        ("e", MacBtnRole::Sci),
                        ("√", MacBtnRole::Sci),
                    ],
                    [
                        ("x²", MacBtnRole::Sci),
                        ("1/x", MacBtnRole::Sci),
                        ("n!", MacBtnRole::Sci),
                    ],
                ];
                let main_rows = [
                    [
                        (clear_lbl, MacBtnRole::Util),
                        ("±", MacBtnRole::Util),
                        ("%", MacBtnRole::Util),
                        ("÷", MacBtnRole::Op),
                    ],
                    [
                        ("7", MacBtnRole::Digit),
                        ("8", MacBtnRole::Digit),
                        ("9", MacBtnRole::Digit),
                        ("×", MacBtnRole::Op),
                    ],
                    [
                        ("4", MacBtnRole::Digit),
                        ("5", MacBtnRole::Digit),
                        ("6", MacBtnRole::Digit),
                        ("−", MacBtnRole::Op),
                    ],
                    [
                        ("1", MacBtnRole::Digit),
                        ("2", MacBtnRole::Digit),
                        ("3", MacBtnRole::Digit),
                        ("+", MacBtnRole::Op),
                    ],
                ];

                ui.spacing_mut().item_spacing = Vec2::splat(gap);
                for r in 0..4 {
                    ui.horizontal(|ui| {
                        ui.add_space(left_pad);
                        if sci {
                            for &(lbl, role) in &sci_cols[r] {
                                if mac_round_btn(
                                    ui,
                                    Vec2::splat(d),
                                    lbl,
                                    role,
                                    false,
                                    p,
                                    self.key_a11y(lbl),
                                )
                                .clicked()
                                {
                                    self.press_key_label(lbl);
                                }
                            }
                        }
                        for &(lbl, role) in &main_rows[r] {
                            let is_active = matches!(
                                (pending, lbl),
                                (Some(Op::Div), "÷")
                                    | (Some(Op::Mul), "×")
                                    | (Some(Op::Sub), "−")
                                    | (Some(Op::Add), "+")
                            );
                            if mac_round_btn(
                                ui,
                                Vec2::splat(d),
                                lbl,
                                role,
                                is_active,
                                p,
                                self.key_a11y(lbl),
                            )
                            .clicked()
                            {
                                self.press_key_label(lbl);
                            }
                        }
                    });
                }
                // Bottom row with pill-shaped 0
                ui.horizontal(|ui| {
                    ui.add_space(left_pad);
                    if sci {
                        for &(lbl, role) in &sci_cols[4] {
                            if mac_round_btn(
                                ui,
                                Vec2::splat(d),
                                lbl,
                                role,
                                false,
                                p,
                                self.key_a11y(lbl),
                            )
                            .clicked()
                            {
                                self.press_key_label(lbl);
                            }
                        }
                    }
                    if mac_round_btn(
                        ui,
                        Vec2::new(d * 2.0 + gap, d),
                        "0",
                        MacBtnRole::Digit,
                        false,
                        p,
                        "0",
                    )
                    .clicked()
                    {
                        self.press_key_label("0");
                    }
                    let dot = if self.lang == Lang::De { "," } else { "." };
                    if mac_round_btn(
                        ui,
                        Vec2::splat(d),
                        dot,
                        MacBtnRole::Digit,
                        false,
                        p,
                        self.key_a11y("."),
                    )
                    .clicked()
                    {
                        self.press_key_label(".");
                    }
                    if mac_round_btn(
                        ui,
                        Vec2::splat(d),
                        "=",
                        MacBtnRole::Op,
                        false,
                        p,
                        self.t("Equals"),
                    )
                    .clicked()
                    {
                        self.press_key_label("=");
                    }
                });
            });
    }

    fn key_a11y<'a>(&'a self, lbl: &'a str) -> &'a str {
        match lbl {
            "MC" => self.t("Memory clear"),
            "MR" => self.t("Memory recall"),
            "MS" => self.t("Memory store"),
            "M+" => self.t("Memory add"),
            "M−" => self.t("Memory subtract"),
            "CE" => self.t("Clear entry"),
            "C" | "AC" => self.t("Clear all"),
            "⌫" | "Backspace" => self.t("Backspace"),
            "=" => self.t("Equals"),
            "±" => self.t("Negate"),
            "%" => self.t("Percent"),
            "1/x" => self.t("Reciprocal"),
            "x²" => self.t("Square"),
            "√" => self.t("Square root"),
            "DEG" | "RAD" => self.t("Degrees / Radians"),
            other => other,
        }
    }

    fn press_key_label(&mut self, lbl: &str) {
        match lbl {
            s if s.len() == 1 && s.as_bytes()[0].is_ascii_digit() => {
                if let Some(ch) = s.chars().next() {
                    self.calc.push_digit(ch);
                }
            }
            "." | "," => self.calc.push_decimal(),
            "+" => self.calc.push_op(Op::Add),
            "−" => self.calc.push_op(Op::Sub),
            "×" => self.calc.push_op(Op::Mul),
            "÷" => self.calc.push_op(Op::Div),
            "=" => self.calc.equals(),
            "C" | "AC" => self.calc.clear_all(),
            "CE" => self.calc.clear_entry(),
            "⌫" | "Backspace" => self.calc.backspace(),
            "±" => self.calc.negate(),
            "%" => self.calc.percent(),
            "1/x" => self.calc.reciprocal(),
            "x²" => self.calc.square(),
            "√" => self.calc.sqrt(),
            "MC" => self.calc.memory_clear(),
            "MR" => self.calc.memory_recall(),
            "MS" => self.calc.memory_store(),
            "M+" => self.calc.memory_add(),
            "M−" => self.calc.memory_sub(),
            "DEG" | "RAD" => self.toggle_angle(),
            "sin" => self.calc.apply_sci_fn(SciFn::Sin),
            "cos" => self.calc.apply_sci_fn(SciFn::Cos),
            "tan" => self.calc.apply_sci_fn(SciFn::Tan),
            "ln" => self.calc.apply_sci_fn(SciFn::Ln),
            "log" => self.calc.apply_sci_fn(SciFn::Log10),
            "x^y" => self.calc.push_power(),
            "10^x" => self.calc.apply_sci_fn(SciFn::TenPow),
            "e^x" => self.calc.apply_sci_fn(SciFn::Exp),
            "n!" => self.calc.apply_sci_fn(SciFn::Factorial),
            "π" => self.calc.push_const("π", std::f64::consts::PI),
            "e" => self.calc.push_const("e", std::f64::consts::E),
            "(" => self.calc.push_paren('('),
            ")" => self.calc.push_paren(')'),
            _ => {}
        }
    }

    fn show_dialogs(&mut self, ctx: &egui::Context, p: Palette) {
        let Some(dialog) = self.dialog.take() else {
            return;
        };
        let mut keep = true;
        match dialog {
            Dialog::About => {
                if self.icon_tex.is_none() {
                    self.icon_tex = app_icon().map(|icon| {
                        let image = egui::ColorImage::from_rgba_unmultiplied(
                            [icon.width as usize, icon.height as usize],
                            &icon.rgba,
                        );
                        ctx.load_texture("ricecalc-icon", image, egui::TextureOptions::LINEAR)
                    });
                }
                egui::Window::new(skin::heading_text(self.skin, self.t("About RiceCalc")))
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                    .frame(
                        egui::Frame::window(&ctx.style())
                            .fill(p.panel_bg)
                            .stroke(Stroke::new(1.0_f32, p.border)),
                    )
                    .show(ctx, |ui| {
                        ui.vertical_centered(|ui| {
                            if let Some(tex) = &self.icon_tex {
                                ui.image((tex.id(), Vec2::splat(72.0)));
                            }
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(format!("RiceCalc {}", env!("CARGO_PKG_VERSION")))
                                    .strong()
                                    .color(p.text)
                                    .size(16.0),
                            );
                            ui.label(self.t("A small riceable calculator for RiceBowl."));
                            ui.add_space(10.0);
                            if phantom::dialog_button(
                                ui,
                                self.skin == Theme::Phantom,
                                self.t("OK"),
                                true,
                            )
                            .clicked()
                            {
                                keep = false;
                            }
                        });
                    });
            }
            Dialog::Shortcuts => {
                egui::Window::new(skin::heading_text(self.skin, self.t("Keyboard shortcuts")))
                    .collapsible(false)
                    .resizable(false)
                    .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                    .frame(
                        egui::Frame::window(&ctx.style())
                            .fill(p.panel_bg)
                            .stroke(Stroke::new(1.0_f32, p.border)),
                    )
                    .show(ctx, |ui| {
                        egui::Grid::new("rc-shortcuts")
                            .num_columns(2)
                            .spacing([20.0, 4.0])
                            .show(ui, |ui| {
                                for (k, desc) in [
                                    ("0-9, + - * /", "Enter digits and operators"),
                                    ("Enter / =", "Equals"),
                                    ("Backspace", "Backspace"),
                                    ("Del", "Clear entry"),
                                    ("Esc", "Clear all"),
                                    ("Ctrl+C", "Copy"),
                                    ("Ctrl+V", "Paste"),
                                    ("Ctrl+1", "Standard mode"),
                                    ("Ctrl+2", "Scientific mode"),
                                    ("Ctrl+H", "Toggle history"),
                                    ("Ctrl+Q", "Quit"),
                                ] {
                                    ui.label(
                                        RichText::new(self.sc(k))
                                            .monospace()
                                            .strong()
                                            .color(p.text),
                                    );
                                    ui.label(self.t(desc));
                                    ui.end_row();
                                }
                            });
                        ui.add_space(10.0);
                        if phantom::dialog_button(
                            ui,
                            self.skin == Theme::Phantom,
                            self.t("Close"),
                            false,
                        )
                        .clicked()
                        {
                            keep = false;
                        }
                    });
            }
        }
        if keep {
            self.dialog = Some(dialog);
        }
    }
}

impl eframe::App for RicecalcApp {
    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        phantom::fix_input(ctx, raw);
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let scheme_changed = self.poll_system_scheme(ctx);
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(self.was_focused));
        let regained_focus = focused && !self.was_focused;
        self.was_focused = focused;
        if scheme_changed || regained_focus {
            self.refresh_skin(ctx);
        }
        self.handle_keyboard(ctx);
        phantom::sync_frame(ctx, self.skin == Theme::Phantom);

        let custom = (self.settings.theme == Theme::System)
            .then_some(self.active_theme.as_ref())
            .flatten();
        let p = skin::palette_with_override(self.skin, self.dark, custom);
        match self.skin {
            Theme::Luna => self.show_luna(ctx, p),
            Theme::Macos => self.show_meridian(ctx, p),
            Theme::Phantom => self.show_phantom(ctx, p),
            _ => self.show_win10(ctx, p),
        }
        self.show_dialogs(ctx, p);

        if let Some((msg, until)) = &self.toast {
            if Instant::now() < *until {
                let sr = ctx.content_rect();
                let pill = Rect::from_center_size(
                    Pos2::new(sr.center().x, sr.bottom() - 26.0),
                    Vec2::new((msg.len() as f32 * 7.2 + 24.0).min(sr.width() - 24.0), 26.0),
                );
                let painter = ctx.layer_painter(egui::LayerId::new(
                    egui::Order::Foreground,
                    egui::Id::new("rc-toast"),
                ));
                let toast_radius = if p.phantom { 0 } else { 6 };
                painter.rect_filled(
                    pill,
                    CornerRadius::same(toast_radius),
                    Color32::from_black_alpha(190),
                );
                painter.text(
                    pill.center(),
                    Align2::CENTER_CENTER,
                    msg,
                    FontId::proportional(12.0),
                    Color32::WHITE,
                );
            } else {
                self.toast = None;
            }
        }

        if let Some(started) = self.bench_started.take() {
            eprintln!("first_frame_ms={}", started.elapsed().as_millis());
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

fn display_font_size(text: &str, max_width: f32, base: f32) -> f32 {
    let chars = text.chars().count().max(1) as f32;
    let est = max_width / (chars * 0.62);
    base.min(est).max(16.0)
}

#[allow(clippy::too_many_arguments)]
fn win_flat_btn(
    ui: &mut egui::Ui,
    size: Vec2,
    label: &str,
    role: WinBtnRole,
    enabled: bool,
    p: Palette,
    a11y: &str,
    disabled_tip: Option<&str>,
) -> egui::Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, a11y.to_owned()));
    let hovered = enabled && resp.hovered();
    let pressed = enabled && resp.is_pointer_button_down_on();
    if p.phantom {
        return phantom_btn(ui, rect, resp, label, role, enabled, disabled_tip);
    }
    let (bg, fg) = match (role, p.dark) {
        (WinBtnRole::Accent, _) => (
            if pressed {
                rgb(0x005A9E)
            } else if hovered {
                rgb(0x1982D8)
            } else {
                rgb(0x0078D7)
            },
            Color32::WHITE,
        ),
        (WinBtnRole::Digit, true) => (
            if pressed {
                rgb(0x4A4A4A)
            } else if hovered {
                rgb(0x3D3D3D)
            } else {
                rgb(0x333333)
            },
            Color32::WHITE,
        ),
        (WinBtnRole::Digit, false) => (
            if pressed {
                rgb(0xD5D5D5)
            } else if hovered {
                rgb(0xE8E8E8)
            } else {
                Color32::WHITE
            },
            rgb(0x1A1A1A),
        ),
        (WinBtnRole::Func, true) => (
            if pressed {
                rgb(0x3E3E3E)
            } else if hovered {
                rgb(0x363636)
            } else {
                rgb(0x2B2B2B)
            },
            if enabled {
                Color32::WHITE
            } else {
                rgb(0x6E6E6E)
            },
        ),
        (WinBtnRole::Func, false) => (
            if pressed {
                rgb(0xD0D0D0)
            } else if hovered {
                rgb(0xE0E0E0)
            } else {
                rgb(0xEBEBEB)
            },
            if enabled {
                rgb(0x1A1A1A)
            } else {
                rgb(0x9A9A9A)
            },
        ),
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(2), bg);
    painter.rect_stroke(
        rect,
        CornerRadius::same(2),
        Stroke::new(
            1.0_f32,
            if role == WinBtnRole::Accent {
                rgb(0x006CBE)
            } else {
                p.border
            },
        ),
        StrokeKind::Inside,
    );
    if label == "⌫" {
        let c = rect.center();
        let st = Stroke::new(1.5_f32, fg);
        let pts = vec![
            Pos2::new(c.x - 10.0, c.y),
            Pos2::new(c.x - 4.0, c.y - 6.0),
            Pos2::new(c.x + 9.0, c.y - 6.0),
            Pos2::new(c.x + 9.0, c.y + 6.0),
            Pos2::new(c.x - 4.0, c.y + 6.0),
            Pos2::new(c.x - 10.0, c.y),
        ];
        painter.add(egui::Shape::line(pts, st));
        painter.line_segment(
            [
                Pos2::new(c.x - 1.0, c.y - 3.0),
                Pos2::new(c.x + 5.0, c.y + 3.0),
            ],
            st,
        );
        painter.line_segment(
            [
                Pos2::new(c.x + 5.0, c.y - 3.0),
                Pos2::new(c.x - 1.0, c.y + 3.0),
            ],
            st,
        );
    } else {
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(if role == WinBtnRole::Digit {
                19.0
            } else {
                14.5
            }),
            fg,
        );
    }
    if !enabled && let Some(tip) = disabled_tip {
        resp.on_disabled_hover_text(tip)
    } else {
        resp
    }
}

#[allow(clippy::too_many_arguments)]
fn phantom_btn(
    ui: &mut egui::Ui,
    rect: Rect,
    resp: egui::Response,
    label: &str,
    role: WinBtnRole,
    enabled: bool,
    disabled_tip: Option<&str>,
) -> egui::Response {
    let tone = match role {
        WinBtnRole::Accent => Tone::Main,
        WinBtnRole::Digit => Tone::Dark,
        WinBtnRole::Func => Tone::Light,
    };
    let (body, fg) = phantom::plate(ui.painter(), rect, &resp, tone, enabled);
    let painter = ui.painter();
    if label == "⌫" {
        let c = body.center();
        let st = Stroke::new(2.0_f32, fg);
        let pts = vec![
            Pos2::new(c.x - 10.0, c.y),
            Pos2::new(c.x - 4.0, c.y - 6.0),
            Pos2::new(c.x + 9.0, c.y - 6.0),
            Pos2::new(c.x + 9.0, c.y + 6.0),
            Pos2::new(c.x - 4.0, c.y + 6.0),
            Pos2::new(c.x - 10.0, c.y),
        ];
        painter.add(egui::Shape::line(pts, st));
        for (a, b) in [((-1.0, -3.0), (5.0, 3.0)), ((5.0, -3.0), (-1.0, 3.0))] {
            painter.line_segment(
                [
                    Pos2::new(c.x + a.0, c.y + a.1),
                    Pos2::new(c.x + b.0, c.y + b.1),
                ],
                st,
            );
        }
    } else {
        let size = match label {
            "÷" | "×" | "−" | "+" | "=" | "±" | "." | "," => 34.0,
            _ if role == WinBtnRole::Digit => 24.0,
            _ => 17.0,
        };
        painter.text(
            body.center(),
            Align2::CENTER_CENTER,
            label,
            phantom::fitted(ui.ctx(), label, size, body.width() * 0.76),
            fg,
        );
    }
    if !enabled && let Some(tip) = disabled_tip {
        resp.on_disabled_hover_text(tip)
    } else {
        resp
    }
}

fn luna_3d_btn(
    ui: &mut egui::Ui,
    size: Vec2,
    label: &str,
    fg: Color32,
    enabled: bool,
    a11y: &str,
    disabled_tip: Option<&str>,
) -> egui::Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, a11y.to_owned()));
    let hovered = enabled && resp.hovered();
    let pressed = enabled && resp.is_pointer_button_down_on();
    let fill = if !enabled {
        rgb(0xECE9D8)
    } else if pressed {
        rgb(0xDEDBC9)
    } else if hovered {
        rgb(0xFFF3CF)
    } else {
        rgb(0xF4F3EE)
    };
    let painter = ui.painter();
    painter.rect_filled(rect, CornerRadius::same(3), fill);
    // Classic 3D bevel highlight (top/left) & shadow (bottom/right)
    let hi = Stroke::new(
        1.0_f32,
        if pressed {
            rgb(0x808080)
        } else {
            Color32::WHITE
        },
    );
    let sh = Stroke::new(
        1.0_f32,
        if pressed {
            Color32::WHITE
        } else {
            rgb(0x8A8A8A)
        },
    );
    painter.line_segment(
        [
            rect.left_top() + Vec2::new(1.0, 1.0),
            rect.right_top() + Vec2::new(-1.0, 1.0),
        ],
        hi,
    );
    painter.line_segment(
        [
            rect.left_top() + Vec2::new(1.0, 1.0),
            rect.left_bottom() + Vec2::new(1.0, -1.0),
        ],
        hi,
    );
    painter.line_segment(
        [
            rect.left_bottom() + Vec2::new(1.0, -1.0),
            rect.right_bottom() + Vec2::new(-1.0, -1.0),
        ],
        sh,
    );
    painter.line_segment(
        [
            rect.right_top() + Vec2::new(-1.0, 1.0),
            rect.right_bottom() + Vec2::new(-1.0, -1.0),
        ],
        sh,
    );
    painter.rect_stroke(
        rect,
        CornerRadius::same(3),
        Stroke::new(
            1.0_f32,
            if hovered {
                rgb(0xE5A92A)
            } else {
                rgb(0x003C74)
            },
        ),
        StrokeKind::Inside,
    );
    painter.text(
        rect.center()
            + if pressed {
                Vec2::splat(1.0)
            } else {
                Vec2::ZERO
            },
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(14.0),
        if enabled { fg } else { rgb(0x9A9A9A) },
    );
    if !enabled && let Some(tip) = disabled_tip {
        resp.on_disabled_hover_text(tip)
    } else {
        resp
    }
}

fn mac_round_btn(
    ui: &mut egui::Ui,
    size: Vec2,
    label: &str,
    role: MacBtnRole,
    active: bool,
    p: Palette,
    a11y: &str,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, a11y.to_owned()));
    let hovered = resp.hovered();
    let pressed = resp.is_pointer_button_down_on();
    let (bg, fg) = match (role, active, p.dark) {
        (MacBtnRole::Op, true, _) => (Color32::WHITE, rgb(0xFF9F0A)),
        (MacBtnRole::Op, false, _) => (
            if pressed {
                rgb(0xCC7A00)
            } else if hovered {
                rgb(0xFFB340)
            } else {
                rgb(0xFF9F0A)
            },
            Color32::WHITE,
        ),
        (MacBtnRole::Util, _, true) => (
            if pressed {
                rgb(0xC8C8CC)
            } else if hovered {
                rgb(0xB8B8BC)
            } else {
                rgb(0xA5A5AA)
            },
            Color32::BLACK,
        ),
        (MacBtnRole::Util, _, false) => (
            if pressed {
                rgb(0xB0B0B6)
            } else if hovered {
                rgb(0xC2C2C8)
            } else {
                rgb(0xCECED2)
            },
            rgb(0x1D1D1F),
        ),
        (MacBtnRole::Sci, _, true) => (
            if pressed {
                rgb(0x424246)
            } else if hovered {
                rgb(0x36363A)
            } else {
                rgb(0x28282B)
            },
            Color32::WHITE,
        ),
        (MacBtnRole::Sci, _, false) => (
            if pressed {
                rgb(0xA8A8AE)
            } else if hovered {
                rgb(0xBCBCC2)
            } else {
                rgb(0xDCDCE0)
            },
            rgb(0x1D1D1F),
        ),
        (MacBtnRole::Digit, _, true) => (
            if pressed {
                rgb(0x5A5A5E)
            } else if hovered {
                rgb(0x48484C)
            } else {
                rgb(0x333336)
            },
            Color32::WHITE,
        ),
        (MacBtnRole::Digit, _, false) => (
            if pressed {
                rgb(0x58585C)
            } else if hovered {
                rgb(0x64646A)
            } else {
                rgb(0x4E4E52)
            },
            Color32::WHITE,
        ),
    };
    let radius = CornerRadius::same((size.y * 0.5).round().clamp(1.0, 255.0) as u8);
    ui.painter().rect_filled(rect, radius, bg);
    let text_pos = if label == "0" && size.x > size.y * 1.4 {
        Pos2::new(rect.left() + size.y * 0.5, rect.center().y)
    } else {
        rect.center()
    };
    let align = if label == "0" && size.x > size.y * 1.4 {
        Align2::LEFT_CENTER
    } else {
        Align2::CENTER_CENTER
    };
    ui.painter().text(
        text_pos,
        align,
        label,
        FontId::proportional(if role == MacBtnRole::Sci { 14.0 } else { 20.0 }),
        fg,
    );
    resp
}

fn read_clipboard() -> Option<String> {
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
    let (tool, args): (&str, &[&str]) = if wayland {
        ("wl-paste", &["--no-newline", "--type", "text"])
    } else {
        ("xclip", &["-o", "-selection", "clipboard"])
    };
    let out = Command::new(tool).args(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8(out.stdout).ok())
        .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_ui_string_has_a_german_translation() {
        let full = include_str!("ui.rs");
        let source = &full[..full.find("#[cfg(test)]").unwrap()];
        let mut missing = Vec::new();
        for marker in ["tr(", "self.t("] {
            let mut rest = source;
            while let Some(pos) = rest.find(marker) {
                rest = &rest[pos + marker.len()..];
                let head: String = rest
                    .chars()
                    .take_while(|c| *c != '"' && *c != ')')
                    .collect();
                let is_call = head
                    .chars()
                    .all(|c| c.is_alphanumeric() || c.is_whitespace() || "_.,".contains(c));
                let needs_lang = marker == "tr(";
                if !is_call
                    || rest[head.len()..].starts_with(')')
                    || (needs_lang && !head.contains(','))
                {
                    continue;
                }
                let literal = &rest[head.len() + 1..];
                let key = &literal[..literal.find('"').unwrap()];
                if key.is_empty() || key.contains('\\') {
                    continue;
                }
                if !crate::i18n::has_german(key) {
                    missing.push(key.to_owned());
                }
            }
        }
        for key in [
            "Automatic (follow desktop)",
            "Light",
            "Dark",
            "Automatic",
            "English",
            "German",
            "Memory clear",
            "Memory recall",
            "Memory add",
            "Memory subtract",
            "Memory store",
            "Clear entry",
            "Clear all",
            "Backspace",
            "Equals",
            "Negate",
            "Percent",
            "Reciprocal",
            "Square",
            "Square root",
            "Degrees / Radians",
            "Cannot divide by zero",
            "Invalid input",
            "Overflow",
            "Enter digits and operators",
            "Standard mode",
            "Scientific mode",
            "Toggle history",
            "Copy",
            "Paste",
            "Quit",
        ] {
            if !crate::i18n::has_german(key) {
                missing.push(key.to_owned());
            }
        }
        for theme in Theme::OFFERED {
            if !crate::i18n::has_german(theme.label()) {
                missing.push(theme.label().to_owned());
            }
        }
        missing.sort();
        missing.dedup();
        assert!(missing.is_empty(), "untranslated: {missing:?}");
    }
}
