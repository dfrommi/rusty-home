use super::*;
use crate::{core::unit::DegreeCelsius, t};
use adapter::IncomingData;
use futures::poll;
use tokio::sync::mpsc;

// Like Tado, hold the first result locally while waiting for the rest of the batch.
struct Source {
    readings: mpsc::UnboundedReceiver<Temperature>,
    batch_size: usize,
}

impl Source {
    fn new(batch_size: usize) -> (mpsc::UnboundedSender<Temperature>, Self) {
        let (tx, readings) = mpsc::unbounded_channel();
        (tx, Self { readings, batch_size })
    }
}

impl IncomingDataSource for Source {
    fn availability_items(&self) -> Vec<DeviceAvailabilityItem> {
        vec![]
    }

    async fn recv_multi(&mut self) -> Option<Vec<IncomingData>> {
        let mut batch = Vec::new();
        for _ in 0..self.batch_size {
            let sensor = self.readings.recv().await?;
            let value = DeviceStateValue::Temperature(sensor, DegreeCelsius(20.0));
            batch.push(DataPoint::new(value, t!(now)).into());
        }
        Some(batch)
    }
}

struct TestFile(std::path::PathBuf);

impl Drop for TestFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn test_client(
    changes: EventEmitter<()>,
    updates: EventEmitter<DataPoint<DeviceStateValue>>,
) -> anyhow::Result<(TestFile, DeviceStateClient)> {
    let path = std::env::temp_dir().join(format!("rusty-ingestion-{}.sqlite", rand::random::<u64>()));
    std::fs::File::create_new(&path)?;
    let file = TestFile(path);
    let client = DeviceStateClient::new(
        SQLiteDatabase::open(&file.0)?,
        DeviceAvailabilityConfig {
            default_offline_after: t!(1 hours),
            overrides: vec![],
        },
        changes,
        updates,
    )?;
    Ok((file, client))
}

#[tokio::test]
async fn competing_batches_do_not_cancel_a_partially_received_batch() -> anyhow::Result<()> {
    use Temperature::{Bedroom, Kitchen, LivingRoom, Outside};
    let (updates, mut events) = infrastructure::event_channel(32, "updates");
    let (changes, _changes) = infrastructure::event_channel(32, "changes");
    let (_file, client) = test_client(changes, updates)?;
    let (slow_tx, slow) = Source::new(2);
    let (fast_tx, fast) = Source::new(1);
    let ingestion = async {
        tokio::select! {
            () = client.run_source(slow) => panic!("slow source closed unexpectedly"),
            () = client.run_source(fast) => {}
        }
    };
    tokio::pin!(ingestion);

    // Advance the same ingestion future after each input, without timing assumptions.
    slow_tx.send(Outside)?;
    assert!(poll!(&mut ingestion).is_pending());
    for sensor in [Bedroom, Kitchen] {
        fast_tx.send(sensor)?;
        assert!(poll!(&mut ingestion).is_pending());
    }
    slow_tx.send(LivingRoom)?;
    assert!(poll!(&mut ingestion).is_pending());

    let mut received = Vec::new();
    while let std::task::Poll::Ready(Some(dp)) = poll!(std::pin::pin!(events.recv())) {
        let DeviceStateValue::Temperature(sensor, _) = dp.value else {
            panic!("expected temperature")
        };
        received.push(sensor);
    }
    assert_eq!(received, [Bedroom, Kitchen, Outside, LivingRoom]);
    drop(fast_tx);
    assert!(poll!(&mut ingestion).is_ready());
    Ok(())
}

#[tokio::test]
async fn buffered_source_yields_to_another_ready_source_before_draining() -> anyhow::Result<()> {
    let (updates, _updates) = infrastructure::event_channel(32, "updates");
    let (changes, _changes) = infrastructure::event_channel(32, "changes");
    let (_file, client) = test_client(changes, updates)?;
    let (busy_tx, busy) = Source::new(1);
    let (other_tx, other) = Source::new(1);
    for sensor in [Temperature::Bedroom, Temperature::Kitchen, Temperature::LivingRoom] {
        busy_tx.send(sensor)?;
    }
    other_tx.send(Temperature::Outside)?;
    drop(other_tx);

    // Poll the busy source first every time, even when both branches are ready.
    tokio::select! {
        biased;
        () = client.run_source(busy) => panic!("busy source closed unexpectedly"),
        () = client.run_source(other) => {}
    }
    let saved = |sensor| client.get_latest_for_device(&DeviceStateId::Temperature(sensor));
    assert!(saved(Temperature::Bedroom)?.is_some());
    assert!(saved(Temperature::Outside)?.is_some());
    assert!(saved(Temperature::LivingRoom)?.is_none());
    Ok(())
}
