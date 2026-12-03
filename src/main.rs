use std::env;
use std::process::ExitCode;

use nextui_slotlike::cart_renderer;
use nextui_slotlike::config::{CliOptions, NextUiPaths};
use nextui_slotlike::input;
use nextui_slotlike::theme_preview;
use nextui_slotlike::ui;

fn main() -> ExitCode {
    let opts = match CliOptions::parse(env::args()) {
        Ok(o) => o,
        Err(err) => {
            eprintln!("slotlike: {err}");
            return ExitCode::from(2);
        }
    };

    if opts.check_failsafe {
        let platform = env::var("PLATFORM")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "h700".to_string());
        if input::check_boot_failsafe(&platform) {
            return ExitCode::from(1);
        }
        return ExitCode::SUCCESS;
    }

    if let Some(dir) = &opts.render_samples {
        if let Err(err) = cart_renderer::render_sample_pack(dir) {
            eprintln!("slotlike: {err}");
            return ExitCode::from(1);
        }
        return ExitCode::SUCCESS;
    }

    if let Some(dir) = &opts.render_themes {
        if let Err(err) = theme_preview::render_all_theme_screenshots(dir) {
            eprintln!("slotlike: {err}");
            return ExitCode::from(1);
        }
        return ExitCode::SUCCESS;
    }

    if let Some(dir) = &opts.render_consoles {
        if let Err(err) = theme_preview::render_all_console_screenshots(dir) {
            eprintln!("slotlike: {err}");
            return ExitCode::from(1);
        }
        return ExitCode::SUCCESS;
    }

    let paths = NextUiPaths::from_env(opts.sdcard_override.clone(), opts.pak_dir_override.clone());
    if let Err(err) = ui::run(paths, opts) {
        eprintln!("slotlike: {err}");
        return ExitCode::from(1);
    }

    ExitCode::SUCCESS
}
