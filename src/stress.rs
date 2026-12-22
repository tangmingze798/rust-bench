use crate::gpu;
use crate::report::{Sample, Section};
use crate::sensors::Sampler;
use crate::util::mix64;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const ITERS: u64 = 100_000;
const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

#[inline(never)]
fn workload(seed: u64, iters: u64) -> u64 {
    let mut x = seed | 1;
    let mut acc = 0u64;
    for _ in 0..iters {
        x = mix64(x ^ acc);
        acc = acc.wrapping_add(x);
    }
    acc ^ x
}

fn max_opt<'a>(it: impl Iterator<Item = &'a Option<f64>>) -> Option<f64> {
    it.flatten().fold(None, |a, b| Some(a.map_or(*b, |x: f64| x.max(*b))))
}

/// 后段相对前段的下降百分比（跳过最前面 10% 的升温/加载阶段）。
/// keep 用来过滤掉"还没进入负载"的采样点（例如 mixed 模式开头 GPU 正在初始化）。
fn drop_pct(
    samples: &[Sample],
    keep: impl Fn(&Sample) -> bool,
    f: impl Fn(&Sample) -> Option<f64>,
) -> Option<f64> {
    let s: Vec<&Sample> = samples.iter().filter(|x| keep(x)).collect();
    let n = s.len();
    if n < 5 {
        return None;
    }
    let seg = (n / 5).max(1);
    let warm = (n / 10).max(1);
    let end_first = (warm + seg).min(n);
    let first: Vec<f64> = s[warm..end_first].iter().filter_map(|x| f(x)).collect();
    let last: Vec<f64> = s[n - seg..].iter().filter_map(|x| f(x)).collect();
    if first.is_empty() || last.is_empty() {
        return None;
    }
    let a = first.iter().sum::<f64>() / first.len() as f64;
    let b = last.iter().sum::<f64>() / last.len() as f64;
    if a > 0.0 {
        Some((a - b) / a * 100.0)
    } else {
        None
    }
}

pub fn run(mode_in: &str, seconds_in: u64, interval_ms: u64) -> Section {
    let mode = match mode_in {
        "cpu" | "gpu" | "mixed" => mode_in,
        _ => "mixed",
    };
    let seconds = seconds_in.max(5);
    let threads = if mode == "gpu" {
        0
    } else {
        std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
    };
    let interval = Duration::from_millis(interval_ms.clamp(250, 60_000));

    let start = Instant::now();
    let deadline = start + Duration::from_secs(seconds);

    let cpu_errors = Arc::new(AtomicU64::new(0));
    let cpu_batches = Arc::new(AtomicU64::new(0));
    let gpu_out: Mutex<Option<Result<gpu::GpuStress, String>>> = Mutex::new(None);
    let sensor_notes: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let gpu_done = Arc::new(AtomicBool::new(mode == "cpu"));
    let (tx, rx) = std::sync::mpsc::channel::<Sample>();

    let expected = workload(0x1234_5678, ITERS);

    std::thread::scope(|s| {
        // ---- CPU 负载线程 ----
        if mode != "gpu" {
            for _ in 0..threads {
                let cpu_errors = cpu_errors.clone();
                let cpu_batches = cpu_batches.clone();
                s.spawn(move || {
                    while Instant::now() < deadline {
                        let got = workload(0x1234_5678, ITERS);
                        cpu_batches.fetch_add(1, Ordering::Relaxed);
                        if got != expected {
                            cpu_errors.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                });
            }
        }

        // ---- GPU 负载线程 ----
        if mode != "cpu" {
            let gpu_out = &gpu_out;
            let gpu_done = gpu_done.clone();
            let gpu_seconds = seconds.max(5);
            s.spawn(move || {
                let r = gpu::stress(gpu_seconds);
                *gpu_out.lock().unwrap() = Some(r);
                gpu_done.store(true, Ordering::Relaxed);
            });
        }

        // ---- 采样线程：周期读 CPU/GPU 温度、功耗、频率、占用 ----
        // 采样持续到"CPU 时限到 且 GPU 也跑完"：mixed 模式下 GPU 初始化慢，
        // 它真正满载的那段时间也要录进曲线。
        let sensor_notes = sensor_notes.clone();
        let gpu_done = gpu_done.clone();
        let tx = tx.clone();
        s.spawn(move || {
            let mut sampler = Sampler::new(true);
            let first_at = start + Duration::from_millis(300).min(interval);
            let mut next = first_at;
            let mut gpu_stop_count = 0u32;
            while Instant::now() < deadline || !gpu_done.load(Ordering::Relaxed) || gpu_stop_count < 1 {
                let now = Instant::now();
                if now < next {
                    std::thread::sleep((next - now).min(Duration::from_millis(100)));
                } else {
                    let mut smp = sampler.sample();
                    smp.t = start.elapsed().as_secs_f64();
                    let _ = tx.send(smp);
                    next += interval;
                }
                if Instant::now() >= deadline && gpu_done.load(Ordering::Relaxed) {
                    gpu_stop_count += 1;
                }
            }
            *sensor_notes.lock().unwrap() = sampler.describe();
        });
    });

    let elapsed = start.elapsed().as_secs_f64();
    let samples: Vec<Sample> = rx.try_iter().collect();
    let mut errors = cpu_errors.load(Ordering::Relaxed);

    let mut sec = Section::new("STRESS");
    sec.metrics.insert("seconds".into(), elapsed);
    sec.notes.push(format!("模式: {}，持续 {:.1} 秒", mode, elapsed));

    if mode != "gpu" {
        let batches = cpu_batches.load(Ordering::Relaxed);
        sec.metrics.insert("cpu_threads".into(), threads as f64);
        sec.metrics.insert("cpu_batches".into(), batches as f64);
        sec.metrics
            .insert("cpu_errors".into(), cpu_errors.load(Ordering::Relaxed) as f64);
        sec.notes.push(format!(
            "CPU: {} 线程跑满，每批 {} 次整数混合运算，所有线程用相同种子并比对校验值（错误检测思路与烤机软件一致），共 {} 批",
            threads, ITERS, batches
        ));
    }

    if mode != "cpu" {
        let g = gpu_out.lock().unwrap().take();
        match g {
            Some(Ok(g)) => {
                sec.metrics.insert("gpu_rounds".into(), g.rounds as f64);
                sec.metrics.insert("gpu_mismatches".into(), g.mismatches as f64);
                sec.notes.push(format!(
                    "GPU: {}，完成 {} 次 dispatch，校验不一致 {} 次",
                    g.device, g.rounds, g.mismatches
                ));
                if g.rounds == 0 {
                    errors += 1;
                    sec.notes.push(
                        "GPU 压力测试未完成任何轮次（初始化耗时超过测试时长或运行异常）".into(),
                    );
                } else {
                    errors += g.mismatches;
                }
            }
            Some(Err(e)) => {
                sec.notes.push(format!("GPU 压力测试未运行: {}", e));
                errors += 1;
            }
            None => {}
        }
    }

    // ---- 曲线统计 ----
    let max_cpu_temp = max_opt(samples.iter().map(|s| &s.cpu_temp_c));
    let max_gpu_temp = max_opt(samples.iter().map(|s| &s.gpu_temp_c));
    let max_cpu_power = max_opt(samples.iter().map(|s| &s.cpu_power_w));
    let max_gpu_power = max_opt(samples.iter().map(|s| &s.gpu_power_w));
    let max_cpu_usage = max_opt(samples.iter().map(|s| &s.cpu_usage_pct));
    let max_mem = max_opt(samples.iter().map(|s| &s.mem_used_gb));
    // GPU 只统计真正进入满载的采样点（跳过初始化/爬升/收尾阶段），避免把频率爬升误判成下降
    let max_gclock = max_opt(samples.iter().map(|s| &s.gpu_clock_mhz)).unwrap_or(0.0);
    let gpu_active = |s: &Sample| match s.gpu_usage_pct {
        Some(u) => u >= 50.0,
        None => s.gpu_clock_mhz.map_or(false, |c| c >= max_gclock * 0.6),
    };
    let cpu_freq_drop = drop_pct(&samples, |_| true, |s| s.cpu_freq_mhz);
    let gpu_clock_drop = drop_pct(&samples, gpu_active, |s| s.gpu_clock_mhz);

    sec.metrics.insert("samples".into(), samples.len() as f64);
    sec.metrics
        .insert("sample_interval_ms".into(), interval.as_millis() as f64);
    if let Some(v) = max_cpu_temp {
        sec.metrics.insert("max_cpu_temp_c".into(), v);
    }
    if let Some(v) = max_gpu_temp {
        sec.metrics.insert("max_gpu_temp_c".into(), v);
    }
    if let Some(v) = max_cpu_power {
        sec.metrics.insert("max_cpu_power_w".into(), v);
    }
    if let Some(v) = max_gpu_power {
        sec.metrics.insert("max_gpu_power_w".into(), v);
    }
    if let Some(v) = max_cpu_usage {
        sec.metrics.insert("max_cpu_pct".into(), v);
    }
    if let Some(v) = max_mem {
        sec.metrics.insert("max_mem_gb".into(), v);
    }
    if let Some(v) = cpu_freq_drop {
        sec.metrics.insert("cpu_freq_drop_pct".into(), v);
    }
    if let Some(v) = gpu_clock_drop {
        sec.metrics.insert("gpu_clock_drop_pct".into(), v);
    }

    // 降频判断：后段均值比前段低 8% 以上视为疑似降频
    if let Some(d) = cpu_freq_drop {
        if d >= 8.0 {
            sec.notes.push(format!(
                "CPU 平均频率后段比前段下降 {:.1}%：疑似触发温度墙/功耗墙降频，对照温度曲线看是不是过热",
                d
            ));
        }
    }
    if let Some(d) = gpu_clock_drop {
        if d >= 8.0 {
            sec.notes.push(format!(
                "GPU 核心频率后段比前段下降 {:.1}%：疑似降频，对照 GPU 温度曲线确认散热余量",
                d
            ));
        }
    }

    // 传感器来源说明
    if let Ok(notes) = sensor_notes.lock() {
        for n in notes.iter() {
            sec.notes.push(format!("传感器：{}", n));
        }
    }
    if mode != "cpu" {
        sec.notes.push(
            "mixed / gpu 模式下 GPU 初始化与着色器编译要几秒（CPU 满载时更慢），曲线开头 GPU 占用低、频率未拉满是正常的".into(),
        );
    }
    if samples.is_empty() {
        sec.notes
            .push("没有采集到任何曲线采样点（采样线程未成功运行）".into());
    } else if max_cpu_temp.is_none()
        && max_gpu_temp.is_none()
        && max_cpu_power.is_none()
        && max_gpu_power.is_none()
    {
        sec.notes
            .push("本次没有读到温度/功耗读数（CPU 需管理员 + LibreHardwareMonitor，GPU 需 NVIDIA 显卡），曲线里只有频率/占用".into());
    }

    sec.series = samples;

    sec.score = if errors == 0 { 1000.0 } else { 0.0 };
    sec.metrics.insert("errors".into(), errors as f64);
    sec.notes.push(
        "温度和功耗读数依赖传感器权限；长时烤机建议 30 分钟以上，并重点看是否后段降频、温度是否顶到墙".into(),
    );
    if errors == 0 {
        sec.notes
            .push("结果: 压力测试期间未发现计算校验错误".into());
    } else {
        sec.notes
            .push(format!("结果: 发现 {} 次异常（计算校验错误或测试未完成）", errors));
    }
    sec
}
