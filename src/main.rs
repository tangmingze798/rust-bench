mod chart;
mod cpu;
mod disk;
mod gpu;
mod html;
mod memory;
mod monitor;
mod rating;
mod report;
mod sensors;
mod stress;
mod util;

use report::{MachineInfo, Report, Section};
use std::path::PathBuf;

struct Opts {
    seconds: Option<u64>,
    stress_seconds: Option<u64>,
    json: Option<String>,
    html: Option<String>,
    dir: Option<String>,
    size_mb: u64,
    threads: Option<usize>,
    interval_ms: Option<u64>,
    mode: String,
}

fn need(args: &[String], i: &mut usize, name: &str) -> Result<String, String> {
    *i += 1;
    args.get(*i)
        .cloned()
        .ok_or_else(|| format!("{} 缺少参数值", name))
}

fn parse_opts(args: &[String]) -> Result<Opts, String> {
    let mut o = Opts {
        seconds: None,
        stress_seconds: None,
        json: None,
        html: None,
        dir: None,
        size_mb: 512,
        threads: None,
        interval_ms: None,
        mode: "mixed".to_string(),
    };
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        match a {
            "--seconds" | "-s" => {
                let v = need(args, &mut i, a)?;
                o.seconds = Some(v.parse().map_err(|_| "seconds 需为非负整数".to_string())?);
            }
            "--stress-seconds" => {
                let v = need(args, &mut i, a)?;
                o.stress_seconds = Some(
                    v.parse()
                        .map_err(|_| "stress-seconds 需为非负整数".to_string())?,
                );
            }
            "--json" => o.json = Some(need(args, &mut i, a)?),
            "--html" => o.html = Some(need(args, &mut i, a)?),
            "--dir" => o.dir = Some(need(args, &mut i, a)?),
            "--size" => {
                let v = need(args, &mut i, a)?;
                o.size_mb = v.parse().map_err(|_| "size 需为整数（MB）".to_string())?;
            }
            "--threads" => {
                let v = need(args, &mut i, a)?;
                o.threads = Some(v.parse().map_err(|_| "threads 需为正整数".to_string())?);
            }
            "--interval" => {
                let v = need(args, &mut i, a)?;
                o.interval_ms = Some(v.parse().map_err(|_| "interval 需为整数（毫秒）".to_string())?);
            }
            "--mode" => o.mode = need(args, &mut i, a)?,
            other => return Err(format!("未知参数: {}", other)),
        }
        i += 1;
    }
    Ok(o)
}

fn print_help() {
    println!(
        "rust-bench {} — 自研 Rust 电脑性能基准套件（CPU / 内存 / 磁盘 / GPU / 烤机 / 监控）",
        env!("CARGO_PKG_VERSION")
    );
    println!("用法: rust-bench <命令> [选项]");
    println!();
    println!("命令:");
    println!("  cpu       CPU 单核 / 多核跑分（整数、浮点、哈希三类负载）[--seconds N]");
    println!("  mem       内存带宽与延迟（读取 / 写入 / 拷贝 / 多线程读 / 指针追逐延迟）[--seconds N]");
    println!("  disk      磁盘顺序读写 + 4K 随机读写（无缓冲 I/O）[--dir 路径] [--size MB] [--threads 队列深度]");
    println!("  gpu       GPU 计算基准（wgpu 离屏 WGSL 计算）[--seconds N]");
    println!("  stress    烤机稳定性测试 + 温度/功耗/频率曲线 [--mode cpu|gpu|mixed] [--seconds N 默认 60] [--interval MS 默认 1000]");
    println!("  burnin    长时烤机（默认 30 分钟），出温度/功耗曲线与降频判断 [同 stress] [--seconds N]");
    println!("  monitor   硬件状态读数 [--seconds N 连续采样]");
    println!("  all       依次跑 CPU / 内存 / 磁盘 / GPU / 压力测试并算总分");
    println!("            [--seconds N] [--stress-seconds N] [--mode ...] [--dir ...] [--size ...] [--threads ...]");
    println!();
    println!("通用选项:");
    println!("  --json <文件>   把完整结果写成 JSON 报告（all 默认写 rust-bench-report.json）");
    println!("  --html <文件>   生成通俗易懂的 HTML 评级报告（all 默认写 rust-bench-report.html）");
    println!();
    println!("支持范围（详细说明见 README.md）:");
    println!("  * Windows 10 / 11 x86_64（64 位）；不支持 32 位、ARM64、Windows 7 及更早系统");
    println!("  * 硬件最低：双核 64 位 CPU、4 GB 内存（内存测试会临时占用约 0.6 GB）、磁盘剩余 600 MB");
    println!("  * 显卡：有 DX12 或 Vulkan 独显/核显则正常测；没有可用 GPU 时改用系统软件渲染(WARP)并标注“仅供参考”");
    println!("  * 没有独显的轻薄本/台式机/迷你主机也能跑，只是显卡和烤机分数会很低，属正常现象");
    println!();
    println!("注意:");
    println!("  * 所有负载均为本项目自行实现，未使用任何商业基准软件代码或素材；");
    println!("  * 分数为相对基准分（参考 = 1000），只适合同一版本内横向对比；");
    println!("  * 磁盘测试默认在 512 MB 临时文件上运行，测完自动删除，请确认目标盘空间充足；");
    println!("  * 温度 / 功耗：GPU 走 NVIDIA NVML（免管理员）；CPU 需管理员权限 + vendor\\lhm\\LibreHardwareMonitorLib.dll，缺失时不显示并会在结果里说明；");
    println!("  * 曲线数据同时写入 JSON 的 series 字段，HTML 里画成温度/功耗/频率/占用曲线。");
}

fn compute_total(sections: &[Section]) -> (f64, String) {
    let weight = |name: &str| match name {
        "CPU" => 0.30,
        "GPU" => 0.30,
        "MEMORY" => 0.15,
        "DISK" => 0.15,
        _ => 0.0,
    };
    let mut sum = 0.0;
    let mut wt = 0.0;
    for s in sections {
        let w = weight(&s.name);
        if w > 0.0 && s.score > 0.0 {
            sum += w * s.score.ln();
            wt += w;
        }
    }
    let mut total = if wt > 0.0 { (sum / wt).exp() } else { 0.0 };
    let mut note = "加权几何平均: CPU 30% / GPU 30% / 内存 15% / 磁盘 15%".to_string();
    if let Some(st) = sections.iter().find(|s| s.name == "STRESS") {
        if st.score > 0.0 {
            note.push_str("；压力测试通过");
        } else {
            total *= 0.5;
            note.push_str("；压力测试未通过，总分减半");
        }
    }
    (total, note)
}

fn write_json(report: &Report, path: &str) {
    match serde_json::to_string_pretty(report) {
        Ok(s) => match std::fs::write(path, s) {
            Ok(_) => println!("\nJSON 报告已写入: {}", path),
            Err(e) => eprintln!("写入 JSON 失败: {}", e),
        },
        Err(e) => eprintln!("序列化 JSON 失败: {}", e),
    }
}

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.is_empty() || argv[0] == "help" || argv[0] == "-h" || argv[0] == "--help" {
        print_help();
        return;
    }
    let cmd = argv[0].as_str();
    let opt = match parse_opts(&argv[1..]) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("参数错误: {}", e);
            std::process::exit(2);
        }
    };

    let mut info = monitor::machine_info();
    if matches!(cmd, "gpu" | "all" | "stress" | "burnin") {
        if let Some(n) = gpu::probe_name() {
            info.gpu = n;
        }
    }
    let mut report = Report::new(info);
    let mut json_path: Option<String> = opt.json.clone();
    let mut html_path: Option<String> = opt.html.clone();

    match cmd {
        "monitor" => {
            println!("== rust-bench {} ==", env!("CARGO_PKG_VERSION"));
            let sec = monitor::run(opt.seconds);
            Report::print_section(&sec);
            report.scoring_note = "monitor 只做读数，不计分".to_string();
            report.total_score = 0.0;
            report.sections.push(sec);
            print_single_rating(&report);
        }
        "cpu" => {
            report.print_header();
            let sec = cpu::run(opt.seconds.unwrap_or(6));
            Report::print_section(&sec);
            report.total_score = sec.score;
            report.scoring_note = "单模块结果".to_string();
            report.sections.push(sec);
            print_single_rating(&report);
        }
        "mem" | "memory" => {
            report.print_header();
            let sec = memory::run(opt.seconds.unwrap_or(6));
            Report::print_section(&sec);
            report.total_score = sec.score;
            report.scoring_note = "单模块结果".to_string();
            report.sections.push(sec);
            print_single_rating(&report);
        }
        "disk" => {
            report.print_header();
            let d = disk::DiskOpts {
                dir: PathBuf::from(opt.dir.clone().unwrap_or_else(|| ".".to_string())),
                size_mb: opt.size_mb,
                queue_depth: opt.threads.unwrap_or(4),
            };
            let sec = disk::run(&d);
            Report::print_section(&sec);
            report.total_score = sec.score;
            report.scoring_note = "单模块结果".to_string();
            report.sections.push(sec);
            print_single_rating(&report);
        }
        "gpu" => {
            report.print_header();
            let sec = gpu::run(opt.seconds.unwrap_or(6));
            Report::print_section(&sec);
            report.total_score = sec.score;
            report.scoring_note = "单模块结果".to_string();
            report.sections.push(sec);
            print_single_rating(&report);
        }
        "stress" | "burnin" => {
            report.print_header();
            let burnin = cmd == "burnin";
            let secs = opt
                .seconds
                .unwrap_or(if burnin { 1800 } else { 60 });
            let interval = opt.interval_ms.unwrap_or(1000);
            let sec = stress::run(&opt.mode, secs, interval);
            Report::print_section(&sec);
            report.total_score = sec.score;
            report.scoring_note = "压力测试: 通过=1000，未通过=0".to_string();
            report.sections.push(sec);
            print_single_rating(&report);
            if json_path.is_none() {
                json_path = Some(if burnin {
                    "rust-bench-burnin.json".to_string()
                } else {
                    "rust-bench-stress-report.json".to_string()
                });
            }
            if html_path.is_none() {
                html_path = Some(match &json_path {
                    Some(p) => format!("{}.html", p.trim_end_matches(".json")),
                    None => "rust-bench-stress-report.html".to_string(),
                });
            }
        }
        "all" => {
            report.print_header();
            let secs = opt.seconds.unwrap_or(6).max(1);
            let stress_secs = opt.stress_seconds.unwrap_or(15).max(5);
            let mut sections: Vec<Section> = Vec::new();

            let s = cpu::run(secs);
            Report::print_section(&s);
            sections.push(s);

            let s = memory::run(secs);
            Report::print_section(&s);
            sections.push(s);

            let d = disk::DiskOpts {
                dir: PathBuf::from(opt.dir.clone().unwrap_or_else(|| ".".to_string())),
                size_mb: opt.size_mb,
                queue_depth: opt.threads.unwrap_or(4),
            };
            let s = disk::run(&d);
            Report::print_section(&s);
            sections.push(s);

            let s = gpu::run(secs);
            Report::print_section(&s);
            sections.push(s);

            let s = stress::run(&opt.mode, stress_secs, opt.interval_ms.unwrap_or(1000));
            Report::print_section(&s);
            sections.push(s);

            let (total, note) = compute_total(&sections);
            report.sections = sections;
            report.total_score = total;
            report.scoring_note = note;
            println!("== 总分 {} ==", util::fmt_num(total));
            println!("计分说明: {}", report.scoring_note);
            let r = rating::build(&report);
            rating::print_card(&r);
            report.rating = Some(r);
            if json_path.is_none() {
                json_path = Some("rust-bench-report.json".to_string());
            }
            if html_path.is_none() {
                html_path = Some(match &json_path {
                    Some(p) => format!("{}.html", p.trim_end_matches(".json")),
                    None => "rust-bench-report.html".to_string(),
                });
            }
        }
        other => {
            eprintln!("未知命令: {}（用 `rust-bench help` 查看用法）", other);
            std::process::exit(2);
        }
    }

    if let Some(p) = &json_path {
        write_json(&report, p);
    }
    if let Some(hp) = &html_path {
        match std::fs::write(hp, html::render(&report)) {
            Ok(_) => println!("HTML 评级报告已写入: {}", hp),
            Err(e) => eprintln!("写入 HTML 失败: {}", e),
        }
    }

    let _ = std::any::type_name::<MachineInfo>();
}

fn print_single_rating(report: &Report) {
    if let Some(sec) = report.sections.last() {
        if let Some(it) = rating::item_for(sec, &report.machine) {
            println!();
            rating::print_item(&it);
        }
    }
}
