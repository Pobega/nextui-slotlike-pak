use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use crate::config::NextUiPaths;

const HOOK_SCRIPT_MODE: u32 = 0o755;

pub fn is_enabled(paths: &NextUiPaths) -> bool {
    paths.boot_hook_path().is_file()
}

pub fn set_enabled(paths: &NextUiPaths, pak_dir: &Path, enabled: bool) -> io::Result<()> {
    let hook_path = paths.boot_hook_path();
    if !enabled {
        match fs::remove_file(&hook_path) {
            Ok(()) => return Ok(()),
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(err) => return Err(err),
        }
    }

    if let Some(parent) = hook_path.parent() {
        fs::create_dir_all(parent)?;
    }

    let launch_path = pak_dir.join("launch.sh");
    let escaped = single_quote_escape(&launch_path.to_string_lossy());
    let script = format!("#!/bin/sh\nexec '{escaped}' --boot\n");
    fs::write(&hook_path, script)?;

    let perms = fs::Permissions::from_mode(HOOK_SCRIPT_MODE);
    fs::set_permissions(&hook_path, perms)?;
    Ok(())
}

fn single_quote_escape(raw: &str) -> String {
    raw.replace('\'', "'\\''")
}
