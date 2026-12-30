use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;

use crate::domain::PushMessageDto;

/// Real-time push broadcast event sent to connected SSE clients.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", content = "payload", rename_all = "snake_case")]
pub enum PushBroadcastEvent {
    MessagePublished(Box<PushMessageDto>),
    MessageRevoked { id: String },
}

/// In-memory broadcast hub for SSE streams (replaceable by Redis Pub/Sub for multi-node).
#[derive(Debug, Clone)]
pub struct PushHub {
    sender: broadcast::Sender<PushBroadcastEvent>,
}

impl PushHub {
    pub fn new(capacity: usize) -> Self {
        let (sender, _) = broadcast::channel(capacity);
        Self { sender }
    }

    pub fn publish(&self, event: PushBroadcastEvent) -> usize {
        self.sender.send(event).unwrap_or(0)
    }

    pub fn subscribe(&self) -> broadcast::Receiver<PushBroadcastEvent> {
        self.sender.subscribe()
    }

    pub fn receiver_count(&self) -> usize {
        self.sender.receiver_count()
    }
}
