use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::{
    Message,
    client::IntoClientRequest,
    http::HeaderValue,
    protocol::{CloseFrame, frame::coding::CloseCode},
};
use tracing::debug;

use crate::{Client, Error, PowerAction, ServerState, models::StatsEventData};

const MAX_RECONNECT_ATTEMPTS: u32 = 5;
const RECONNECT_DELAY: Duration = Duration::from_secs(1);

#[derive(Debug, Clone)]
pub enum WebSocketEvent {
    Open,
    AuthSuccess,
    ConsoleOutput(String),
    DaemonMessage(String),
    Status(ServerState),
    Stats(StatsEventData),
    JwtError(String),
    Unknown { event: String, args: Vec<String> },
    Error(String),
    Close(Option<u16>),
}

#[derive(Debug)]
enum Command {
    Send(Message),
    Close,
}

#[derive(Debug, Serialize, Deserialize)]
struct RawMessage {
    event: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    args: Option<Vec<serde_json::Value>>,
}

#[derive(Debug, Clone)]
pub struct WebSocketHandle {
    tx: mpsc::UnboundedSender<Command>,
}

impl WebSocketHandle {
    pub fn send_message(&self, event: &str, args: &[&str]) {
        let message = RawMessage {
            event: event.to_string(),
            args: if args.is_empty() { None } else { Some(args.iter().map(|a| (*a).into()).collect()) },
        };
        if let Ok(text) = serde_json::to_string(&message) {
            let _ = self.tx.send(Command::Send(Message::text(text)));
        }
    }

    pub fn request_logs(&self) {
        self.send_message("send logs", &[]);
    }

    pub fn send_command(&self, command: &str) {
        self.send_message("send command", &[command]);
    }

    pub fn send_power_state(&self, state: PowerAction) {
        self.send_message("set state", &[state.as_str()]);
    }

    pub fn close(&self) {
        let _ = self.tx.send(Command::Close);
    }
}

pub struct PelicanWebSocket;

impl PelicanWebSocket {
    pub fn spawn(
        client: &Client,
        server_id: impl Into<String>,
    ) -> (WebSocketHandle, mpsc::UnboundedReceiver<WebSocketEvent>) {
        let (cmd_tx, cmd_rx) = mpsc::unbounded_channel();
        let (event_tx, event_rx) = mpsc::unbounded_channel();

        tokio::spawn(run(client.clone(), server_id.into(), event_tx, cmd_rx));

        (WebSocketHandle { tx: cmd_tx }, event_rx)
    }
}

async fn run(
    client: Client,
    server_id: String,
    events: mpsc::UnboundedSender<WebSocketEvent>,
    mut commands: mpsc::UnboundedReceiver<Command>,
) {
    let mut attempts = 0u32;

    let mut socket = loop {
        match connect(&client, &server_id).await {
            Ok((socket, token)) => break Some((socket, token)),
            Err(err) => {
                let _ = events.send(WebSocketEvent::Error(err.to_string()));
                if attempts >= MAX_RECONNECT_ATTEMPTS {
                    break None;
                }
                let delay = RECONNECT_DELAY * 2u32.pow(attempts);
                attempts += 1;
                debug!(?delay, attempts, "websocket connection failed, retrying");

                tokio::select! {
                    _ = tokio::time::sleep(delay) => {}
                    cmd = commands.recv() => {
                        if matches!(cmd, Some(Command::Close) | None) {
                            break None;
                        }
                    }
                }
            }
        }
    };

    let Some((mut stream, token)) = socket.take() else {
        let _ = events.send(WebSocketEvent::Close(None));
        return;
    };

    let _ = events.send(WebSocketEvent::Open);
    authenticate(&mut stream, token, &events).await;
    let mut authenticated = false;

    loop {
        tokio::select! {
            incoming = stream.next() => match incoming {
                Some(Ok(Message::Text(text))) => match parse_text(text.as_str()) {
                    // Tokens last 10 minutes
                    WebSocketEvent::Unknown { event, .. } if event == "token expiring" || event == "token expired" => {
                        match client.servers().websocket_token(&server_id).await {
                            Ok(new) => authenticate(&mut stream, new.token, &events).await,
                            Err(err) => {
                                let _ = events.send(WebSocketEvent::Error(err.to_string()));
                            }
                        }
                    }
                    WebSocketEvent::AuthSuccess if authenticated => {}
                    event => {
                        authenticated |= matches!(event, WebSocketEvent::AuthSuccess);
                        let _ = events.send(event);
                    }
                },
                Some(Ok(Message::Close(frame))) => {
                    let _ = events.send(WebSocketEvent::Close(frame.map(|f| u16::from(f.code))));
                    break;
                }
                Some(Ok(_)) => {} // ping/pong are handled by tungstenite
                Some(Err(err)) => {
                    let _ = events.send(WebSocketEvent::Error(err.to_string()));
                    let _ = events.send(WebSocketEvent::Close(None));
                    break;
                }
                None => {
                    let _ = events.send(WebSocketEvent::Close(None));
                    break;
                }
            },
            command = commands.recv() => match command {
                Some(Command::Send(message)) => {
                    if let Err(err) = stream.send(message).await {
                        let _ = events.send(WebSocketEvent::Error(err.to_string()));
                    }
                }
                Some(Command::Close) | None => {
                    let _ = stream
                        .send(Message::Close(Some(CloseFrame {
                            code: CloseCode::Normal,
                            reason: "Manual close".into(),
                        })))
                        .await;
                    let _ = events.send(WebSocketEvent::Close(Some(1000)));
                    break;
                }
            },
        }
    }
}

type Socket = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn connect(client: &Client, server_id: &str) -> Result<(Socket, String), Error> {
    let token = client.servers().websocket_token(server_id).await?;

    let mut request = token
        .socket
        .as_str()
        .into_client_request()
        .map_err(|e| Error::WebSocket(format!("invalid WebSocket URL: {e}")))?;

    let headers = request.headers_mut();
    let bearer =
        HeaderValue::from_str(&format!("Bearer {}", token.token)).map_err(|e| Error::WebSocket(e.to_string()))?;
    headers.insert("Authorization", bearer);
    if let Ok(origin) = HeaderValue::from_str(client.url()) {
        headers.insert("Origin", origin);
    }

    let (socket, _) = tokio_tungstenite::connect_async(request).await.map_err(|e| Error::WebSocket(e.to_string()))?;

    Ok((socket, token.token))
}

async fn authenticate(stream: &mut Socket, token: String, events: &mpsc::UnboundedSender<WebSocketEvent>) {
    let auth = RawMessage { event: "auth".into(), args: Some(vec![token.into()]) };
    if let Ok(text) = serde_json::to_string(&auth)
        && let Err(err) = stream.send(Message::text(text)).await
    {
        let _ = events.send(WebSocketEvent::Error(err.to_string()));
    }
}

fn parse_text(text: &str) -> WebSocketEvent {
    let message: RawMessage = match serde_json::from_str(text) {
        Ok(m) => m,
        Err(err) => return WebSocketEvent::Error(format!("invalid WebSocket message: {err}")),
    };

    let args: Vec<String> = message
        .args
        .unwrap_or_default()
        .into_iter()
        .map(|v| match v {
            serde_json::Value::String(s) => s,
            other => other.to_string(),
        })
        .collect();
    let first = args.first().cloned();

    match (message.event.as_str(), first) {
        ("auth success", _) => WebSocketEvent::AuthSuccess,
        ("console output", Some(log)) => WebSocketEvent::ConsoleOutput(log),
        ("daemon message", Some(log)) => WebSocketEvent::DaemonMessage(log),
        ("status", Some(status)) => WebSocketEvent::Status(status.into()),
        ("jwt error", Some(error)) => WebSocketEvent::JwtError(error),
        ("stats", Some(raw)) => match serde_json::from_str::<StatsEventData>(&raw) {
            Ok(stats) => WebSocketEvent::Stats(stats),
            Err(err) => WebSocketEvent::Error(format!("invalid stats payload: {err}")),
        },
        (event @ ("console output" | "daemon message" | "status" | "jwt error" | "stats"), None) => {
            WebSocketEvent::Error(format!("received the '{event}' event but without any arguments"))
        }
        (other, _) => {
            debug!(event = other, "unknown websocket event");
            WebSocketEvent::Unknown { event: other.to_string(), args }
        }
    }
}
