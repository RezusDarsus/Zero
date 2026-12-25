use crate::sim::World;
use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{self, BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const SAVE_VERSION: u32 = 3;
static NEXT_STAGE: AtomicU64 = AtomicU64::new(0);

#[derive(Serialize, Deserialize)]
struct Checkpoint<T> {
    version: u32,
    world: T,
}

pub struct SaveFile {
    path: PathBuf,
    _lock: File,
}

impl SaveFile {
    pub fn open(path: PathBuf) -> io::Result<Self> {
        fs::create_dir_all(parent(&path))?;
        let mut lock_path = path.as_os_str().to_owned();
        lock_path.push(".lock");
        let lock = File::options()
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock_path)?;
        lock.try_lock().map_err(|error| {
            io::Error::other(format!("Cannot lock {}: {error}", path.display()))
        })?;
        Ok(Self { path, _lock: lock })
    }

    pub fn load(&self) -> io::Result<Option<World>> {
        let file = match File::open(&self.path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        let mut saved: Checkpoint<World> = serde_json::from_reader(BufReader::new(file))?;
        if !(1..=SAVE_VERSION).contains(&saved.version) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("Unsupported save version {}", saved.version),
            ));
        }
        saved
            .world
            .restore_terrain()
            .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
        Ok(Some(saved.world))
    }

    pub fn write(&self, world: &World) -> io::Result<()> {
        let (stage, file) = loop {
            let serial = NEXT_STAGE.fetch_add(1, Ordering::Relaxed);
            let stage =
                parent(&self.path).join(format!(".genesis-{}-{serial}.tmp", std::process::id()));
            match File::create_new(&stage) {
                Ok(file) => break (stage, file),
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
        };
        let result = (|| {
            let mut writer = BufWriter::new(file);
            serde_json::to_writer(
                &mut writer,
                &Checkpoint {
                    version: SAVE_VERSION,
                    world,
                },
            )?;
            writer.flush()?;
            writer.get_ref().sync_all()?;
            drop(writer);
            fs::rename(&stage, &self.path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(&stage);
        }
        result
    }
}

fn parent(path: &Path) -> &Path {
    path.parent()
        .filter(|path| !path.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reloaded_world_replays_the_same_choices() {
        let directory = std::env::temp_dir().join(format!(
            "genesis-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let path = directory.join("world.json");
        let mut uninterrupted = World::new(42, 20);
        uninterrupted.advance(360);

        let save = SaveFile::open(path.clone()).unwrap();
        save.write(&uninterrupted).unwrap();
        assert!(SaveFile::open(path.clone()).is_err());
        drop(save);

        let save = SaveFile::open(path.clone()).unwrap();
        let mut reloaded = save.load().unwrap().unwrap();
        assert!(
            reloaded
                .snapshot()
                .agents
                .iter()
                .any(|agent| agent.mind.successful_returns > 0)
        );
        assert!(
            serde_json::to_vec(&uninterrupted).unwrap() == serde_json::to_vec(&reloaded).unwrap(),
            "Checkpoint round trip changed the world"
        );
        uninterrupted.advance(180);
        reloaded.advance(180);
        assert!(
            serde_json::to_vec(&uninterrupted).unwrap() == serde_json::to_vec(&reloaded).unwrap(),
            "Reloaded world diverged after advancing"
        );
        save.write(&reloaded).unwrap();
        assert_eq!(save.load().unwrap().unwrap().snapshot().tick, 540);
        drop(save);
        fs::remove_file(path).unwrap();
        fs::remove_file(directory.join("world.json.lock")).unwrap();
        fs::remove_dir(directory).unwrap();
    }
}
