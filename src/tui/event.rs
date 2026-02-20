use std::time::Duration;

use crossterm::event::{Event as CtEvent, EventStream, KeyEvent};
use futures::StreamExt;
use tokio::sync::mpsc;

/// Events consumed by the TUI app.
#[derive(Debug, Clone)]
pub enum Event {
    Key(KeyEvent),
    Resize(u16, u16),
    Tick,
    Render,
}

/// Async event loop: crossterm events + tick + render intervals.
/// Uses bounded channels to prevent unbounded queue growth when the
/// consumer (main loop) is slow to drain.
pub struct EventLoop {
    rx: mpsc::Receiver<Event>,
}

impl EventLoop {
    pub fn new(tick_rate: Duration, render_rate: Duration) -> Self {
        // Bound the channel: if the consumer is behind, senders will skip
        // rather than accumulate an unbounded backlog.
        let (tx, rx) = mpsc::channel(16);

        let tx_key = tx.clone();
        tokio::spawn(async move {
            let mut reader = EventStream::new();
            loop {
                if let Some(Ok(event)) = reader.next().await {
                    let mapped = match event {
                        CtEvent::Key(key) => Some(Event::Key(key)),
                        CtEvent::Resize(w, h) => Some(Event::Resize(w, h)),
                        _ => None,
                    };
                    if let Some(e) = mapped {
                        // Key events: block to ensure none are lost
                        if tx_key.send(e).await.is_err() {
                            break;
                        }
                    }
                }
            }
        });

        let tx_tick = tx.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(tick_rate);
            loop {
                interval.tick().await;
                // Tick is periodic — drop if channel is full rather than
                // accumulating a backlog of stale ticks.
                if tx_tick.try_send(Event::Tick).is_err() {
                    // Channel full or closed; if closed, break.
                    if tx_tick.is_closed() {
                        break;
                    }
                }
            }
        });

        tokio::spawn(async move {
            let mut interval = tokio::time::interval(render_rate);
            loop {
                interval.tick().await;
                // Render is periodic — drop if channel is full.
                if tx.try_send(Event::Render).is_err() && tx.is_closed() {
                    break;
                }
            }
        });

        Self { rx }
    }

    pub async fn next(&mut self) -> Option<Event> {
        self.rx.recv().await
    }
}
