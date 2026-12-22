use libc::{mlockall, munlockall, sched_setaffinity, cpu_set_t, CPU_SET, CPU_ZERO, MCL_CURRENT, MCL_FUTURE};
use macroquad::prelude::*;
use macroquad::ui::{hash, root_ui, widgets::Window};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::thread::{self, JoinHandle};
use std::time::Duration;

struct TuningWorker {
    stop: Arc<AtomicBool>,
    affinity_failed: Arc<AtomicBool>,
    memory_lock_failed: bool,
    worker: Option<JoinHandle<()>>,
}

impl TuningWorker {
    fn start() -> Self {
        let memory_lock_failed = unsafe { mlockall(MCL_CURRENT | MCL_FUTURE) } != 0;
        if memory_lock_failed {
            warn!("mlockall failed: {}", std::io::Error::last_os_error());
        }

        let stop = Arc::new(AtomicBool::new(false));
        let affinity_failed = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop);
        let worker_affinity_failed = Arc::clone(&affinity_failed);

        let worker = thread::spawn(move || {
            while !worker_stop.load(Ordering::Relaxed) {
                let mut cpuset: cpu_set_t = unsafe { std::mem::zeroed() };
                unsafe {
                    for core in 0..8 {
                        if worker_stop.load(Ordering::Relaxed) {
                            break;
                        }
                        CPU_ZERO(&mut cpuset);
                        CPU_SET(core, &mut cpuset);
                        if sched_setaffinity(0, std::mem::size_of::<cpu_set_t>(), &cpuset) != 0
                            && !worker_affinity_failed.swap(true, Ordering::Relaxed)
                        {
                            warn!("sched_setaffinity failed: {}", std::io::Error::last_os_error());
                        }
                        thread::sleep(Duration::from_millis(10));
                    }
                }
                thread::sleep(Duration::from_millis(100));
            }
        });

        Self {
            stop,
            affinity_failed,
            memory_lock_failed,
            worker: Some(worker),
        }
    }

    fn stop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(worker) = self.worker.take() {
            if worker.join().is_err() {
                warn!("Tuning worker exited unexpectedly");
            }
        }
        if unsafe { munlockall() } != 0 {
            warn!("munlockall failed: {}", std::io::Error::last_os_error());
        }
    }
}

impl Drop for TuningWorker {
    fn drop(&mut self) {
        self.stop();
    }
}

#[macroquad::main("Rst")]
async fn main() {
    let mut worker = Some(TuningWorker::start());

    loop {
        clear_background(Color::from_rgba(18, 24, 35, 255));

        let panel_size = vec2((screen_width() - 32.0).max(280.0), 220.0);
        Window::new(hash!(), vec2(16.0, 24.0), panel_size)
            .label("Rst Performance")
            .titlebar(true)
            .ui(&mut *root_ui(), |ui| {
                ui.label(None, "The tuning loop runs only while this app is open.");
                ui.separator();

                if let Some(active_worker) = worker.as_ref() {
                    ui.label(None, "Status: running");
                    if active_worker.memory_lock_failed {
                        ui.label(None, "Memory locking is unavailable on this device.");
                    }
                    if active_worker.affinity_failed.load(Ordering::Relaxed) {
                        ui.label(None, "Some CPU affinity changes were denied.");
                    }
                    if ui.button(None, "Stop") {
                        if let Some(mut active_worker) = worker.take() {
                            active_worker.stop();
                        }
                    }
                } else {
                    ui.label(None, "Status: stopped");
                    if ui.button(None, "Start") {
                        worker = Some(TuningWorker::start());
                    }
                }
            });

        next_frame().await;
    }
}
