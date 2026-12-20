//! The background thread that reads the machine once and the process's CPU
//! and memory use every second, so sampling never costs a frame.

use std::{
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::Duration,
};

use bevy::log::warn;
use sysinfo::{
    CpuRefreshKind, MemoryRefreshKind, ProcessRefreshKind, ProcessesToUpdate, RefreshKind, System,
};

/// How often the process is read.
const SAMPLE_INTERVAL: Duration = Duration::from_secs(1);

/// One reading of the process.
pub(super) struct ProcessSample {
    /// Percent of one logical core (all cores busy reads `100 × cores`).
    pub cpu_percent: f32,
    /// Resident memory (working set on Windows).
    pub memory_bytes: u64,
}

/// Machine facts, read once.
pub(super) struct MachineInfo {
    pub cpu: String,
    pub logical_cores: usize,
    pub memory_bytes: u64,
}

pub(super) enum SamplerMessage {
    Machine(MachineInfo),
    Sample(ProcessSample),
}

/// Starts the thread. It ends when the receiver is dropped.
pub(super) fn spawn() -> Receiver<SamplerMessage> {
    let (sender, receiver) = mpsc::channel();
    let spawned = thread::Builder::new()
        .name("benchmark-sampler".into())
        .spawn(move || sample_process(sender));
    if let Err(error) = spawned {
        warn!("Benchmark: CPU and memory sampling unavailable: {error}");
    }
    receiver
}

fn sample_process(sender: Sender<SamplerMessage>) {
    let Ok(pid) = sysinfo::get_current_pid() else {
        return;
    };
    let mut system = System::new_with_specifics(
        RefreshKind::nothing()
            .with_cpu(CpuRefreshKind::nothing())
            .with_memory(MemoryRefreshKind::nothing().with_ram()),
    );
    let machine = MachineInfo {
        cpu: system
            .cpus()
            .first()
            .map_or_else(|| "unknown".into(), |cpu| cpu.brand().trim().to_string()),
        logical_cores: system.cpus().len(),
        memory_bytes: system.total_memory(),
    };
    if sender.send(SamplerMessage::Machine(machine)).is_err() {
        return;
    }
    // CPU use is measured between two refreshes, so the first reading is
    // only a baseline.
    // Only CPU and memory are read: the plain refresh also reads every
    // thread's task entry, disk use and the executable.
    let kind = ProcessRefreshKind::nothing().with_cpu().with_memory();
    system.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), false, kind);
    loop {
        thread::sleep(SAMPLE_INTERVAL);
        system.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), false, kind);
        let Some(process) = system.process(pid) else {
            return;
        };
        let sample = ProcessSample {
            cpu_percent: process.cpu_usage(),
            memory_bytes: process.memory(),
        };
        if sender.send(SamplerMessage::Sample(sample)).is_err() {
            return;
        }
    }
}
