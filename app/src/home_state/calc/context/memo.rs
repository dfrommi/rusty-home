use std::{
    any::{Any, TypeId},
    collections::HashMap,
    hash::Hash,
    sync::{Arc, Mutex, OnceLock},
};

type Entries<K, V> = HashMap<K, Arc<OnceLock<V>>>;

#[derive(Default)]
pub(super) struct Memo {
    tables: Mutex<HashMap<TypeId, Box<dyn Any + Send>>>,
}

impl Memo {
    #[allow(clippy::expect_used)]
    pub(super) fn get_or_init<K, V>(&self, key: K, calculate: impl FnOnce() -> V) -> V
    where
        K: Eq + Hash + Send + 'static,
        V: Clone + Send + Sync + 'static,
    {
        // Release the table lock before calculating or waiting: dependencies can use this memo too.
        let cell = {
            let mut tables = self.tables.lock().expect("memo table lock poisoned");
            let entries = tables
                .entry(TypeId::of::<Entries<K, V>>())
                .or_insert_with(|| Box::new(Entries::<K, V>::new()))
                .downcast_mut::<Entries<K, V>>()
                .expect("memo table must match its type ID");
            entries.entry(key).or_default().clone()
        };
        cell.get_or_init(calculate).clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn concurrent_requests_share_even_a_missing_result() {
        let memo = Memo::default();
        let calls = AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    let value = memo.get_or_init(1, || {
                        calls.fetch_add(1, Ordering::Relaxed);
                        None::<i32>
                    });
                    assert_eq!(value, None);
                });
            }
        });
        assert_eq!(calls.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn nested_calculations_are_distinct_by_key_and_type() {
        let memo = Memo::default();
        assert_eq!(memo.get_or_init(1, || memo.get_or_init(2, || 3) + 1), 4);
        assert_eq!(memo.get_or_init(2, || 0), 3);
        assert_eq!(memo.get_or_init(1_u8, || 5), 5);
        assert_eq!(memo.get_or_init(1, || 6_u8), 6);
    }
}
