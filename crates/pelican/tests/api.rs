use std::sync::{Arc, Mutex};

use pelican::{Client, ClientOptions, PelicanWebSocket, PowerAction, ServerState, WebSocketEvent};
use serde_json::{Value, json};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_json, header, method, path, query_param},
};

fn client(server: &MockServer) -> Client {
    Client::new(ClientOptions::new(server.uri(), "pacc_token").user_agent("test")).unwrap()
}

#[test]
fn rejects_urls_ending_with_api() {
    assert!(Client::new(ClientOptions::new("https://panel.example.com/api", "t")).is_err());
}

#[tokio::test]
async fn lists_servers_with_a_bearer_token() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/client"))
        .and(header("authorization", "Bearer pacc_token"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "object": "list",
            "data": [{
                "object": "server",
                "attributes": {
                    "identifier": "abcd1234", "name": "My server", "description": null, "node": "n1",
                    "limits": { "memory": 512, "swap": 0, "disk": 1024, "io": 500, "cpu": 100 }
                }
            }],
            "meta": { "pagination": { "total": 1, "count": 1, "per_page": 50, "current_page": 1, "total_pages": 1, "links": {} } }
        })))
        .mount(&server)
        .await;

    let servers = client(&server).servers().list().await.unwrap();
    assert_eq!(servers.len(), 1);
    assert_eq!(servers[0].identifier, "abcd1234");
    assert_eq!(servers[0].description, None);
}

#[tokio::test]
async fn api_errors_expose_the_status() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/client/account"))
        .respond_with(ResponseTemplate::new(401))
        .mount(&server)
        .await;

    let err = client(&server).account().get().await.unwrap_err();
    assert_eq!(err.status(), Some(401));
    assert_eq!(err.to_string(), "Failed to fetch /client/account: Unauthorized (401)");
}

#[tokio::test]
async fn power_actions_require_a_204() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/client/servers/abcd1234/power"))
        .and(body_json(json!({ "signal": "kill" })))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/client/servers/abcd1234/power"))
        .and(body_json(json!({ "signal": "start" })))
        .respond_with(ResponseTemplate::new(200))
        .mount(&server)
        .await;

    let client = client(&server);
    client.servers().send_power_action("abcd1234", PowerAction::Kill).await.unwrap();
    let err = client.servers().send_power_action("abcd1234", PowerAction::Start).await.unwrap_err();
    assert!(err.to_string().contains("did not return a 204"));
}

#[tokio::test]
async fn files_list_double_encodes_the_directory() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/client/servers/abcd1234/files/list"))
        .and(query_param("directory", "%2Fmy%20dir"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "object": "list",
            "data": [
                { "object": "file_object", "attributes": { "name": "index.js" } },
                { "object": "file_object", "attributes": { "name": null } }
            ]
        })))
        .mount(&server)
        .await;

    let names = client(&server).files().list("abcd1234", "/my dir").await.unwrap();
    assert_eq!(names, ["index.js"]);
}

#[tokio::test]
async fn deletes_decompresses_and_uploads() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/api/client/servers/s/files/delete"))
        .and(body_json(json!({ "root": "/", "files": ["a", "b"] })))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/client/servers/s/files/decompress"))
        .and(body_json(json!({ "root": "/", "file": "orion-deployment.zip" })))
        .respond_with(ResponseTemplate::new(204))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/api/client/servers/s/files/upload"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "object": "signed_url",
            "attributes": { "url": format!("{}/upload?token=xyz", server.uri()) }
        })))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/upload"))
        .and(query_param("token", "xyz"))
        .and(header("authorization", "Bearer pacc_token"))
        .respond_with(ResponseTemplate::new(200))
        .expect(1)
        .mount(&server)
        .await;

    let client = client(&server);
    client.files().delete("s", "/", &["a".into(), "b".into()]).await.unwrap();
    client.files().decompress("s", "/", "orion-deployment.zip").await.unwrap();

    let content: Vec<u8> = (0..150_000u32).map(|i| i as u8).collect();
    let progress = Arc::new(Mutex::new(Vec::new()));
    let seen = progress.clone();
    client
        .files()
        .upload("s", "/", "orion-deployment.zip", "application/zip", content.clone(), move |done, total| {
            seen.lock().unwrap().push((done, total));
        })
        .await
        .unwrap();
    assert_eq!(*progress.lock().unwrap(), [(65_536, 150_000), (131_072, 150_000), (150_000, 150_000)]);

    let requests = server.received_requests().await.unwrap();
    let upload = requests.iter().find(|r| r.url.path() == "/upload").unwrap();
    assert_eq!(upload.headers["content-length"], upload.body.len().to_string().as_str());
    assert!(upload.body.windows(content.len()).any(|window| window == content), "the file must be sent intact");
    let body = String::from_utf8_lossy(&upload.body);
    assert!(body.contains("name=\"files\"") && body.contains("filename=\"orion-deployment.zip\""));
}

#[tokio::test]
async fn console_websocket_roundtrip() {
    use futures_util::{SinkExt, StreamExt};
    use tokio::net::TcpListener;
    use tokio_tungstenite::tungstenite::Message;

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let daemon = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut ws = tokio_tungstenite::accept_async(stream).await.unwrap();

        let auth = ws.next().await.unwrap().unwrap().into_text().unwrap();
        assert_eq!(auth.as_str(), r#"{"event":"auth","args":["jwt-token"]}"#);
        ws.send(Message::text(r#"{"event":"auth success"}"#)).await.unwrap();

        let logs = ws.next().await.unwrap().unwrap().into_text().unwrap();
        assert_eq!(logs.as_str(), r#"{"event":"send logs"}"#);

        ws.send(Message::text(r#"{"event":"console output","args":["hello \u001b[32mworld\u001b[0m"]}"#))
            .await
            .unwrap();
        ws.send(Message::text(r#"{"event":"status","args":["running"]}"#)).await.unwrap();
        let stats = r#"{"state":"running","memory_bytes":1,"memory_limit_bytes":2,"cpu_absolute":0.5,"disk_bytes":3,"network":{"rx_bytes":4,"tx_bytes":5},"uptime":6}"#;
        ws.send(Message::text(serde_json::to_string(&json!({ "event": "stats", "args": [stats] })).unwrap()))
            .await
            .unwrap();

        let power = ws.next().await.unwrap().unwrap().into_text().unwrap();
        assert_eq!(power.as_str(), r#"{"event":"set state","args":["restart"]}"#);
        ws.close(None).await.ok();
    });

    let panel = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/client/servers/abcd1234/websocket"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "data": { "token": "jwt-token", "socket": format!("ws://{addr}/api/servers/uuid/ws") }
        })))
        .mount(&panel)
        .await;

    let client = client(&panel);
    let (handle, mut events) = PelicanWebSocket::spawn(&client, "abcd1234");

    let mut seen = Vec::new();
    while let Some(event) = tokio::time::timeout(std::time::Duration::from_secs(5), events.recv()).await.unwrap() {
        match &event {
            WebSocketEvent::AuthSuccess => handle.request_logs(),
            WebSocketEvent::Stats(_) => handle.send_power_state(PowerAction::Restart),
            WebSocketEvent::Close(_) => {
                seen.push(event);
                break;
            }
            _ => {}
        }
        seen.push(event);
    }

    assert!(matches!(seen[0], WebSocketEvent::Open));
    assert!(seen.iter().any(|e| matches!(e, WebSocketEvent::AuthSuccess)));
    assert!(seen.iter().any(|e| matches!(e, WebSocketEvent::ConsoleOutput(l) if l.starts_with("hello"))));
    assert!(seen.iter().any(|e| matches!(e, WebSocketEvent::Status(ServerState::Running))));
    assert!(seen.iter().any(|e| matches!(e, WebSocketEvent::Stats(s) if s.uptime == 6 && s.network.tx_bytes == 5)));
    assert!(matches!(seen.last(), Some(WebSocketEvent::Close(_))));
    daemon.await.unwrap();
}

async fn client_answering(route: &str, response: ResponseTemplate) -> (MockServer, Client) {
    let mock = MockServer::start().await;
    Mock::given(method("GET")).and(path(route)).respond_with(response).mount(&mock).await;
    let client = client(&mock);
    (mock, client)
}

fn ok(body: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

fn server(allocations: Value) -> Value {
    json!({
        "object": "server",
        "attributes": {
            "identifier": "abcd1234", "name": "My server", "node": "n1",
            "limits": { "memory": 512, "disk": 1024 },
            "relationships": { "allocations": { "data": allocations } }
        }
    })
}

#[tokio::test]
async fn server_exposes_its_primary_allocation() {
    let allocations = json!([
        { "object": "allocation", "attributes": { "ip_alias": "", "port": 3000 } },
        { "object": "allocation", "attributes": { "ip_alias": "other.host", "port": 3001 } }
    ]);
    let (_mock, client) = client_answering("/api/client/servers/abcd1234", ok(server(allocations))).await;

    let server = client.servers().get("abcd1234").await.unwrap();
    assert_eq!(server.identifier, "abcd1234");
    assert_eq!(server.limits.disk, 1024);

    let allocation = server.first_allocation().unwrap();
    assert_eq!(allocation.port, 3000);
    assert!(allocation.urls().is_empty(), "an empty alias is no alias");
}

#[tokio::test]
async fn servers_come_from_every_page() {
    let page = ok(json!({ "data": [server(json!([]))], "meta": { "pagination": { "total": 2, "total_pages": 2 } } }));
    let (mock, client) = client_answering("/api/client", page).await;

    let servers = client.servers().list().await.unwrap();
    assert_eq!(servers.len(), 2);
    assert!(servers[0].first_allocation().is_none());

    let requests = mock.received_requests().await.unwrap();
    assert_eq!(requests[1].url.query(), Some("page=2"));
}

#[tokio::test]
async fn unknown_states_are_kept() {
    for (raw, expected) in
        [("running", ServerState::Running), ("hibernating", ServerState::Other("hibernating".into()))]
    {
        let body = json!({ "object": "stats", "attributes": {
            "current_state": raw, "is_suspended": false,
            "resources": { "memory_bytes": 1, "cpu_absolute": 0.5, "disk_bytes": 2, "uptime": 3 }
        }});
        let (_mock, client) = client_answering("/api/client/servers/s/resources", ok(body)).await;

        let usage = client.servers().resource_usage("s").await.unwrap();
        assert_eq!(usage.current_state, expected);
        assert_eq!(usage.current_state.to_string(), raw);
    }
}

#[tokio::test]
async fn console_renews_its_token_silently() {
    use futures_util::{SinkExt, StreamExt};
    use tokio_tungstenite::tungstenite::Message;

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let socket = format!("ws://{}", listener.local_addr().unwrap());

    let daemon = tokio::spawn(async move {
        let (stream, _) = listener.accept().await.unwrap();
        let mut ws = tokio_tungstenite::accept_async(stream).await.unwrap();
        ws.next().await.unwrap().unwrap();
        ws.send(Message::text(r#"{"event":"auth success"}"#)).await.unwrap();

        ws.send(Message::text(r#"{"event":"token expiring"}"#)).await.unwrap();
        let renewed = ws.next().await.unwrap().unwrap().into_text().unwrap();
        assert_eq!(renewed.as_str(), r#"{"event":"auth","args":["jwt"]}"#);

        for message in [
            r#"{"event":"auth success"}"#,
            r#"{"event":"something new","args":["?"]}"#,
            r#"{"event":"console output","args":["hello"]}"#,
        ] {
            ws.send(Message::text(message)).await.unwrap();
        }
        ws.close(None).await.ok();
    });

    let body = json!({ "data": { "token": "jwt", "socket": socket } });
    let (_mock, client) = client_answering("/api/client/servers/s/websocket", ok(body)).await;
    let (_console, mut events) = PelicanWebSocket::spawn(&client, "s");

    assert!(matches!(events.recv().await, Some(WebSocketEvent::Open)));
    assert!(matches!(events.recv().await, Some(WebSocketEvent::AuthSuccess)));
    assert!(matches!(events.recv().await, Some(WebSocketEvent::Unknown { event, .. }) if event == "something new"));
    assert!(matches!(events.recv().await, Some(WebSocketEvent::ConsoleOutput(text)) if text == "hello"));
    assert!(matches!(events.recv().await, Some(WebSocketEvent::Close(_))));
    assert!(events.recv().await.is_none());
    daemon.await.unwrap();
}
