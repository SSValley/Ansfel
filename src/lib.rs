//! Platform-independent window model and Dofus selection rules.

#[cfg(target_os = "macos")]
pub mod dock;
#[cfg(target_os = "macos")]
pub mod macos;

pub fn is_dofus_or_launcher_dock_id(id: &str) -> bool {
    id == "com.Ankama.Dofus" || is_ankama_launcher_id(id)
}

pub fn is_ankama_launcher_id(id: &str) -> bool {
    matches!(id, "com.ankama.launcher" | "com.ankama.zaap")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SwitchShortcut {
    Slot(usize),
    Previous,
    Next,
}

impl SwitchShortcut {
    pub fn target_index(self, count: usize, active: Option<usize>) -> Option<usize> {
        if count == 0 {
            return None;
        }
        let active = active.filter(|index| *index < count);
        match self {
            Self::Slot(index) => (index < count).then_some(index),
            Self::Next => Some(active.map_or(0, |index| (index + 1) % count)),
            Self::Previous => Some(active.map_or(count - 1, |index| (index + count - 1) % count)),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Window {
    pub id: u32,
    pub pid: i32,
    pub owner: String,
    pub title: Option<String>,
    pub layer: i64,
    pub on_screen: bool,
    /// Global desktop coordinates, in points rather than physical pixels.
    pub bounds: Bounds,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Bounds {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Only quit clients the user confirmed that still have the same PID/window ID.
/// New clients opened while the confirmation is visible are never included.
pub fn confirmed_quit_targets(confirmed: &[Window], current: &[Window]) -> Vec<Window> {
    let mut seen = std::collections::BTreeSet::new();
    confirmed
        .iter()
        .filter(|target| {
            target.is_dofus()
                && current
                    .iter()
                    .any(|live| live.is_dofus() && live.pid == target.pid && live.id == target.id)
                && seen.insert(target.pid)
        })
        .cloned()
        .collect()
}

impl Window {
    /// Dofus titles are typically "Character - Class - Version - Release".
    /// Preserve names when macOS omits the title instead of inventing an identity.
    pub fn character_label(&self) -> (String, String) {
        let Some(title) = self
            .title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            return (
                format!("Dofus client {}", self.pid),
                "Character name unavailable".into(),
            );
        };
        let mut parts = title.split(" - ");
        let name = parts.next().unwrap_or(title).trim();
        let class = parts.next().unwrap_or("Dofus").trim();
        (name.to_owned(), class.to_owned())
    }

    pub fn is_application_window(&self) -> bool {
        self.layer == 0 && self.bounds.width > 0.0 && self.bounds.height > 0.0
    }

    /// Match the owning application, never a browser/document title.
    /// Keep unknown client names visible through the CLI's --all option.
    pub fn is_dofus(&self) -> bool {
        let owner = self.owner.trim().to_ascii_lowercase();
        self.is_application_window()
            // Unity creates layer-zero helper strips (24–37 points high).
            && self.bounds.width >= 100.0
            && self.bounds.height >= 100.0
            && matches!(
                owner.as_str(),
                "dofus" | "dofus beta" | "dofus retro" | "dofus.exe"
            )
    }
}

/// One representative game window per process. Prefer the largest content
/// window, then on-screen status and a title. This removes Unity helper windows
/// and duplicate surfaces without relying on titles being available.
pub fn dofus_clients(windows: impl IntoIterator<Item = Window>) -> Vec<Window> {
    let mut clients = std::collections::BTreeMap::<i32, Window>::new();
    for window in windows.into_iter().filter(Window::is_dofus) {
        let entry = clients.entry(window.pid).or_insert_with(|| window.clone());
        let rank = |w: &Window| {
            (
                (w.bounds.width * w.bounds.height) as u64,
                w.on_screen,
                w.title.is_some(),
                std::cmp::Reverse(w.id),
            )
        };
        if rank(&window) > rank(entry) {
            *entry = window;
        }
    }
    clients.into_values().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dock_cleanup_preserves_unrelated_pins_and_helpers() {
        for id in ["com.Ankama.Dofus", "com.ankama.launcher", "com.ankama.zaap"] {
            assert!(is_dofus_or_launcher_dock_id(id));
        }
        for id in [
            "com.ansfel.organizer",
            "com.apple.finder",
            "com.apple.dock",
            "com.ankama.launcher.helper",
            "com.dofusbook",
            "",
        ] {
            assert!(!is_dofus_or_launcher_dock_id(id));
        }
    }

    #[test]
    fn launcher_identification_excludes_games_helpers_and_similar_ids() {
        assert!(is_ankama_launcher_id("com.ankama.launcher"));
        assert!(is_ankama_launcher_id("com.ankama.zaap"));
        for id in [
            "com.Ankama.Dofus",
            "com.ankama.launcher.helper",
            "com.ankama.launcher.other",
            "",
        ] {
            assert!(!is_ankama_launcher_id(id));
        }
    }

    #[test]
    fn quit_plan_excludes_new_unrelated_stale_and_duplicate_clients() {
        let valid = window("Dofus");
        let mut stale = valid.clone();
        stale.pid = 43;
        let mut reused = stale.clone();
        reused.id = 99;
        let mut new_client = valid.clone();
        new_client.pid = 44;
        let mut unrelated = window("Google Chrome");
        unrelated.pid = 45;
        let confirmed = [valid.clone(), valid.clone(), stale, unrelated.clone()];
        assert_eq!(
            confirmed_quit_targets(&confirmed, &[valid.clone(), reused, new_client, unrelated]),
            vec![valid]
        );
        assert!(confirmed_quit_targets(&confirmed, &[]).is_empty());
    }

    #[test]
    fn shortcut_selection_handles_empty_missing_and_out_of_range_clients() {
        for action in [
            SwitchShortcut::Slot(0),
            SwitchShortcut::Next,
            SwitchShortcut::Previous,
        ] {
            assert_eq!(action.target_index(0, None), None);
        }
        assert_eq!(SwitchShortcut::Slot(8).target_index(2, None), None);
        assert_eq!(SwitchShortcut::Slot(1).target_index(2, Some(0)), Some(1));
        assert_eq!(SwitchShortcut::Next.target_index(2, None), Some(0));
        assert_eq!(SwitchShortcut::Previous.target_index(2, None), Some(1));
    }

    #[test]
    fn cycling_wraps_and_handles_single_or_closed_clients() {
        assert_eq!(SwitchShortcut::Next.target_index(2, Some(1)), Some(0));
        assert_eq!(SwitchShortcut::Previous.target_index(2, Some(0)), Some(1));
        assert_eq!(SwitchShortcut::Next.target_index(1, Some(0)), Some(0));
        assert_eq!(SwitchShortcut::Previous.target_index(1, Some(0)), Some(0));
        assert_eq!(SwitchShortcut::Next.target_index(2, Some(4)), Some(0));
    }

    fn window(owner: &str) -> Window {
        Window {
            id: 1,
            pid: 42,
            owner: owner.into(),
            title: None,
            layer: 0,
            on_screen: false,
            bounds: Bounds {
                width: 800.0,
                height: 600.0,
                ..Bounds::default()
            },
        }
    }

    #[test]
    fn finds_clients_without_titles_or_visibility() {
        for owner in ["Dofus", "DOFUS", "Dofus Beta", "Dofus Retro", "Dofus.exe"] {
            assert!(window(owner).is_dofus(), "{owner}");
        }
    }

    #[test]
    fn excludes_launcher_and_unrelated_owners_even_with_game_title() {
        for owner in ["Ankama Launcher", "Google Chrome", "Dofusbook", ""] {
            let mut item = window(owner);
            item.title = Some("Dofus".into());
            assert!(!item.is_dofus(), "{owner}");
        }
    }

    #[test]
    fn excludes_overlays_and_empty_windows() {
        let mut item = window("Dofus");
        item.layer = 3;
        assert!(!item.is_dofus());
        item.layer = 0;
        item.bounds.width = 0.0;
        assert!(!item.is_dofus());
    }

    #[test]
    fn removes_unity_helper_strips_and_duplicate_surfaces() {
        let main = window("Dofus");
        let mut strip = main.clone();
        strip.id = 2;
        strip.bounds = Bounds {
            width: 3440.0,
            height: 24.0,
            ..Bounds::default()
        };
        let mut duplicate = main.clone();
        duplicate.id = 3;
        duplicate.bounds.width = 500.0;
        duplicate.bounds.height = 500.0;
        let mut other_client = main.clone();
        other_client.pid = 43;
        assert_eq!(
            dofus_clients([strip, duplicate, other_client.clone(), main.clone()]),
            vec![main, other_client]
        );
    }

    #[test]
    fn selection_is_stable_and_prefers_visible_window_on_equal_size() {
        let mut hidden = window("Dofus");
        hidden.id = 2;
        let mut visible = hidden.clone();
        visible.id = 3;
        visible.on_screen = true;
        assert_eq!(
            dofus_clients([hidden.clone(), visible.clone()]),
            vec![visible.clone()]
        );
        assert_eq!(dofus_clients([visible.clone(), hidden]), vec![visible]);
    }

    #[test]
    fn character_labels_preserve_hyphens_and_handle_missing_titles() {
        let mut item = window("Dofus");
        item.title = Some("Example-name - Pandawa - 3.7.14.18 - Release".into());
        assert_eq!(
            item.character_label(),
            ("Example-name".into(), "Pandawa".into())
        );
        item.title = Some("Dofus".into());
        assert_eq!(item.character_label(), ("Dofus".into(), "Dofus".into()));
        item.title = Some("  ".into());
        assert_eq!(item.character_label().0, "Dofus client 42");
    }
}
