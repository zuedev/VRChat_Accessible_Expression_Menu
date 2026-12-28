//! Records who has focus around each click, to answer the milestone 1 question:
//! can this window be clicked without taking focus from VRChat?

use std::{collections::VecDeque, fs::File, io::Write, path::PathBuf, time::Instant};

use crate::platform::Foreground;

const LINES_SHOWN: usize = 100;

pub struct FocusLog {
    started: Instant,
    last: Option<Foreground>,
    lines: VecDeque<String>,
    file: Option<File>,
    pub path: Option<PathBuf>,
}

impl FocusLog {
    /// Starts a new log, replacing the file from the previous run. The log still
    /// works on screen when the file cannot be written.
    pub fn new(path: Option<PathBuf>) -> Self {
        let file = path.as_ref().and_then(|path| {
            std::fs::create_dir_all(path.parent()?).ok()?;
            File::create(path).ok()
        });
        Self {
            started: Instant::now(),
            last: None,
            lines: VecDeque::new(),
            path: path.filter(|_| file.is_some()),
            file,
        }
    }

    pub fn note(&mut self, text: &str) {
        let line = format!("{:9.3} s  {text}", self.started.elapsed().as_secs_f64());
        if let Some(file) = &mut self.file {
            let _ = writeln!(file, "{line}");
        }
        if self.lines.len() == LINES_SHOWN {
            self.lines.pop_front();
        }
        self.lines.push_back(line);
    }

    /// Adds a line if focus moved. Returns whether it did.
    pub fn observe(&mut self, now: Foreground) -> bool {
        if self.last == Some(now) {
            return false;
        }
        match self.last.replace(now) {
            Some(before) => self.note(&format!("Focus moved: {before} -> {now}")),
            None => self.note(&format!("Focus at start: {now}")),
        }
        true
    }

    /// Newest first, so the latest result needs no scrolling.
    pub fn lines(&self) -> Vec<String> {
        self.lines.iter().rev().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logs_only_changes_and_keeps_the_newest() {
        let mut log = FocusLog::new(None);
        assert!(log.observe(Foreground::VrChat));
        assert!(!log.observe(Foreground::VrChat));
        assert!(log.observe(Foreground::ThisApp));
        assert!(log.lines()[0].ends_with("Focus moved: VRChat -> this app"));
        for _ in 0..LINES_SHOWN {
            log.note("x");
        }
        assert_eq!(log.lines().len(), LINES_SHOWN);
    }
}
