//! Bounded asynchronous event bus (**L1**) enabling lower layers to publish
//! state transitions without holding reverse references to UI or orchestration services.

use ore_domain::{InputModality, InstanceStatus, NavAction, TaskProgressSnapshot};
use tokio::sync::broadcast;
use uuid::Uuid;

/// Default bounded capacity of the broadcast event channel.
pub const DEFAULT_EVENT_BUS_CAPACITY: usize = 256;

/// Domain and runtime lifecycle events broadcast across OreLauncher.
#[derive(Debug, Clone)]
pub enum OreEvent {
    /// Active account list or selected active account changed.
    AccountsChanged,
    /// Instance list or configuration changed.
    InstancesChanged,
    /// Single instance transitioned to a new lifecycle state.
    InstanceStatusChanged {
        /// Affected instance ID.
        instance_id: Uuid,
        /// New lifecycle status.
        status: InstanceStatus,
    },
    /// Throttled background task progress update.
    TaskProgress(Box<TaskProgressSnapshot>),
    /// Global application settings were updated.
    SettingsChanged,
    /// Launcher background audio playback state or availability changed.
    AudioStateChanged,
    /// Launcher layered backdrop or panorama availability/consent state changed.
    BackdropStateChanged,
    /// Active user input modality switched (KeyboardMouse / Gamepad / Touch).
    InputModalityChanged(InputModality),
    /// Semantic navigation action emitted by gamepad or input adapter.
    NavActionEmitted(NavAction),
}

/// Cloneable handle to a bounded broadcast channel for [`OreEvent`]s.
#[derive(Clone)]
pub struct EventBus {
    sender: broadcast::Sender<OreEvent>,
}

impl std::fmt::Debug for EventBus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EventBus")
            .field("receivers", &self.sender.receiver_count())
            .finish()
    }
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new(DEFAULT_EVENT_BUS_CAPACITY)
    }
}

impl EventBus {
    /// Creates a new bounded event bus with the given queue `capacity`.
    pub fn new(capacity: usize) -> Self {
        let (sender, _) = broadcast::channel(capacity.max(1));
        Self { sender }
    }

    /// Publishes an event to all active subscribers. Returns the number of
    /// receivers notified (`0` when no subscribers are listening).
    pub fn publish(&self, event: OreEvent) -> usize {
        self.sender.send(event).unwrap_or(0)
    }

    /// Creates a new subscriber receiver handle.
    pub fn subscribe(&self) -> broadcast::Receiver<OreEvent> {
        self.sender.subscribe()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn event_bus_delivers_published_events() -> Result<(), Box<dyn std::error::Error>> {
        let bus = EventBus::default();
        let mut rx = bus.subscribe();
        let instance_id = Uuid::new_v4();

        let delivered = bus.publish(OreEvent::InstanceStatusChanged {
            instance_id,
            status: InstanceStatus::Ready,
        });
        assert_eq!(delivered, 1);

        let received = rx.recv().await?;
        match received {
            OreEvent::InstanceStatusChanged {
                instance_id: id,
                status,
            } => {
                assert_eq!(id, instance_id);
                assert_eq!(status, InstanceStatus::Ready);
            }
            other => return Err(format!("unexpected event: {other:?}").into()),
        }
        Ok(())
    }
}
