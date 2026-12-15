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
    fs::create_dir(&target).map_err(|e| {
        if e.kind() == io::ErrorKind::AlreadyExists {
            io::Error::other("Companion already exists. With SixM stopped, back up and move resources/sixadmin outside resources, then install again.")
        } else {
            e
        }
    })?;
    for (name, data) in [
        ("server.luau", include_str!("../companion/server.luau")),
        ("client.luau", include_str!("../companion/client.luau")),
        ("resource.toml", include_str!("../companion/resource.toml")),
    ] {
        fs::write(target.join(name), data)?
    }
    Ok(())
}

#[derive(Debug, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Event {
    Position {
        id: u32,
        key: String,
        x: f64,
        y: f64,
        z: f64,
        zone: u32,
    },
    Report {
        id: u32,
        key: String,
        name: String,
        text: String,
    },
    Death {
        id: u32,
        key: String,
        killer: Option<u32>,
    },
    Respawn {
        id: u32,
        key: String,
    },
    #[serde(skip)]
    Invalid,
}

/// Consume even malformed companion frames before the console/archive path.
/// Only the exact server prefix qualifies, never a marker inside chat.
pub fn parse(line: &str) -> Option<Event> {
    let (stamp, body) = line.split_once(' ')?;
    let payload = body.strip_prefix("[sixadmin] SA4 ")?;
    if !matches!(
        stamp.as_bytes(),
        [
            b'0'..=b'2',
            b'0'..=b'9',
            b':',
            b'0'..=b'5',
            b'0'..=b'9',
            b':',
            b'0'..=b'5',
            b'0'..=b'9'
        ]
    ) || payload.len() > 2048
    {
        return Some(Event::Invalid);
    }
    let Ok(event) = serde_json::from_str::<Event>(payload) else {
        return Some(Event::Invalid);
    };
    let (id, key, valid) = match &event {
        Event::Report {
            id,
            key,
            text,
            name,
        } => (
            id,
            key,
            !name.trim().is_empty()
                && name.len() <= 256
                && !name.chars().any(char::is_control)
                && !text.trim().is_empty()
                && text.len() <= 240
                && !text.chars().any(char::is_control),
        ),
        Event::Position {
            id, key, x, y, z, ..
        } => (id, key, [x, y, z].iter().all(|v| v.abs() < 100_000.0)),
        Event::Death { id, key, .. } | Event::Respawn { id, key } => (id, key, true),
        Event::Invalid => return Some(Event::Invalid),
    };
    Some(
        if valid && *id != 0 && key.len() == 8 && key.bytes().all(|b| b.is_ascii_hexdigit()) {
            event
        } else {
            Event::Invalid
        },
    )
}

#[test]
fn build_192_companion_frames() {
    let frame = r#"15:44:59 [sixadmin] SA4 {"id":1,"key":"abcdef12","kind":"position","x":-1733.4,"y":-4255.2,"z":2.6,"zone":0}"#;
    assert!(matches!(
        parse(frame),
        Some(Event::Position { id: 1, zone: 0, .. })
    ));
    assert!(parse(&format!("15:44:59 [chat] player: {frame}")).is_none());
    assert!(matches!(
        parse(&frame.replace("-1733.4", "1e18")),
        Some(Event::Invalid)
    ));
    assert!(matches!(
        parse("15:44:59 [sixadmin] SA4 {"),
        Some(Event::Invalid)
    ));
    assert!(matches!(
        parse(
            r#"15:45:00 [sixadmin] SA4 {"id":1,"key":"abcdef12","kind":"report","name":"river","text":"example\nline"}"#
        ),
        Some(Event::Invalid)
    ));
    assert!(matches!(
        parse(r#"15:45:01 [sixadmin] SA4 {"id":1,"key":"abcdef12","kind":"death"}"#),
        Some(Event::Death { killer: None, .. })
    ));
    assert!(matches!(
        parse(r#"15:45:06 [sixadmin] SA4 {"id":1,"key":"abcdef12","kind":"respawn"}"#),
        Some(Event::Respawn { .. })
    ));
}
