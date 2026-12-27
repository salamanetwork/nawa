// What the program asks of the operating system, the same in "nawa" and in a
// built program. Nothing here may take more than the memory limit allows.
use crate::meter;
use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

/// None when the file cannot be read, or is larger than the memory left
pub fn read_file(path: &str) -> Option<Vec<u8>> {
    let file = std::fs::File::open(path).ok()?;
    // Some files, such as /dev/zero, never end
    // The text is copied on its way to the program
    let room = meter::room() / 4;
    let mut bytes = Vec::new();
    file.take(room + 1).read_to_end(&mut bytes).ok()?;
    let fits = bytes.len() as u64 <= room;
    fits.then_some(bytes)
}

pub fn read_text(path: &str) -> Option<String> {
    String::from_utf8(read_file(path)?).ok()
}

// Reads a child's output in its own thread, so the child never blocks on a full pipe
fn collect(mut from: impl Read + Send + 'static, done: mpsc::Sender<()>) -> Arc<Mutex<Vec<u8>>> {
    let held = Arc::new(Mutex::new(Vec::new()));
    let filled = held.clone();
    std::thread::spawn(move || {
        let mut part = [0; 8192];
        while let Ok(count @ 1..) = from.read(&mut part) {
            let Ok(mut all) = filled.lock() else { break };
            // Past the limit the rest is read and dropped
            // The output is copied a few times on its way to the program
            if meter::room() / 6 > (all.len() + count) as u64 {
                all.extend_from_slice(&part[..count]);
            }
        }
        let _ = done.send(());
    });
    held
}

/// The names in a folder, sorted
pub fn list(path: &str) -> Option<Vec<String>> {
    let mut names = std::fs::read_dir(path).ok()?
        .map(|entry| entry.map(|e| e.file_name().to_string_lossy().into_owned()))
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    names.sort();
    Some(names)
}

/// Milliseconds since 1970
pub fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

pub fn sleep(milliseconds: i64) -> Result<(), String> {
    let time = u64::try_from(milliseconds).map_err(|_| "a time to sleep cannot be negative")?;
    std::thread::sleep(Duration::from_millis(time));
    Ok(())
}

/// The exit code, the output and the errors; None when it cannot be started.
/// A program that runs longer than "timeout" milliseconds (0: no end) is
/// stopped, and its code is -1.
pub fn run(program: &str, args: &[String], timeout: i64) -> Option<(i64, String, String)> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    let (done, finished) = mpsc::channel();
    let output = collect(child.stdout.take()?, done.clone());
    let errors = collect(child.stderr.take()?, done);
    let end = u64::try_from(timeout).ok().filter(|t| *t > 0)
        .and_then(|t| Instant::now().checked_add(Duration::from_millis(t)));
    let late = |end: Option<Instant>| end.map_or(false, |end| Instant::now() >= end);
    let mut pause = Duration::from_micros(100);
    let mut stopped = false;
    let status = loop {
        if let Some(status) = child.try_wait().ok()? {
            break status;
        }
        if late(end) {
            stopped = true;
            let _ = child.kill();
            break child.wait().ok()?;
        }
        std::thread::sleep(pause);
        pause = (pause * 2).min(Duration::from_millis(10));
    };
    // What it started may still hold the pipes open
    let mut readers = 2;
    while readers > 0 && !(stopped || late(end)) {
        if finished.recv_timeout(Duration::from_millis(10)).is_ok() {
            readers -= 1;
        }
    }
    if readers > 0 {
        let _ = finished.recv_timeout(Duration::from_millis(100));
    }
    let text = |held: Arc<Mutex<Vec<u8>>>| {
        held.lock().map(|all| String::from_utf8_lossy(&all).into_owned()).unwrap_or_default()
    };
    let code = if stopped { -1 } else { status.code().map_or(-1, i64::from) };
    Some((code, text(output), text(errors)))
}
