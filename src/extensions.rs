use crate::operations;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, path::Path};

#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Plan {
    pub time: String,
    pub days: Vec<u64>,
    pub empty: bool,
    pub notify: bool,
}
impl Plan {
    pub fn parse(raw: &str) -> Result<Self, String> {
        let p: Self = serde_json::from_str(raw).map_err(|_| "Invalid update plan")?;
        if !p.time.is_empty() {
            operations::single(&p.time, 0)?;
            if p.days.is_empty() || p.days.len() > 7 || p.days.iter().any(|d| *d > 6) {
                return Err("Select weekdays".into());
            }
        }
        Ok(p)
    }
    pub fn due(&self, t: u64) -> bool {
        let day = t / 86400;
        self.days.contains(&((day + 3) % 7))
            && operations::single(&self.time, t).is_ok_and(|at| at / 86400 > day)
    }
}
#[derive(Default, Serialize)]
pub struct Release {
    pub latest: Option<u64>,
    pub package: bool,
    pub checked: u64,
    pub checking: bool,
    pub error: bool,
}
pub async fn check() -> Option<(u64, bool)> {
    let key = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => "sixm-server.exe",
        ("linux", "x86_64") => "sixm-server-linux-x86_64",
        ("linux", "aarch64") => "sixm-server-linux-aarch64",
        _ => "",
    };
    let mut r = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(12))
        .user_agent("SixAdmin")
        .build()
        .ok()?
        .get("https://fastermp.app/downloads/update.json")
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?;
    let mut data = Vec::new();
    while let Some(c) = r.chunk().await.ok()? {
        if data.len() + c.len() > 524288 {
            return None;
        }
        data.extend_from_slice(&c)
    }
    parse_release(&data, key)
}
fn parse_release(data: &[u8], key: &str) -> Option<(u64, bool)> {
    let v: serde_json::Value = serde_json::from_slice(data).ok()?;
    Some((
        v["build"].as_u64()?,
        !key.is_empty()
            && v["servers"][key]
                .as_str()
                .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())),
    ))
}
pub async fn build(path: std::path::PathBuf) -> Option<u64> {
    let mut cmd = tokio::process::Command::new(&path);
    cmd.current_dir(path.parent()?)
        .env_clear()
        .arg("--help")
        .kill_on_drop(true);
    #[cfg(windows)]
    if let Some(root) = std::env::var_os("SystemRoot") {
        cmd.env("SystemRoot", root);
    }
    let out = tokio::time::timeout(std::time::Duration::from_secs(5), cmd.output())
        .await
        .ok()?
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    text.split_once("--min-build <MIN_BUILD>")?
        .1
        .split("\n      --")
        .next()?
        .split_once("[default: ")?
        .1
        .split(']')
        .next()?
        .parse()
        .ok()
}
pub fn admins(root: &Path) -> Vec<String> {
    let path = root.join("admins.txt");
    if path.is_symlink() {
        return vec![];
    }
    fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .map(|l| l.split('#').next().unwrap_or("").trim().to_lowercase())
        .filter(|k| admin_key(k))
        .collect()
}
pub fn admin_key(k: &str) -> bool {
    (k.len() == 64 && k.bytes().all(|b| b.is_ascii_hexdigit()))
        || k.strip_prefix("fluxer:").is_some_and(|id| {
            !id.is_empty() && id.len() <= 20 && id.bytes().all(|b| b.is_ascii_digit())
        })
}
fn manifest(
    root: &Path,
    name: &str,
) -> Option<(std::path::PathBuf, String, toml_edit::DocumentMut)> {
    if name.is_empty()
        || name.len() > 48
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
    {
        return None;
    }
    let dir = root.join("resources");
    let folder = dir.join(name);
    let path = folder.join("resource.toml");
    if dir.is_symlink() || folder.is_symlink() || path.is_symlink() || !path.is_file() {
        return None;
    }
    let raw = fs::read_to_string(&path).ok()?;
    let doc = raw.parse().ok()?;
    Some((path, raw, doc))
}
pub fn inventory(root: &Path) -> BTreeMap<String, Option<bool>> {
    let dir = root.join("resources");
    if dir.is_symlink() {
        return BTreeMap::new();
    }
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            let Some((_, _, doc)) = manifest(root, &name) else {
                let dir = e.path();
                return (!dir.is_symlink()
                    && ["fxmanifest.lua", "__resource.lua", "resource.toml"]
                        .iter()
                        .any(|f| dir.join(f).is_file()))
                .then_some((name, None));
            };
            Some((
                name,
                Some(
                    doc.get("autostart")
                        .and_then(|i| i.as_bool())
                        .unwrap_or(true),
                ),
            ))
        })
        .collect()
}
pub fn toggle(root: &Path, name: &str, enabled: bool) -> Result<(), String> {
    let (path, raw, mut doc) = manifest(root, name).ok_or("Invalid resource manifest")?;
    doc["autostart"] = toml_edit::value(enabled);
    crate::settings::preserve(&path, &raw, &doc.to_string()).map_err(|e| e.to_string())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn platform_package() {
        let raw = serde_json::json!({"build":192,"servers":{"linux":"a".repeat(64)}}).to_string();
        assert_eq!(parse_release(raw.as_bytes(), "linux"), Some((192, true)));
        assert_eq!(parse_release(raw.as_bytes(), "windows"), Some((192, false)));
        assert_eq!(parse_release(b"{}", "linux"), None);
    }
    #[test]
    fn weekdays() {
        let p = Plan::parse(r#"{"time":"02:00","days":[3]}"#).unwrap();
        assert!(!p.due(7199));
        assert!(p.due(7200));
        assert!(!p.due(86400 + 7200));
        assert!(Plan::parse(r#"{"time":"22:00","days":[7]}"#).is_err());
    }
    #[test]
    fn resources() {
        let root = std::env::temp_dir().join(format!("res-{}", rand::random::<u64>()));
        let d = root.join("resources/test");
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("resource.toml"), "# keep\nversion='1'").unwrap();
        assert_eq!(inventory(&root)["test"], Some(true));
        assert!(toggle(&root, "../test", false).is_err());
        toggle(&root, "test", false).unwrap();
        assert_eq!(inventory(&root)["test"], Some(false));
        assert!(
            fs::read_to_string(d.join("resource.toml"))
                .unwrap()
                .contains("# keep")
        );
        fs::remove_dir_all(root).unwrap()
    }
}
