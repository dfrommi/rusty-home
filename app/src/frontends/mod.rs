pub mod energy_meter;
pub mod feedback;
pub mod homekit;
pub mod remote;

#[cfg(test)]
mod tests {
    use infrastructure::SQLiteDatabase;
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

    pub struct TestDatabaseFile(PathBuf);

    impl Drop for TestDatabaseFile {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    pub fn test_database() -> anyhow::Result<(TestDatabaseFile, SQLiteDatabase)> {
        static NEXT_ID: AtomicU64 = AtomicU64::new(0);
        let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("rusty-home-frontend-{}-{id}.sqlite", std::process::id()));
        fs::File::create_new(&path)?;
        let file = TestDatabaseFile(path);
        let db = SQLiteDatabase::open(&file.0)?;
        Ok((file, db))
    }
}
