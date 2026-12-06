use std::process::ExitCode;

#[cfg(target_os = "macos")]
mod desktop;
#[cfg(target_os = "macos")]
mod shortcuts;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Ansfel: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let mut all = false;
    let mut watch = false;
    let mut list = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--all" => all = true,
            "--watch" => watch = true,
            "--list" => list = true,
            "--help" | "-h" => {
                println!(
                    "Ansfel — macOS Dofus character switcher\n\nUsage: ansfel [--list | --all | --watch]\n\n  (default) Open the desktop character switcher\n  --list    List detected Dofus clients in the terminal\n  --all     List all normal application windows for diagnosis\n  --watch   Poll every two seconds; print only when the list changes\n  --help    Show this help\n\nCLI modes are read-only. Ctrl-C stops watch mode. Desktop requires macOS 14+."
                );
                return Ok(());
            }
            _ => return Err(format!("unknown argument {arg:?}; use --help")),
        }
    }
    if all || watch || list {
        detect(all, watch)
    } else {
        #[cfg(target_os = "macos")]
        {
            desktop::run()
        }
        #[cfg(not(target_os = "macos"))]
        {
            Err("The desktop switcher currently supports macOS only".into())
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn detect(_all: bool, _watch: bool) -> Result<(), String> {
    Err("window detection currently supports macOS only".into())
}

#[cfg(target_os = "macos")]
fn detect(all: bool, watch: bool) -> Result<(), String> {
    use ansfel::macos;
    println!(
        "Ansfel — {}",
        if all {
            "application windows"
        } else {
            "Dofus windows"
        }
    );
    let authorized = macos::screen_recording_authorized();
    println!(
        "Screen Recording permission: {}",
        if authorized {
            "granted"
        } else {
            "not granted (window titles may be unavailable)"
        }
    );
    let mut previous = None;
    loop {
        let raw_windows = macos::list_windows()?;
        let windows: Vec<_> = if all {
            raw_windows
                .into_iter()
                .filter(|w| w.is_application_window())
                .collect()
        } else {
            ansfel::dofus_clients(raw_windows)
        };
        if previous.as_ref() != Some(&windows) {
            println!("\n{} window(s)", windows.len());
            if windows.is_empty() {
                println!(
                    "Open a Dofus client, or use --all to check the application name macOS reports."
                );
            }
            for w in &windows {
                // Escape control characters supplied by external application titles.
                println!(
                    "  id={} pid={} owner={:?} title={:?} {} active={} bounds=({:.0},{:.0}) {:.0}×{:.0} pt",
                    w.id,
                    w.pid,
                    w.owner,
                    w.title.as_deref().unwrap_or("<unavailable>"),
                    if w.on_screen {
                        "on-screen"
                    } else {
                        "off-screen"
                    },
                    macos::is_client_active(w.pid),
                    w.bounds.x,
                    w.bounds.y,
                    w.bounds.width,
                    w.bounds.height
                );
            }
            previous = Some(windows);
        }
        if !watch {
            break;
        }
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
    Ok(())
}
