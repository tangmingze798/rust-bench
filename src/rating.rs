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
    format!(
        "{}{}",
        "★".repeat(level),
        "☆".repeat(5usize.saturating_sub(level))
    )
}

/// 模块分级线（1000 分 ≈ 2020 年前后主流四核轻薄本的参考水平）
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

/// 总评分级线：总分是加权几何平均，门槛略低于单模块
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
        "单核性能优异，可满足游戏及日常操作的响应需求"
    } else if single >= 2500.0 {
        "单核性能良好，可满足网络游戏及一般游戏需求"
    } else if single >= 1500.0 {
        "单核性能处于主流水平，可满足日常软件使用需求"
    } else {
        "单核性能偏弱，高负载网页及大型软件运行可能较慢"
    };
    let m_note = if multi >= 6000.0 {
        "多核性能优异，可满足视频剪辑、三维渲染、代码编译及多任务处理需求"
    } else if multi >= 3000.0 {
        "多核性能良好，可满足剪辑、渲染及编程编译需求"
    } else if multi >= 1500.0 {
        "多核性能处于主流水平，可满足办公多任务及轻度剪辑需求"
    } else {
        "多核性能偏弱，适用于办公、网页及影音场景，高负载渲染不具优势"
    };
    format!(
        "{} 核 {} 线程。单核得分 {}：{}；多核得分 {}：{}。",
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
        "带宽充足，达到双通道高频内存水平"
    } else if read >= 18.0 {
        "带宽正常，可满足日常使用与游戏需求"
    } else {
        "带宽偏低，建议检查是否为单通道模式或内存频率设置偏低"
    };
    let lnote = if lat <= 85.0 {
        "延迟较低，有利于电竞类应用"
    } else if lat <= 118.0 {
        "延迟处于正常范围（笔记本 DDR5 通常在 90–110 ns）"
    } else {
        "延迟偏高，建议在 BIOS 中开启 XMP/EXPO 并确认双通道模式"
    };
    format!(
        "多线程读取 {:.1} GB/s，访问延迟 {:.0} ns。{}；{}。",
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
        "性能较低（机械硬盘或受限的移动盘/接口）"
    };
    let feel = if sr >= 1000.0 {
        "系统启动、软件加载及应用切换响应迅速"
    } else if sr >= 400.0 {
        "可满足日常使用，更换 NVMe SSD 后可进一步提升"
    } else {
        "为整机主要性能瓶颈，建议将系统迁移至 NVMe SSD"
    };
    format!(
        "顺序读 {:.0} MB/s，顺序写 {:.0} MB/s，4K 随机读 {:.0} IOPS。属于{}，{}（测试对象为测试目录所在磁盘）。",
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
        "集成显卡或软件渲染水平，适用于办公影音及网络游戏"
    } else if g >= 8000.0 {
        "高端独立显卡水平，可满足 2K 高画质游戏及内容创作加速需求"
    } else if g >= 3000.0 {
        "中高端独立显卡水平，可满足 1080p/2K 游戏及渲染加速需求"
    } else if g >= 1500.0 {
        "中端独立显卡水平，可满足 1080p 主流游戏及轻度剪辑需求"
    } else {
        "入门级独立显卡水平，可满足网络游戏及轻量应用；大型 3D 游戏建议适当降低画质"
    };
    let prefix = if dev.is_empty() {
        String::new()
    } else {
        format!("{}：", dev)
    };
    format!(
        "{}通用计算 {:.0} Gops，属于{}。该指标衡量通用计算性能，不代表实际游戏帧率；具体帧率请以 3DMark 或游戏内置基准为准。",
        prefix, g, tier
    )
}

fn eval_stress(sec: &Section) -> String {
    let errs = m(sec, "errors");
    let secs = m(sec, "seconds");
    if sec.score > 0.0 && errs == 0.0 {
        format!(
            "压力测试持续 {:.0} 秒（CPU 与 GPU 校验），未发现计算错误，短时稳定性测试通过。如需验证超频或散热余量，建议将测试延长至 30 分钟以上，并配合 HWiNFO 监测温度与频率。",
            secs
        )
    } else {
        format!(
            "检测到 {:.0} 次计算校验错误：当前负载下系统不稳定，可能由超频/降压设置过于激进、散热不足或供电问题引起。建议先恢复默认设置后重新测试。",
            errs.max(1.0)
        )
    }
}

/// 给单个模块生成评价条目（未知模块返回 None）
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
        return format!("整机性能评级为「{}」。", total_label);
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
        "卓越" => "可满足大型游戏、专业渲染及重度内容创作需求",
        "优秀" => "可满足 1080p/2K 游戏、视频剪辑及多任务编程需求",
        "良好" => "可满足主流网络游戏、单机游戏及日常办公、剪辑需求",
        "主流" => "可满足日常办公、网页浏览、在线课程及轻度剪辑需求",
        "入门" => "适用于日常办公与影音播放",
        _ => "高负载场景性能不足，建议升级硬件",
    };
    let stress_failed = items
        .iter()
        .any(|i| i.name == "STRESS" && i.score <= 0.0);
    let structure = if worst.score >= 1500.0 {
        "各项表现均衡，无明显短板".to_string()
    } else {
        format!(
            "{}表现较为突出，{}相对偏弱",
            zh_name(&best.name),
            zh_name(&worst.name)
        )
    };
    let tail = if stress_failed {
        "；但压力测试未通过，建议先排查稳定性问题"
    } else {
        ""
    };
    format!(
        "整机性能评级为「{}」：{}，{}{}。",
        total_label, structure, usage, tail
    )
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
                    advice.push("CPU：性能偏弱，可满足日常办公需求；视频剪辑、渲染及大型游戏等高负载场景将明显受限，如需求较高，建议优先考虑升级 CPU 或整机。".into());
                }
            }
            "MEMORY" => {
                if it.score < 900.0 {
                    advice.push("内存：请在 BIOS 中确认已开启 XMP/EXPO，并核实是否工作在双通道模式（内存应安装于主板推荐的成对插槽）；内存带宽偏低会直接影响游戏帧率与多任务性能。".into());
                } else if it.score < 1800.0 {
                    advice.push("内存：性能处于主流偏下水平，建议确认 XMP/EXPO 已开启；如有大量网页、剪辑或多任务需求，升级至 32 GB 可获得更充裕的余量。".into());
                }
            }
            "DISK" => {
                if it.score < 1200.0 {
                    advice.push("硬盘：存储性能为当前明显短板。若系统盘仍为机械硬盘或 SATA SSD，更换 NVMe SSD 是性价比最高的升级方案。".into());
                }
            }
            "GPU" => {
                if it.score < 1500.0 {
                    advice.push("显卡：图形性能处于入门水平，运行大型游戏时建议适当降低画质；如以游戏为主要用途，可将显卡列为下次升级重点。".into());
                }
            }
            "STRESS" => {
                if it.score <= 0.0 {
                    advice.push("稳定性：建议先恢复默认频率（关闭超频/降压设置），检查散热条件（清灰、导热硅脂、风道）后重新运行 stress 测试。".into());
                }
            }
            _ => {}
        }
    }
    if advice.is_empty() {
        advice.push("配置整体均衡，未发现明显短板；如需进一步提升，可优先考虑增加内存容量或更换更高性能的 SSD。".into());
    } else if items.iter().all(|i| i.score >= 1500.0) {
        advice.push("整体表现良好，无硬件短板；进一步升级可考虑增加内存容量或更换更高端显卡。".into());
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
    println!("改进建议:");
    for a in &r.advice {
        println!("  - {}", a);
    }
    println!("----------------------------------------------------");
    println!("评分基准：1000 分约相当于 2020 年前后主流四核轻薄本的水平，分数越高代表性能越强。");
    println!("模块分级：S≥8000 卓越 / A≥3000 优秀 / B≥1500 良好 / C≥800 主流 / D≥400 入门 / E<400 待提升；烤机仅判定通过或未通过");
    println!("总评分级：S≥7000 / A≥3500 / B≥1500 / C≥800 / D≥400（总分为加权几何平均，门槛略低于单模块）");
    println!("====================================================");
}
