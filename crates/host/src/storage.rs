//! Native state store. Never silently replace a corrupt, unrelated, or
//! externally modified file. Writes use a sibling temporary file.
use cellweft_core::{Document, Session, Signal};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};
use tempfile::NamedTempFile;
const MAX_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Default)]
pub struct Store {
    path: Option<PathBuf>,
    expected: Option<Vec<u8>>,
    blocked: bool,
}
fn inspect(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match fs::symlink_metadata(path) {
        Ok(m) if !m.is_file() || m.len() > MAX_BYTES => {
            Err(io::Error::other("状态路径必须是小于等于 4 MiB 的普通文件"))
        }
        Ok(_) => fs::read(path).map(Some),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

// The destination inode changes on every rename. Lock a stable sibling
// through the compare-and-replace operation. Deleting the lock file on
// unlock would allow a second writer to acquire a different inode.
fn lock_writer(path: &Path) -> io::Result<File> {
    let mut name = std::ffi::OsString::from(".");
    name.push(
        path.file_name()
            .ok_or_else(|| io::Error::other("无效状态路径"))?,
    );
    name.push(".cellweft-lock");
    let lock = path.with_file_name(name);
    match fs::symlink_metadata(&lock) {
        Ok(meta) if !meta.is_file() || meta.len() != 0 => {
            return Err(io::Error::other("无法使用状态文件锁"));
        }
        Err(err) if err.kind() != io::ErrorKind::NotFound => return Err(err),
        _ => {}
    }
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(lock)?;
    file.try_lock()
        .map_err(|_| io::Error::other("文件正被写入，请稍后重试"))?;
    Ok(file)
}

impl Store {
    pub fn open(path: PathBuf, session: &mut Session) -> Self {
        let mut store = Self {
            path: Some(path.clone()),
            ..Self::default()
        };
        let result = inspect(&path).and_then(|bytes| {
            if let Some(data) = &bytes {
                let doc: Document = serde_json::from_slice(data).map_err(io::Error::other)?;
                session.load_initial(doc).map_err(io::Error::other)?;
            }
            store.expected = bytes;
            Ok(())
        });
        if let Err(e) = result {
            store.blocked = true;
            session.notify(format!("无法载入，已保护原文件。{e}"), true);
        }
        store
    }
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    fn write(&mut self, doc: &Document) -> io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if self.blocked {
            return Err(io::Error::other("载入失败，请备份并检查文件或使用其他路径"));
        }
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(parent)?;
        let bytes = serde_json::to_vec_pretty(doc)?;
        if bytes.len() as u64 > MAX_BYTES {
            return Err(io::Error::other("状态超过 4 MiB"));
        }
        let mut file = NamedTempFile::new_in(parent)?;
        file.write_all(&bytes)?;
        file.as_file().sync_all()?;
        let _guard = lock_writer(path)?;
        if inspect(path)? != self.expected {
            return Err(io::Error::other("文件已被其他程序修改，请先重新载入"));
        }
        if self.expected.is_none() {
            file.persist_noclobber(path)?;
        } else {
            file.persist(path)?;
        }
        self.expected = Some(bytes);
        Ok(())
    }
    /// Resolves storage effects synchronously. Returns true only for a confirmed exit.
    pub fn handle(&mut self, s: &mut Session, signal: Signal) -> bool {
        match signal {
            Signal::Store(doc) => {
                let result = s
                    .check_document(&doc)
                    .map_err(io::Error::other)
                    .and_then(|()| self.write(&doc))
                    .and_then(|()| s.stored(doc).map_err(io::Error::other));
                if let Err(e) = result {
                    s.notify(format!("保存失败。{e}"), true);
                } else if self.path.is_none() {
                    s.notify("已保存到会话，退出后不保留", false)
                }
            }
            Signal::Exit => return true,
            _ => {}
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cellweft_core::{Action, Field, Intent};
    fn fixture() -> Session {
        Session::new("fixture", "测试", vec![Field::switch("on", "开", true)]).unwrap()
    }
    fn save(s: &mut Session, store: &mut Store) {
        let sig = s.send(Intent::Save).unwrap();
        store.handle(s, sig);
    }
    #[test]
    fn persisted_and_conflicting_writes() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("nested/state.json");
        let mut s = fixture();
        let mut store = Store::open(p.clone(), &mut s);
        s.send(Action::Toggle).unwrap();
        save(&mut s, &mut store);
        assert!(!s.dirty());
        let mut loaded = fixture();
        let mut other = Store::open(p.clone(), &mut loaded);
        assert_eq!(s.document(), loaded.document());
        s.send(Action::Toggle).unwrap();
        save(&mut s, &mut store);
        assert!(!s.dirty());
        let persisted = fs::read(&p).unwrap();
        loaded.send(Intent::Art).unwrap();
        save(&mut loaded, &mut other);
        assert!(loaded.dirty() && loaded.notice().error);
        assert_eq!(fs::read(&p).unwrap(), persisted);
    }
    #[test]
    fn corrupt_document_is_preserved() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("invalid");
        fs::write(&p, b"unrelated").unwrap();
        let mut s = fixture();
        let mut store = Store::open(p.clone(), &mut s);
        s.send(Action::Toggle).unwrap();
        save(&mut s, &mut store);
        assert!(s.dirty() && s.notice().error);
        assert_eq!(fs::read(&p).unwrap(), b"unrelated");
    }

    #[test]
    fn contention_and_invalid_requests_leave_disk_unchanged() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let mut s = fixture();
        let mut store = Store::open(path.clone(), &mut s);
        save(&mut s, &mut store);
        let bytes = fs::read(&path).unwrap();
        let guard = lock_writer(&path).unwrap();
        s.send(Action::Toggle).unwrap();
        save(&mut s, &mut store);
        assert!(s.dirty() && s.notice().error);
        assert_eq!(fs::read(&path).unwrap(), bytes);
        drop(guard);
        let mut forged = s.document();
        forged.fields.clear();
        store.handle(&mut s, Signal::Store(forged));
        assert!(s.dirty() && s.notice().error);
        assert_eq!(fs::read(&path).unwrap(), bytes);
        save(&mut s, &mut store);
        assert!(!s.dirty());
    }
}
