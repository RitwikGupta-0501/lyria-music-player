use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, AtomicBool, Ordering};
use std::sync::Mutex;
use serde::{Deserialize, Serialize};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::EnvFilter;

static LOG_ID_COUNTER: AtomicU64 = AtomicU64::new(1);
static LOG_REVISION: AtomicU64 = AtomicU64::new(0);
static LOG_COLLECTION_ENABLED: AtomicBool = AtomicBool::new(true);
const MAX_LOG_ENTRIES: usize = 500;

/// Monotonic revision bumped whenever entries are pushed to or cleared from `LOG_BUFFER`.
pub fn log_revision() -> u64 {
    LOG_REVISION.load(Ordering::Relaxed)
}

/// Formats a Unix timestamp in milliseconds as `HH:MM:SS.mmm` (UTC).
pub fn format_timestamp_ms(timestamp_ms: i64) -> String {
    let total_ms = timestamp_ms.max(0) as u64;
    let ms = total_ms % 1000;
    let total_secs = total_ms / 1000;
    let secs = total_secs % 60;
    let mins = (total_secs / 60) % 60;
    let hours = (total_secs / 3600) % 24;
    format!("{hours:02}:{mins:02}:{secs:02}.{ms:03}")
}

pub fn is_log_collection_enabled() -> bool {
    LOG_COLLECTION_ENABLED.load(Ordering::Relaxed)
}

pub fn set_log_collection_active(enabled: bool) {
    LOG_COLLECTION_ENABLED.store(enabled, Ordering::Relaxed);
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogEntry {
    pub id: u64,
    pub timestamp: i64,
    pub category: String,
    pub level: String,
    pub message: String,
}

lazy_static::lazy_static! {
    pub static ref LOG_BUFFER: Mutex<VecDeque<LogEntry>> = Mutex::new(VecDeque::with_capacity(MAX_LOG_ENTRIES));
}

pub fn push_log(category: &str, level: &str, message: &str) {
    if !is_log_collection_enabled() {
        return;
    }

    let id = LOG_ID_COUNTER.fetch_add(1, Ordering::Relaxed);
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);

    let entry = LogEntry {
        id,
        timestamp,
        category: category.to_string(),
        level: level.to_string(),
        message: message.to_string(),
    };

    if let Ok(mut buffer) = LOG_BUFFER.lock() {
        if buffer.len() >= MAX_LOG_ENTRIES {
            buffer.pop_front();
        }
        buffer.push_back(entry);
        LOG_REVISION.fetch_add(1, Ordering::Relaxed);
    }
}

// ── Tracing Layer ──────────────────────────────────────────────────────────────

struct BufferLogLayer;

impl<S> tracing_subscriber::Layer<S> for BufferLogLayer
where
    S: tracing::Subscriber,
{
    fn on_event(
        &self,
        event: &tracing::Event<'_>,
        _ctx: tracing_subscriber::layer::Context<'_, S>,
    ) {
        let metadata = event.metadata();
        let level = metadata.level().as_str();
        let target = metadata.target();

        let mut visitor = MessageVisitor(String::new());
        event.record(&mut visitor);

        push_log(target, level, &visitor.0);
    }
}

struct MessageVisitor(String);

impl tracing::field::Visit for MessageVisitor {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            self.0 = format!("{:?}", value);
        } else if self.0.is_empty() {
            self.0 = format!("{}={:?}", field.name(), value);
        } else {
            self.0.push_str(&format!(" {}={:?}", field.name(), value));
        }
    }

    fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
        if field.name() == "message" {
            self.0 = value.to_string();
        } else if self.0.is_empty() {
            self.0 = format!("{}={}", field.name(), value);
        } else {
            self.0.push_str(&format!(" {}={}", field.name(), value));
        }
    }
}

// ── Initialization ─────────────────────────────────────────────────────────────

pub fn init_logger() {
    let buffer_layer = BufferLogLayer;

    let env_filter = EnvFilter::try_from_default_env()
        .or_else(|_| EnvFilter::try_new("info"))
        .unwrap_or_else(|_| EnvFilter::new("info"));

    let stdout_enabled = std::env::var("RUST_LOG_STDOUT")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    let stdout_layer = if stdout_enabled {
        Some(tracing_subscriber::fmt::layer())
    } else {
        None
    };

    if let Ok(app_dir) = crate::get_lyria_data_dir() {
        let log_dir = app_dir.join("logs");
        let _ = std::fs::create_dir_all(&log_dir);

        let file_appender = tracing_appender::rolling::daily(&log_dir, "echo.log");
        let (non_blocking, _guard) = tracing_appender::non_blocking(file_appender);

        let file_layer = tracing_subscriber::fmt::layer()
            .with_writer(non_blocking)
            .with_ansi(false);

        let _ = tracing_subscriber::registry()
            .with(env_filter)
            .with(stdout_layer)
            .with(file_layer)
            .with(buffer_layer)
            .try_init();
    } else {
        let _ = tracing_subscriber::registry()
            .with(env_filter)
            .with(stdout_layer)
            .with(buffer_layer)
            .try_init();
    }

    push_log("System", "INFO", "Lyria logging system initialized");
}

pub fn get_debug_logs() -> Vec<LogEntry> {
    LOG_BUFFER.lock().map(|b| b.iter().cloned().collect()).unwrap_or_default()
}

pub fn clear_debug_logs() {
    if let Ok(mut buffer) = LOG_BUFFER.lock() {
        buffer.clear();
        LOG_REVISION.fetch_add(1, Ordering::Relaxed);
    }
    push_log("System", "INFO", "Debug log buffer cleared");
}

pub fn copy_debug_log_to_clipboard() -> String {
    if let Ok(buffer) = LOG_BUFFER.lock() {
        buffer
            .iter()
            .map(|e| {
                format!(
                    "[{}] [{}] [{}] {}",
                    format_timestamp_ms(e.timestamp),
                    e.level,
                    e.category,
                    e.message
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        String::new()
    }
}

pub fn sandbox_log(category: Option<String>, level: Option<String>, message: String) {
    let cat = category.unwrap_or_else(|| "JS Sandbox".to_string());
    let lvl = level.unwrap_or_else(|| "INFO".to_string());
    push_log(&cat, &lvl, &message);
}

pub fn client_log(category: Option<String>, level: Option<String>, message: String) {
    let cat = category.unwrap_or_else(|| "Frontend".to_string());
    let lvl = level.unwrap_or_else(|| "INFO".to_string());
    push_log(&cat, &lvl, &message);
}

pub fn set_log_collection_enabled(enabled: bool) {
    set_log_collection_active(enabled);
    if enabled {
        push_log("System", "INFO", "Diagnostic log collection enabled");
    }
}

pub fn get_log_collection_enabled() -> bool {
    is_log_collection_enabled()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_format_timestamp_ms() {
        assert_eq!(format_timestamp_ms(0), "00:00:00.000");
        // 01:02:03.456 UTC
        let ms = (3600 + 2 * 60 + 3) * 1000 + 456;
        assert_eq!(format_timestamp_ms(ms), "01:02:03.456");
        assert_eq!(format_timestamp_ms(-500), "00:00:00.000");
    }
}
