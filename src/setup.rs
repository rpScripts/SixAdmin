//! A portable install next to one initialized server. No service or elevation.
use std::{
    env,
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};

fn server(dir: &Path) -> io::Result<PathBuf> {
    let exe = dir.join(format!("sixm-server{}", env::consts::EXE_SUFFIX));
    if !exe.is_file() || !dir.join("server.toml").is_file() || exe.is_symlink() {
        return Err(io::Error::other(
            "Choose a SixM folder with sixm-server and server.toml. Run sixm-server init first.",
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if exe.metadata()?.permissions().mode() & 0o111 == 0 {
            return Err(io::Error::other("sixm-server is not executable"));
        }
    }
    Ok(exe)
}
fn install(dir: &Path) -> io::Result<PathBuf> {
    let dir = dir.canonicalize()?;
    server(&dir)?;
    let target = dir.join(format!("sixadmin{}", env::consts::EXE_SUFFIX));
    let source = env::current_exe()?.canonicalize()?;
    if source == target {
        return Ok(target);
    }
    if target.try_exists()? {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "SixAdmin is already installed. No files replaced.",
        ));
    }
    let temp = dir.join(format!(".sixadmin-{:032x}.tmp", rand::random::<u128>()));
    let mut output = File::create_new(&temp)?;
    let result = (|| {
        io::copy(&mut File::open(source)?, &mut output)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            output.set_permissions(fs::Permissions::from_mode(0o700))?;
        }
        output.sync_all()?;
        drop(output);
        // Link only a complete binary, without replacing an existing entry.
        fs::hard_link(&temp, &target)
    })();
    fs::remove_file(temp)?;
    result?;
    println!("Installed {}", target.display());
    Ok(target)
}

pub fn launch() -> io::Result<Option<(PathBuf, bool)>> {
    let mut args = env::args_os().skip(1);
    if let Some(arg) = args.next() {
        if arg == "--recipe" {
            let usage = || {
                io::Error::other(
                    "Usage: --recipe home|friends|everyone <trusted SixM executable> <new directory>",
                )
            };
            let mode = args
                .next()
                .and_then(|v| v.into_string().ok())
                .filter(|v| crate::settings::reach(v))
                .ok_or_else(usage)?;
            let source = PathBuf::from(args.next().ok_or_else(usage)?).canonicalize()?;
            let dir = PathBuf::from(args.next().ok_or_else(usage)?);
            if args.next().is_some() || !source.is_file() {
                return Err(usage());
            }
            fs::create_dir(&dir)?;
            let dir = dir.canonicalize()?;
            let exe = dir.join(format!("sixm-server{}", env::consts::EXE_SUFFIX));
            fs::copy(source, &exe)?;
            if !std::process::Command::new(&exe)
                .arg("init")
                .current_dir(&dir)
                .env_remove("SIXADMIN_PASSWORD")
                .env_remove("SIXADMIN_TEAM")
                .env_remove("SIXADMIN_BRIDGE_PASSWORD")
                .env_remove("SIXADMIN_DISCORD_TOKEN")
                .env_remove("SIXADMIN_WEBHOOK")
                .status()?
                .success()
            {
                return Err(io::Error::other("SixM initialization failed"));
            }
            let mut cfg =
                crate::settings::read(&dir).ok_or_else(|| io::Error::other("Missing settings"))?;
            (cfg.slots, cfg.world.traffic) = match mode.as_str() {
                "home" => (8, 0.3),
                "friends" => (16, 0.5),
                _ => (64, 0.6),
            };
            cfg.who = mode;
            crate::settings::save(&dir, cfg).map_err(io::Error::other)?;
            crate::companion::install(&dir)?;
            install(&dir)?;
            return Ok(None);
        }
        if arg == "--install" {
            let path = args
                .next()
                .ok_or_else(|| io::Error::other("Usage: --install <SixM folder>"))?;
            install(Path::new(&path))?;
            return Ok(None);
        }
        return Ok(Some((PathBuf::from(arg), false)));
    }
    let here = env::current_exe()?.canonicalize()?;
    #[cfg(target_os = "linux")]
    {
        use io::IsTerminal;
        if !io::stdin().is_terminal()
            && env::var_os("SIXADMIN_PASSWORD").is_none()
            && (env::var_os("DISPLAY").is_some() || env::var_os("WAYLAND_DISPLAY").is_some())
            && env::var_os("SIXADMIN_TERMINAL").is_none()
        {
            for terminal in ["x-terminal-emulator", "xterm"] {
                if std::process::Command::new(terminal)
                    .env("SIXADMIN_TERMINAL", "1")
                    .arg("-e")
                    .arg(&here)
                    .spawn()
                    .is_ok()
                {
                    return Ok(None);
                }
            }
            return Err(io::Error::other(
                "Open SixAdmin in a terminal to set a password.",
            ));
        }
    }
    let dir = here.parent().unwrap();
    if here.file_stem() == Some(std::ffi::OsStr::new("sixadmin")) && server(dir).is_ok() {
        return Ok(Some((server(dir)?, true)));
    }
    if server(dir).is_ok() {
        let target = install(dir)?;
        return launch_installed(target);
    }
    println!(
        "SixAdmin setup\nChoose your trusted, initialized SixM server folder. Existing files will be preserved."
    );
    loop {
        print!("SixM folder (Enter to cancel): ");
        io::stdout().flush()?;
        let mut line = String::new();
        io::stdin().read_line(&mut line)?;
        let path = line.trim().trim_matches(['"', '\'']);
        if path.is_empty() {
            return Ok(None);
        }
        match install(Path::new(path)) {
            Ok(target) => return launch_installed(target),
            Err(e) => eprintln!("{e}"),
        }
    }
}

fn launch_installed(target: PathBuf) -> io::Result<Option<(PathBuf, bool)>> {
    println!("Next time, run {} directly.", target.display());
    let status = std::process::Command::new(target).status()?;
    if !status.success() {
        return Err(io::Error::other("SixAdmin exited with an error"));
    }
    Ok(None)
}
pub fn password() -> io::Result<String> {
    loop {
        let p =
            rpassword::prompt_password("Operator password for this session (12+ characters): ")?;
        if p.trim().len() >= 12 && p == rpassword::prompt_password("Confirm password: ")? {
            return Ok(p);
        }
        eprintln!("Use at least 12 characters and enter the same password twice.");
    }
}
pub fn browser() {
    #[cfg(windows)]
    let mut cmd = std::process::Command::new("rundll32.exe");
    #[cfg(windows)]
    cmd.arg("url.dll,FileProtocolHandler");
    #[cfg(target_os = "linux")]
    let mut cmd = std::process::Command::new("xdg-open");
    #[cfg(target_os = "macos")]
    let mut cmd = std::process::Command::new("open");
    #[cfg(any(windows, target_os = "linux", target_os = "macos"))]
    std::thread::spawn(move || {
        let _ = cmd
            .env_remove("SIXADMIN_PASSWORD")
            .env_remove("SIXADMIN_TEAM")
            .env_remove("SIXADMIN_BRIDGE_PASSWORD")
            .env_remove("SIXADMIN_DISCORD_TOKEN")
            .env_remove("SIXADMIN_WEBHOOK")
            .arg("http://127.0.0.1:34120")
            .status();
    });
}
