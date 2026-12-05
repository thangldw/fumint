//! `fumint-ls`: runs `fumint --lsp`, the language server, from the same folder (or `PATH`).
//!
//! Editors are configured with this name, so it stays; the server lives in `fumint` so the
//! dictionaries are installed once rather than in two binaries.

use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let name = format!("fumint{}", std::env::consts::EXE_SUFFIX);
    let program = std::env::current_exe()
        .ok()
        .map(|p| p.with_file_name(&name))
        .filter(|p| p.is_file())
        .map_or_else(|| name.clone().into(), std::path::PathBuf::into_os_string);
    let mut cmd = Command::new(&program);
    cmd.arg("--lsp").args(std::env::args_os().skip(1));
    // Hand the process over, so the editor talks to the server directly.
    #[cfg(unix)]
    let e = std::os::unix::process::CommandExt::exec(&mut cmd);
    #[cfg(not(unix))]
    let e = match cmd.status() {
        Ok(s) => return ExitCode::from(u8::try_from(s.code().unwrap_or(1)).unwrap_or(1)),
        Err(e) => e,
    };
    eprintln!(
        "fumint-ls: cannot start `{} --lsp`: {e}",
        program.to_string_lossy()
    );
    ExitCode::from(2)
}
