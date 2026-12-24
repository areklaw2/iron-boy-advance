use std::{
    env, fs, io,
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicUsize, Ordering},
};

static TEMP_COUNT: AtomicUsize = AtomicUsize::new(0);

pub struct TempDirectory {
    path: PathBuf,
}

impl TempDirectory {
    pub fn new() -> io::Result<Self> {
        let count = TEMP_COUNT.fetch_add(1, Ordering::Relaxed);
        let path = env::temp_dir()
            .join("ironboyadvance-testing")
            .join(format!("{}-{}", process::id(), count));
        fs::create_dir_all(&path)?;
        Ok(Self { path })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}
