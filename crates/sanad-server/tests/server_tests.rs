//! SA-049 integration tests: real HTTP against an ephemeral-port server.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;

use sanad_server::{run, Config, Identity, Role};
use serde_json::{json, Value};

fn start() -> (String, PathBuf) {
    let dir = std::env::temp_dir().join(format!("sanad-server-test-{}", uuid::Uuid::new_v4()));
    let mut tokens = BTreeMap::new();
    tokens.insert(
        "tok-a".to_string(),
        Identity {
            tenant: "alpha".into(),
            user: "alice".into(),
            role: Role::Owner,
        },
    );
    tokens.insert(
        "tok-b".to_string(),
        Identity {
            tenant: "beta".into(),
            user: "bob".into(),
            role: Role::Owner,
        },
    );
    tokens.insert(
        "tok-view".to_string(),
        Identity {
            tenant: "alpha".into(),
            user: "vera".into(),
            role: Role::Viewer,
        },
    );
    let config = Config {
        addr: "127.0.0.1:0".into(),
        data_dir: dir.clone(),
        tokens,
        dev_token: false,
    };
    let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
    let addr = format!("http://{}", server.server_addr());
    std::thread::spawn(move || run(server, config));
    (addr, dir)
}

fn call(
    addr: &str,
    method: &str,
    path: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (u16, Value) {
    let host = addr.trim_start_matches("http://");
    let mut stream = TcpStream::connect(host).unwrap();
    let payload = body.map(|b| b.to_string()).unwrap_or_default();
    let auth = token
        .map(|t| format!("Authorization: Bearer {t}\r\n"))
        .unwrap_or_default();
    let req = format!(
        "{method} {path} HTTP/1.1\r\nHost: {host}\r\n{auth}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
        payload.len()
    );
    stream.write_all(req.as_bytes()).unwrap();
    let mut raw = String::new();
    stream.read_to_string(&mut raw).unwrap();
    let status: u16 = raw
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let body = raw.split("\r\n\r\n").nth(1).unwrap_or("");
    // tiny_http may use chunked encoding; our responses set no length, so
    // de-chunk defensively if the body is not plain JSON.
    let value = serde_json::from_str(body).unwrap_or_else(|_| {
        let mut out = String::new();
        let mut rest = body;
        while let Some(nl) = rest.find("\r\n") {
            let size = usize::from_str_radix(rest[..nl].trim(), 16).unwrap_or(0);
            if size == 0 {
                break;
            }
            out.push_str(&rest[nl + 2..nl + 2 + size]);
            rest = &rest[nl + 2 + size + 2..];
        }
        serde_json::from_str(&out).unwrap_or(json!({"raw": raw}))
    });
    (status, value)
}

#[test]
fn project_storage_tenant_isolation_and_roles() {
    let (addr, dir) = start();

    let (status, _) = call(&addr, "GET", "/health", None, None);
    assert_eq!(status, 200);
    let (status, _) = call(&addr, "GET", "/api/v1/projects", None, None);
    assert_eq!(status, 401, "no token rejected");
    let (status, _) = call(&addr, "GET", "/api/v1/projects", Some("wrong"), None);
    assert_eq!(status, 401, "bad token rejected");

    let (status, created) = call(
        &addr,
        "POST",
        "/api/v1/projects",
        Some("tok-a"),
        Some(json!({"name": "Tower A"})),
    );
    assert_eq!(status, 201, "{created}");
    let id = created["meta"]["id"].as_str().unwrap().to_string();
    assert_eq!(created["meta"]["revision"], 1);

    // Other tenant cannot see it (404, not 403: no existence leak).
    let (status, _) = call(
        &addr,
        "GET",
        &format!("/api/v1/projects/{id}"),
        Some("tok-b"),
        None,
    );
    assert_eq!(status, 404);
    let (status, list) = call(&addr, "GET", "/api/v1/projects", Some("tok-b"), None);
    assert_eq!(status, 200);
    assert_eq!(list["projects"].as_array().unwrap().len(), 0);

    // Viewer reads but cannot write.
    let (status, _) = call(
        &addr,
        "GET",
        &format!("/api/v1/projects/{id}"),
        Some("tok-view"),
        None,
    );
    assert_eq!(status, 200);
    let (status, _) = call(
        &addr,
        "POST",
        "/api/v1/projects",
        Some("tok-view"),
        Some(json!({"name": "Nope"})),
    );
    assert_eq!(status, 403);

    // Optimistic concurrency on PUT.
    let (_, got) = call(
        &addr,
        "GET",
        &format!("/api/v1/projects/{id}"),
        Some("tok-a"),
        None,
    );
    let project = got["project"].clone();
    let (status, _) = call(
        &addr,
        "PUT",
        &format!("/api/v1/projects/{id}"),
        Some("tok-a"),
        Some(json!({"project": project, "expected_revision": 99})),
    );
    assert_eq!(status, 409);
    let (status, put) = call(
        &addr,
        "PUT",
        &format!("/api/v1/projects/{id}"),
        Some("tok-a"),
        Some(json!({"project": project, "expected_revision": 1})),
    );
    assert_eq!(status, 200, "{put}");
    assert_eq!(put["meta"]["revision"], 2);

    // Invalid project payload rejected by core revalidation.
    let (status, _) = call(
        &addr,
        "PUT",
        &format!("/api/v1/projects/{id}"),
        Some("tok-a"),
        Some(json!({"project": {"id": id, "name": 42}})),
    );
    assert_eq!(status, 400);

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn commands_and_sevc_sync() {
    let (addr, dir) = start();
    let (_, created) = call(
        &addr,
        "POST",
        "/api/v1/projects",
        Some("tok-a"),
        Some(json!({"name": "Sync Tower"})),
    );
    let id = created["meta"]["id"].as_str().unwrap().to_string();

    // Command Bus on the server: rename via typed command.
    let (status, after) = call(
        &addr,
        "POST",
        &format!("/api/v1/projects/{id}/commands"),
        Some("tok-a"),
        Some(json!({"commands": [{"RenameProject": {"name": "Sync Tower v2"}}]})),
    );
    assert_eq!(status, 200, "{after}");
    assert_eq!(after["project"]["name"], "Sync Tower v2");

    // Rejected batch leaves stored project intact.
    let (status, _) = call(
        &addr,
        "POST",
        &format!("/api/v1/projects/{id}/commands"),
        Some("tok-a"),
        Some(json!({"commands": [{"RenameProject": {"name": ""}}]})),
    );
    assert_eq!(status, 400);
    let (_, got) = call(
        &addr,
        "GET",
        &format!("/api/v1/projects/{id}"),
        Some("tok-a"),
        None,
    );
    assert_eq!(got["project"]["name"], "Sync Tower v2");

    // SEVC commit + log with attribution.
    let (status, committed) = call(
        &addr,
        "POST",
        &format!("/api/v1/projects/{id}/sevc/commit"),
        Some("tok-a"),
        Some(json!({"message": "first version"})),
    );
    assert_eq!(status, 201, "{committed}");
    let head = committed["commit"].as_str().unwrap().to_string();
    let (status, log) = call(
        &addr,
        "GET",
        &format!("/api/v1/projects/{id}/sevc/log"),
        Some("tok-a"),
        None,
    );
    assert_eq!(status, 200);
    assert_eq!(log["commits"].as_array().unwrap().len(), 1);
    assert_eq!(log["commits"][0]["author"], "alice");

    // Push with stale expected head → 409 divergence, never overwrite.
    let (_, sevc) = call(
        &addr,
        "GET",
        &format!("/api/v1/projects/{id}/sevc"),
        Some("tok-a"),
        None,
    );
    let (status, _) = call(
        &addr,
        "PUT",
        &format!("/api/v1/projects/{id}/sevc"),
        Some("tok-a"),
        Some(json!({"repository": sevc["repository"], "expected_head": null})),
    );
    assert_eq!(status, 409);
    // Push based on the real head succeeds.
    let (status, pushed) = call(
        &addr,
        "PUT",
        &format!("/api/v1/projects/{id}/sevc"),
        Some("tok-a"),
        Some(json!({"repository": sevc["repository"], "expected_head": head})),
    );
    assert_eq!(status, 200, "{pushed}");

    let _ = std::fs::remove_dir_all(dir);
}
