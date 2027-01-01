use std::sync::Arc;

use tao::event_loop::EventLoopProxy;

#[derive(Clone)]
pub struct Bus {
    proxy: Arc<EventLoopProxy<String>>,
}

impl Bus {
    pub fn new(proxy: EventLoopProxy<String>) -> Self {
        Self { proxy: Arc::new(proxy) }
    }

    pub fn emit(&self, value: serde_json::Value) {
        let js = format!("window.__ps && window.__ps({value})");
        let _ = self.proxy.send_event(js);
    }

    pub fn log(&self, text: &str, level: &str) {
        self.emit(serde_json::json!({
            "type": "log",
            "time": crate::win::now_hms(),
            "text": text,
            "level": level,
        }));
    }

    pub fn status(&self, kind: &str, text: &str) {
        self.emit(serde_json::json!({
            "type": "frpStatus",
            "kind": kind,
            "text": text,
        }));
    }

    pub fn error(&self, title: &str, message: &str) {
        self.emit(serde_json::json!({
            "type": "error",
            "title": title,
            "message": message,
        }));
    }
}
