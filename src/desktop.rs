use crate::shortcuts::Shortcuts;
use ansfel::{SwitchShortcut, Window, dofus_clients, macos};
use eframe::egui::{self, Color32, RichText};
use std::time::{Duration, Instant};

const ACCENT: Color32 = Color32::from_rgb(151, 218, 172);
const MUTED: Color32 = Color32::from_rgb(156, 166, 179);

pub fn run() -> Result<(), String> {
    // Cooperative application activation was introduced in macOS 14.
    let version = std::process::Command::new("/usr/bin/sw_vers")
        .arg("-productVersion")
        .output()
        .map_err(|e| e.to_string())?;
    let major = String::from_utf8_lossy(&version.stdout)
        .split('.')
        .next()
        .and_then(|s| s.trim().parse::<u32>().ok())
        .unwrap_or(0);
    if major < 14 {
        return Err(
            "The desktop switcher requires macOS 14 or newer; --list is still available.".into(),
        );
    }
    eframe::run_native(
        "Ansfel",
        eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_title("Ansfel — Characters")
                .with_inner_size([460.0, 640.0])
                .with_min_inner_size([380.0, 500.0])
                .with_position([60.0, 90.0])
                .with_always_on_top(),
            ..Default::default()
        },
        Box::new(|cc| {
            let mut visuals = egui::Visuals::dark();
            visuals.panel_fill = Color32::from_rgb(19, 24, 31);
            visuals.selection.bg_fill = Color32::from_rgb(47, 85, 65);
            cc.egui_ctx.set_visuals(visuals);
            cc.egui_ctx.style_mut(|style| {
                style.spacing.item_spacing = egui::vec2(12.0, 10.0);
                style.spacing.button_padding = egui::vec2(14.0, 12.0);
            });
            Ok(Box::new(Desktop::new(cc.egui_ctx.clone())))
        }),
    )
    .map_err(|e| e.to_string())
}

struct PendingSwitch {
    pid: i32,
    name: String,
    started: Instant,
}

struct PendingClose {
    pids: Vec<i32>,
    started: Instant,
    errors: Vec<String>,
    launchers: Option<Vec<macos::LauncherTarget>>,
    launcher_phase: bool,
}

#[derive(Clone)]
struct ClosePlan {
    clients: Vec<Window>,
    launchers: Option<Vec<macos::LauncherTarget>>,
}

struct Desktop {
    clients: Vec<Window>,
    last_refresh: Instant,
    scan_error: Option<String>,
    status: String,
    pending: Option<PendingSwitch>,
    active_pid: Option<i32>,
    keep_on_top: bool,
    recording_authorized: bool,
    shortcuts: Option<Shortcuts>,
    shortcuts_enabled: bool,
    shortcut_error: Option<String>,
    confirm_close: Option<ClosePlan>,
    closing: Option<PendingClose>,
    launchers: Vec<macos::LauncherTarget>,
}

impl Desktop {
    fn new(ctx: egui::Context) -> Self {
        let (shortcuts, shortcut_error) = match Shortcuts::new(ctx) {
            Ok(shortcuts) => (Some(shortcuts), None),
            Err(error) => (
                None,
                Some(format!("Keyboard shortcuts unavailable: {error}")),
            ),
        };
        let mut app = Self {
            clients: Vec::new(),
            last_refresh: Instant::now(),
            scan_error: None,
            status: "Click a character to bring its Dofus client forward.".into(),
            pending: None,
            active_pid: None,
            keep_on_top: true,
            recording_authorized: false,
            shortcuts,
            shortcuts_enabled: true,
            shortcut_error,
            confirm_close: None,
            closing: None,
            launchers: Vec::new(),
        };
        app.refresh();
        app
    }

    fn refresh(&mut self) {
        match macos::list_windows() {
            Ok(windows) => {
                self.clients = dofus_clients(windows);
                self.scan_error = None;
            }
            Err(error) => {
                self.clients.clear();
                self.scan_error = Some(error);
            }
        }
        self.recording_authorized = macos::screen_recording_authorized();
        self.launchers = macos::list_launchers();
        self.last_refresh = Instant::now();
    }

    fn check_activation(&mut self) {
        self.active_pid = self
            .clients
            .iter()
            .find(|w| macos::is_client_active(w.pid))
            .map(|w| w.pid);
        if let Some(pending) = &self.pending {
            if self.active_pid == Some(pending.pid) {
                self.status = format!("Switched to {}.", pending.name);
                self.pending = None;
            } else if pending.started.elapsed() > Duration::from_secs(3) {
                self.status = "The client did not become active. It may be minimized or on another Space; restore it and try again.".into();
                self.pending = None;
            }
        }
    }

    fn switch(&mut self, window: &Window) {
        let Some(mtm) = objc2::MainThreadMarker::new() else {
            self.status = "Switching must run on the macOS main thread.".into();
            return;
        };
        self.pending = None;
        match macos::activate_client(window, mtm) {
            Ok(()) => {
                let name = window.character_label().0;
                self.status = format!("Switching to {name}…");
                self.pending = Some(PendingSwitch {
                    pid: window.pid,
                    name,
                    started: Instant::now(),
                });
            }
            Err(error) => {
                self.status = error;
                self.refresh();
            }
        }
    }

    fn handle_shortcuts(&mut self) {
        let actions = self
            .shortcuts
            .as_mut()
            .map(Shortcuts::actions)
            .unwrap_or_default();
        if actions.is_empty() || self.confirm_close.is_some() || self.closing.is_some() {
            return;
        }
        // Rescan before selecting, so closed clients never keep a stale binding.
        self.refresh();
        for action in actions {
            let active_pid = self
                .pending
                .as_ref()
                .map(|pending| pending.pid)
                .or(self.active_pid);
            let active = self
                .clients
                .iter()
                .position(|client| Some(client.pid) == active_pid);
            if let Some(index) = action.target_index(self.clients.len(), active) {
                self.switch(&self.clients[index].clone());
            } else {
                self.status =
                    "No character is assigned to that shortcut. Check the current list.".into();
            }
        }
    }

    fn close_confirmed(&mut self, plan: &ClosePlan) {
        let Some(mtm) = objc2::MainThreadMarker::new() else {
            return;
        };
        self.pending = None;
        match macos::request_quit_clients(&plan.clients, mtm) {
            Ok(result) => {
                self.status = format!(
                    "Requested a normal quit for {} Dofus client(s).",
                    result.requested.len()
                );
                self.closing = Some(PendingClose {
                    pids: result.requested,
                    errors: result.errors,
                    started: Instant::now(),
                    launchers: plan.launchers.clone(),
                    launcher_phase: false,
                });
            }
            Err(error) => self.status = format!("Could not close Dofus: {error}"),
        }
        self.refresh();
    }

    fn check_closing(&mut self) {
        let Some(pending) = &self.closing else {
            return;
        };
        let remaining = pending
            .pids
            .iter()
            .filter(|pid| macos::is_client_running(**pid))
            .count();
        if remaining == 0
            && pending.errors.is_empty()
            && !pending.launcher_phase
            && let Some(launchers) = &pending.launchers
        {
            // Never quit the launcher while any Dofus client remains,
            // including a client opened after the original confirmation.
            match macos::list_windows() {
                Ok(windows) if !windows.iter().any(Window::is_dofus) => {
                    let Some(mtm) = objc2::MainThreadMarker::new() else {
                        return;
                    };
                    let result = macos::request_quit_launchers(launchers, mtm);
                    self.status = format!(
                        "Dofus closed. Requesting quit for {} launcher(s)…",
                        result.requested.len()
                    );
                    self.closing = Some(PendingClose {
                        pids: result.requested,
                        errors: result.errors,
                        started: Instant::now(),
                        launchers: None,
                        launcher_phase: true,
                    });
                }
                Ok(_) => {
                    self.status =
                        "A Dofus client is still open. Ankama Launcher was left running.".into();
                    self.closing = None;
                }
                Err(error) => {
                    self.status =
                        format!("Could not verify Dofus closure. Launcher left running: {error}");
                    self.closing = None;
                }
            }
            self.refresh();
            return;
        }
        if remaining == 0 || pending.started.elapsed() > Duration::from_secs(15) {
            let clean_dock = pending.launcher_phase && remaining == 0 && pending.errors.is_empty();
            self.status = if remaining == 0 {
                if pending.launcher_phase {
                    if pending.errors.is_empty() {
                        "Dofus closed. Ankama Launcher closed or already stopped.".into()
                    } else {
                        "Dofus closed. Some launcher quit requests failed.".into()
                    }
                } else {
                    format!("{} Dofus client(s) closed.", pending.pids.len())
                }
            } else {
                format!(
                    "{remaining} {} still running. Check for a quit prompt, then retry.",
                    if pending.launcher_phase {
                        "launcher(s)"
                    } else {
                        "Dofus client(s)"
                    }
                )
            };
            for error in &pending.errors {
                self.status.push_str(&format!(" {error}."));
            }
            if pending.launchers.is_some() && (remaining > 0 || !pending.errors.is_empty()) {
                self.status.push_str(" Ankama Launcher was left running.");
            }
            self.closing = None;
            self.refresh();
            if clean_dock {
                // Recheck all current clients/launchers, including any started
                // after confirmation. Never clean up while one is still running.
                if self.scan_error.is_none() && self.clients.is_empty() && self.launchers.is_empty()
                {
                    match ansfel::dock::remove_dofus_and_launcher_icons() {
                        Ok(count) => self
                            .status
                            .push_str(&format!(" Removed {count} Dofus/Launcher Dock item(s).")),
                        Err(error) => self
                            .status
                            .push_str(&format!(" Dock cleanup failed: {error}.")),
                    }
                } else {
                    self.status.push_str(" Dock cleanup skipped because an app is still running or could not be checked.");
                }
            }
        }
    }

    fn close_confirmation(&mut self, ctx: &egui::Context) {
        let Some(plan) = self.confirm_close.clone() else {
            return;
        };
        let mut cancel = ctx.input(|input| input.key_pressed(egui::Key::Escape));
        let mut close = false;
        egui::Modal::new(egui::Id::new("confirm-close-dofus")).show(ctx, |ui| {
            ui.set_max_width(360.0);
            ui.heading(if plan.launchers.is_some() {
                format!(
                    "Close {} Dofus client(s), then Launcher?",
                    plan.clients.len()
                )
            } else {
                format!("Close {} Dofus client(s)?", plan.clients.len())
            });
            ui.label(
                "This will disconnect these characters. Dofus may ask you to confirm quitting.",
            );
            egui::ScrollArea::vertical()
                .max_height(180.0)
                .show(ui, |ui| {
                    for target in &plan.clients {
                        ui.label(target.character_label().0);
                    }
                    if let Some(launchers) = &plan.launchers {
                        ui.label("Then close Ankama Launcher once all Dofus clients exit.");
                        ui.label("After both have quit, remove their pinned/recent Dock icons. The Dock may briefly refresh.");
                        for launcher in launchers {
                            ui.label(&launcher.name);
                        }
                    }
                });
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
                if ui
                    .button(
                        RichText::new(if plan.launchers.is_some() {
                            "Close Dofus + Launcher"
                        } else {
                            "Close all Dofus"
                        })
                        .color(Color32::LIGHT_RED),
                    )
                    .clicked()
                {
                    close = true;
                }
            });
        });
        if close || cancel {
            self.confirm_close = None;
        }
        if close {
            self.close_confirmed(&plan);
        }
    }
}

impl eframe::App for Desktop {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.last_refresh.elapsed() >= Duration::from_secs(2) {
            self.refresh();
        }
        self.check_activation();
        self.check_closing();
        self.handle_shortcuts();
        ctx.request_repaint_after(Duration::from_millis(250));

        egui::CentralPanel::default().frame(egui::Frame::new()
            .fill(Color32::from_rgb(19, 24, 31)).inner_margin(22)).show(ctx, |ui| {
            ui.label(RichText::new("ANSFEL").size(13.0).strong().color(ACCENT));
            ui.add_space(2.0);
            ui.heading(RichText::new("Your characters").size(28.0));
            ui.label(RichText::new("Your team, one click away.").color(MUTED));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(format!("{} clients connected", self.clients.len())).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button("Refresh").clicked() { self.refresh(); }
                });
            });
            ui.separator();

            let mut clicked = None;
            egui::ScrollArea::vertical().max_height((ui.available_height() - 275.0).max(100.0))
                .show(ui, |ui| {
                    if let Some(error) = &self.scan_error {
                        ui.colored_label(Color32::LIGHT_RED, error);
                    } else if self.clients.is_empty() {
                        ui.add_space(20.0);
                        ui.label(RichText::new("No Dofus clients found").size(19.0));
                        ui.label("Open Dofus and select a character. This list refreshes automatically.");
                    }
                    for (index, client) in self.clients.iter().enumerate() {
                        let (name, class) = client.character_label();
                        let active = self.active_pid == Some(client.pid);
                        let shortcut = self.shortcuts.as_ref().and_then(|keys| keys.label(SwitchShortcut::Slot(index))).unwrap_or("");
                        let text = format!("{name}{}   {shortcut}\n{class}  ·  {}", if active { "   • Active" } else { "" },
                            if client.on_screen { "Ready to switch" } else { "Off-screen" });
                        let button = egui::Button::new(RichText::new(text).size(17.0)
                            .color(if active { ACCENT } else { Color32::from_rgb(230, 235, 241) }))
                            .fill(if active { Color32::from_rgb(32, 54, 43) } else { Color32::from_rgb(31, 39, 49) })
                            .stroke(egui::Stroke::new(1.0_f32, if active { ACCENT } else { Color32::from_rgb(48, 59, 72) }))
                            .corner_radius(10).min_size(egui::vec2(ui.available_width(), 70.0));
                        if ui.add(button).on_hover_text(format!("Switch to {name} · Dofus process {}", client.pid)).clicked() {
                            clicked = Some(client.clone());
                        }
                    }
                });
            if let Some(window) = clicked { self.switch(&window); }

            ui.add_space(10.0);
            ui.separator();
            if ui.add_enabled(!self.clients.is_empty() && self.closing.is_none(), egui::Button::new(
                RichText::new(if self.closing.is_some() { "Closing Dofus…" } else { "Close all Dofus…" }).color(Color32::LIGHT_RED)
            )).clicked() {
                self.refresh();
                if !self.clients.is_empty() { self.confirm_close = Some(ClosePlan { clients: self.clients.clone(), launchers: None }); }
            }
            if ui.add_enabled(self.closing.is_none(),
                egui::Button::new(RichText::new("Close Dofus + Launcher…").color(Color32::LIGHT_RED))).clicked() {
                self.refresh();
                    self.confirm_close = Some(ClosePlan { clients: self.clients.clone(), launchers: Some(self.launchers.clone()) });
            }
            if ui.add_enabled(self.shortcuts.is_some(), egui::Checkbox::new(&mut self.shortcuts_enabled, "Enable global shortcuts")).changed()
                && let Some(shortcuts) = &mut self.shortcuts {
                    shortcuts.set_enabled(self.shortcuts_enabled);
            }
            ui.label(RichText::new("` : next character · Ctrl+Option+1…9: select").size(11.0).color(MUTED));
            if let Some(error) = &self.shortcut_error { ui.colored_label(Color32::LIGHT_RED, error); }
            if let Some(shortcuts) = &self.shortcuts {
                for warning in &shortcuts.warnings { ui.colored_label(Color32::LIGHT_RED, warning); }
            }
            if ui.checkbox(&mut self.keep_on_top, "Keep Ansfel on top").changed() {
                ctx.send_viewport_cmd(egui::ViewportCommand::WindowLevel(if self.keep_on_top {
                    egui::WindowLevel::AlwaysOnTop
                } else { egui::WindowLevel::Normal }));
            }
            ui.label(RichText::new(&self.status).size(12.0).color(MUTED));
            if !self.recording_authorized {
                ui.label(RichText::new("Names hidden? Enable Screen Recording for Ansfel in macOS Privacy & Security, then relaunch.")
                    .size(12.0).color(Color32::from_rgb(231, 189, 121)));
            }
        });
        self.close_confirmation(ctx);
    }
}
