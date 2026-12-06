//! Registers only explicit shortcuts with macOS; does not monitor typing.
use ansfel::SwitchShortcut;
use global_hotkey::{
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
    hotkey::{Code, HotKey, Modifiers},
};
use std::{collections::HashSet, sync::mpsc};

pub struct Shortcuts {
    manager: GlobalHotKeyManager,
    registered: Vec<(HotKey, SwitchShortcut, String)>,
    events: mpsc::Receiver<GlobalHotKeyEvent>,
    held: HashSet<u32>,
    pub warnings: Vec<String>,
}

impl Shortcuts {
    pub fn new(ctx: eframe::egui::Context) -> Result<Self, String> {
        let manager = GlobalHotKeyManager::new().map_err(|e| e.to_string())?;
        let (sender, events) = mpsc::channel();
        // This handler is installed exactly once for the lifetime of the app.
        GlobalHotKeyEvent::set_event_handler(Some(move |event| {
            let _ = sender.send(event);
            ctx.request_repaint();
        }));
        let mut shortcuts = Self {
            manager,
            registered: Vec::new(),
            events,
            held: HashSet::new(),
            warnings: Vec::new(),
        };
        shortcuts.set_enabled(true);
        Ok(shortcuts)
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.warnings.clear();
        self.held.clear();
        // Never replay keys queued before the user enabled/disabled shortcuts.
        while self.events.try_recv().is_ok() {}
        if !enabled {
            self.registered
                .retain(|(key, _, label)| match self.manager.unregister(*key) {
                    Ok(()) => false,
                    Err(error) => {
                        self.warnings
                            .push(format!("Could not release {label}: {error}"));
                        true
                    }
                });
            return;
        }
        let digits = [
            Code::Digit1,
            Code::Digit2,
            Code::Digit3,
            Code::Digit4,
            Code::Digit5,
            Code::Digit6,
            Code::Digit7,
            Code::Digit8,
            Code::Digit9,
        ];
        let bindings = digits
            .into_iter()
            .enumerate()
            .map(|(index, code)| {
                (
                    code,
                    SwitchShortcut::Slot(index),
                    format!("Ctrl+Opt+{}", index + 1),
                )
            })
            .chain([
                (
                    Code::ArrowLeft,
                    SwitchShortcut::Previous,
                    "Ctrl+Opt+Left".into(),
                ),
                (
                    Code::ArrowRight,
                    SwitchShortcut::Next,
                    "Ctrl+Opt+Right".into(),
                ),
            ])
            .map(|(code, action, label)| {
                (
                    HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), code),
                    action,
                    label,
                )
            })
            .chain([(
                HotKey::new(None, Code::Backquote),
                SwitchShortcut::Next,
                "`".into(),
            )]);
        for (key, action, label) in bindings {
            if self
                .registered
                .iter()
                .any(|(registered, _, _)| registered.id() == key.id())
            {
                continue;
            }
            match self.manager.register(key) {
                Ok(()) => self.registered.push((key, action, label)),
                Err(error) => self.warnings.push(format!(
                    "{label} unavailable (possibly used by another app): {error}"
                )),
            }
        }
    }

    pub fn label(&self, action: SwitchShortcut) -> Option<&str> {
        self.registered
            .iter()
            .find(|(_, candidate, _)| *candidate == action)
            .map(|(_, _, label)| label.as_str())
    }

    pub fn actions(&mut self) -> Vec<SwitchShortcut> {
        let mut actions = Vec::new();
        while let Ok(event) = self.events.try_recv() {
            if event.state == HotKeyState::Released {
                self.held.remove(&event.id);
                continue;
            }
            if !self.held.insert(event.id) {
                continue;
            }
            if let Some((_, action, _)) = self
                .registered
                .iter()
                .find(|(key, _, _)| key.id() == event.id)
            {
                actions.push(*action);
            }
        }
        actions
    }
}
