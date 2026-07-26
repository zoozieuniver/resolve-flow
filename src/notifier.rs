use notify_rust::Notification;
use tracing::{error, info};

pub struct Notifier {
    enabled: bool,
}

impl Notifier {
    pub fn new(enabled: bool) -> Self {
        Self { enabled }
    }

    pub fn notify_info(&self, summary: &str, body: &str) {
        info!("[Notification] {}: {}", summary, body);
        if !self.enabled {
            return;
        }

        if let Err(e) = Notification::new()
            .appname("resolve-flow")
            .summary(summary)
            .body(body)
            .icon("video-x-generic")
            .timeout(5000)
            .show()
        {
            error!("Failed to display desktop notification: {}", e);
        }
    }

    pub fn notify_error(&self, summary: &str, body: &str) {
        error!("[Notification Error] {}: {}", summary, body);
        if !self.enabled {
            return;
        }

        if let Err(e) = Notification::new()
            .appname("resolve-flow")
            .summary(summary)
            .body(body)
            .icon("dialog-error")
            .timeout(7000)
            .show()
        {
            error!("Failed to display error notification: {}", e);
        }
    }
}
