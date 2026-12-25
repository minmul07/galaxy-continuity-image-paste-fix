use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

use windows::Win32::System::SystemInformation::GetLocalTime;

pub const LOG_FILE: &str = "helper.log";
const MAX_LOG_BYTES: u64 = 512 * 1024;

/// Best-effort diagnostic log. Failures are ignored so logging can never affect a transfer.
#[derive(Clone)]
pub struct EventLog {
    path: PathBuf,
}

impl EventLog {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// Appends one timestamped line, keeping a single previous file (`helper.old.log`) once the size cap is hit.
    pub fn write(&self, message: &str) {
        if fs::metadata(&self.path).is_ok_and(|meta| meta.len() >= MAX_LOG_BYTES) {
            let _ = fs::rename(&self.path, self.path.with_extension("old.log"));
        }
        if let Some(parent) = self.path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        // SAFETY: `GetLocalTime` has no preconditions and returns the time by value.
        let t = unsafe { GetLocalTime() };
        let line = format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}.{:03} {message}\n",
            t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds
        );
        if let Ok(mut file) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
        {
            let _ = file.write_all(line.as_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::tests::make_temp_dir;

    #[test]
    fn appends_lines_and_rotates_at_size_cap() {
        let dir = make_temp_dir("event-log");
        let path = dir.join(LOG_FILE);
        let log = EventLog::new(path.clone());

        log.write("first");
        log.write("second");
        let text = fs::read_to_string(&path).expect("read log");
        let lines: Vec<_> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].ends_with(" first") && lines[1].ends_with(" second"));

        fs::write(&path, vec![b'x'; MAX_LOG_BYTES as usize]).expect("fill log");
        log.write("after rotation");
        let rotated = fs::metadata(dir.join("helper.old.log")).expect("rotated log");
        assert_eq!(rotated.len(), MAX_LOG_BYTES);
        let text = fs::read_to_string(&path).expect("read new log");
        assert!(text.ends_with(" after rotation\n"));
        assert_eq!(text.lines().count(), 1);

        let _ = fs::remove_dir_all(&dir);
    }
}
