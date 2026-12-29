//! Sanad Arc server — M5 foundation (SA-049), local/dev only.
//!
//! What this is: a small Rust HTTP service (tiny_http, no async runtime)
//! providing project storage and SEVC (Sanad Design History) sync for a
//! single machine / LAN development setup. No paid hosting is involved;
//! deployment options and costs for the owner are documented in
//! `docs/development/server-m5.md` and remain an owner decision.
//!
//! Honest scope limits (not production):
//! - Auth is static bearer tokens mapped to tenant/user/role
//!   (`SANAD_TOKENS`), with a loudly-announced local dev token when unset.
//!   Production needs real accounts/OIDC, TLS termination, rate limits.
//! - Storage is files on disk (atomic tmp+rename), one directory per
//!   tenant/project. PostgreSQL remains the planned direction (ROADMAP M5);
//!   the store boundary here is where that adapter would slot in.
//! - The server re-validates every project payload and every command batch
//!   through `sanad-core` (deserialization revalidates; commands go through
//!   the single Command Bus) — the client is never trusted.
//! - SEVC push is optimistic-concurrency: the client states the head it
//!   based its repository on; divergence returns 409 and the client merges
//!   locally with core three-way merge, then pushes again. The server never
//!   silently overwrites history.

use std::collections::BTreeMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use sanad_core::command::{Command, CommandBus, ValidationResult};
use sanad_core::model::Project;
use sanad_core::sevc::Repository;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tiny_http::{Header, Method, Request, Response, Server, StatusCode};
use uuid::Uuid;

const MAX_BODY_BYTES: u64 = 32 * 1024 * 1024;

// ------------------------------------------------------------------ config

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Role {
    Owner,
    Editor,
    Viewer,
}

impl Role {
    fn parse(s: &str) -> Option<Role> {
        match s {
            "owner" => Some(Role::Owner),
            "editor" => Some(Role::Editor),
            "viewer" => Some(Role::Viewer),
            _ => None,
        }
    }
    fn can_write(&self) -> bool {
        matches!(self, Role::Owner | Role::Editor)
    }
}

#[derive(Debug, Clone)]
pub struct Identity {
    pub tenant: String,
    pub user: String,
    pub role: Role,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub addr: String,
    pub data_dir: PathBuf,
    /// token → identity
    pub tokens: BTreeMap<String, Identity>,
    pub dev_token: bool,
}

impl Config {
    /// Env: `SANAD_ADDR` (default 127.0.0.1:8787), `SANAD_DATA_DIR`
    /// (default ./sanad-data), `SANAD_TOKENS`
    /// (`token:tenant:user:role` comma-separated; role owner|editor|viewer).
    pub fn from_env() -> Config {
        let addr = std::env::var("SANAD_ADDR").unwrap_or_else(|_| "127.0.0.1:8787".into());
        let data_dir = std::env::var("SANAD_DATA_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("sanad-data"));
        let mut tokens = BTreeMap::new();
        let mut dev_token = false;
        match std::env::var("SANAD_TOKENS") {
            Ok(spec) if !spec.trim().is_empty() => {
                for entry in spec.split(',') {
                    let parts: Vec<&str> = entry.trim().split(':').collect();
                    if parts.len() == 4 {
                        if let Some(role) = Role::parse(parts[3]) {
                            tokens.insert(
                                parts[0].to_string(),
                                Identity {
                                    tenant: parts[1].to_string(),
                                    user: parts[2].to_string(),
                                    role,
                                },
                            );
                        }
                    }
                }
            }
            _ => {
                dev_token = true;
                tokens.insert(
                    "dev-token".to_string(),
                    Identity {
                        tenant: "dev".into(),
                        user: "dev".into(),
                        role: Role::Owner,
                    },
                );
            }
        }
        Config {
            addr,
            data_dir,
            tokens,
            dev_token,
        }
    }
}

// ------------------------------------------------------------------- store

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Meta {
    id: String,
    name: String,
    revision: u64,
    updated_by: String,
    updated_at_ms: i64,
}

struct Store {
    root: PathBuf,
}

fn safe_segment(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

impl Store {
    fn project_dir(&self, tenant: &str, id: &str) -> Option<PathBuf> {
        if safe_segment(tenant) && Uuid::parse_str(id).is_ok() {
            Some(self.root.join(tenant).join(id))
        } else {
            None
        }
    }

    fn read_json(&self, path: &Path) -> Option<Value> {
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
    }

    fn write_atomic(&self, path: &Path, value: &Value) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let tmp = path.with_extension("json.tmp");
        fs::write(
            &tmp,
            serde_json::to_string(value).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        fs::rename(&tmp, path).map_err(|e| e.to_string())
    }

    fn meta(&self, tenant: &str, id: &str) -> Option<Meta> {
        let dir = self.project_dir(tenant, id)?;
        serde_json::from_value(self.read_json(&dir.join("meta.json"))?).ok()
    }

    fn list(&self, tenant: &str) -> Vec<Meta> {
        let mut out = Vec::new();
        if safe_segment(tenant) {
            if let Ok(entries) = fs::read_dir(self.root.join(tenant)) {
                for entry in entries.flatten() {
                    if let Some(id) = entry.file_name().to_str() {
                        if let Some(meta) = self.meta(tenant, id) {
                            out.push(meta);
                        }
                    }
                }
            }
        }
        out.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
        out
    }
}

// ------------------------------------------------------------------ errors

struct ApiError {
    status: u16,
    code: &'static str,
    message: String,
}

impl ApiError {
    fn new(status: u16, code: &'static str, message: impl Into<String>) -> ApiError {
        ApiError {
            status,
            code,
            message: message.into(),
        }
    }
    fn bad_request(m: impl Into<String>) -> ApiError {
        ApiError::new(400, "bad_request", m)
    }
    fn not_found() -> ApiError {
        // Tenant isolation: another tenant's project is indistinguishable
        // from a missing one.
        ApiError::new(404, "not_found", "project not found")
    }
}

type ApiResult = Result<(u16, Value), ApiError>;

// ------------------------------------------------------------------- state

struct State {
    config: Config,
    store: Store,
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Length-independent-ish token compare (dev auth; still avoid early exit).
fn token_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut diff = (a.len() ^ b.len()) as u8;
    for i in 0..a.len().max(b.len()) {
        diff |= a.get(i).copied().unwrap_or(0) ^ b.get(i).copied().unwrap_or(0);
    }
    diff == 0
}

impl State {
    fn authenticate(&self, req: &Request) -> Result<Identity, ApiError> {
        let header = req
            .headers()
            .iter()
            .find(|h| h.field.equiv("Authorization"))
            .map(|h| h.value.as_str().to_string());
        let token = header
            .as_deref()
            .and_then(|h| h.strip_prefix("Bearer "))
            .ok_or_else(|| ApiError::new(401, "unauthorized", "Bearer token required"))?;
        self.config
            .tokens
            .iter()
            .find(|(t, _)| token_eq(t, token))
            .map(|(_, id)| id.clone())
            .ok_or_else(|| ApiError::new(401, "unauthorized", "invalid token"))
    }

    fn require_write(&self, id: &Identity) -> Result<(), ApiError> {
        if id.role.can_write() {
            Ok(())
        } else {
            Err(ApiError::new(403, "forbidden", "viewer role is read-only"))
        }
    }

    fn load_project(&self, tenant: &str, id: &str) -> Result<(Meta, Value), ApiError> {
        let meta = self
            .store
            .meta(tenant, id)
            .ok_or_else(ApiError::not_found)?;
        let dir = self.store.project_dir(tenant, id).unwrap();
        let project = self
            .store
            .read_json(&dir.join("project.json"))
            .ok_or_else(|| ApiError::new(500, "store_corrupt", "project file unreadable"))?;
        Ok((meta, project))
    }

    fn save_project(
        &self,
        identity: &Identity,
        id: &str,
        project: &Project,
        revision: u64,
    ) -> Result<Meta, ApiError> {
        let dir = self
            .store
            .project_dir(&identity.tenant, id)
            .ok_or_else(ApiError::not_found)?;
        let meta = Meta {
            id: id.to_string(),
            name: project.name().to_string(),
            revision,
            updated_by: identity.user.clone(),
            updated_at_ms: now_ms(),
        };
        let value = serde_json::to_value(project)
            .map_err(|e| ApiError::new(500, "serialize", e.to_string()))?;
        self.store
            .write_atomic(&dir.join("project.json"), &value)
            .map_err(|e| ApiError::new(500, "store_write", e))?;
        self.store
            .write_atomic(
                &dir.join("meta.json"),
                &serde_json::to_value(&meta).unwrap(),
            )
            .map_err(|e| ApiError::new(500, "store_write", e))?;
        Ok(meta)
    }

    fn load_repo(&self, tenant: &str, id: &str) -> Repository {
        self.store
            .project_dir(tenant, id)
            .and_then(|dir| self.store.read_json(&dir.join("sevc.json")))
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default()
    }

    fn save_repo(&self, tenant: &str, id: &str, repo: &Repository) -> Result<(), ApiError> {
        let dir = self
            .store
            .project_dir(tenant, id)
            .ok_or_else(ApiError::not_found)?;
        let value = serde_json::to_value(repo)
            .map_err(|e| ApiError::new(500, "serialize", e.to_string()))?;
        self.store
            .write_atomic(&dir.join("sevc.json"), &value)
            .map_err(|e| ApiError::new(500, "store_write", e))
    }

    // ------------------------------------------------------------- routes

    fn route(&self, method: &Method, path: &str, body: &Value, req: &Request) -> ApiResult {
        if path == "/health" {
            return Ok((200, json!({"status": "ok", "service": "sanad-server"})));
        }
        let identity = self.authenticate(req)?;
        let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
        // /api/v1/projects[/{id}[/commands|/sevc[/commit|/log]]]
        if parts.len() < 3 || parts[0] != "api" || parts[1] != "v1" || parts[2] != "projects" {
            return Err(ApiError::not_found());
        }
        match (method, parts.len()) {
            (Method::Get, 3) => Ok((200, json!({"projects": self.store.list(&identity.tenant)}))),
            (Method::Post, 3) => self.create_project(&identity, body),
            (Method::Get, 4) => {
                let (meta, project) = self.load_project(&identity.tenant, parts[3])?;
                Ok((200, json!({"meta": meta, "project": project})))
            }
            (Method::Put, 4) => self.put_project(&identity, parts[3], body),
            (Method::Delete, 4) => self.delete_project(&identity, parts[3]),
            (Method::Post, 5) if parts[4] == "commands" => {
                self.apply_commands(&identity, parts[3], body)
            }
            (Method::Get, 5) if parts[4] == "sevc" => self.get_sevc(&identity, parts[3]),
            (Method::Put, 5) if parts[4] == "sevc" => self.put_sevc(&identity, parts[3], body),
            (Method::Post, 6) if parts[4] == "sevc" && parts[5] == "commit" => {
                self.commit_sevc(&identity, parts[3], body)
            }
            (Method::Get, 6) if parts[4] == "sevc" && parts[5] == "log" => {
                self.sevc_log(&identity, parts[3])
            }
            _ => Err(ApiError::not_found()),
        }
    }

    fn parse_project(&self, value: &Value) -> Result<Project, ApiError> {
        // Project deserialization revalidates invariants in core.
        serde_json::from_value(value.clone())
            .map_err(|e| ApiError::bad_request(format!("invalid project: {e}")))
    }

    fn create_project(&self, identity: &Identity, body: &Value) -> ApiResult {
        self.require_write(identity)?;
        let project = match body.get("project") {
            Some(value) => self.parse_project(value)?,
            None => {
                let name = body
                    .get("name")
                    .and_then(Value::as_str)
                    .filter(|n| !n.trim().is_empty())
                    .ok_or_else(|| ApiError::bad_request("name or project required"))?;
                let mut project = Project::empty();
                let command = Command::CreateProject {
                    id: Uuid::new_v4(),
                    name: name.to_string(),
                };
                if let ValidationResult::Invalid(e) = CommandBus::apply(&command, &mut project) {
                    return Err(ApiError::bad_request(e));
                }
                project
            }
        };
        let id = project.id().to_string();
        if self.store.meta(&identity.tenant, &id).is_some() {
            return Err(ApiError::new(409, "already_exists", "project id exists"));
        }
        let meta = self.save_project(identity, &id, &project, 1)?;
        Ok((201, json!({"meta": meta, "project": project})))
    }

    fn put_project(&self, identity: &Identity, id: &str, body: &Value) -> ApiResult {
        self.require_write(identity)?;
        let (meta, _) = self.load_project(&identity.tenant, id)?;
        if let Some(expected) = body.get("expected_revision").and_then(Value::as_u64) {
            if expected != meta.revision {
                return Err(ApiError::new(
                    409,
                    "revision_conflict",
                    format!(
                        "expected revision {expected}, server is at {}",
                        meta.revision
                    ),
                ));
            }
        }
        let value = body
            .get("project")
            .ok_or_else(|| ApiError::bad_request("project required"))?;
        let project = self.parse_project(value)?;
        if project.id().to_string() != id {
            return Err(ApiError::bad_request("project id does not match path"));
        }
        let meta = self.save_project(identity, id, &project, meta.revision + 1)?;
        Ok((200, json!({"meta": meta, "project": project})))
    }

    fn delete_project(&self, identity: &Identity, id: &str) -> ApiResult {
        if identity.role != Role::Owner {
            return Err(ApiError::new(403, "forbidden", "owner role required"));
        }
        let dir = self
            .store
            .project_dir(&identity.tenant, id)
            .filter(|_| self.store.meta(&identity.tenant, id).is_some())
            .ok_or_else(ApiError::not_found)?;
        fs::remove_dir_all(&dir).map_err(|e| ApiError::new(500, "store_write", e.to_string()))?;
        Ok((200, json!({"deleted": id})))
    }

    /// Server-side Command Bus: the same typed, validated path as the UI.
    /// All-or-nothing: a rejected command leaves the stored project intact.
    fn apply_commands(&self, identity: &Identity, id: &str, body: &Value) -> ApiResult {
        self.require_write(identity)?;
        let (meta, stored) = self.load_project(&identity.tenant, id)?;
        let mut project = self.parse_project(&stored)?;
        let commands: Vec<Command> = serde_json::from_value(
            body.get("commands")
                .cloned()
                .ok_or_else(|| ApiError::bad_request("commands required"))?,
        )
        .map_err(|e| ApiError::bad_request(format!("invalid commands: {e}")))?;
        if commands.is_empty() || commands.len() > 1000 {
            return Err(ApiError::bad_request("commands must be 1..=1000"));
        }
        for command in &commands {
            if let ValidationResult::Invalid(e) = CommandBus::apply(command, &mut project) {
                return Err(ApiError::bad_request(e));
            }
        }
        let meta = self.save_project(identity, id, &project, meta.revision + 1)?;
        Ok((200, json!({"meta": meta, "project": project})))
    }

    fn sevc_summary(&self, repo: &Repository) -> Value {
        json!({
            "head_branch": repo.current_branch(),
            "head": repo.head_commit().map(|c| c.id.clone()),
            "branches": repo.branches(),
            "tags": repo.tags(),
            "objects": repo.object_count(),
        })
    }

    fn get_sevc(&self, identity: &Identity, id: &str) -> ApiResult {
        self.load_project(&identity.tenant, id)?;
        let repo = self.load_repo(&identity.tenant, id);
        Ok((
            200,
            json!({"summary": self.sevc_summary(&repo), "repository": repo}),
        ))
    }

    /// Push a client repository. `expected_head` is the server head the
    /// client based its work on (null for first push); divergence → 409,
    /// the client merges locally (core three-way merge) and retries.
    fn put_sevc(&self, identity: &Identity, id: &str, body: &Value) -> ApiResult {
        self.require_write(identity)?;
        self.load_project(&identity.tenant, id)?;
        let server_repo = self.load_repo(&identity.tenant, id);
        let server_head = server_repo.head_commit().map(|c| c.id.clone());
        let expected = body.get("expected_head").and_then(Value::as_str);
        if expected != server_head.as_deref() {
            return Err(ApiError::new(
                409,
                "sevc_diverged",
                format!(
                    "server head is {}; fetch, merge locally, push again",
                    server_head.as_deref().unwrap_or("<none>")
                ),
            ));
        }
        let repo: Repository = serde_json::from_value(
            body.get("repository")
                .cloned()
                .ok_or_else(|| ApiError::bad_request("repository required"))?,
        )
        .map_err(|e| ApiError::bad_request(format!("invalid repository: {e}")))?;
        // The pushed head must reconstruct a valid project in core.
        if let Some(head) = repo.head_commit() {
            repo.project_at(&head.id)
                .map_err(|e| ApiError::bad_request(format!("repository head invalid: {e}")))?;
        }
        self.save_repo(&identity.tenant, id, &repo)?;
        Ok((200, json!({"summary": self.sevc_summary(&repo)})))
    }

    fn commit_sevc(&self, identity: &Identity, id: &str, body: &Value) -> ApiResult {
        self.require_write(identity)?;
        let (_, stored) = self.load_project(&identity.tenant, id)?;
        let project = self.parse_project(&stored)?;
        let message = body
            .get("message")
            .and_then(Value::as_str)
            .filter(|m| !m.trim().is_empty())
            .ok_or_else(|| ApiError::bad_request("message required"))?;
        let author = body
            .get("author")
            .and_then(Value::as_str)
            .unwrap_or(&identity.user);
        let commands: Vec<Command> = match body.get("commands") {
            Some(value) => serde_json::from_value(value.clone())
                .map_err(|e| ApiError::bad_request(format!("invalid commands: {e}")))?,
            None => Vec::new(),
        };
        let mut repo = self.load_repo(&identity.tenant, id);
        let commit = repo
            .commit(&project, author, now_ms(), message, commands)
            .map_err(ApiError::bad_request)?;
        self.save_repo(&identity.tenant, id, &repo)?;
        Ok((
            201,
            json!({"commit": commit, "summary": self.sevc_summary(&repo)}),
        ))
    }

    fn sevc_log(&self, identity: &Identity, id: &str) -> ApiResult {
        self.load_project(&identity.tenant, id)?;
        let repo = self.load_repo(&identity.tenant, id);
        Ok((
            200,
            json!({
                "summary": self.sevc_summary(&repo),
                "commits": repo.log(),
                "attribution": repo.attribution_log(),
            }),
        ))
    }
}

// -------------------------------------------------------------------- http

fn respond(req: Request, status: u16, value: &Value) {
    let body = value.to_string();
    let headers = vec![
        Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap(),
        // Local-dev CORS so the Vite/Pages web app can call the dev server.
        // Production deployment must restrict origins (see server-m5.md).
        Header::from_bytes(&b"Access-Control-Allow-Origin"[..], &b"*"[..]).unwrap(),
        Header::from_bytes(
            &b"Access-Control-Allow-Headers"[..],
            &b"Authorization, Content-Type"[..],
        )
        .unwrap(),
        Header::from_bytes(
            &b"Access-Control-Allow-Methods"[..],
            &b"GET, POST, PUT, DELETE, OPTIONS"[..],
        )
        .unwrap(),
    ];
    let mut response = Response::from_string(body).with_status_code(StatusCode(status));
    for header in headers {
        response.add_header(header);
    }
    let _ = req.respond(response);
}

fn handle(state: &Arc<Mutex<State>>, mut req: Request) {
    if *req.method() == Method::Options {
        respond(req, 204, &json!({}));
        return;
    }
    let path = req.url().split('?').next().unwrap_or("/").to_string();
    let mut raw = String::new();
    let read = req
        .as_reader()
        .take(MAX_BODY_BYTES + 1)
        .read_to_string(&mut raw);
    let result = match read {
        Ok(n) if n as u64 > MAX_BODY_BYTES => Err(ApiError::new(
            413,
            "too_large",
            "request body exceeds 32 MiB",
        )),
        Ok(_) => {
            let body: Value = if raw.trim().is_empty() {
                json!({})
            } else {
                match serde_json::from_str(&raw) {
                    Ok(v) => v,
                    Err(e) => {
                        respond(
                            req,
                            400,
                            &json!({"error": {"code": "bad_json", "message": e.to_string()}}),
                        );
                        return;
                    }
                }
            };
            let state = state.lock().unwrap();
            state.route(req.method(), &path, &body, &req)
        }
        Err(e) => Err(ApiError::bad_request(format!("body read failed: {e}"))),
    };
    match result {
        Ok((status, value)) => respond(req, status, &value),
        Err(e) => respond(
            req,
            e.status,
            &json!({"error": {"code": e.code, "message": e.message}}),
        ),
    }
}

/// Bind and serve forever (thread per request; state behind one mutex —
/// dev-scale concurrency, correctness over throughput).
pub fn serve(config: Config) -> Result<(), String> {
    let server = Server::http(&config.addr).map_err(|e| e.to_string())?;
    run(server, config);
    Ok(())
}

/// Serve on an already-bound server (tests bind port 0).
pub fn run(server: Server, config: Config) {
    let state = Arc::new(Mutex::new(State {
        store: Store {
            root: config.data_dir.clone(),
        },
        config,
    }));
    for req in server.incoming_requests() {
        let state = Arc::clone(&state);
        std::thread::spawn(move || handle(&state, req));
    }
}
