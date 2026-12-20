#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

#[cfg(windows)]
mod appx;

#[cfg(windows)]
fn main() -> anyhow::Result<()> {
    use anyhow::Context as _;

    let mut args = std::env::args_os().skip(1);
    let action = args
        .next()
        .and_then(|arg| appx::Action::parse(arg.to_str()?))
        .context("Expected an Explorer extension operation")?;
    anyhow::ensure!(args.next().is_none(), "Unexpected arguments");
    // Setup places this executable next to the package in the appx subdirectory.
    let executable = std::env::current_exe()?;
    let app_dir = executable
        .parent()
        .and_then(std::path::Path::parent)
        .context("Missing installation directory")?;
    action.run(app_dir)
}

#[cfg(not(windows))]
fn main() {}
