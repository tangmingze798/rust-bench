use crate::report::{MachineInfo, Report, Section};
use crate::util::fmt_num;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct RatingItem {
    pub name: String,
    pub grade: String,
    pub label: String,
    pub stars: String,
    pub score: f64,
    pub text: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Rating {
    pub grade: String,
    pub label: String,
    pub stars: String,
    pub total_score: f64,
    pub headline: String,
    pub items: Vec<RatingItem>,
    pub advice: Vec<String>,
}

pub fn zh_name(name: &str) -> &'static str {
    match name {
        "CPU" => "CPU",
        "MEMORY" => "内存",
        "DISK" => "硬盘",
        "GPU" => "显卡",
        "STRESS" => "烤机",
        "MONITOR" => "监控",
        _ => "其他",
    }
}

fn stars(level: usize) -> String {
    format!("{}{}", "★".repeat(level), "☆".repeat(5usize.saturating_sub(level)))
}

/// 模块分级线（1200 分 ≈ 2020 年前后主流 4 核轻薄本的参考水平）
fn grade_module(score: f64) -> (&'static str, &'static str, usize) {
    if score >= 8000.0 {
        ("S", "卓越", 5)
    } else if score >= 3000.0 {
        ("A", "优秀", 4)
    } else if score >= 1500.0 {
        ("B", "良好", 3)
    } else if score >= 800.0 {
        ("C", "主流", 2)
    } else if score >= 400.0 {
        ("D", "入门", 1)
    } else {
        ("E", "待提升", 0)
    }
}

/// 总评分级线：总分是加权几何平均，所以门槛比单模块略低
fn grade_total(score: f64) -> (&'static str, &'static str, usize) {
    if score >= 7000.0 {
        ("S", "卓越", 5)
    } else if score >= 3500.0 {
        ("A", "优秀", 4)
    } else if score >= 1500.0 {
        ("B", "良好", 3)
    } else if score >= 800.0 {
        ("C", "主流", 2)
    } else if score >= 400.0 {
        ("D", "入门", 1)
    } else {
        ("E", "待提升", 0)
    }
}

fn m(sec: &Section, key: &str) -> f64 {
    sec.metrics.get(key).copied().unwrap_or(0.0)
}

fn eval_cpu(sec: &Section, machine: &MachineInfo) -> String {
    let single = m(sec, "single_score");
    let multi = m(sec, "multi_score");
    let s_note = if single >= 4000.0 {
        "单核很强，游戏和日常操作都很跟手"
    } else if single >= 2500.0 {
        "单核中上，网游和一般游戏不会拖后腿"
    } else if single >= 1500.0 {
        "单核主流，日常软件够用"
    } else {
        "单核偏弱，重网页和大型软件会显得慢"
    };
    let m_note = if multi >= 6000.0 {
        "多核很强，视频剪辑、3D 渲染、代码编译、多开虚拟机都轻松"
    } else if multi >= 3000.0 {
        "多核不错，剪辑、渲染和编程编译够用"
    } else if multi >= 1500.0 {
        "多核主流，办公多任务、轻度剪辑没问题"
    } else {
        "多核偏弱，适合办公、网页和影音，重负载渲染不太划算"
    };
    format!(
        "{} 核 {} 线程。单核 {} 分：{}；多核 {} 分：{}。",
        machine.physical_cores,
        machine.logical_cores,
        fmt_num(single),
        s_note,
        fmt_num(multi),
        m_note
    )
}

fn eval_mem(sec: &Section) -> String {
    let read = m(sec, "read_mt_gbs");
    let lat = m(sec, "latency_ns");
    let bw = if read >= 30.0 {
        "带宽充足，属于双通道高频内存的水准"
    } else if read >= 18.0 {
        "带宽正常，日常和游戏够用"
    } else {
        "带宽偏低，可能是单通道或内存频率较低"
    };
    let lnote = if lat <= 85.0 {
        "延迟低，对电竞游戏友好"
    } else if lat <= 118.0 {
        "延迟正常（笔记本 DDR5 多在 90~110 ns）"
    } else {
        "延迟偏高，建议进 BIOS 打开 XMP/EXPO 并确认双通道"
    };
    format!(
        "多线程读取 {:.1} GB/s，内存延迟 {:.0} ns。{}；{}。",
        read, lat, bw, lnote
    )
}

fn eval_disk(sec: &Section) -> String {
    let sr = m(sec, "seq_read_mbs");
    let sw = m(sec, "seq_write_mbs");
    let rr = m(sec, "rand_read_iops");
    let kind = if sr >= 3000.0 {
        "高速 NVMe SSD（PCIe 4.0 级别）"
    } else if sr >= 1000.0 {
        "NVMe SSD 正常水平"
    } else if sr >= 400.0 {
        "SATA SSD 或入门级 SSD 水平"
    } else if sr >= 150.0 {
        "机械硬盘水平或接口受限"
    } else {
        "很慢（机械硬盘或受限的移动盘/接口）"
    };
    let feel = if sr >= 1000.0 {
        "开机、加载软件和切换应用都很利索"
    } else if sr >= 400.0 {
        "日常够用，换成 NVMe 还能更快"
    } else {
        "是整机明显的短板，建议把系统换到 NVMe SSD"
    };
    format!(
        "顺序读 {:.0} MB/s、写 {:.0} MB/s，4K 随机读 {:.0} IOPS。属于{}，{}（测的是测试目录所在磁盘）。",
        sr, sw, rr, kind, feel
    )
}

fn eval_gpu(sec: &Section) -> String {
    let g = m(sec, "gpu_gops");
    let fb = m(sec, "fallback") > 0.5;
    let note = sec
        .notes
        .iter()
        .find(|n| n.starts_with("适配器: "))
        .map(|s| s.trim_start_matches("适配器: ").to_string())
        .unwrap_or_default();
    let dev = note.split(" | ").next().unwrap_or("").to_string();
    let tier = if fb || g < 500.0 {
        "核显或软件渲染水平，适合办公影音和网游"
    } else if g >= 8000.0 {
        "高端独显水平，2K 高画质游戏和内容创作加速都很轻松"
    } else if g >= 3000.0 {
        "中高端独显，1080p/2K 游戏和渲染加速没问题"
    } else if g >= 1500.0 {
        "中端独显，1080p 主流游戏、轻度剪辑够用"
    } else {
        "入门独显水平，网游和轻量应用可以，大型 3A 需降低画质"
    };
    let prefix = if dev.is_empty() {
        String::new()
    } else {
        format!("{}：", dev)
    };
    format!(
        "{}通用计算 {:.0} Gops，属于{}（这里测的是通用计算速度，具体游戏帧率请用 3DMark 或游戏自带基准确认）。",
        prefix, g, tier
    )
}

fn eval_stress(sec: &Section) -> String {
    let errs = m(sec, "errors");
    let secs = m(sec, "seconds");
    if sec.score > 0.0 && errs == 0.0 {
        format!(
            "满载 {:.0} 秒（CPU + GPU 校验）没有发现计算错误，短时稳定性通过。想验证超频或散热，建议加长到 30 分钟以上，并开 HWiNFO 看温度和频率。",
            secs
        )
    } else {
        format!(
            "发现 {:.0} 次计算校验错误：当前负载下不稳定，可能是超频/降压过猛、散热不足或供电问题。建议先恢复默认设置再测。",
            errs.max(1.0)
        )
    }
}

/// 给单个模块生成通俗评价条目（未知模块返回 None）
pub fn item_for(sec: &Section, machine: &MachineInfo) -> Option<RatingItem> {
    let text = match sec.name.as_str() {
        "CPU" => eval_cpu(sec, machine),
        "MEMORY" => eval_mem(sec),
        "DISK" => eval_disk(sec),
        "GPU" => eval_gpu(sec),
        "STRESS" => eval_stress(sec),
        _ => return None,
    };
    let (g, label, level) = grade_module(sec.score);
    let (grade, label, star_text) = if sec.name == "STRESS" {
        if sec.score > 0.0 {
            ("P".to_string(), "通过".to_string(), "✓".to_string())
        } else {
            ("F".to_string(), "未通过".to_string(), "✗".to_string())
        }
    } else {
        (g.to_string(), label.to_string(), stars(level))
    };
    Some(RatingItem {
        name: sec.name.clone(),
        grade,
        label,
        stars: star_text,
        score: sec.score,
        text,
    })
}

fn headline(total_label: &str, items: &[RatingItem]) -> String {
    let scored: Vec<&RatingItem> = items.iter().filter(|i| i.name != "STRESS").collect();
    if scored.is_empty() {
        return format!("整机性能{}", total_label);
    }
    let best = scored
        .iter()
        .max_by(|a, b| a.score.partial_cmp(&b.score).unwrap_or(std::cmp::Ordering::Equal))
        .unwrap();
    let worst = scored
        .iter()
        .min_by(|a, b| a.score.partial_cmp(&b.score).unwrap_or(std::cmp::Ordering::Equal))
        .unwrap();
    let usage = match total_label {
        "卓越" => "游戏、专业渲染和重度创作都能胜任",
        "优秀" => "1080p/2K 游戏、剪辑、编程多任务都很轻松",
        "良好" => "主流网游和单机、办公剪辑都能胜任",
        "主流" => "办公、网页、网课、轻度剪辑都够用",
        "入门" => "适合日常办公和影音",
        _ => "重负载会比较吃力，建议升级",
    };
    let stress_failed = items
        .iter()
        .any(|i| i.name == "STRESS" && i.score <= 0.0);
    let structure = if worst.score >= 1500.0 {
        "各项比较均衡，没有明显短板".to_string()
    } else {
        format!(
            "{}最突出，{}相对偏弱",
            zh_name(&best.name),
            zh_name(&worst.name)
        )
    };
    let tail = if stress_failed {
        "；但烤机没通过，先解决稳定性问题"
    } else {
        ""
    };
    format!("整机性能{}：{}，{}{}。", total_label, structure, usage, tail)
}

pub fn build(report: &Report) -> Rating {
    let mut items = Vec::new();
    for sec in &report.sections {
        if let Some(it) = item_for(sec, &report.machine) {
            items.push(it);
        }
    }
    let total_score = report.total_score;
    let (grade, label, level) = grade_total(total_score);

    let mut advice: Vec<String> = Vec::new();
    for it in &items {
        match it.name.as_str() {
            "CPU" => {
                if it.score < 1500.0 {
                    advice.push("CPU：性能偏弱，日常办公没问题；如果经常剪辑/渲染/玩大作，整机升级收益最大。".into());
                }
            }
            "MEMORY" => {
                if it.score < 900.0 {
                    advice.push("内存：进 BIOS 确认 XMP/EXPO 已开启，并检查是否双通道（内存应插在推荐的成对插槽）；带宽低会直接拖慢游戏帧率和多任务。".into());
                } else if it.score < 1800.0 {
                    advice.push("内存：已能用但不算快，确认 XMP/EXPO 已开启；常开大量网页或做剪辑的话，加到 32 GB 会更从容。".into());
                }
            }
            "DISK" => {
                if it.score < 1200.0 {
                    advice.push("硬盘：速度是明显短板，如果系统还在机械盘或 SATA SSD 上，换一块 NVMe SSD 是性价比最高的升级。".into());
                }
            }
            "GPU" => {
                if it.score < 1500.0 {
                    advice.push("显卡：图形性能偏入门，大型游戏建议适当降低画质；如果主要玩游戏，显卡是下次升级的重点。".into());
                }
            }
            "STRESS" => {
                if it.score <= 0.0 {
                    advice.push("稳定性：先恢复默认频率（关闭超频/降压），检查散热（清灰、硅脂、风道）后再跑一次 stress。".into());
                }
            }
            _ => {}
        }
    }
    if advice.is_empty() {
        advice.push("配置均衡，没有明显短板；想继续提升，优先加内存容量或换更快的 SSD。".into());
    } else if items.iter().all(|i| i.score >= 1500.0) {
        advice.push("整体已经不错，没有硬伤；进一步提升可以加内存容量或升级更高端的显卡。".into());
    }

    let head = headline(label, &items);
    Rating {
        grade: grade.to_string(),
        label: label.to_string(),
        stars: stars(level),
        total_score,
        headline: head,
        items,
        advice,
    }
}

pub fn print_item(it: &RatingItem) {
    println!(
        "[评级] {}  {} {} {}  {} 分",
        zh_name(&it.name),
        it.grade,
        it.label,
        it.stars,
        fmt_num(it.score)
    );
    println!("       {}", it.text);
}

pub fn print_card(r: &Rating) {
    println!("==================== 跑分评级卡 ====================");
    println!(
        "总评: {} {}  {}   总分 {} 分",
        r.grade,
        r.label,
        r.stars,
        fmt_num(r.total_score)
    );
    println!("{}", r.headline);
    println!("----------------------------------------------------");
    for it in &r.items {
        println!(
            "{:<3}  {:<2} {:<4} {}  {:>7} 分",
            zh_name(&it.name),
            it.grade,
            it.label,
            it.stars,
            fmt_num(it.score)
        );
        println!("      {}", it.text);
    }
    println!("----------------------------------------------------");
    println!("建议:");
    for a in &r.advice {
        println!("  - {}", a);
    }
    println!("----------------------------------------------------");
    println!("怎么读这个分：1000 分 ≈ 2020 年前后主流 4 核轻薄本的水平，分数越高越强。");
    println!("模块分级: S≥8000 卓越 / A≥3000 优秀 / B≥1500 良好 / C≥800 主流 / D≥400 入门 / E<400 待提升；烤机只看通过/未通过");
    println!("总评分级: S≥7000 / A≥3500 / B≥1500 / C≥800 / D≥400（总分是加权几何平均，门槛略低于单模块）");
    println!("====================================================");
}
