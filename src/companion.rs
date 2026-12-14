use std::{fs, io, path::Path};
pub fn install(root: &Path) -> io::Result<()> {
    crate::backup::ready(root)?;
    let dir = root.join("resources");
    if !dir.is_dir() || dir.is_symlink() || dir.canonicalize()? != dir {
        return Err(io::Error::other("Expected a local resources directory."));
    }
    let cfg = fs::read_to_string(root.join("server.toml"))?
        .parse::<toml::Table>()
        .map_err(|_| io::Error::other("Invalid configuration"))?;
    if cfg
        .get("resources")
        .is_some_and(|v| v.as_str() != Some("resources"))
    {
        return Err(io::Error::other(
            "Install manually in your custom resource directory.",
        ));
    }
    let target = dir.join("sixadmin");
    fs::create_dir(&target)?;
    for (name, data) in [
        ("server.luau", include_str!("../companion/server.luau")),
        ("client.luau", include_str!("../companion/client.luau")),
        ("resource.toml", include_str!("../companion/resource.toml")),
    ] {
        fs::write(target.join(name), data)?
    }
    Ok(())
}
