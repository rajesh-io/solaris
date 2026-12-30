use crate::error::{SolarisError, SolarisResult};
use crate::models::HeaderEntry;
use chrono::Utc;
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::{Mutex, mpsc};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::{HeaderName, HeaderValue};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WsEvent {
    pub session_id: String,
    pub direction: String,    // "sent" | "received" | "system"
    pub message_type: String, // "text" | "binary" | "open" | "close" | "error" | "ping" | "pong"
    pub data: String,
    pub timestamp: i64,
}

#[derive(Clone, Default)]
pub struct WebSocketManager {
    sessions: Arc<Mutex<HashMap<String, mpsc::Sender<WsCommand>>>>,
}

enum WsCommand {
    SendText(String),
    SendBinary(Vec<u8>),
    Close,
}

impl WebSocketManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn connect<F>(
        &self,
        session_id: String,
        url: String,
        headers: Vec<HeaderEntry>,
        on_event: F,
    ) -> SolarisResult<()>
    where
        F: Fn(WsEvent) + Send + Sync + 'static,
    {
        let mut req = url
            .as_str()
            .into_client_request()
            .map_err(|e| SolarisError::WebSocket(format!("Invalid WebSocket URL: {e}")))?;
        for h in headers {
            if !h.enabled || h.key.trim().is_empty() {
                continue;
            }
            if let (Ok(name), Ok(val)) = (
                HeaderName::from_bytes(h.key.trim().as_bytes()),
                HeaderValue::from_str(&h.value),
            ) {
                req.headers_mut().append(name, val);
            }
        }

        let (ws_stream, resp) = tokio_tungstenite::connect_async(req)
            .await
            .map_err(|e| SolarisError::WebSocket(format!("Connection failed: {e}")))?;

        let on_event = Arc::new(on_event);
        on_event(WsEvent {
            session_id: session_id.clone(),
            direction: "system".into(),
            message_type: "open".into(),
            data: format!("Connected (HTTP {})", resp.status().as_u16()),
            timestamp: Utc::now().timestamp_millis(),
        });

        let (mut write, mut read) = ws_stream.split();
        let (tx, mut rx) = mpsc::channel::<WsCommand>(64);
        self.sessions.lock().await.insert(session_id.clone(), tx);

        let sessions_ref = self.sessions.clone();
        let sid_write = session_id.clone();
        let ev_write = on_event.clone();
        tokio::spawn(async move {
            while let Some(cmd) = rx.recv().await {
                match cmd {
                    WsCommand::SendText(text) => {
                        if let Err(e) = write.send(Message::Text(text.clone().into())).await {
                            ev_write(WsEvent {
                                session_id: sid_write.clone(),
                                direction: "system".into(),
                                message_type: "error".into(),
                                data: format!("Send failed: {e}"),
                                timestamp: Utc::now().timestamp_millis(),
                            });
                            break;
                        }
                        ev_write(WsEvent {
                            session_id: sid_write.clone(),
                            direction: "sent".into(),
                            message_type: "text".into(),
                            data: text,
                            timestamp: Utc::now().timestamp_millis(),
                        });
                    }
                    WsCommand::SendBinary(bytes) => {
                        let len = bytes.len();
                        if let Err(e) = write.send(Message::Binary(bytes.into())).await {
                            ev_write(WsEvent {
                                session_id: sid_write.clone(),
                                direction: "system".into(),
                                message_type: "error".into(),
                                data: format!("Binary send failed: {e}"),
                                timestamp: Utc::now().timestamp_millis(),
                            });
                            break;
                        }
                        ev_write(WsEvent {
                            session_id: sid_write.clone(),
                            direction: "sent".into(),
                            message_type: "binary".into(),
                            data: format!("[{len} bytes]"),
                            timestamp: Utc::now().timestamp_millis(),
                        });
                    }
                    WsCommand::Close => {
                        let _ = write.send(Message::Close(None)).await;
                        break;
                    }
                }
            }
            sessions_ref.lock().await.remove(&sid_write);
        });

        let sessions_ref_read = self.sessions.clone();
        let sid_read = session_id;
        tokio::spawn(async move {
            while let Some(msg_res) = read.next().await {
                match msg_res {
                    Ok(Message::Text(txt)) => on_event(WsEvent {
                        session_id: sid_read.clone(),
                        direction: "received".into(),
                        message_type: "text".into(),
                        data: txt.to_string(),
                        timestamp: Utc::now().timestamp_millis(),
                    }),
                    Ok(Message::Binary(bytes)) => on_event(WsEvent {
                        session_id: sid_read.clone(),
                        direction: "received".into(),
                        message_type: "binary".into(),
                        data: format!(
                            "[{} bytes] {}",
                            bytes.len(),
                            hex::encode(&bytes[..bytes.len().min(64)])
                        ),
                        timestamp: Utc::now().timestamp_millis(),
                    }),
                    Ok(Message::Close(frame)) => {
                        on_event(WsEvent {
                            session_id: sid_read.clone(),
                            direction: "system".into(),
                            message_type: "close".into(),
                            data: frame
                                .map(|f| format!("Closed ({}): {}", f.code, f.reason))
                                .unwrap_or_else(|| "Connection closed".into()),
                            timestamp: Utc::now().timestamp_millis(),
                        });
                        break;
                    }
                    Ok(Message::Ping(_)) | Ok(Message::Pong(_)) | Ok(Message::Frame(_)) => {}
                    Err(e) => {
                        on_event(WsEvent {
                            session_id: sid_read.clone(),
                            direction: "system".into(),
                            message_type: "error".into(),
                            data: e.to_string(),
                            timestamp: Utc::now().timestamp_millis(),
                        });
                        break;
                    }
                }
            }
            sessions_ref_read.lock().await.remove(&sid_read);
        });

        Ok(())
    }

    pub async fn send_text(&self, session_id: &str, text: String) -> SolarisResult<()> {
        let tx = self
            .sessions
            .lock()
            .await
            .get(session_id)
            .cloned()
            .ok_or_else(|| SolarisError::WebSocket("Session not connected".into()))?;
        tx.send(WsCommand::SendText(text))
            .await
            .map_err(|e| SolarisError::WebSocket(e.to_string()))
    }

    pub async fn send_binary(&self, session_id: &str, bytes: Vec<u8>) -> SolarisResult<()> {
        let tx = self
            .sessions
            .lock()
            .await
            .get(session_id)
            .cloned()
            .ok_or_else(|| SolarisError::WebSocket("Session not connected".into()))?;
        tx.send(WsCommand::SendBinary(bytes))
            .await
            .map_err(|e| SolarisError::WebSocket(e.to_string()))
    }

    pub async fn disconnect(&self, session_id: &str) -> SolarisResult<()> {
        if let Some(tx) = self.sessions.lock().await.remove(session_id) {
            let _ = tx.send(WsCommand::Close).await;
        }
        Ok(())
    }
}
