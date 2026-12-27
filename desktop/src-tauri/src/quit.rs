//! Quitting: the window goes at once, then everything stops in an order that loses nothing, quickly.
//!
//! 1. The worker stops taking jobs. A job on its way out (a send, a paid call) gets up to `gtm_jobs::HOLD` to finish;
//!    anything else gets a second, then goes back to the queue for the next start.
//! 2. The app's server and the AI bridge close: open requests get a second; the live-updates stream ends by itself (it
//!    used to hold every quit for the full 22 s).
//! 3. The AI command-line tools still running are stopped, with everything they started.
//! 4. The database closes cleanly (pg.rs).
//!
//! It runs on the main thread with nothing else to rely on: the wait has its own thread and its own clock, since a
//! page's call waiting for the main thread can hold the shared runtime's threads and timers.
use std::time::{Duration, Instant};
use tokio::sync::watch;

pub type Task = tauri::async_runtime::JoinHandle<()>;

/// What a normal stop needs at most: the longest send, then handing jobs back.
const WORKER: Duration = Duration::from_secs(10);
/// Open requests, once the worker is done (longer only while an approved action is going out).
const SERVERS: Duration = Duration::from_secs(1);

/// The background parts of the running app, and how to stop them.
pub struct Parts {
    pub stop_worker: watch::Sender<bool>,
    pub stop: watch::Sender<bool>,
    pub worker: Option<Task>,
    pub servers: Vec<(&'static str, Task)>,
}

/// Wait for `task` up to `most`; false when it was still going.
async fn ends(task: Task, most: Duration) -> bool {
    tokio::time::timeout(most, task).await.is_ok()
}

/// Stop the worker, then the servers. Returns what was still going when its time ran out (for the log).
pub fn stop(p: Parts) -> Vec<&'static str> {
    let run = std::thread::spawn(move || {
        let Ok(rt) = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
        else {
            return vec!["everything (no clock)"];
        };
        rt.block_on(async {
            let mut late = vec![];
            let _ = p.stop_worker.send(true);
            if let Some(w) = p.worker
                && !ends(w, WORKER).await
            {
                late.push("worker");
            }
            let _ = p.stop.send(true);
            let since = Instant::now();
            // An approval answered in the window just before the quit is still being carried out.
            while gtm_jobs::held() && since.elapsed() < gtm_jobs::HOLD {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            let end = Instant::now() + SERVERS;
            for (name, t) in p.servers {
                if !ends(t, end.saturating_duration_since(Instant::now())).await {
                    late.push(name);
                }
            }
            late
        })
    });
    run.join().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(worker: Task, servers: Vec<(&'static str, Task)>) -> Parts {
        Parts {
            stop_worker: watch::channel(false).0,
            stop: watch::channel(false).0,
            worker: Some(worker),
            servers,
        }
    }

    /// Every shared runtime thread stuck (as on a page call waiting for the main thread): quitting still goes on.
    #[test]
    fn quit_goes_on_when_the_shared_runtime_is_stuck() {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .expect("runtime");
        let stuck = rt.spawn(async { std::thread::sleep(Duration::from_secs(60)) });
        let next = rt.spawn(async {});
        let t = Instant::now();
        let late = stop(parts(Task::Tokio(stuck), vec![("app", Task::Tokio(next))]));
        assert_eq!(late, ["worker", "app"]);
        assert!(t.elapsed() < Duration::from_secs(13), "{:?}", t.elapsed());
        rt.shutdown_background();
    }

    /// A page that keeps a request open doesn't hold the quit.
    #[test]
    fn an_open_request_gets_a_second() {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("runtime");
        let done = rt.spawn(async {});
        let open = rt.spawn(std::future::pending());
        let t = Instant::now();
        let late = stop(parts(Task::Tokio(done), vec![("app", Task::Tokio(open))]));
        assert_eq!(late, ["app"]);
        assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
        rt.shutdown_background();
    }
}
