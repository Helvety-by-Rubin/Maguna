use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Counts work that must not be cut off by an app update, such as a running
/// reply, image, speech clip, or engine install.
#[derive(Default)]
pub struct Jobs {
    running: Arc<AtomicUsize>,
}

pub struct JobGuard {
    running: Arc<AtomicUsize>,
}

impl Jobs {
    pub fn start(&self) -> JobGuard {
        self.running.fetch_add(1, Ordering::SeqCst);
        JobGuard {
            running: self.running.clone(),
        }
    }

    pub fn is_busy(&self) -> bool {
        self.running.load(Ordering::SeqCst) > 0
    }
}

impl Drop for JobGuard {
    fn drop(&mut self) {
        self.running.fetch_sub(1, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn busy_until_every_job_ends() {
        let jobs = Jobs::default();
        assert!(!jobs.is_busy());
        let first = jobs.start();
        let second = jobs.start();
        drop(first);
        assert!(jobs.is_busy());
        drop(second);
        assert!(!jobs.is_busy());
    }
}
