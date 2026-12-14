//! Admin announcements (F-34, R-21): packs-src/announcements.json, published inside the signed catalog.
//! Every change re-signs the catalog with a higher serial, so launchers pick it up on their next refresh.

use anyhow::{Result, bail};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::PathBuf;

use super::schema::Schemas;
use super::sign;
use super::util::{Env, iso, json_bytes, read_json, valid_pack_id, write_atomic, write_json};

const MAX: usize = 20;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Announcement {
    pub id: String,
    pub level: String,
    pub text: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pack_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    pub published: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub until: Option<String>,
}

impl Announcement {
    pub fn text_pl(&self) -> String {
        match &self.text {
            Value::String(s) => s.clone(),
            v => v["pl"].as_str().unwrap_or_default().to_string(),
        }
    }
}

fn file(env: &Env) -> PathBuf {
    env.src.join("announcements.json")
}

pub fn read(env: &Env) -> Result<Vec<Announcement>> {
    let f = file(env);
    if f.exists() {
        read_json(&f)
    } else {
        Ok(vec![])
    }
}

fn save(env: &Env, list: &[Announcement]) -> Result<()> {
    write_json(&file(env), &list)
}

fn parse_time(s: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s)
        .map(|t| t.with_timezone(&Utc))
        .ok()
        .or_else(|| {
            NaiveDate::parse_from_str(s, "%Y-%m-%d")
                .ok()
                .and_then(|d| d.and_hms_opt(0, 0, 0))
                .map(|t| t.and_utc())
        })
}

/// Active only (expired ones are dropped from the source too), newest first, at most MAX.
fn active(list: Vec<Announcement>, now: DateTime<Utc>) -> Vec<Announcement> {
    let mut l: Vec<Announcement> = list
        .into_iter()
        .filter(|a| {
            a.until
                .as_deref()
                .and_then(parse_time)
                .is_none_or(|t| t > now)
        })
        .collect();
    l.sort_by(|a, b| b.published.cmp(&a.published));
    l.truncate(MAX);
    l
}

/// Writes and signs catalog.json with these packs, the current announcements and serial + 1.
/// `before_write` runs after everything is validated and signed (publishing the staged version folder).
pub fn write_catalog(
    env: &Env,
    schemas: &Schemas,
    packs: Vec<Value>,
    prev_serial: u64,
    now: DateTime<Utc>,
    before_write: impl FnOnce() -> Result<()>,
) -> Result<u64> {
    let key_file = env.signing_key();
    if !key_file.exists() {
        bail!(
            "brak klucza podpisu katalogu ({}) — uruchom: blopctl pack keygen",
            key_file.display()
        );
    }
    let announcements = active(read(env)?, now);
    save(env, &announcements)?;
    let serial = prev_serial + 1;
    let mut catalog = json!({
        "schemaVersion": 1,
        "serial": serial,
        "published": iso(now),
        "authServer": env.auth_url,
    });
    if let Some(h) = &env.hub_url {
        catalog["hubServer"] = json!(h);
    }
    if !announcements.is_empty() {
        catalog["announcements"] = serde_json::to_value(&announcements)?;
    }
    catalog["packs"] = Value::Array(packs);
    schemas.assert("catalog", &catalog, "catalog")?;
    let bytes = json_bytes(&catalog)?;
    let key = sign::parse_private_pem(&std::fs::read_to_string(&key_file)?)?;
    let signature = sign::sign(&bytes, &key);
    let sig_value = serde_json::to_value(&signature)?;
    schemas.assert("signature", &sig_value, "signature")?;
    before_write()?;
    // Signature first, then catalog: a client racing us sees a mismatch and retries (data-flows).
    let path = env.catalog();
    write_atomic(&path.with_extension("json.sig"), &json_bytes(&sig_value)?)?;
    write_atomic(&path, &bytes)?;
    Ok(serial)
}

pub fn read_catalog(env: &Env) -> Result<Option<Value>> {
    let p = env.catalog();
    if p.exists() {
        read_json(&p).map(Some)
    } else {
        Ok(None)
    }
}

/// Re-signs the published catalog (packs unchanged) so announcement changes go live. No catalog yet = None.
pub fn republish(env: &Env, schemas: &Schemas, now: DateTime<Utc>) -> Result<Option<u64>> {
    let Some(prev) = read_catalog(env)? else {
        return Ok(None);
    };
    let packs = prev["packs"].as_array().cloned().unwrap_or_default();
    let serial = prev["serial"].as_u64().unwrap_or(0);
    write_catalog(env, schemas, packs, serial, now, || Ok(())).map(Some)
}

/// Takes a pack out of the signed catalog (and drops announcements pinned to it); returns its entry.
pub fn withdraw_pack(
    env: &Env,
    schemas: &Schemas,
    id: &str,
    now: DateTime<Utc>,
) -> Result<Option<Value>> {
    let Some(prev) = read_catalog(env)? else {
        return Ok(None);
    };
    let all = prev["packs"].as_array().cloned().unwrap_or_default();
    let Some(entry) = all.iter().find(|p| p["id"] == id).cloned() else {
        return Ok(None);
    };
    let packs: Vec<Value> = all.iter().filter(|p| p["id"] != id).cloned().collect();
    let list = read(env)?;
    let kept: Vec<Announcement> = list
        .iter()
        .filter(|a| a.pack_id.as_deref() != Some(id))
        .cloned()
        .collect();
    if kept.len() != list.len() {
        save(env, &kept)?;
    }
    let serial = prev["serial"].as_u64().unwrap_or(0);
    write_catalog(env, schemas, packs, serial, now, || Ok(()))?;
    Ok(Some(entry))
}

/// Puts a pack entry (back) into the signed catalog, in release order (order, then name).
pub fn put_pack(env: &Env, schemas: &Schemas, entry: Value, now: DateTime<Utc>) -> Result<u64> {
    let prev = read_catalog(env)?;
    let mut packs: Vec<Value> = prev
        .as_ref()
        .and_then(|c| c["packs"].as_array().cloned())
        .unwrap_or_default()
        .into_iter()
        .filter(|e| e["id"] != entry["id"])
        .collect();
    packs.push(entry);
    let order = |e: &Value| e["order"].as_f64().unwrap_or(1e9);
    let name = |e: &Value| e["name"].as_str().unwrap_or_default().to_lowercase();
    packs.sort_by(|a, b| {
        order(a)
            .total_cmp(&order(b))
            .then_with(|| name(a).cmp(&name(b)))
    });
    let serial = prev.and_then(|c| c["serial"].as_u64()).unwrap_or(0);
    write_catalog(env, schemas, packs, serial, now, || Ok(()))
}

#[derive(Default)]
pub struct AddOptions {
    pub en: Option<String>,
    pub pack_id: Option<String>,
    pub important: bool,
    pub url: Option<String>,
    pub until: Option<String>,
    pub days: Option<u32>,
    pub id: Option<String>,
}

pub fn add(env: &Env, text: &str, o: AddOptions, now: DateTime<Utc>) -> Result<Announcement> {
    if text.trim().is_empty() {
        bail!("puste ogłoszenie");
    }
    if text.chars().count() > 500 || o.en.as_ref().is_some_and(|e| e.chars().count() > 500) {
        bail!("ogłoszenie dłuższe niż 500 znaków");
    }
    if let Some(p) = &o.pack_id
        && !valid_pack_id(p)
    {
        bail!("zły identyfikator paczki: {p}");
    }
    if o.url.as_ref().is_some_and(|u| !u.starts_with("https://")) {
        bail!("adres musi zaczynać się od https://");
    }
    let until = if let Some(u) = &o.until {
        let Some(t) = parse_time(u) else {
            bail!("zła data: {u} (np. 2026-12-31 albo 2026-12-31T20:00:00Z)")
        };
        if t <= now {
            bail!("--until jest w przeszłości: {u}");
        }
        Some(iso(t))
    } else {
        o.days
            .filter(|d| *d > 0)
            .map(|d| iso(now + chrono::Duration::days(d.into())))
    };
    let id =
        o.id.unwrap_or_else(|| format!("a-{}", base36(now.timestamp_millis() as u64)));
    if id.is_empty()
        || id.len() > 64
        || !id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        || id.starts_with('-')
    {
        bail!("zły identyfikator: {id}");
    }
    let a = Announcement {
        id: id.clone(),
        level: if o.important { "important" } else { "info" }.into(),
        text: match o.en {
            Some(en) => json!({"pl": text, "en": en}),
            None => json!(text),
        },
        pack_id: o.pack_id,
        url: o.url,
        published: iso(now),
        until,
    };
    let mut list = vec![a.clone()];
    list.extend(read(env)?.into_iter().filter(|x| x.id != id));
    save(env, &list)?;
    Ok(a)
}

pub fn remove(env: &Env, id: &str) -> Result<Announcement> {
    let list = read(env)?;
    let Some(found) = list.iter().find(|a| a.id == id).cloned() else {
        bail!("nie ma ogłoszenia {id} (lista: blopctl announce list)")
    };
    save(
        env,
        &list.into_iter().filter(|a| a.id != id).collect::<Vec<_>>(),
    )?;
    Ok(found)
}

/// Automatic "new version" announcement for `release` (replaces the previous one of the same pack), 7 days.
pub fn release_announcement(
    env: &Env,
    pack_id: &str,
    name: &str,
    version: &str,
    now: DateTime<Utc>,
) -> Result<()> {
    let prefix = format!("release-{pack_id}-");
    let list: Vec<Announcement> = read(env)?
        .into_iter()
        .filter(|a| !a.id.starts_with(&prefix))
        .collect();
    save(env, &list)?;
    add(
        env,
        &format!("Nowa wersja {name} {version} — zmiany w zakładce Zmiany."),
        AddOptions {
            en: Some(format!(
                "New version of {name}: {version} — see the Changes tab."
            )),
            pack_id: Some(pack_id.into()),
            days: Some(7),
            id: Some(format!("{prefix}{}", version.replace('.', "-"))),
            ..Default::default()
        },
        now,
    )?;
    Ok(())
}

fn base36(mut n: u64) -> String {
    const D: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut s = Vec::new();
    loop {
        s.push(D[(n % 36) as usize]);
        n /= 36;
        if n == 0 {
            break;
        }
    }
    s.reverse();
    String::from_utf8(s).expect("ascii")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_list_expire_remove() {
        let d = std::env::temp_dir().join(format!("blopctl-ann-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let env = Env {
            src: d.clone(),
            public: d.join("p"),
            secrets: d.join("s"),
            public_url: "https://p".into(),
            auth_url: "https://a".into(),
            hub_url: None,
        };
        let now = DateTime::parse_from_rfc3339("2026-12-13T12:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let a = add(
            &env,
            "Cześć",
            AddOptions {
                days: Some(1),
                important: true,
                ..Default::default()
            },
            now,
        )
        .unwrap();
        assert_eq!(
            (a.level.as_str(), a.until.as_deref()),
            ("important", Some("2026-12-14T12:00:00Z"))
        );
        assert!(a.id.starts_with("a-"));
        assert!(
            add(
                &env,
                "x",
                AddOptions {
                    until: Some("2026-01-01".into()),
                    ..Default::default()
                },
                now
            )
            .is_err()
        );
        assert!(
            add(
                &env,
                "x",
                AddOptions {
                    url: Some("http://x".into()),
                    ..Default::default()
                },
                now
            )
            .is_err()
        );
        release_announcement(&env, "demo", "Demo", "1.0.1", now).unwrap();
        release_announcement(&env, "demo", "Demo", "1.0.2", now).unwrap();
        let l = read(&env).unwrap();
        assert_eq!(l.len(), 2);
        assert_eq!(l[0].id, "release-demo-1-0-2");
        assert_eq!(active(l.clone(), now + chrono::Duration::days(2)).len(), 1);
        remove(&env, &a.id).unwrap();
        assert!(remove(&env, &a.id).is_err());
        assert_eq!(base36(35), "z");
        assert_eq!(
            parse_time("2026-12-31").map(iso).as_deref(),
            Some("2026-12-31T00:00:00Z")
        );
        std::fs::remove_dir_all(&d).unwrap();
    }
}
