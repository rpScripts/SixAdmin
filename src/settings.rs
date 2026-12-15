//! Edit only fields the panel owns. Never return the raw TOML to a browser.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, Write},
    path::Path,
};
use toml_edit::{Array, DocumentMut, Item, Value};

#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct World {
    pub time: String,
    pub weather: String,
    pub ambient: bool,
    pub traffic: f64,
    pub people: f64,
}
#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub name: String,
    pub description: String,
    pub tags: Vec<String>,
    pub slots: i64,
    pub welcome: String,
    pub who: String,
    pub world: World,
    pub revision: String,
}
pub fn reach(who: &str) -> bool {
    matches!(who, "home" | "friends" | "everyone")
}
impl World {
    pub fn commands(&self) -> Result<Vec<String>, String> {
        if crate::operations::single(&self.time, 0).is_err()
            || !matches!(
                self.weather.as_str(),
                "cycle"
                    | "none"
                    | "sunny"
                    | "clear"
                    | "clouds"
                    | "overcast"
                    | "fog"
                    | "drizzle"
                    | "rain"
                    | "thunder"
                    | "hurricane"
            )
            || ![self.traffic, self.people]
                .iter()
                .all(|n| (0.0..=1.0).contains(n))
        {
            return Err("Check time, weather and density (0–1).".into());
        }
        Ok(vec![
            format!("time {}", self.time),
            format!("weather {}", self.weather),
            format!("ambient {}", if self.ambient { "on" } else { "off" }),
            format!("traffic {}", self.traffic),
            format!("people {}", self.people),
        ])
    }
}
fn digest(data: &str) -> String {
    Sha256::digest(data.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}
pub fn read(root: &Path) -> Option<Settings> {
    let raw = fs::read_to_string(root.join("server.toml")).ok()?;
    let c = raw.parse::<toml::Table>().ok()?;
    let list = c
        .get("list")
        .and_then(|v| v.as_table())
        .cloned()
        .unwrap_or_default();
    let string = |key: &str, default: &str| {
        c.get(key)
            .and_then(|v| v.as_str())
            .unwrap_or(default)
            .to_owned()
    };
    let density = |k: &str, d: f64| {
        c.get(k)
            .and_then(|v| v.as_float().or_else(|| v.as_integer().map(|n| n as f64)))
            .unwrap_or(d)
    };
    let who = string(
        "who",
        if list.get("enabled").and_then(|v| v.as_bool()) == Some(true) {
            "everyone"
        } else {
            "home"
        },
    );
    let weather = string("weather", "cycle");
    Some(Settings {
        revision: digest(&raw),
        name: list
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("SixM Server")
            .into(),
        description: list
            .get("description")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .into(),
        tags: list
            .get("tags")
            .and_then(|v| v.as_array())
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(String::from))
            .collect(),
        slots: c
            .get("max_players")
            .and_then(|v| v.as_integer())
            .unwrap_or(64),
        welcome: string("welcome", ""),
        who: if who == "private" {
            "friends".into()
        } else {
            who
        },
        world: World {
            time: string("time", "12:00"),
            weather: if weather.is_empty() {
                "cycle".into()
            } else {
                weather
            },
            ambient: c.get("ambient").and_then(|v| v.as_bool()).unwrap_or(true),
            traffic: density("traffic", 0.6),
            people: density("people", 1.),
        },
    })
}
fn replace(item: &mut Item, mut value: Value) {
    if let Some(old) = item.as_value() {
        *value.decor_mut() = old.decor().clone()
    }
    *item = Item::Value(value);
}
pub fn edit(raw: &str, c: &Settings) -> Result<String, String> {
    if digest(raw) != c.revision {
        return Err("Settings changed on disk. Reload before saving.".into());
    }
    let valid =
        |s: &str, n: usize| s.encode_utf16().count() <= n && !s.chars().any(char::is_control);
    if !reach(&c.who)
        || !valid(&c.name, 48)
        || c.name.trim().is_empty()
        || !valid(&c.description, 300)
        || !valid(&c.welcome, 160)
        || !(0..=1024).contains(&c.slots)
        || c.tags.len() > 8
        || !c
            .tags
            .iter()
            .all(|v| !v.trim().is_empty() && valid(v, 20) && !v.contains(','))
    {
        return Err("Invalid listing, visibility, welcome or slot count.".into());
    }
    c.world.commands()?;
    let mut doc = raw
        .parse::<DocumentMut>()
        .map_err(|_| "Invalid server.toml")?;
    for (key, value) in [
        ("who", Value::from(c.who.as_str())),
        ("max_players", c.slots.into()),
        ("welcome", c.welcome.as_str().into()),
        ("time", c.world.time.as_str().into()),
        ("weather", c.world.weather.as_str().into()),
        ("ambient", c.world.ambient.into()),
        ("traffic", c.world.traffic.into()),
        ("people", c.world.people.into()),
    ] {
        replace(&mut doc[key], value);
    }
    if !doc.contains_key("list") {
        doc["list"] = Item::Table(Default::default())
    }
    if !doc["list"].is_table() {
        return Err("Use a [list] table for listing settings.".into());
    }
    replace(&mut doc["list"]["name"], c.name.as_str().into());
    replace(
        &mut doc["list"]["description"],
        c.description.as_str().into(),
    );
    replace(
        &mut doc["list"]["tags"],
        Value::Array(c.tags.iter().map(String::as_str).collect::<Array>()),
    );
    let out = doc.to_string();
    out.parse::<toml::Table>()
        .map_err(|_| "Could not validate new settings.")?;
    Ok(out)
}
fn atomic(path: &Path, raw: &str) -> io::Result<()> {
    let temp = path.with_extension(format!("{:032x}.tmp", rand::random::<u128>()));
    let mut file = fs::File::create_new(&temp)?;
    let write = move || -> io::Result<()> {
        file.set_permissions(fs::metadata(path)?.permissions())?;
        file.write_all(raw.as_bytes())?;
        file.sync_all()?;
        drop(file);
        Ok(())
    };
    let result = write().and_then(|_| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}
const PENDING: &str = ".sixadmin-pending";
pub fn save(root: &Path, c: Settings) -> Result<(), String> {
    crate::backup::ready(root).map_err(|e| e.to_string())?;
    let path = root.join("server.toml");
    if path.is_symlink() || root.join(PENDING).exists() {
        return Err(
            "Start the pending configuration or roll it back first. Links are unsupported.".into(),
        );
    }
    let raw = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let out = edit(&raw, &c)?;
    let write = || -> io::Result<()> {
        let backup = root.join(format!(".sixadmin-{}.toml", digest(&raw)));
        if !backup.exists() {
            let mut file = fs::File::create_new(&backup)?;
            file.set_permissions(fs::metadata(&path)?.permissions())?;
            file.write_all(raw.as_bytes())?;
            file.sync_all()?;
        }
        if backup.is_symlink()
            || fs::read_to_string(&backup)? != raw
            || fs::read_to_string(&path)? != raw
        {
            return Err(io::Error::other("Configuration changed, save cancelled."));
        }
        let mut marker = fs::File::create_new(root.join(PENDING))?;
        write!(marker, "{} {}", digest(&raw), digest(&out))?;
        marker.sync_all()?;
        atomic(&path, &out)
    };
    write().map_err(|e| e.to_string())
}
pub fn pending(root: &Path) -> bool {
    root.join(PENDING).exists()
}
pub fn finish(root: &Path, rollback: bool) -> io::Result<()> {
    let marker = root.join(PENDING);
    if !marker.exists() {
        return Ok(());
    }
    if rollback {
        let data = fs::read_to_string(&marker)?;
        let invalid = || {
            io::Error::other("Pending settings changed. Inspect .sixadmin-pending and server.toml.")
        };
        let (before, after) = data.split_once(' ').ok_or_else(invalid)?;
        if before.len() != 64 || !before.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(invalid());
        }
        let path = root.join("server.toml");
        let current = digest(&fs::read_to_string(&path)?);
        if current == after && current != before {
            let original = fs::read_to_string(root.join(format!(".sixadmin-{before}.toml")))?;
            if digest(&original) != before || path.is_symlink() {
                return Err(invalid());
            }
            atomic(&path, &original)?;
        } else if current != before {
            return Err(invalid());
        }
    }
    fs::remove_file(marker)
}
pub fn preserve(path: &Path, raw: &str, out: &str) -> io::Result<()> {
    if path.is_symlink() {
        return Err(io::Error::other("Links unsupported"));
    }
    let copy = path.with_file_name(format!(".sixadmin-{}.bak", digest(raw)));
    if !copy.exists() {
        let mut f = fs::File::create_new(&copy)?;
        f.set_permissions(fs::metadata(path)?.permissions())?;
        f.write_all(raw.as_bytes())?;
        f.sync_all()?;
    }
    if copy.is_symlink() || fs::read_to_string(copy)? != raw || fs::read_to_string(path)? != raw {
        return Err(io::Error::other("File changed"));
    }
    atomic(path, out)
}
pub fn persist(root: &Path, world: &World, revision: &str) -> Result<(), String> {
    let path = root.join("server.toml");
    let raw = fs::read_to_string(&path).map_err(|e| e.to_string())?;
    if pending(root) || digest(&raw) != revision {
        return Err("Reload settings first".into());
    }
    let mut doc = raw.parse::<DocumentMut>().map_err(|_| "Invalid settings")?;
    for (key, v) in [("traffic", world.traffic), ("people", world.people)] {
        replace(&mut doc[key], v.into())
    }
    preserve(&path, &raw, &doc.to_string()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn safe_edit() {
        let root = std::env::temp_dir().join(format!("config-{}", rand::random::<u64>()));
        fs::create_dir(&root).unwrap();
        let p = root.join("server.toml");
        let original = "# hello\nmax_players = 20 # keep\n[fluxer]\nrequired=true\n";
        fs::write(&p, original).unwrap();
        let mut c = read(&root).unwrap();
        c.name = "New".into();
        c.slots = 60;
        save(&root, c).unwrap();
        let out = fs::read_to_string(&p).unwrap();
        assert!(
            out.contains("60 # keep") && out.contains("required=true") && out.contains("# hello")
        );
        assert_eq!(read(&root).unwrap().name, "New");
        fs::write(&p, "# external").unwrap();
        assert!(finish(&root, true).is_err());
        fs::write(&p, out).unwrap();
        finish(&root, true).unwrap();
        assert_eq!(fs::read_to_string(&p).unwrap(), original);
        let mut c = read(&root).unwrap();
        c.world.weather = "rain\nwho everyone".into();
        assert!(save(&root, c).is_err());
        fs::remove_dir_all(root).unwrap()
    }
}
