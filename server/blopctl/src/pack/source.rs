//! pack.toml (schemas/pack-source.schema.json): reading, and comment-preserving text edits for
//! add/remove/set-server/version bump. Port of tools/pack-builder/src/pack.ts.

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use serde_json::Value;
use std::path::{Path, PathBuf};

use super::schema::Schemas;

#[derive(Debug, Clone, Deserialize)]
pub struct Optional {
    pub default: bool,
    #[serde(default)]
    pub description: Option<Value>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ModSpec {
    pub source: String,
    #[serde(default)]
    pub id: Option<Value>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub file: Option<String>,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub optional: Option<Optional>,
    /// "client" = players only, "server" = game server only, "both" (ADR-0012); overrides Modrinth's side.
    #[serde(default)]
    pub side: Option<String>,
}

impl ModSpec {
    /// Stable identity: lockfile key and changelog diffs.
    pub fn key(&self) -> String {
        // Files from the server (ADR-0021): by mod id when known, so "Podmień plik" keeps the identity; older
        // entries without one by file.
        if self.source == "direct" && self.id.is_none() {
            return format!("direct:{}", self.file.as_deref().unwrap_or(""));
        }
        let id = match &self.id {
            Some(Value::String(s)) => s.clone(),
            Some(v) => v.to_string(),
            None => String::new(),
        };
        format!("{}:{id}", self.source)
    }

    pub fn id_str(&self) -> String {
        match &self.id {
            Some(Value::String(s)) => s.clone(),
            Some(v) => v.to_string(),
            None => String::new(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Loader {
    #[serde(rename = "type")]
    pub kind: String,
    pub version: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Meta {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub summary: Option<Value>,
    #[serde(default)]
    pub description: Option<Value>,
    pub version: String,
    pub minecraft: String,
    pub loader: Loader,
    #[serde(default)]
    pub icon: Option<String>,
    /// Built-in animated icon, `item-colour` (F-49); a PNG `icon` wins.
    #[serde(default)]
    pub icon_item: Option<String>,
    #[serde(default)]
    pub banner: Option<String>,
    #[serde(default)]
    pub order: Option<Value>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Server {
    pub host: String,
    #[serde(default)]
    pub port: Option<u16>,
    #[serde(default)]
    pub auto_connect: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Memory {
    pub min_mb: u64,
    pub recommended_mb: u64,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Jvm {
    #[serde(default)]
    pub args: Option<Vec<String>>,
    #[serde(default)]
    pub java_major: Option<u32>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Rule {
    pub path: String,
    pub policy: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
pub struct Overrides {
    #[serde(default)]
    pub default_policy: Option<String>,
    #[serde(default)]
    pub rules: Option<Vec<Rule>>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PackSource {
    pub pack: Meta,
    #[serde(default)]
    pub server: Option<Server>,
    pub memory: Memory,
    #[serde(default)]
    pub jvm: Option<Jvm>,
    #[serde(default)]
    pub mods: Vec<ModSpec>,
    #[serde(default)]
    pub overrides: Option<Overrides>,
}

pub struct Pack {
    pub dir: PathBuf,
    pub toml_path: PathBuf,
    pub text: String,
    pub data: PackSource,
}

fn parse(text: &str, path: &Path, schemas: &Schemas) -> Result<PackSource> {
    let t: toml::Table = toml::from_str(text).with_context(|| format!("{}", path.display()))?;
    let mut v = serde_json::to_value(t)?;
    if !v.get("mods").is_some_and(Value::is_array) {
        v["mods"] = Value::Array(vec![]);
    }
    schemas.assert("pack-source", &v, &path.display().to_string())?;
    serde_json::from_value(v).with_context(|| format!("{}", path.display()))
}

fn is_header(l: &str) -> bool {
    l.trim_start().starts_with('[')
}

fn is_blank_or_comment(l: &str) -> bool {
    let t = l.trim();
    t.is_empty() || t.starts_with('#')
}

impl Pack {
    pub fn load(src: &Path, id: &str, schemas: &Schemas) -> Result<Self> {
        let dir = src.join(id);
        let toml_path = dir.join("pack.toml");
        let text = std::fs::read_to_string(&toml_path).map_err(|_| {
            anyhow::anyhow!(
                "nie ma paczki \"{id}\" (brak {}); utwórz ją: blopctl pack init {id}",
                toml_path.display()
            )
        })?;
        let data = parse(&text, &toml_path, schemas)?;
        if data.pack.id != id {
            bail!(
                "pack.toml: id \"{}\" nie zgadza się z folderem \"{id}\"",
                data.pack.id
            );
        }
        Ok(Self {
            dir,
            toml_path,
            text,
            data,
        })
    }

    /// Re-validates the edited text, then writes it.
    pub fn save(&mut self, schemas: &Schemas) -> Result<()> {
        self.data = parse(&self.text, &self.toml_path, schemas)?;
        super::util::write_atomic(&self.toml_path, self.text.as_bytes())
    }

    pub fn has_mod(&self, key: &str) -> bool {
        self.data.mods.iter().any(|m| m.key() == key)
    }

    /// The key of the mod a reference names: the key itself, or `direct:files/x.jar` for a file from the server.
    pub fn key_of(&self, reference: &str) -> Option<String> {
        let key = super::commands::mod_key(reference);
        if self.has_mod(&key) {
            return Some(key);
        }
        let file = reference.strip_prefix("direct:")?;
        self.data
            .mods
            .iter()
            .find(|m| m.source == "direct" && m.file.as_deref() == Some(file))
            .map(ModSpec::key)
    }

    /// Appends a [[mods]] block at the end of the file (valid TOML anywhere at top level).
    pub fn append_mod(&mut self, fields: &[(&str, Value)], comment: Option<&str>) {
        let body: Vec<String> = fields
            .iter()
            .map(|(k, v)| format!("{k} = {}", toml_inline(v)))
            .collect();
        let head = self.text.trim_end();
        self.text = format!(
            "{head}\n\n{}[[mods]]\n{}\n",
            comment.map(|c| format!("# {c}\n")).unwrap_or_default(),
            body.join("\n")
        );
    }

    /// Removes the [[mods]] block with this key (and its preceding comment lines).
    pub fn remove_mod(&mut self, key: &str) -> Result<bool> {
        let mut lines: Vec<&str> = self.text.split('\n').collect();
        // Block boundaries: table headers, except sub-tables of the current entry ([mods.optional] …).
        let headers: Vec<usize> = (0..lines.len())
            .filter(|&i| is_header(lines[i]) && !lines[i].trim_start().starts_with("[mods."))
            .collect();
        for (h, &start) in headers.iter().enumerate() {
            if !lines[start].trim_start().starts_with("[[mods]]") {
                continue;
            }
            let end = headers.get(h + 1).copied().unwrap_or(lines.len());
            let block = lines[start..end].join("\n");
            #[derive(Deserialize)]
            struct One {
                mods: Vec<ModSpec>,
            }
            let parsed: One = toml::from_str(&block)?;
            if parsed.mods.first().map(ModSpec::key).as_deref() != Some(key) {
                continue;
            }
            let mut from = start;
            while from > 0 && lines[from - 1].trim_start().starts_with('#') {
                from -= 1;
            }
            // Trailing comments belong to the next block; keep them.
            let mut to = end;
            while to > start + 1 && is_blank_or_comment(lines[to - 1]) {
                to -= 1;
            }
            lines.drain(from..to);
            let mut t = lines.join("\n");
            while t.contains("\n\n\n") {
                t = t.replace("\n\n\n", "\n\n");
            }
            self.text = t;
            return Ok(true);
        }
        Ok(false)
    }

    /// Pins a Modrinth mod to a version, or lets it follow the newest one again (`None`).
    pub fn set_mod_version(&mut self, key: &str, version: Option<&str>) -> Result<bool> {
        self.set_mod_field(key, "version", version.map(Value::from).as_ref())
    }

    /// Sets a field of a [[mods]] entry, or takes it out (`None`); also when it was written as a sub-table
    /// ([mods.optional]) or with dotted keys. Comments and other fields stay. False = no such mod.
    pub fn set_mod_field(&mut self, key: &str, field: &str, value: Option<&Value>) -> Result<bool> {
        let mut lines: Vec<String> = self.text.split('\n').map(String::from).collect();
        let starts: Vec<usize> = (0..lines.len())
            .filter(|&i| lines[i].trim_start().starts_with("[[mods]]"))
            .collect();
        // Entries are in file order, the same as in the parsed list.
        let Some(&start) = self
            .data
            .mods
            .iter()
            .position(|m| m.key() == key)
            .and_then(|n| starts.get(n))
        else {
            return Ok(false);
        };
        // The entry's own fields end at the next header, also its sub-table ([mods.optional]).
        let end = (start + 1..lines.len())
            .find(|&i| is_header(&lines[i]))
            .unwrap_or(lines.len());
        // Sub-tables of this entry first: they come after `end`, so the indexes above stay right.
        let mut next = starts
            .iter()
            .copied()
            .find(|&s| s > start)
            .unwrap_or(lines.len());
        let mut i = end;
        while i < next && lines[i].trim_start().starts_with("[mods.") {
            let stop = (i + 1..next)
                .find(|&j| is_header(&lines[j]))
                .unwrap_or(next);
            let name = lines[i].trim_start()["[mods.".len()..].trim_start();
            let ours = name
                .strip_prefix(field)
                .is_some_and(|r| r.trim_start().starts_with([']', '.']));
            if ours {
                // Trailing comments belong to the next block.
                let mut to = stop;
                while to > i + 1 && is_blank_or_comment(&lines[to - 1]) {
                    to -= 1;
                }
                lines.drain(i..to);
                next -= to - i;
                i = stop - (to - i);
            } else {
                i = stop;
            }
        }
        self.finish_field(lines, start, end, field, value)
    }

    fn finish_field(
        &mut self,
        mut lines: Vec<String>,
        start: usize,
        end: usize,
        field: &str,
        value: Option<&Value>,
    ) -> Result<bool> {
        let at: Vec<usize> = (start + 1..end)
            .filter(|&i| {
                lines[i]
                    .trim_start()
                    .strip_prefix(field)
                    .is_some_and(|r| r.trim_start().starts_with(['=', '.']))
            })
            .collect();
        for &i in at.iter().rev() {
            lines.remove(i);
        }
        if let Some(v) = value {
            let line = format!("{field} = {}", toml_inline(v));
            // In place, else after the entry's last field.
            let to = at.first().copied().unwrap_or_else(|| {
                (start..end)
                    .rev()
                    .find(|&i| !is_blank_or_comment(&lines[i]))
                    .map_or(start + 1, |i| i + 1)
            });
            lines.insert(to, line);
        }
        self.text = lines.join("\n");
        Ok(true)
    }

    /// Replaces the [server] table (address shown in the launcher); keeps auto_connect.
    pub fn set_server(&mut self, host: &str, port: Option<u16>) {
        let auto = self.data.server.as_ref().and_then(|s| s.auto_connect);
        self.clear_server();
        let mut block = vec![
            "[server]".to_string(),
            format!("host = {}", toml_inline(&Value::from(host))),
        ];
        if let Some(p) = port.filter(|p| *p != 25565) {
            block.push(format!("port = {p}"));
        }
        if let Some(a) = auto {
            block.push(format!("auto_connect = {a}"));
        }
        self.text = format!("{}\n\n{}\n", self.text.trim_end(), block.join("\n"));
    }

    /// Takes the [server] table out: players get no address.
    pub fn clear_server(&mut self) {
        let mut lines: Vec<&str> = self.text.split('\n').collect();
        if let Some(start) = lines.iter().position(|l| l.trim() == "[server]") {
            let mut end = start + 1;
            while end < lines.len() && !is_header(lines[end]) {
                end += 1;
            }
            while end > start + 1 && is_blank_or_comment(lines[end - 1]) {
                end -= 1;
            }
            lines.drain(start..end);
        }
        self.text = format!("{}\n", lines.join("\n").trim_end());
    }

    /// The address is still an example (mc.example.com): players would be sent nowhere.
    pub fn check_server(&self) -> Result<()> {
        if let Some(s) = &self.data.server
            && is_example_host(&s.host)
        {
            bail!(
                "adres serwera gry to wciąż przykład ({}) — ustaw prawdziwy w Ustawieniach paczki (panel) albo: blopctl pack set-server {} <adres>",
                s.host,
                self.data.pack.id
            );
        }
        Ok(())
    }

    /// Sets `version = "…"` inside the [pack] table only.
    pub fn set_version(&mut self, version: &str) -> Result<()> {
        let mut lines: Vec<String> = self.text.split('\n').map(String::from).collect();
        let mut in_pack = false;
        for l in lines.iter_mut() {
            if is_header(l) {
                in_pack = l.trim() == "[pack]";
            } else if in_pack && l.trim_start().starts_with("version") && l.contains('=') {
                let key = l.trim_start()["version".len()..].trim_start();
                if !key.starts_with('=') {
                    continue;
                }
                let eq = l.find('=').expect("has =");
                *l = format!("{}= \"{version}\"", &l[..eq]);
                self.text = lines.join("\n");
                return Ok(());
            }
        }
        bail!("[pack] version not found in pack.toml")
    }
}

/// Names reserved for documentation (RFC 2606): never a real server.
pub fn is_example_host(host: &str) -> bool {
    let h = host.trim_end_matches('.').to_lowercase();
    [
        "example.com",
        "example.org",
        "example.net",
        "example",
        "invalid",
    ]
    .iter()
    .any(|d| h == *d || h.ends_with(&format!(".{d}")))
}

/// TOML value with inline tables/arrays only (one [[mods]] block = one contiguous text region).
pub fn toml_inline(v: &Value) -> String {
    match v {
        Value::String(s) => serde_json::to_string(s).expect("string"),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Array(a) => format!(
            "[{}]",
            a.iter().map(toml_inline).collect::<Vec<_>>().join(", ")
        ),
        Value::Object(o) => {
            let parts: Vec<String> = o
                .iter()
                .filter(|(_, x)| !x.is_null())
                .map(|(k, x)| {
                    let key = if !k.is_empty()
                        && k.bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
                    {
                        k.clone()
                    } else {
                        serde_json::to_string(k).expect("string")
                    };
                    format!("{key} = {}", toml_inline(x))
                })
                .collect();
            format!("{{ {} }}", parts.join(", "))
        }
        Value::Null => "\"\"".into(),
    }
}

pub fn template(id: &str, minecraft: &str, loader: &str) -> String {
    format!(
        r#"# Blop server source — edit by hand or with: blopctl pack add/remove {id} …
# Schema: schemas/pack-source.schema.json. Resolved versions live in pack.lock.json (generated).

[pack]
id = "{id}"
name = "{id}"
summary = {{ pl = "Opis serwera", en = "Server description" }}
version = "0.0.0"
minecraft = "{minecraft}"
loader = {{ type = "{loader}", version = "latest" }}
# Without an icon the launcher draws one from the pack id. Your own (square PNG): blopctl pack icon {id} <file.png>
# icon = "icon.png"

# Game server: the panel (Ustawienia → Adres serwera gry) or: blopctl pack set-server {id} <address>

[memory]
min_mb = 3072
recommended_mb = 4096

[overrides]
default_policy = "if-unmodified"
rules = [
  {{ path = "options.txt", policy = "once" }},
]
"#
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn pack(text: &str) -> (Pack, Schemas) {
        let schemas = Schemas::load().unwrap();
        let p = Path::new("/x/demo/pack.toml");
        let data = parse(text, p, &schemas).unwrap();
        (
            Pack {
                dir: "/x/demo".into(),
                toml_path: p.into(),
                text: text.into(),
                data,
            },
            schemas,
        )
    }

    #[test]
    fn edits_keep_comments() {
        let (mut p, schemas) = pack(&template("demo", "1.21.4", "fabric"));
        p.append_mod(
            &[("source", json!("modrinth")), ("id", json!("sodium"))],
            None,
        );
        p.append_mod(
            &[
                ("source", json!("modrinth")),
                ("id", json!("fabric-api")),
                ("optional", json!({"default": true, "description": "x y"})),
            ],
            Some("required by sodium"),
        );
        p.data = parse(&p.text, &p.toml_path, &schemas).unwrap();
        assert!(p.has_mod("modrinth:sodium") && p.has_mod("modrinth:fabric-api"));
        assert!(
            p.text
                .contains("optional = { default = true, description = \"x y\" }")
        );
        assert!(p.remove_mod("modrinth:fabric-api").unwrap());
        assert!(!p.text.contains("required by sodium"));
        assert!(!p.remove_mod("modrinth:nope").unwrap());
        p.set_server("mc.example.com", Some(25566));
        p.set_version("1.0.0").unwrap();
        let d = parse(&p.text, &p.toml_path, &schemas).unwrap();
        assert_eq!(d.pack.version, "1.0.0");
        assert_eq!(d.server.unwrap().port, Some(25566));
        assert_eq!(d.mods.len(), 1);
        assert!(p.text.contains("# Without an icon"));
    }

    #[test]
    fn set_server_replaces_and_keeps_auto_connect() {
        let mut t = template("demo", "1.21.4", "fabric");
        t.push_str("\n[server]\nhost = \"old\"\nauto_connect = true\n");
        let (mut p, schemas) = pack(&t);
        p.set_server("new.example.com", None);
        let d = parse(&p.text, &p.toml_path, &schemas).unwrap();
        let s = d.server.unwrap();
        assert_eq!(
            (s.host.as_str(), s.auto_connect),
            ("new.example.com", Some(true))
        );
        assert_eq!(p.text.matches("[server]").count(), 1);
        p.data = parse(&p.text, Path::new("x"), &schemas).unwrap();
        p.check_server().unwrap_err();
        p.set_server("mc.bloppo.pl", None);
        p.data = parse(&p.text, Path::new("x"), &schemas).unwrap();
        p.check_server().unwrap();
        p.clear_server();
        assert!(
            parse(&p.text, Path::new("x"), &schemas)
                .unwrap()
                .server
                .is_none()
        );
    }

    #[test]
    fn mod_version_pin_and_unpin() {
        let mut t = template("demo", "1.21.4", "fabric");
        t.push_str("\n[[mods]]\nsource = \"modrinth\"\nid = \"a\"\n\n# note\n[[mods]]\nsource = \"modrinth\"\nid = \"b\"\nversion = \"1\"\n[mods.optional]\ndefault = true\n");
        let (mut p, schemas) = pack(&t);
        let mut set = |key: &str, v: Option<&str>| {
            let found = p.set_mod_version(key, v).unwrap();
            p.data = parse(&p.text, Path::new("x"), &schemas).unwrap();
            let pins: Vec<Option<String>> = p.data.mods.iter().map(|m| m.version.clone()).collect();
            (found, pins)
        };
        let s = |v: &str| Some(v.to_string());
        assert_eq!(
            set("modrinth:a", Some("AAAA1111")),
            (true, vec![s("AAAA1111"), s("1")])
        );
        assert_eq!(
            set("modrinth:b", Some("BBBB2222")),
            (true, vec![s("AAAA1111"), s("BBBB2222")])
        );
        assert_eq!(set("modrinth:b", None), (true, vec![s("AAAA1111"), None]));
        assert!(!set("modrinth:c", Some("x")).0);
        assert!(p.text.contains("# note"));
        assert!(p.data.mods[1].optional.is_some());
    }

    #[test]
    fn mod_fields_in_every_spelling() {
        let mut t = template("demo", "1.21.4", "fabric");
        t.push_str("\n[[mods]]\nsource = \"modrinth\"\nid = \"a\"\noptional.default = true\noptional.description = \"d\"\n\n# b note\n[[mods]]\nsource = \"modrinth\"\nid = \"b\"\n[mods.optional]\ndefault = true\n[mods.optional.description]\npl = \"p\"\nen = \"e\"\n\n# c note\n[[mods]]\nsource = \"modrinth\"\nid = \"c\"\nside = \"client\"\n");
        let (mut p, schemas) = pack(&t);
        let off = json!({ "default": false });
        for k in ["modrinth:a", "modrinth:b", "modrinth:c"] {
            assert!(p.set_mod_field(k, "optional", Some(&off)).unwrap());
            p.data = parse(&p.text, Path::new("x"), &schemas).unwrap();
            assert!(p.set_mod_field(k, "side", Some(&json!("both"))).unwrap());
            p.data = parse(&p.text, Path::new("x"), &schemas).unwrap();
        }
        for m in &p.data.mods {
            let o = m.optional.as_ref().unwrap();
            assert!(!o.default && o.description.is_none(), "{}", p.text);
            assert_eq!(m.side.as_deref(), Some("both"));
        }
        assert!(p.text.contains("# b note") && p.text.contains("# c note"));
        for f in ["optional", "side"] {
            assert!(p.set_mod_field("modrinth:b", f, None).unwrap());
        }
        p.data = parse(&p.text, Path::new("x"), &schemas).unwrap();
        assert!(p.data.mods[1].optional.is_none() && p.data.mods[1].side.is_none());
        assert!(p.data.mods[0].optional.is_some() && p.data.mods[2].side.is_some());
    }
}
