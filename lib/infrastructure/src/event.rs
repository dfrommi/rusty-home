use tokio::sync::mpsc::{self, error::TrySendError};

pub type EventListener<T> = mpsc::Receiver<T>;

pub struct EventEmitter<T> {
    subscriber: &'static str,
    tx: mpsc::Sender<T>,
}

pub fn event_channel<T>(capacity: usize, subscriber: &'static str) -> (EventEmitter<T>, EventListener<T>) {
    let (tx, rx) = mpsc::channel(capacity);
    (EventEmitter { subscriber, tx }, rx)
}

impl<T> EventEmitter<T> {
    pub fn send(&self, event: T) {
        match self.tx.try_send(event) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) => {
                crate::meter::increment("event_queue_overflow", &[("subscriber", self.subscriber)]);
                tracing::error!(
                    subscriber = self.subscriber,
                    capacity = self.tx.max_capacity(),
                    "Event queue full; dropping incoming event"
                );
            }
            Err(TrySendError::Closed(_)) => {
                tracing::error!(subscriber = self.subscriber, "Event receiver closed");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn overflow_drops_only_the_incoming_event_and_the_receiver_drains_before_closure() {
        let (tx, mut rx) = event_channel(2, "test");
        tx.send(1);
        tx.send(2);
        tx.send(3);
        assert_eq!(rx.recv().await, Some(1));
        tx.send(4);
        drop(tx);
        assert_eq!(rx.recv().await, Some(2));
        assert_eq!(rx.recv().await, Some(4));
        assert_eq!(rx.recv().await, None);
    }

    #[test]
    fn concurrent_publishers_preserve_each_producers_order() {
        let (tx, mut rx) = event_channel(200, "test");
        std::thread::scope(|scope| {
            for id in 0..2 {
                let tx = &tx;
                scope.spawn(move || {
                    for i in 0..100 {
                        tx.send((id, i));
                    }
                });
            }
        });
        let mut next = [0; 2];
        while let Ok((id, i)) = rx.try_recv() {
            assert_eq!(i, next[id]);
            next[id] += 1;
        }
        assert_eq!(next, [100, 100]);
    }
}
