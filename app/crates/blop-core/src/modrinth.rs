//! Modrinth API v2 for local packs (ADR-0015): search, project details, version choice, required dependencies,
//! updates by hash. Network access goes through [`Api`], so the resolution logic is testable without a network.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde::{Deserialize, Serialize};

use crate::{Error, Result, http::Http, packs::LoaderType};

pub const API: &str = "https://api.modrinth.com/v2";
/// How deep required dependencies are followed.
const MAX_DEPTH: usize = 8;
/// Modrinth project of the Iris shader loader (shaders need it on Fabric and NeoForge).
pub const IRIS: &str = "iris";
/// Oculus: Iris port for Forge (owner 2026-12-13: shaders on Forge too).
pub const OCULUS: &str = "oculus";

/// Mod that loads shader packs for a loader; None = vanilla (no shaders).
pub fn shader_loader_mod(loader: Option<LoaderType>) -> Option<&'static str> {
    match loader? {
        LoaderType::Fabric | LoaderType::Neoforge => Some(IRIS),
        LoaderType::Forge => Some(OCULUS),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ContentType {
    Mod,
    Resourcepack,
    Shader,
}

impl ContentType {
    pub fn as_str(self) -> &'static str {
        match self {
            ContentType::Mod => "mod",
            ContentType::Resourcepack => "resourcepack",
            ContentType::Shader => "shader",
        }
    }

    pub fn from_project_type(t: &str) -> Option<Self> {
        match t {
            "mod" => Some(ContentType::Mod),
            "resourcepack" => Some(ContentType::Resourcepack),
            "shader" => Some(ContentType::Shader),
            _ => None,
        }
    }

    /// Folder under `.minecraft`, with a trailing slash.
    pub fn folder(self) -> &'static str {
        match self {
            ContentType::Mod => "mods/",
            ContentType::Resourcepack => "resourcepacks/",
            ContentType::Shader => "shaderpacks/",
        }
    }

    /// Whether a pack with `loader` (None = vanilla) can hold this kind of content.
    pub fn allowed(self, loader: Option<LoaderType>) -> bool {
        match self {
            ContentType::Resourcepack => true,
            ContentType::Mod => loader.is_some(),
            // Iris (Fabric, NeoForge) or Oculus (Forge) loads them; vanilla cannot.
            ContentType::Shader => shader_loader_mod(loader).is_some(),
        }
    }
}

pub fn loader_name(l: LoaderType) -> &'static str {
    match l {
        LoaderType::Fabric => "fabric",
        LoaderType::Neoforge => "neoforge",
        LoaderType::Forge => "forge",
    }
}

/// Values of the `loaders` filter on version queries.
pub fn version_loaders(kind: ContentType, loader: Option<LoaderType>) -> Result<Vec<String>> {
    match kind {
        ContentType::Resourcepack => Ok(vec!["minecraft".into()]),
        ContentType::Shader => Ok(vec!["iris".into()]),
        ContentType::Mod => loader
            .map(|l| vec![loader_name(l).to_string()])
            .ok_or_else(|| Error::local("local.notAllowed", kind.as_str())),
    }
}

// --- Wire types ------------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    Relevance,
    #[default]
    Downloads,
    Updated,
    Follows,
    Newest,
}

impl Sort {
    fn index(self) -> &'static str {
        match self {
            Sort::Relevance => "relevance",
            Sort::Downloads => "downloads",
            Sort::Updated => "updated",
            Sort::Follows => "follows",
            Sort::Newest => "newest",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Category {
    pub name: String,
    pub project_type: String,
    pub header: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SearchQuery {
    pub query: String,
    pub kind: ContentType,
    pub minecraft: String,
    pub loader: Option<LoaderType>,
    pub categories: Vec<String>,
    pub sort: Sort,
    pub offset: u32,
    pub limit: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchHit {
    pub project_id: String,
    pub slug: String,
    pub title: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub downloads: u64,
    pub project_type: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SearchResult {
    pub hits: Vec<SearchHit>,
    pub offset: u32,
    pub limit: u32,
    pub total_hits: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GalleryImage {
    pub url: String,
    #[serde(default)]
    pub featured: bool,
    #[serde(default)]
    pub title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub slug: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub project_type: String,
    #[serde(default)]
    pub client_side: String,
    #[serde(default)]
    pub server_side: String,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub gallery: Vec<GalleryImage>,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub followers: u64,
    /// Long description (Markdown); shown as text in the modpack card.
    #[serde(default)]
    pub body: String,
}

impl Project {
    pub fn kind(&self) -> Result<ContentType> {
        ContentType::from_project_type(&self.project_type)
            .ok_or_else(|| Error::local("local.notAllowed", self.title.clone()))
    }

    /// Page on modrinth.com.
    pub fn url(&self) -> String {
        format!("https://modrinth.com/project/{}", self.slug)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FileHashes {
    pub sha1: String,
    #[serde(default)]
    pub sha512: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VersionFile {
    pub url: String,
    pub filename: String,
    #[serde(default)]
    pub primary: bool,
    pub size: u64,
    pub hashes: FileHashes,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Dependency {
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub version_id: Option<String>,
    pub dependency_type: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Version {
    pub id: String,
    pub project_id: String,
    pub version_number: String,
    pub version_type: String,
    pub date_published: String,
    pub files: Vec<VersionFile>,
    #[serde(default)]
    pub dependencies: Vec<Dependency>,
    #[serde(default)]
    pub game_versions: Vec<String>,
    #[serde(default)]
    pub loaders: Vec<String>,
}

impl Version {
    pub fn primary_file(&self) -> Option<&VersionFile> {
        self.files.iter().find(|f| f.primary).or(self.files.first())
    }
}

// --- Pure helpers ----------------------------------------------------------------------------------------------

/// Percent-encoding for a query component (RFC 3986 unreserved characters kept).
pub fn encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// `facets` for a search: AND of OR-groups.
pub fn facets(q: &SearchQuery) -> String {
    let mut groups: Vec<Vec<String>> = vec![
        vec![format!("project_type:{}", q.kind.as_str())],
        vec![format!("versions:{}", q.minecraft)],
    ];
    match q.kind {
        ContentType::Mod => {
            if let Some(l) = q.loader {
                groups.push(vec![format!("categories:{}", loader_name(l))]);
            }
        }
        ContentType::Shader => groups.push(vec!["categories:iris".into()]),
        ContentType::Resourcepack => {}
    }
    for c in &q.categories {
        groups.push(vec![format!("categories:{c}")]);
    }
    serde_json::to_string(&groups).expect("facets serialize")
}

/// Loaders a modpack may use to be importable (ADR-0018; Quilt is not supported).
pub const MODPACK_LOADERS: [&str; 3] = ["fabric", "neoforge", "forge"];

/// Modpack search (F-65): Minecraft version, one loader (else any the launcher supports), categories (all of them).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ModpackQuery {
    pub query: String,
    pub minecraft: Option<String>,
    pub loader: Option<LoaderType>,
    pub categories: Vec<String>,
    pub sort: Sort,
    pub offset: u32,
    pub limit: u32,
}

pub fn modpack_facets(q: &ModpackQuery) -> String {
    let mut groups: Vec<Vec<String>> = vec![
        vec!["project_type:modpack".into()],
        match q.loader {
            Some(l) => vec![format!("categories:{}", loader_name(l))],
            None => MODPACK_LOADERS
                .iter()
                .map(|l| format!("categories:{l}"))
                .collect(),
        },
    ];
    if let Some(mc) = q.minecraft.as_deref().filter(|m| !m.is_empty()) {
        groups.push(vec![format!("versions:{mc}")]);
    }
    for c in &q.categories {
        groups.push(vec![format!("categories:{c}")]);
    }
    serde_json::to_string(&groups).expect("facets serialize")
}

pub fn modpack_search_url(api: &str, q: &ModpackQuery) -> String {
    format!(
        "{api}/search?query={}&facets={}&index={}&offset={}&limit={}",
        encode(&q.query),
        encode(&modpack_facets(q)),
        q.sort.index(),
        q.offset,
        q.limit.clamp(1, 100)
    )
}

pub fn search_url(api: &str, q: &SearchQuery) -> String {
    format!(
        "{api}/search?query={}&facets={}&index={}&offset={}&limit={}",
        encode(&q.query),
        encode(&facets(q)),
        q.sort.index(),
        q.offset,
        q.limit.clamp(1, 100)
    )
}

/// Newest release, else newest beta; alpha builds are never picked automatically.
pub fn pick_version(versions: &[Version]) -> Option<&Version> {
    let newest = |t: &str| {
        versions
            .iter()
            .filter(|v| v.version_type == t && v.primary_file().is_some())
            .max_by(|a, b| a.date_published.cmp(&b.date_published))
    };
    newest("release").or_else(|| newest("beta"))
}

// --- API access --------------------------------------------------------------------------------------------------

/// What resolution needs from Modrinth. Used generically (never as `dyn`), so plain `async fn` is fine.
#[allow(async_fn_in_trait)]
pub trait Api {
    async fn project(&self, id_or_slug: &str) -> Result<Project>;
    async fn versions(
        &self,
        project_id: &str,
        loaders: &[String],
        minecraft: &str,
    ) -> Result<Vec<Version>>;
    async fn version(&self, version_id: &str) -> Result<Version>;
    /// Versions of files by sha1 (`POST /version_files`); files Modrinth does not know are left out.
    async fn versions_by_sha1(&self, _sha1s: &[String]) -> Result<BTreeMap<String, Version>> {
        Ok(BTreeMap::new())
    }
    /// Several projects by id; unknown ids are left out.
    async fn projects(&self, ids: &[String]) -> Result<Vec<Project>> {
        let mut out = vec![];
        for id in ids {
            match self.project(id).await {
                Ok(p) => out.push(p),
                Err(Error::Network(_)) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(out)
    }
    /// Several versions by id; ids Modrinth does not know are left out.
    async fn versions_by_id(&self, ids: &[String]) -> Result<Vec<Version>> {
        let mut out = vec![];
        for id in ids {
            match self.version(id).await {
                Ok(v) => out.push(v),
                Err(Error::Network(_)) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(out)
    }
}

/// Real client over [`Http`].
#[derive(Clone)]
pub struct Modrinth {
    http: Http,
    api: String,
}

impl Modrinth {
    pub fn new(http: Http) -> Self {
        Self::with_api(http, API)
    }

    pub fn with_api(http: Http, api: &str) -> Self {
        Self {
            http,
            api: api.trim_end_matches('/').to_string(),
        }
    }

    /// Every category with its project type and group (`header`), for the browser's filters.
    pub async fn categories(&self) -> Result<Vec<Category>> {
        self.http
            .get_json(&format!("{}/tag/category", self.api))
            .await
    }

    pub async fn search(&self, q: &SearchQuery) -> Result<SearchResult> {
        self.http.get_json(&search_url(&self.api, q)).await
    }

    /// Modpacks for the loaders the launcher supports (F-47), most downloaded first unless `sort` says otherwise.
    pub async fn search_modpacks(&self, q: &ModpackQuery) -> Result<SearchResult> {
        self.http.get_json(&modpack_search_url(&self.api, q)).await
    }

    /// All versions of a modpack for the supported loaders, newest first.
    pub async fn modpack_versions(&self, project: &str) -> Result<Vec<Version>> {
        let loaders = serde_json::to_string(&MODPACK_LOADERS)?;
        let mut v: Vec<Version> = self
            .http
            .get_json(&format!(
                "{}/project/{}/version?loaders={}",
                self.api,
                encode(project),
                encode(&loaders)
            ))
            .await?;
        v.retain(|v| v.files.iter().any(|f| f.filename.ends_with(".mrpack")) && importable(v));
        v.sort_by(|a, b| b.date_published.cmp(&a.date_published));
        Ok(v)
    }

    /// Newest versions for files given by sha1 (`POST /version_files/update`); key = the sha1 asked for.
    /// Entries whose newest version is the installed one are included; the caller compares version ids.
    pub async fn updates(
        &self,
        sha1s: &[String],
        loaders: &[String],
        minecraft: &str,
    ) -> Result<BTreeMap<String, Version>> {
        if sha1s.is_empty() {
            return Ok(BTreeMap::new());
        }
        let body = serde_json::json!({
            "hashes": sha1s,
            "algorithm": "sha1",
            "loaders": loaders,
            "game_versions": [minecraft],
        });
        self.http
            .post_json(&format!("{}/version_files/update", self.api), &body)
            .await
    }
}

impl Api for Modrinth {
    async fn project(&self, id_or_slug: &str) -> Result<Project> {
        self.http
            .get_json(&format!("{}/project/{}", self.api, encode(id_or_slug)))
            .await
    }

    async fn versions(
        &self,
        project_id: &str,
        loaders: &[String],
        minecraft: &str,
    ) -> Result<Vec<Version>> {
        let loaders = serde_json::to_string(loaders)?;
        let games = serde_json::to_string(&[minecraft])?;
        self.http
            .get_json(&format!(
                "{}/project/{}/version?loaders={}&game_versions={}",
                self.api,
                encode(project_id),
                encode(&loaders),
                encode(&games)
            ))
            .await
    }

    async fn version(&self, version_id: &str) -> Result<Version> {
        self.http
            .get_json(&format!("{}/version/{}", self.api, encode(version_id)))
            .await
    }

    async fn versions_by_sha1(&self, sha1s: &[String]) -> Result<BTreeMap<String, Version>> {
        let mut out = BTreeMap::new();
        for chunk in sha1s.chunks(500) {
            let body = serde_json::json!({ "hashes": chunk, "algorithm": "sha1" });
            let part: BTreeMap<String, Version> = self
                .http
                .post_json(&format!("{}/version_files", self.api), &body)
                .await?;
            out.extend(part);
        }
        Ok(out)
    }

    /// `GET /projects?ids=[…]`, 100 ids per request.
    async fn projects(&self, ids: &[String]) -> Result<Vec<Project>> {
        let mut out = vec![];
        for chunk in ids.chunks(100) {
            let ids = serde_json::to_string(chunk)?;
            let mut part: Vec<Project> = self
                .http
                .get_json(&format!("{}/projects?ids={}", self.api, encode(&ids)))
                .await?;
            out.append(&mut part);
        }
        Ok(out)
    }

    /// `GET /versions?ids=[…]`, 100 ids per request.
    async fn versions_by_id(&self, ids: &[String]) -> Result<Vec<Version>> {
        let mut out = vec![];
        for chunk in ids.chunks(100) {
            let ids = serde_json::to_string(chunk)?;
            let mut part: Vec<Version> = self
                .http
                .get_json(&format!("{}/versions?ids={}", self.api, encode(&ids)))
                .await?;
            out.append(&mut part);
        }
        Ok(out)
    }
}

// --- Resolution --------------------------------------------------------------------------------------------------

/// What the pack already holds, for skipping and conflict checks.
#[derive(Debug, Clone, Default)]
pub struct Installed {
    /// project id → display name.
    pub projects: BTreeMap<String, String>,
}

/// One file to add: the project asked for, or a required dependency of `required_by`.
#[derive(Debug, Clone, PartialEq)]
pub struct Resolved {
    pub project: Project,
    pub kind: ContentType,
    pub version: Version,
    pub file: VersionFile,
    /// None = asked for by the player.
    pub required_by: Option<String>,
}

impl Resolved {
    /// Path relative to `.minecraft`.
    pub fn path(&self) -> String {
        format!("{}{}", self.kind.folder(), self.file.filename)
    }
}

/// [`resolve_version`] with the newest version.
pub async fn resolve(
    api: &impl Api,
    project: &str,
    minecraft: &str,
    loader: Option<LoaderType>,
    installed: &Installed,
) -> Result<Vec<Resolved>> {
    resolve_version(api, project, None, minecraft, loader, installed).await
}

/// Plans adding `project` (id or slug) in the given version (id; None = newest) to a pack: the chosen version plus every required dependency not in the pack yet.
/// Shaders also pull Iris. Fails, downloading nothing, when something has no suitable version or two projects are
/// declared incompatible.
pub async fn resolve_version(
    api: &impl Api,
    project: &str,
    version: Option<&str>,
    minecraft: &str,
    loader: Option<LoaderType>,
    installed: &Installed,
) -> Result<Vec<Resolved>> {
    let mut out: Vec<Resolved> = vec![];
    let mut seen: BTreeSet<String> = BTreeSet::new();
    // (project id or slug, pinned version, required by, depth)
    let mut queue: VecDeque<(String, Option<String>, Option<String>, usize)> = VecDeque::new();
    queue.push_back((project.to_string(), version.map(String::from), None, 0));

    while let Some((id, pin, by, depth)) = queue.pop_front() {
        if depth > MAX_DEPTH {
            return Err(Error::Invalid(format!(
                "dependency chain of {project} is deeper than {MAX_DEPTH}"
            )));
        }
        let p = api.project(&id).await?;
        if installed.projects.contains_key(&p.id) || !seen.insert(p.id.clone()) {
            if by.is_none() && installed.projects.contains_key(&p.id) {
                return Err(Error::local("local.alreadyIn", p.title.clone()));
            }
            continue;
        }
        let kind = p.kind()?;
        if !kind.allowed(loader) {
            return Err(Error::local("local.notAllowed", p.title.clone()));
        }
        let version = match pin {
            Some(vid) => {
                let v = api.version(&vid).await?;
                if v.project_id != p.id {
                    return Err(Error::Invalid(format!(
                        "{vid} is not a version of {}",
                        p.title
                    )));
                }
                if !v.game_versions.iter().any(|g| g == minecraft) {
                    return Err(Error::local("local.noVersion", p.title.clone()));
                }
                v
            }
            None => {
                let loaders = version_loaders(kind, loader)?;
                let vs = api.versions(&p.id, &loaders, minecraft).await?;
                pick_version(&vs)
                    .cloned()
                    .ok_or_else(|| Error::local("local.noVersion", p.title.clone()))?
            }
        };
        let file = version.primary_file().cloned().ok_or_else(|| {
            Error::Invalid(format!("{} {}: no files", p.title, version.version_number))
        })?;

        for d in &version.dependencies {
            let dep = d.project_id.clone();
            match d.dependency_type.as_str() {
                "incompatible" => {
                    let clash = dep
                        .as_ref()
                        .and_then(|dp| installed.projects.get(dp).cloned());
                    if let Some(name) = clash {
                        return Err(Error::local(
                            "local.incompatible",
                            format!("{} ↔ {name}", p.title),
                        ));
                    }
                }
                "required" => match (dep, &d.version_id) {
                    (Some(dp), vid) => {
                        queue.push_back((dp, vid.clone(), Some(p.id.clone()), depth + 1))
                    }
                    (None, Some(vid)) => {
                        let v = api.version(vid).await?;
                        queue.push_back((
                            v.project_id,
                            Some(vid.clone()),
                            Some(p.id.clone()),
                            depth + 1,
                        ));
                    }
                    (None, None) => {}
                },
                _ => {}
            }
        }
        if kind == ContentType::Shader
            && let Some(m) = shader_loader_mod(loader)
        {
            queue.push_back((m.into(), None, Some(p.id.clone()), depth + 1));
        }
        out.push(Resolved {
            project: p,
            kind,
            version,
            file,
            required_by: by,
        });
    }
    // Conflicts among the new files themselves (either side may declare them).
    for r in &out {
        for d in r
            .version
            .dependencies
            .iter()
            .filter(|d| d.dependency_type == "incompatible")
        {
            if let Some(o) = out
                .iter()
                .find(|o| Some(&o.project.id) == d.project_id.as_ref())
            {
                return Err(Error::local(
                    "local.incompatible",
                    format!("{} ↔ {}", r.project.title, o.project.title),
                ));
            }
        }
    }
    Ok(out)
}

/// A modpack version the launcher can install: Fabric or Forge, or NeoForge on Minecraft 1.20.2+ (NeoForge for
/// 1.20.1 is the old `net.neoforged:forge` fork, not offered).
fn importable(v: &Version) -> bool {
    v.loaders.iter().any(|l| l == "fabric" || l == "forge")
        || v.loaders.iter().any(|l| l == "neoforge")
            && v.game_versions
                .iter()
                .any(|g| crate::loaders::versions::neoforge_supported(g))
}

#[cfg(test)]
mod tests {
    #[test]
    fn modpack_versions_without_old_neoforge() {
        let v = |loaders: &[&str], mc: &str| -> super::Version {
            serde_json::from_value(serde_json::json!({
                "id": "x", "project_id": "p", "version_number": "1", "version_type": "release",
                "date_published": "2026-01-01T00:00:00Z", "files": [], "game_versions": [mc], "loaders": loaders
            }))
            .unwrap()
        };
        assert!(!super::importable(&v(&["neoforge"], "1.20.1")));
        assert!(super::importable(&v(&["neoforge", "forge"], "1.20.1")));
        assert!(super::importable(&v(&["neoforge"], "1.21.1")));
        assert!(super::importable(&v(&["fabric"], "1.20.1")));
        assert!(!super::importable(&v(&["quilt"], "1.21.1")));
    }

    use super::*;

    fn version(project: &str, id: &str, kind: &str, date: &str, deps: Vec<Dependency>) -> Version {
        Version {
            id: id.into(),
            project_id: project.into(),
            version_number: format!("{id}-num"),
            version_type: kind.into(),
            date_published: date.into(),
            files: vec![VersionFile {
                url: format!("https://cdn.modrinth.com/data/{project}/versions/{id}/{project}.jar"),
                filename: format!("{project}-{id}.jar"),
                primary: true,
                size: 10,
                hashes: FileHashes {
                    sha1: format!("{project}{id}"),
                    sha512: None,
                },
            }],
            dependencies: deps,
            game_versions: vec!["1.21.1".into()],
            loaders: vec!["fabric".into()],
        }
    }

    fn dep(project: &str, t: &str) -> Dependency {
        Dependency {
            project_id: Some(project.into()),
            version_id: None,
            dependency_type: t.into(),
        }
    }

    /// In-memory Modrinth: project id/slug → (type, versions).
    #[derive(Default)]
    struct Fake {
        projects: BTreeMap<String, (String, Vec<Version>)>,
    }

    impl Fake {
        fn add(&mut self, id: &str, kind: &str, versions: Vec<Version>) {
            self.projects.insert(id.into(), (kind.into(), versions));
        }
    }

    impl Api for Fake {
        async fn project(&self, id: &str) -> Result<Project> {
            let (kind, _) = self
                .projects
                .get(id)
                .ok_or_else(|| Error::Network(format!("404 {id}")))?;
            Ok(Project {
                id: id.into(),
                slug: id.into(),
                title: id.to_uppercase(),
                description: String::new(),
                project_type: kind.clone(),
                client_side: "required".into(),
                server_side: "optional".into(),
                icon_url: None,
                categories: vec![],
                gallery: vec![],
                body: String::new(),
                downloads: 0,
                followers: 0,
            })
        }
        async fn versions(&self, id: &str, _l: &[String], _mc: &str) -> Result<Vec<Version>> {
            Ok(self.projects[id].1.clone())
        }
        async fn version(&self, vid: &str) -> Result<Version> {
            self.projects
                .values()
                .flat_map(|(_, vs)| vs)
                .find(|v| v.id == vid)
                .cloned()
                .ok_or_else(|| Error::Network(format!("404 version {vid}")))
        }
    }

    fn run<F: std::future::Future>(f: F) -> F::Output {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(f)
    }

    #[test]
    fn picks_newest_release_then_beta() {
        let vs = vec![
            version("a", "1", "release", "2026-01-01", vec![]),
            version("a", "2", "release", "2026-03-01", vec![]),
            version("a", "3", "beta", "2026-05-01", vec![]),
            version("a", "4", "alpha", "2026-06-01", vec![]),
        ];
        assert_eq!(pick_version(&vs).unwrap().id, "2");
        assert_eq!(pick_version(&vs[2..]).unwrap().id, "3");
        assert!(pick_version(&vs[3..]).is_none());
    }

    #[test]
    fn modpack_facets_and_url() {
        let mut q = ModpackQuery {
            query: "fo".into(),
            sort: Sort::Downloads,
            limit: 20,
            ..Default::default()
        };
        assert_eq!(
            modpack_facets(&q),
            r#"[["project_type:modpack"],["categories:fabric","categories:neoforge","categories:forge"]]"#
        );
        q.minecraft = Some("1.21.1".into());
        q.loader = Some(LoaderType::Fabric);
        q.categories = vec!["optimization".into()];
        q.offset = 40;
        assert_eq!(
            modpack_facets(&q),
            r#"[["project_type:modpack"],["categories:fabric"],["versions:1.21.1"],["categories:optimization"]]"#
        );
        assert!(modpack_search_url(API, &q).ends_with("&index=downloads&offset=40&limit=20"));
    }

    #[test]
    fn facets_and_url() {
        let mut q = SearchQuery {
            query: "create & more".into(),
            kind: ContentType::Mod,
            minecraft: "1.21.1".into(),
            loader: Some(LoaderType::Neoforge),
            categories: vec!["technology".into()],
            sort: Sort::Downloads,
            offset: 20,
            limit: 20,
        };
        assert_eq!(
            facets(&q),
            r#"[["project_type:mod"],["versions:1.21.1"],["categories:neoforge"],["categories:technology"]]"#
        );
        let url = search_url(API, &q);
        assert!(url.starts_with(
            "https://api.modrinth.com/v2/search?query=create%20%26%20more&facets=%5B%5B"
        ));
        assert!(url.ends_with("&index=downloads&offset=20&limit=20"));
        q.kind = ContentType::Shader;
        q.categories.clear();
        assert_eq!(
            facets(&q),
            r#"[["project_type:shader"],["versions:1.21.1"],["categories:iris"]]"#
        );
    }

    #[test]
    fn content_rules() {
        assert!(!ContentType::Mod.allowed(None));
        assert!(ContentType::Resourcepack.allowed(None));
        assert!(ContentType::Shader.allowed(Some(LoaderType::Forge)));
        assert!(!ContentType::Shader.allowed(None));
        assert_eq!(shader_loader_mod(Some(LoaderType::Forge)), Some(OCULUS));
        assert!(ContentType::Shader.allowed(Some(LoaderType::Neoforge)));
        assert_eq!(
            version_loaders(ContentType::Shader, None).unwrap(),
            vec!["iris"]
        );
        assert!(version_loaders(ContentType::Mod, None).is_err());
    }

    #[test]
    fn resolves_required_dependencies_once() {
        let mut f = Fake::default();
        f.add(
            "supp",
            "mod",
            vec![version(
                "supp",
                "s1",
                "release",
                "2026-01-01",
                vec![dep("moon", "required"), dep("opt", "optional")],
            )],
        );
        f.add(
            "moon",
            "mod",
            vec![version(
                "moon",
                "m1",
                "release",
                "2026-01-01",
                vec![dep("api", "required")],
            )],
        );
        f.add(
            "api",
            "mod",
            vec![version("api", "a1", "release", "2026-01-01", vec![])],
        );
        f.add(
            "other",
            "mod",
            vec![version(
                "other",
                "o1",
                "release",
                "2026-01-01",
                vec![dep("api", "required")],
            )],
        );
        let mut installed = Installed::default();
        installed.projects.insert("api".into(), "Fabric API".into());
        let plan = run(resolve(
            &f,
            "supp",
            "1.21.1",
            Some(LoaderType::Fabric),
            &installed,
        ))
        .unwrap();
        let ids: Vec<_> = plan
            .iter()
            .map(|r| (r.project.id.as_str(), r.required_by.as_deref()))
            .collect();
        assert_eq!(ids, vec![("supp", None), ("moon", Some("supp"))]);
        assert_eq!(plan[1].path(), "mods/moon-m1.jar");
        // Already in the pack.
        assert!(
            run(resolve(
                &f,
                "api",
                "1.21.1",
                Some(LoaderType::Fabric),
                &installed
            ))
            .is_err()
        );
    }

    #[test]
    fn incompatible_and_cycles() {
        let mut f = Fake::default();
        f.add(
            "opt",
            "mod",
            vec![version(
                "opt",
                "x",
                "release",
                "2026-01-01",
                vec![dep("sodium", "incompatible")],
            )],
        );
        f.add(
            "a",
            "mod",
            vec![version(
                "a",
                "a1",
                "release",
                "2026-01-01",
                vec![dep("b", "required")],
            )],
        );
        f.add(
            "b",
            "mod",
            vec![version(
                "b",
                "b1",
                "release",
                "2026-01-01",
                vec![dep("a", "required")],
            )],
        );
        let mut installed = Installed::default();
        installed.projects.insert("sodium".into(), "Sodium".into());
        let e = run(resolve(
            &f,
            "opt",
            "1.21.1",
            Some(LoaderType::Fabric),
            &installed,
        ))
        .unwrap_err();
        assert_eq!(e.code(), "local.incompatible");
        assert!(e.to_string().ends_with("↔ Sodium"), "{e}");
        let plan = run(resolve(
            &f,
            "a",
            "1.21.1",
            Some(LoaderType::Fabric),
            &Installed::default(),
        ))
        .unwrap();
        assert_eq!(plan.len(), 2);
    }

    #[test]
    fn shaders_pull_iris_and_vanilla_refuses_mods() {
        let mut f = Fake::default();
        f.add(
            "bsl",
            "shader",
            vec![version("bsl", "b1", "release", "2026-01-01", vec![])],
        );
        f.add(
            IRIS,
            "mod",
            vec![version(IRIS, "i1", "release", "2026-01-01", vec![])],
        );
        let plan = run(resolve(
            &f,
            "bsl",
            "1.21.1",
            Some(LoaderType::Fabric),
            &Installed::default(),
        ))
        .unwrap();
        assert_eq!(plan[0].path(), "shaderpacks/bsl-b1.jar");
        assert_eq!(plan[1].project.id, IRIS);
        assert!(run(resolve(&f, "bsl", "1.21.1", None, &Installed::default())).is_err());
        assert!(run(resolve(&f, IRIS, "1.21.1", None, &Installed::default())).is_err());
    }

    #[test]
    fn parses_real_shapes() {
        let hit: SearchResult = serde_json::from_str(
            r#"{"hits":[{"project_id":"AANobbMI","slug":"sodium","title":"Sodium","author":"jellysquid3","description":"x",
            "icon_url":"https://cdn.modrinth.com/data/AANobbMI/icon.png","categories":["optimization","fabric"],"downloads":5,
            "project_type":"mod","follows":1,"versions":["1.21.1"]}],"offset":0,"limit":20,"total_hits":1}"#,
        )
        .unwrap();
        assert_eq!(hit.hits[0].slug, "sodium");
        let v: Version = serde_json::from_str(
            r#"{"id":"v","project_id":"p","version_number":"1","version_type":"release","date_published":"2026-01-01T00:00:00Z",
            "files":[{"url":"https://x/y.jar","filename":"y.jar","primary":true,"size":3,"hashes":{"sha1":"a","sha512":"b"},"file_type":null}],
            "dependencies":[{"version_id":null,"project_id":"q","file_name":null,"dependency_type":"required"}],
            "game_versions":["1.21.1"],"loaders":["fabric"],"name":"n","changelog":"","downloads":0,"featured":false,"status":"listed"}"#,
        )
        .unwrap();
        assert_eq!(v.dependencies[0].project_id.as_deref(), Some("q"));
    }

    /// Real API (network): `cargo test -p blop-core modrinth::tests::live -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn live() {
        let m = Modrinth::new(Http::new(None).unwrap());
        let q = SearchQuery {
            query: "sodium".into(),
            kind: ContentType::Mod,
            minecraft: "1.21.1".into(),
            loader: Some(LoaderType::Fabric),
            categories: vec![],
            sort: Sort::Relevance,
            offset: 0,
            limit: 5,
        };
        let r = run(m.search(&q)).unwrap();
        println!(
            "search: {:?}",
            r.hits.iter().map(|h| &h.slug).collect::<Vec<_>>()
        );
        assert!(r.hits.iter().any(|h| h.slug == "sodium"));
        let plan = run(resolve(
            &m,
            "supplementaries",
            "1.21.1",
            Some(LoaderType::Fabric),
            &Installed::default(),
        ))
        .unwrap();
        for r in &plan {
            println!(
                "plan: {} {} {} by {:?}",
                r.project.slug,
                r.version.version_number,
                r.path(),
                r.required_by
            );
        }
        assert!(plan.len() >= 2, "Supplementaries needs Moonlight");
        let shader = run(resolve(
            &m,
            "complementary-reimagined",
            "1.21.1",
            Some(LoaderType::Fabric),
            &Installed::default(),
        ))
        .unwrap();
        println!(
            "shader: {:?}",
            shader.iter().map(|r| r.path()).collect::<Vec<_>>()
        );
        assert!(shader.iter().any(|r| r.project.slug == "iris"));
        let forge = run(resolve(
            &m,
            "complementary-reimagined",
            "1.20.1",
            Some(LoaderType::Forge),
            &Installed::default(),
        ))
        .unwrap();
        println!(
            "forge shader: {:?}",
            forge.iter().map(|r| r.path()).collect::<Vec<_>>()
        );
        assert!(forge.iter().any(|r| r.project.slug == OCULUS));
        let rp = run(resolve(
            &m,
            "fresh-animations",
            "1.21.1",
            Some(LoaderType::Fabric),
            &Installed::default(),
        ))
        .unwrap();
        println!("rp: {:?}", rp.iter().map(|r| r.path()).collect::<Vec<_>>());
        let old = &plan[0];
        let ups = run(m.updates(
            std::slice::from_ref(&old.file.hashes.sha1),
            &["fabric".into()],
            "1.21.1",
        ))
        .unwrap();
        println!(
            "updates: {:?}",
            ups.values().map(|v| &v.version_number).collect::<Vec<_>>()
        );
        assert_eq!(ups.len(), 1);
    }
}
