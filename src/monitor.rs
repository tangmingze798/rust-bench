use crate::report::{MachineInfo, Section};
use std::time::Duration;
use sysinfo::System;

const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

pub fn machine_info() -> MachineInfo {
    let mut sys = System::new_all();
    sys.refresh_cpu();
    std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
    sys.refresh_cpu();

    let cpus = sys.cpus();
    let logical = cpus.len().max(1);
    let brand = cpus
        .first()
        .map(|c| c.brand().trim().to_string())
        .unwrap_or_default();
    let physical = sys.physical_core_count().unwrap_or(logical);
    let hostname = System::host_name().unwrap_or_else(|| "unknown".to_string());
    let os = format!(
        "{} {} ({})",
        System::name().unwrap_or_default(),
        System::os_version().unwrap_or_default(),
        System::kernel_version().unwrap_or_default()
    );

    MachineInfo {
        hostname,
        os,
        cpu_brand: if brand.is_empty() {
            "unknown".to_string()
        } else {
            brand
        },
        physical_cores: physical,
        logical_cores: logical,
        total_memory_gb: sys.total_memory() as f64 / GIB,
        gpu: String::new(),
    }
}

fn avg_usage(sys: &System) -> f32 {
    let cpus = sys.cpus();
    if cpus.is_empty() {
        0.0
    } else {
        cpus.iter().map(|c| c.cpu_usage()).sum::<f32>() / cpus.len() as f32
    }
}

fn avg_freq(sys: &System) -> u64 {
    let cpus = sys.cpus();
    if cpus.is_empty() {
        0
    } else {
        cpus.iter().map(|c| c.frequency()).sum::<u64>() / cpus.len() as u64
    }
}

/// 监控模块：读数使用（CPU 占用、频率、内存、交换区、进程数）。
/// 标题里的得分固定为 0（它是读数工具，不参与总分）。
pub fn run(seconds: Option<u64>) -> Section {
    let mut sys = System::new_all();
    let live = seconds.is_some();
    let rounds = seconds.unwrap_or(1).clamp(1, 86_400);

    sys.refresh_cpu();
    std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
    sys.refresh_cpu();
    sys.refresh_memory();

    if live {
        println!("采样间隔 1 秒，共 {} 秒（Ctrl+C 可中断）", rounds);
    }

    let mut sum_usage = 0.0f64;
    let mut max_usage = 0.0f32;
    let mut max_mem = 0u64;
    let mut last_freq = 0u64;
    let mut last_used = 0u64;
    let mut last_total = 0u64;

    for r in 0..rounds {
        if live {
            std::thread::sleep(Duration::from_secs(1));
        }
        sys.refresh_cpu();
        sys.refresh_memory();

        let u = avg_usage(&sys);
        let f = avg_freq(&sys);
        let used = sys.used_memory();
        let total = sys.total_memory();
        let swap_used = sys.used_swap();

        sum_usage += u as f64;
        if u > max_usage {
            max_usage = u;
        }
        if used > max_mem {
            max_mem = used;
        }
        last_freq = f;
        last_used = used;
        last_total = total;

        if live {
            println!(
                "[{:>4}s] CPU {:>5.1}% | {} MHz | 内存 {:.2}/{:.2} GB | 交换 {:.2} GB | 进程 {}",
                r + 1,
                u,
                f,
                used as f64 / GIB,
                total as f64 / GIB,
                swap_used as f64 / GIB,
                sys.processes().len()
            );
            let cores = sys
                .cpus()
                .iter()
                .enumerate()
                .map(|(i, c)| format!("c{}:{:.0}%", i, c.cpu_usage()))
                .collect::<Vec<_>>()
                .join(" ");
            println!("       {}", cores);
        }
    }

    if !live {
        println!(
            "CPU {:.1}% | {} MHz | 内存 {:.2}/{:.2} GB | 进程 {} | 已开机 {:.1} 小时",
            avg_usage(&sys),
            last_freq,
            last_used as f64 / GIB,
            last_total as f64 / GIB,
            sys.processes().len(),
            System::uptime() as f64 / 3600.0
        );
        println!("提示: 用 `rust-bench monitor --seconds 10` 可连续采样 10 秒看波动");
    }

    let mut sec = Section::new("MONITOR");
    sec.score = 0.0;
    sec.metrics.insert("avg_cpu_pct".into(), sum_usage / rounds as f64);
    sec.metrics.insert("max_cpu_pct".into(), max_usage as f64);
    sec.metrics.insert("freq_mhz".into(), last_freq as f64);
    sec.metrics
        .insert("mem_used_gb".into(), last_used as f64 / GIB);
    sec.metrics
        .insert("mem_total_gb".into(), last_total as f64 / GIB);
    sec.metrics
        .insert("mem_used_max_gb".into(), max_mem as f64 / GIB);
    sec.metrics
        .insert("swap_used_gb".into(), sys.used_swap() as f64 / GIB);
    sec.metrics
        .insert("processes".into(), sys.processes().len() as f64);
    sec.metrics
        .insert("uptime_hours".into(), System::uptime() as f64 / 3600.0);
    sec.notes.push(
        "监控模块不参与总分；温度与功耗需要内核驱动（WinRing0 等），本工具不加载驱动，请配合 HWiNFO64 查看".to_string(),
    );
    sec
}
