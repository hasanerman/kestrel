use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

static LAST_DOWNLOAD: AtomicU64 = AtomicU64::new(0);
static RUNNING: AtomicBool = AtomicBool::new(false);

pub fn capacity() -> Option<u64> {
    Some(LAST_DOWNLOAD.load(Ordering::Relaxed)).filter(|bytes| *bytes > 0)
}
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::health::history::SpeedTest;
use crate::health::{now_ms, own_rate, Archive, Condition, Latest};
use crate::settings::Store;
use crate::{i18n, log, notify};

const DOWNLOAD_URL: &str = "https://speed.cloudflare.com/__down?bytes=25000000";
const UPLOAD_URL: &str = "https://speed.cloudflare.com/__up";
const STREAMS: usize = 4;
const UPLOAD_BYTES: usize = 20_000_000;
const PHASE_LIMIT: Duration = Duration::from_secs(10);
const REPORT_EVERY: Duration = Duration::from_millis(250);
const SCHEDULE_TICK: Duration = Duration::from_secs(60);
const FIRST_DELAY: Duration = Duration::from_secs(120);
const RETRY_AFTER_MS: i64 = 10 * 60_000;
const BUSY_RATE: u64 = 256 * 1024;
const HOUR_MS: i64 = 3_600_000;
const SLOWER_RATIO: f64 = 0.7;
const MIN_COMPARE_TESTS: usize = 3;

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Download,
    Upload,
}

#[derive(Clone, Serialize)]
pub struct Progress {
    phase: Phase,
    mbps: f64,
}

pub fn mbps(bytes: u64, elapsed: Duration) -> f64 {
    let seconds = elapsed.as_secs_f64().max(0.001);
    (bytes as f64 * 8.0 / seconds / 1_000_000.0 * 10.0).round() / 10.0
}

fn client() -> std::result::Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .no_proxy()
        .connect_timeout(Duration::from_secs(6))
        .user_agent(concat!("kestrel/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| e.to_string())
}

async fn stream(client: reqwest::Client, received: Arc<AtomicU64>, start: Instant) -> std::result::Result<(), String> {
    while start.elapsed() < PHASE_LIMIT {
        let mut response = client.get(DOWNLOAD_URL).send().await.map_err(|e| e.to_string())?;
        if !response.status().is_success() {
            return Err(format!("HTTP {}", response.status()));
        }
        loop {
            if start.elapsed() >= PHASE_LIMIT {
                return Ok(());
            }
            match tokio::time::timeout(Duration::from_secs(5), response.chunk()).await {
                Ok(Ok(Some(chunk))) => {
                    received.fetch_add(chunk.len() as u64, Ordering::Relaxed);
                }
                Ok(Ok(None)) => break,
                Ok(Err(e)) => return Err(e.to_string()),
                Err(_) => return Err("timed out".into()),
            }
        }
    }
    Ok(())
}

pub async fn download(client: &reqwest::Client, report: impl Fn(f64)) -> std::result::Result<f64, String> {
    let received = Arc::new(AtomicU64::new(0));
    let start = Instant::now();
    let tasks: Vec<_> = (0..STREAMS)
        .map(|_| tokio::spawn(stream(client.clone(), received.clone(), start)))
        .collect();
    while start.elapsed() < PHASE_LIMIT && !tasks.iter().all(|t| t.is_finished()) {
        tokio::time::sleep(REPORT_EVERY).await;
        report(mbps(received.load(Ordering::Relaxed), start.elapsed()));
    }
    let elapsed = start.elapsed();
    let mut failure = None;
    for task in tasks {
        task.abort();
        if let Ok(Err(error)) = task.await {
            failure.get_or_insert(error);
        }
    }
    let total = received.load(Ordering::Relaxed);
    if total == 0 {
        return Err(failure.unwrap_or_else(|| "no data".into()));
    }
    Ok(mbps(total, elapsed))
}

async fn upload(client: &reqwest::Client) -> std::result::Result<f64, String> {
    let body = vec![0u8; UPLOAD_BYTES];
    let start = Instant::now();
    let sent = tokio::time::timeout(PHASE_LIMIT + Duration::from_secs(5), client.post(UPLOAD_URL).body(body).send()).await;
    match sent {
        Ok(Ok(response)) if response.status().is_success() => Ok(mbps(UPLOAD_BYTES as u64, start.elapsed())),
        Ok(Ok(response)) => Err(format!("HTTP {}", response.status())),
        Ok(Err(e)) => Err(e.to_string()),
        Err(_) => Err("timed out".into()),
    }
}

struct RunningGuard;

impl RunningGuard {
    fn take() -> Option<Self> {
        RUNNING.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).ok().map(|_| RunningGuard)
    }
}

impl Drop for RunningGuard {
    fn drop(&mut self) {
        RUNNING.store(false, Ordering::Release);
    }
}

pub async fn run(app: AppHandle, scheduled: bool) -> std::result::Result<SpeedTest, String> {
    let _guard = RunningGuard::take().ok_or("busy")?;
    let client = client()?;
    log::write(if scheduled { "scheduled speed test started" } else { "speed test started" });
    let download = download(&client, |mbps| {
        let _ = app.emit("speed", Progress { phase: Phase::Download, mbps });
    })
    .await
    .inspect_err(|e| log::error(format!("speed test download: {e}")))?;
    LAST_DOWNLOAD.store((download * 125_000.0) as u64, Ordering::Relaxed);
    let _ = app.emit("speed", Progress { phase: Phase::Upload, mbps: 0.0 });
    let upload = upload(&client).await.inspect_err(|e| log::warn(format!("speed test upload: {e}"))).unwrap_or(0.0);
    log::write(format!("speed test: {download} Mbps down, {upload} Mbps up"));
    let test = SpeedTest { at: now_ms(), download, upload, scheduled };
    if let Some(archive) = app.try_state::<Archive>() {
        archive.add_speed(&test);
    }
    let _ = app.emit("speed_recorded", test.clone());
    Ok(test)
}

pub fn is_due(last: Option<i64>, now: i64, interval_hours: u32) -> bool {
    interval_hours > 0 && last.is_none_or(|at| now - at >= i64::from(interval_hours) * HOUR_MS)
}

pub fn slower_percent(download: f64, earlier: &[f64]) -> Option<u32> {
    if earlier.len() < MIN_COMPARE_TESTS {
        return None;
    }
    let average = earlier.iter().sum::<f64>() / earlier.len() as f64;
    (average > 0.0 && download < average * SLOWER_RATIO).then(|| ((1.0 - download / average) * 100.0).round() as u32)
}

fn line_is_free(app: &AppHandle) -> bool {
    let online = app
        .try_state::<Latest>()
        .and_then(|l| l.get())
        .is_some_and(|s| matches!(s.condition, Condition::Ok | Condition::Degraded));
    online && own_rate(app).is_none_or(|rate| rate < BUSY_RATE)
}

fn announce(app: &AppHandle, test: &SpeedTest, earlier: &[f64]) {
    let Some(settings) = app.try_state::<Store>().map(|s| s.get()) else {
        return;
    };
    if !settings.notifications {
        return;
    }
    let labels = i18n::labels(&settings.language);
    let mut body = labels.speed_done.replace("{down}", &test.download.to_string()).replace("{up}", &test.upload.to_string());
    if let Some(percent) = slower_percent(test.download, earlier) {
        body.push(' ');
        body.push_str(&labels.speed_slower.replace("{percent}", &percent.to_string()));
    }
    notify::show(app, &body);
}

pub fn schedule(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FIRST_DELAY).await;
        let mut retry_at = 0;
        loop {
            let interval = app.try_state::<Store>().map_or(0, |s| s.get().speed_interval_hours);
            let now = now_ms();
            let earlier = app.try_state::<Archive>().map(|a| a.speeds(7)).unwrap_or_default();
            let last = earlier.last().map(|t| t.at);
            if now >= retry_at && is_due(last, now, interval) {
                if line_is_free(&app) {
                    match run(app.clone(), true).await {
                        Ok(test) => {
                            let downloads: Vec<f64> = earlier.iter().map(|t| t.download).collect();
                            announce(&app, &test, &downloads);
                        }
                        Err(_) => retry_at = now + RETRY_AFTER_MS,
                    }
                } else {
                    log::write("scheduled speed test postponed, line is busy or offline");
                    retry_at = now + RETRY_AFTER_MS;
                }
            }
            tokio::time::sleep(SCHEDULE_TICK).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_bytes_to_mbps() {
        assert_eq!(mbps(12_500_000, Duration::from_secs(1)), 100.0);
        assert_eq!(mbps(1_000_000, Duration::from_secs(2)), 4.0);
    }

    #[test]
    fn schedules_by_interval() {
        assert!(!is_due(None, 10 * HOUR_MS, 0));
        assert!(is_due(None, 10 * HOUR_MS, 6));
        assert!(!is_due(Some(5 * HOUR_MS), 10 * HOUR_MS, 6));
        assert!(is_due(Some(4 * HOUR_MS), 10 * HOUR_MS, 6));
    }

    #[test]
    fn compares_with_weekly_average() {
        assert_eq!(slower_percent(2.0, &[4.0, 4.0]), None);
        assert_eq!(slower_percent(2.0, &[4.0, 4.0, 4.0]), Some(50));
        assert_eq!(slower_percent(3.5, &[4.0, 4.0, 4.0]), None);
    }

    #[tokio::test]
    #[ignore]
    async fn measures_real_download() {
        let client = client().unwrap();
        let result = download(&client, |mbps| println!("{mbps} Mbps")).await.unwrap();
        println!("download {result} Mbps");
        assert!(result > 0.0);
    }
}
