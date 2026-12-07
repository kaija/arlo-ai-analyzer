use anyhow::Result;
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

/// How long the logs must stay quiet before `on_change` runs…
const QUIET: Duration = Duration::from_secs(2);
/// …unless they never do: a session streaming a long answer writes its
/// transcript several times a second, and still gets counted this often.
const MAX_DELAY: Duration = Duration::from_secs(10);

/// Watches the given paths and calls `on_change` after transcripts under them
/// change. A burst of writes, and any that land while `on_change` runs, end in
/// a single call. The returned watcher must be kept alive for the duration of
/// the watch; dropping it stops the thread without a final call.
pub fn watch_paths<F>(paths: &[PathBuf], on_change: F) -> Result<RecommendedWatcher>
where
    F: Fn() + Send + 'static,
{
    let (tx, rx) = channel();
    let mut watcher: RecommendedWatcher = notify::recommended_watcher(tx)?;
    // A root that can't be watched is skipped rather than failing the rest.
    // A root that doesn't exist yet isn't watched at all; a manual rescan
    // re-creates the watcher and picks it up.
    for path in paths {
        if path.exists() {
            if let Err(e) = watcher.watch(path, RecursiveMode::Recursive) {
                eprintln!("cannot watch {}: {e}", path.display());
            }
        }
    }

    std::thread::spawn(move || debounce(rx, is_transcript_change, QUIET, MAX_DELAY, on_change));

    Ok(watcher)
}

/// Whether an event can change what a scan finds. Claude Code also keeps
/// tool output, images and other files beside its transcripts.
fn is_transcript_change(event: &notify::Result<Event>) -> bool {
    let Ok(event) = event else {
        return false;
    };
    if matches!(event.kind, EventKind::Access(_)) {
        return false;
    }
    // No paths: the OS dropped events and asks for a rescan.
    event.paths.is_empty() || event.paths.iter().any(|p| p.extension().is_some_and(|e| e == "jsonl"))
}

/// Call `on_change` once per burst of relevant messages: after `quiet` with
/// none, or `max_delay` after the first, whichever comes first. Returns when
/// the sender is gone.
fn debounce<T>(
    rx: Receiver<T>,
    relevant: impl Fn(&T) -> bool,
    quiet: Duration,
    max_delay: Duration,
    on_change: impl Fn(),
) {
    while let Ok(msg) = rx.recv() {
        if !relevant(&msg) {
            continue;
        }
        let first = Instant::now();
        loop {
            let left = max_delay.saturating_sub(first.elapsed());
            if left.is_zero() {
                break;
            }
            match rx.recv_timeout(quiet.min(left)) {
                Ok(_) => {}
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
        on_change();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    fn run(sends: impl FnOnce(std::sync::mpsc::Sender<bool>) + Send + 'static, quiet: u64, max: u64) -> usize {
        let (tx, rx) = channel();
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = calls.clone();
        let sender = std::thread::spawn(move || sends(tx));
        debounce(rx, |relevant: &bool| *relevant, Duration::from_millis(quiet), Duration::from_millis(max), || {
            counter.fetch_add(1, Ordering::SeqCst);
        });
        sender.join().unwrap();
        calls.load(Ordering::SeqCst)
    }

    #[test]
    fn a_burst_is_one_call() {
        let calls = run(
            |tx| {
                for _ in 0..50 {
                    tx.send(true).unwrap();
                }
                std::thread::sleep(Duration::from_millis(150));
            },
            50,
            10_000,
        );
        assert_eq!(calls, 1);
    }

    #[test]
    fn irrelevant_messages_do_nothing() {
        let calls = run(
            |tx| {
                tx.send(false).unwrap();
                std::thread::sleep(Duration::from_millis(100));
            },
            20,
            1_000,
        );
        assert_eq!(calls, 0);
    }

    #[test]
    fn writes_that_never_pause_still_get_counted() {
        let calls = run(
            |tx| {
                let start = Instant::now();
                while start.elapsed() < Duration::from_millis(500) {
                    tx.send(true).unwrap();
                    std::thread::sleep(Duration::from_millis(10));
                }
                std::thread::sleep(Duration::from_millis(200));
            },
            100,
            150,
        );
        assert!((2..=5).contains(&calls), "{calls} calls");
    }

    #[test]
    fn only_transcripts_count() {
        let event = |path: &str| Ok(Event::new(EventKind::Any).add_path(PathBuf::from(path)));
        assert!(is_transcript_change(&event("/p/x/abc.jsonl")));
        assert!(!is_transcript_change(&event("/p/x/abc/tool-results/1.txt")));
        assert!(is_transcript_change(&Ok(Event::new(EventKind::Any))));
        assert!(!is_transcript_change(&Err(notify::Error::generic("x"))));
    }
}
