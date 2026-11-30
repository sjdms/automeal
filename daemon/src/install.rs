use std::fs;
use std::io::ErrorKind;
use std::process::Command;

use anyhow::{Context, Result, bail};
use colored::Colorize;

const UNIT: &str = "webetud.service";

fn unit_path() -> Result<std::path::PathBuf> {
    Ok(dirs::config_dir()
        .context("could not determine the config directory")?
        .join("systemd")
        .join("user")
        .join(UNIT))
}

fn systemctl(args: &[&str]) -> Result<()> {
    let status = Command::new("systemctl")
        .arg("--user")
        .args(args)
        .status()
        .context("running systemctl")?;
    if !status.success() {
        bail!("`systemctl --user {}` failed", args.join(" "));
    }
    Ok(())
}

/// Installs and starts a systemd *user* service: it starts at login, checks
/// immediately, after every wake-up from suspend, then every 12 hours
/// (`webetud run`).
pub fn install() -> Result<()> {
    let exe = std::env::current_exe().context("finding the webetud binary")?;
    if exe.components().any(|c| c.as_os_str() == "target") {
        eprintln!(
            "{} {} is inside a build directory; `cargo install --path webetu-daemon` first \
             if you want a stable location",
            "warning:".yellow().bold(),
            exe.display()
        );
    }

    let path = unit_path()?;
    fs::create_dir_all(path.parent().context("unit path has no parent")?)?;
    fs::write(
        &path,
        format!(
            "[Unit]\n\
             Description=Webetu meal reservation daemon\n\n\
             [Service]\n\
             ExecStart=\"{}\" run\n\
             Restart=on-failure\n\
             RestartSec=60\n\n\
             [Install]\n\
             WantedBy=default.target\n",
            exe.display()
        ),
    )
    .with_context(|| format!("writing {}", path.display()))?;

    systemctl(&["daemon-reload"])?;
    systemctl(&["enable", "--now", UNIT])?;

    println!(
        "{} {} and started it.",
        "Installed".green().bold(),
        path.display()
    );
    println!(
        "{} {}",
        "Logs:".dimmed(),
        format!("journalctl --user -u {UNIT} -f").cyan()
    );
    Ok(())
}

pub fn uninstall() -> Result<()> {
    let _ = systemctl(&["disable", "--now", UNIT]);

    let path = unit_path()?;
    match fs::remove_file(&path) {
        Ok(()) => println!("{} {}", "Removed".green().bold(), path.display()),
        Err(error) if error.kind() == ErrorKind::NotFound => println!("{}", "Not installed.".yellow()),
        Err(error) => return Err(error).with_context(|| format!("deleting {}", path.display())),
    }
    let _ = systemctl(&["daemon-reload"]);
    Ok(())
}
