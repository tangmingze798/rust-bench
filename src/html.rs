use crate::chart::{render as chart_render, ChartSeries};
use crate::rating::{zh_name, RatingItem};
use crate::report::{Report, Section};
use crate::util::fmt_num;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn short(v: f64) -> String {
    if !v.is_finite() {
        "—".to_string()
    } else if (v.fract()).abs() < 0.05 {
        format!("{:.0}", v)
    } else {
        format!("{:.1}", v)
    }
}

fn thousands(v: f64) -> String {
    if !v.is_finite() {
        return "—".to_string();
    }
    let neg = v < 0.0;
    let s = format!("{:.0}", v.abs());
    let b = s.as_bytes();
    let mut out = String::new();
    for (i, ch) in b.iter().enumerate() {
        if i > 0 && (b.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(*ch as char);
    }
    if neg {
        format!("-{}", out)
    } else {
        out
    }
}

fn tint_for_grade(g: &str) -> &'static str {
    match g {
        "S" => "var(--purple)",
        "A" => "var(--indigo)",
        "B" => "var(--blue)",
        "C" => "var(--orange)",
        "D" => "var(--gray)",
        "E" => "var(--red)",
        "P" => "var(--green)",
        "F" => "var(--red)",
        _ => "var(--blue)",
    }
}

fn icon(name: &str) -> &'static str {
    match name {
        "CPU" => r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="6" y="6" width="12" height="12" rx="2.6"/><rect x="9.5" y="9.5" width="5" height="5" rx="1"/><path d="M9 2.5v3M15 2.5v3M9 18.5v3M15 18.5v3M2.5 9h3M2.5 15h3M18.5 9h3M18.5 15h3"/></svg>"#,
        "MEMORY" => r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3" y="6" width="18" height="10" rx="2.5"/><path d="M7 16v3.2M11 16v3.2M15 16v3.2M19 16v3.2M7 10.7h2.2M11 10.7h2.2M15 10.7h2.2"/></svg>"#,
        "DISK" => r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="3.5" y="4.5" width="17" height="15" rx="4"/><circle cx="12" cy="12" r="3.2"/><circle cx="12" cy="12" r="0.5" fill="currentColor"/></svg>"#,
        "GPU" => r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="2.5" y="7" width="19" height="10.5" rx="2.6"/><circle cx="9.2" cy="12.2" r="2.9"/><path d="M14.5 10.6h4M14.5 13.8h2.8M6 17.5v2.3M8.5 17.5v2.3"/></svg>"#,
        "STRESS" => r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3c2 3 5 5 5 9a5 5 0 0 1-10 0c0-2 1-3.2 2-4.2.3 1.3 1 2.1 2 2.6-.4-2.6 0-5 1-7.4z"/></svg>"#,
        _ => r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" aria-hidden="true"><circle cx="12" cy="12" r="8"/></svg>"#,
    }
}

fn item_sub(name: &str) -> &'static str {
    match name {
        "CPU" => "处理器",
        "MEMORY" => "内存",
        "DISK" => "硬盘",
        "GPU" => "显卡",
        "STRESS" => "烤机稳定性",
        "MONITOR" => "监控读数",
        _ => "",
    }
}

fn metric_label(k: &str) -> String {
    let s = match k {
        "single_score" => "单核得分",
        "multi_score" => "多核得分",
        "threads" => "逻辑线程数",
        "single_int_mops" => "单核整数 (Mops/s)",
        "single_fp_mflops" => "单核浮点 (MFLOP/s)",
        "single_hash_mbs" => "单核哈希 (MB/s)",
        "multi_int_mops" => "多核整数 (Mops/s)",
        "multi_fp_mflops" => "多核浮点 (MFLOP/s)",
        "multi_hash_mbs" => "多核哈希 (MB/s)",
        "read_gbs" => "单线程读 (GB/s)",
        "write_gbs" => "单线程写 (GB/s)",
        "copy_gbs" => "拷贝 (GB/s)",
        "read_mt_gbs" => "多线程读 (GB/s)",
        "latency_ns" => "访问延迟 (ns)",
        "buffer_mb" => "缓冲大小 (MB)",
        "seq_read_mbs" => "顺序读 (MB/s)",
        "seq_write_mbs" => "顺序写 (MB/s)",
        "rand_read_iops" => "4K 随机读 (IOPS)",
        "rand_write_iops" => "4K 随机写 (IOPS)",
        "queue_depth" => "队列深度",
        "file_mb" => "测试文件 (MB)",
        "gpu_gops" => "GPU 算力 (Gops)",
        "batches" => "批次数",
        "iters_per_thread" => "每线程迭代次数",
        "checksum_ok" => "校验一致 (1=是)",
        "fallback" => "软件回退 WARP (1=是)",
        "seconds" => "时长 (秒)",
        "sample_interval_ms" => "采样间隔 (ms)",
        "samples" => "采样点数",
        "cpu_threads" => "CPU 线程数",
        "cpu_batches" => "CPU 批次数",
        "cpu_errors" => "CPU 校验错误",
        "errors" => "错误总数",
        "gpu_rounds" => "GPU dispatch 次数",
        "gpu_mismatches" => "GPU 校验错误",
        "max_cpu_temp_c" => "CPU 最高温度 (°C)",
        "max_gpu_temp_c" => "GPU 最高温度 (°C)",
        "max_cpu_power_w" => "CPU 最高功耗 (W)",
        "max_gpu_power_w" => "GPU 最高功耗 (W)",
        "max_cpu_pct" => "最高 CPU 占用 (%)",
        "max_mem_gb" => "峰值内存 (GB)",
        "cpu_freq_drop_pct" => "CPU 频率下降 (%)",
        "gpu_clock_drop_pct" => "GPU 频率下降 (%)",
        "avg_cpu_pct" => "平均 CPU 占用 (%)",
        "freq_mhz" => "CPU 频率 (MHz)",
        "mem_used_gb" => "已用内存 (GB)",
        "mem_total_gb" => "内存总量 (GB)",
        "mem_used_max_gb" => "内存峰值 (GB)",
        "swap_used_gb" => "交换区 (GB)",
        "processes" => "进程数",
        "uptime_hours" => "开机时长 (h)",
        other => return other.to_string(),
    };
    s.to_string()
}

fn metric(sec: &Section, key: &str) -> Option<f64> {
    sec.metrics.get(key).copied().filter(|v| v.is_finite())
}

fn metrics_disclosure(sec: Option<&Section>) -> String {
    let Some(s) = sec else {
        return String::new();
    };
    if s.metrics.is_empty() && s.notes.is_empty() {
        return String::new();
    }
    let mut body = String::new();
    if !s.metrics.is_empty() {
        body.push_str("<table class=\"kv\">");
        for (k, v) in &s.metrics {
            body.push_str(&format!(
                "<tr><td>{}</td><td>{}</td></tr>",
                esc(&metric_label(k)),
                esc(&fmt_num(*v))
            ));
        }
        body.push_str("</table>");
    }
    if !s.notes.is_empty() {
        body.push_str("<ul class=\"notes\">");
        for n in &s.notes {
            body.push_str(&format!("<li>{}</li>", esc(n)));
        }
        body.push_str("</ul>");
    }
    format!(
        "<details class=\"disclosure\"><summary><span>查看测试明细</span><span class=\"chev\" aria-hidden=\"true\">›</span></summary><div class=\"disc-body\">{}</div></details>",
        body
    )
}

fn item_card(it: &RatingItem, report: &Report) -> String {
    let sec = report.sections.iter().find(|s| s.name == it.name);
    let tint = tint_for_grade(&it.grade);
    format!(
        "<article class=\"card item\"><div class=\"item-top\"><span class=\"icon\" style=\"--tint:{}\">{}</span><div class=\"item-title\"><h3 class=\"item-name\">{}</h3><div class=\"item-sub\">{}</div></div><span class=\"pill\" style=\"--tint:{}\">{} {}</span></div><div class=\"item-score\">{}<span class=\"unit\">分</span><span class=\"stars\" aria-label=\"星级\">{}</span></div><p class=\"item-text\">{}</p>{}</article>",
        tint,
        icon(&it.name),
        esc(zh_name(&it.name)),
        item_sub(&it.name),
        tint,
        it.grade,
        esc(&it.label),
        thousands(it.score),
        esc(&it.stars),
        esc(&it.text),
        metrics_disclosure(sec)
    )
}

fn stat_tile(label: &str, value: &str, unit: &str, tone: &str) -> String {
    format!(
        "<div class=\"dstat\"><div class=\"dstat-l\">{}</div><div class=\"dstat-v\" style=\"color:{}\">{}<span class=\"dstat-u\">{}</span></div></div>",
        esc(label),
        tone,
        esc(value),
        esc(unit)
    )
}

fn curve_band(report: &Report) -> Option<String> {
    let sec = report.sections.iter().find(|s| !s.series.is_empty())?;
    let samples = &sec.series;
    let m = |k: &str| metric(sec, k);

    let mut html = String::new();
    html.push_str("<section class=\"band dark\" id=\"curves\"><div class=\"band-in\">");
    html.push_str("<p class=\"eyebrow\">稳定性压力测试 · 时序采样</p><h2>温度与功耗曲线</h2>");

    let mut tiles = String::new();
    if let Some(v) = m("max_cpu_temp_c") {
        let tone = if v >= 95.0 {
            "var(--red)"
        } else if v >= 85.0 {
            "var(--orange)"
        } else {
            "var(--text)"
        };
        tiles.push_str(&stat_tile("CPU 最高温度", &short(v), "°C", tone));
    }
    if let Some(v) = m("max_gpu_temp_c") {
        let tone = if v >= 86.0 {
            "var(--red)"
        } else if v >= 78.0 {
            "var(--orange)"
        } else {
            "var(--text)"
        };
        tiles.push_str(&stat_tile("GPU 最高温度", &short(v), "°C", tone));
    }
    if let Some(v) = m("max_cpu_power_w") {
        tiles.push_str(&stat_tile("CPU 最高功耗", &short(v), "W", "var(--text)"));
    }
    if let Some(v) = m("max_gpu_power_w") {
        tiles.push_str(&stat_tile("GPU 最高功耗", &short(v), "W", "var(--text)"));
    }
    for (key, label) in [
        ("cpu_freq_drop_pct", "CPU 后段频率"),
        ("gpu_clock_drop_pct", "GPU 后段频率"),
    ] {
        if let Some(v) = m(key) {
            let (text, tone) = if v >= 8.0 {
                (format!("-{}", short(v)), "var(--orange)")
            } else if v <= -8.0 {
                (format!("+{}", short(-v)), "var(--text)")
            } else {
                ("持平".to_string(), "var(--green)")
            };
            tiles.push_str(&stat_tile(label, &text, "%", tone));
        }
    }
    tiles.push_str(&stat_tile(
        "采样点",
        &format!("{}", samples.len()),
        "个",
        "var(--text)",
    ));
    html.push_str(&format!("<div class=\"dstarts\">{}</div>", tiles));

    let mut charts = String::new();
    let temp_series = [
        ChartSeries { name: "CPU 温度", color: "--red", get: |s| s.cpu_temp_c, scale: 1.0 },
        ChartSeries { name: "GPU 温度", color: "--orange", get: |s| s.gpu_temp_c, scale: 1.0 },
    ];
    if let Some(c) = chart_render("温度", "°C", samples, &temp_series, 0) {
        charts.push_str(&c);
    }
    let power_series = [
        ChartSeries { name: "CPU 功耗", color: "--purple", get: |s| s.cpu_power_w, scale: 1.0 },
        ChartSeries { name: "GPU 功耗", color: "--blue", get: |s| s.gpu_power_w, scale: 1.0 },
    ];
    if let Some(c) = chart_render("功耗", "W", samples, &power_series, 0) {
        charts.push_str(&c);
    }
    let freq_series = [
        ChartSeries { name: "CPU 频率", color: "--green", get: |s| s.cpu_freq_mhz, scale: 0.001 },
        ChartSeries { name: "GPU 频率", color: "--indigo", get: |s| s.gpu_clock_mhz, scale: 0.001 },
    ];
    if let Some(c) = chart_render("频率", "GHz", samples, &freq_series, 1) {
        charts.push_str(&c);
    }
    let usage_series = [
        ChartSeries { name: "CPU 占用", color: "--teal", get: |s| s.cpu_usage_pct, scale: 1.0 },
        ChartSeries { name: "GPU 占用", color: "--pink", get: |s| s.gpu_usage_pct, scale: 1.0 },
    ];
    if let Some(c) = chart_render("占用率", "%", samples, &usage_series, 0) {
        charts.push_str(&c);
    }

    if charts.is_empty() {
        html.push_str("<p class=\"curve-empty\">本次未采集到可用于绘图的数据（温度、功耗、频率与占用率均为空）。</p>");
    } else {
        html.push_str(&format!("<div class=\"charts\">{}</div>", charts));
    }

    let sensor_notes: Vec<&String> = sec
        .notes
        .iter()
        .filter(|n| {
            n.starts_with("传感器：")
                || n.contains("降频")
                || n.contains("没有读到温度")
                || n.contains("没有采集到")
        })
        .collect();
    if !sensor_notes.is_empty() {
        html.push_str("<ul class=\"curve-notes\">");
        for n in sensor_notes {
            html.push_str(&format!("<li>{}</li>", esc(n)));
        }
        html.push_str("</ul>");
    }
    html.push_str("</div></section>");
    Some(html)
}

fn tile_lg(eyebrow: &str, num: &str, unit: &str, sub: &str, class: &str) -> String {
    format!(
        "<div class=\"tile {}\"><div class=\"t-eyebrow\">{}</div><div class=\"t-big\">{}<span class=\"t-unit\">{}</span></div><div class=\"t-sub\">{}</div></div>",
        class,
        esc(eyebrow),
        esc(num),
        esc(unit),
        esc(sub)
    )
}

fn highlights_band(report: &Report) -> String {
    let mut tiles = String::new();
    let sec = |name: &str| report.sections.iter().find(|s| s.name == name);

    let (grade, label) = report
        .rating
        .as_ref()
        .map(|r| (r.grade.clone(), r.label.clone()))
        .unwrap_or_else(|| ("—".to_string(), "单项测试".to_string()));
    let total_sub = if report.rating.is_some() {
        format!(
            "评级 {} {} · 参考基准 1000 分（2020 年前后主流四核轻薄本）",
            grade, label
        )
    } else {
        "单项测试".to_string()
    };
    let full = if report.rating.is_some() { "wide" } else { "full" };
    tiles.push_str(&tile_lg(
        "综合得分",
        &thousands(report.total_score),
        "分",
        &total_sub,
        full,
    ));

    if let Some(s) = sec("CPU") {
        if let (Some(multi), Some(single)) = (metric(s, "multi_score"), metric(s, "single_score")) {
            tiles.push_str(&tile_lg(
                "CPU",
                &thousands(multi),
                "多核分",
                &format!(
                    "单核 {} 分 · {} 核 {} 线程",
                    thousands(single),
                    report.machine.physical_cores,
                    report.machine.logical_cores
                ),
                "wide",
            ));
        }
    }
    if let Some(s) = sec("MEMORY") {
        if let (Some(read), Some(lat)) = (metric(s, "read_mt_gbs"), metric(s, "latency_ns")) {
            tiles.push_str(&tile_lg(
                "内存",
                &format!("{:.1}", read),
                "GB/s",
                &format!("多线程读 · 访问延迟 {:.0} ns", lat),
                "",
            ));
        }
    }
    if let Some(s) = sec("DISK") {
        if let (Some(read), Some(iops)) = (metric(s, "seq_read_mbs"), metric(s, "rand_read_iops")) {
            tiles.push_str(&tile_lg(
                "硬盘",
                &thousands(read),
                "MB/s",
                &format!("顺序读 · 4K 随机读 {:.0} IOPS", iops),
                "",
            ));
        }
    }
    if let Some(s) = sec("GPU") {
        if let Some(g) = metric(s, "gpu_gops") {
            let sub = if report.machine.gpu.is_empty() {
                "wgpu 离屏通用计算".to_string()
            } else {
                report.machine.gpu.clone()
            };
            tiles.push_str(&tile_lg("显卡", &thousands(g), "Gops", &format!("通用计算 · {}", sub), ""));
        }
    }
    if let Some(s) = sec("STRESS") {
        let temp = metric(s, "max_gpu_temp_c").or_else(|| metric(s, "max_cpu_temp_c"));
        let power = metric(s, "max_gpu_power_w").or_else(|| metric(s, "max_cpu_power_w"));
        if let Some(t) = temp {
            let is_gpu = metric(s, "max_gpu_temp_c").is_some();
            let mut sub = format!("{} 个采样点", s.series.len());
            if let Some(p) = power {
                sub = format!("最高功耗 {} W · {}", short(p), sub);
            }
            sub = format!("{}最高温度 · {}", if is_gpu { "GPU " } else { "CPU " }, sub);
            tiles.push_str(&tile_lg("烤机", &short(t), "°C", &sub, ""));
        } else {
            let res = if s.score > 0.0 { "通过" } else { "未通过" };
            tiles.push_str(&tile_lg(
                "烤机",
                res,
                "",
                &format!("{} 个采样点", s.series.len()),
                "",
            ));
        }
    }

    format!(
        "<section class=\"band alt\" id=\"highlights\"><div class=\"band-in\"><p class=\"eyebrow\">核心指标</p><h2>关键测试结果</h2><div class=\"bento\">{}</div></div></section>",
        tiles
    )
}

pub fn render(report: &Report) -> String {
    let machine = &report.machine;
    let rating_ref = report.rating.as_ref();
    let curves = curve_band(report);
    let mut html = String::new();

    html.push_str("<!doctype html>\n<html lang=\"zh-CN\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><meta name=\"color-scheme\" content=\"light\"><title>rust-bench 跑分报告</title><style>\n");
    html.push_str(CSS);
    html.push_str("\n</style></head><body id=\"top\">");

    // 全局导航栏（apple.com 风格：44px 高、毛玻璃、12px 链接）
    html.push_str("<header class=\"gnav\"><div class=\"gnav-in\"><a class=\"gnav-brand\" href=\"#top\"><svg viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.9\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><rect x=\"6\" y=\"6\" width=\"12\" height=\"12\" rx=\"2.6\"/><path d=\"M9 2.5v3M15 2.5v3M9 18.5v3M15 18.5v3M2.5 9h3M2.5 15h3M18.5 9h3M18.5 15h3\"/></svg><span>rust-bench</span></a><nav class=\"gnav-links\" aria-label=\"页面导航\"><a href=\"#highlights\">总览</a><a href=\"#items\">分项测试</a>");
    if curves.is_some() {
        html.push_str("<a href=\"#curves\">曲线</a>");
    }
    if rating_ref.is_some() {
        html.push_str("<a href=\"#advice\">建议</a>");
    }
    html.push_str("<a href=\"#about\">评分</a></nav>");
    match rating_ref {
        Some(r) => html.push_str(&format!(
            "<span class=\"gnav-score\">{} {} · {} 分</span>",
            r.grade,
            r.label,
            thousands(r.total_score)
        )),
        None => html.push_str("<span class=\"gnav-score\">单项测试</span>"),
    }
    html.push_str("</div></header><main>");

    // Hero
    match rating_ref {
        Some(r) => {
            let (btn_href, btn_text) = if curves.is_some() {
                ("#curves", "查看温度与功耗曲线")
            } else {
                ("#items", "查看测试结果")
            };
            html.push_str(&format!(
                "<section class=\"hero\"><p class=\"eyebrow\">rust-bench 性能评估报告 · {}</p><h1>整机性能评级：<span class=\"grad\">{}</span></h1><p class=\"hero-sub\">{}</p><div class=\"heroscore\"><span class=\"hs-num\">{}</span><span class=\"hs-lab\">总分</span><span class=\"hs-stars\">{}</span></div><div class=\"cta\"><a class=\"btn\" href=\"{}\">{}</a><a class=\"tlink\" href=\"#items\">查看分项结果 <span aria-hidden=\"true\">›</span></a></div><div class=\"badges\">",
                esc(&report.generated_at_utc),
                esc(&r.label),
                esc(&r.headline),
                thousands(r.total_score),
                esc(&r.stars),
                btn_href,
                btn_text
            ));
            for it in &r.items {
                html.push_str(&format!(
                    "<a class=\"badge\" href=\"#items\"><i style=\"background:{}\"></i>{} <b>{}</b> {} <span>{}</span></a>",
                    tint_for_grade(&it.grade),
                    zh_name(&it.name),
                    it.grade,
                    esc(&it.label),
                    thousands(it.score)
                ));
            }
            html.push_str("</div></section>");
        }
        None => {
            let (name, score) = report
                .sections
                .first()
                .map(|s| (s.name.clone(), s.score))
                .unwrap_or(("MONITOR".to_string(), report.total_score));
            let (big, is_stress) = if name == "STRESS" {
                (
                    if score > 0.0 { "通过" } else { "未通过" }.to_string(),
                    true,
                )
            } else {
                (format!("{} 分", thousands(score)), false)
            };
            let title = if name == "STRESS" {
                "烤机稳定性测试".to_string()
            } else {
                format!("{} 性能测试", zh_name(&name))
            };
            let (btn_href, btn_text) = if curves.is_some() {
                ("#curves", "查看温度与功耗曲线")
            } else {
                ("#items", "查看测试结果")
            };
            html.push_str(&format!(
                "<section class=\"hero\"><p class=\"eyebrow\">rust-bench 单项测试报告 · {}</p><h1>{}：<span class=\"grad\">{}</span></h1><p class=\"hero-sub\">{}</p><div class=\"cta\"><a class=\"btn\" href=\"{}\">{}</a><a class=\"tlink\" href=\"#items\">查看分项结果 <span aria-hidden=\"true\">›</span></a></div></section>",
                esc(&report.generated_at_utc),
                esc(&title),
                esc(&big),
                esc(if is_stress {
                    "压力测试期间的计算校验结果与温度、功耗曲线见下方。"
                } else {
                    "以下为本次测试的详细结果、时序曲线与原始读数。"
                }),
                btn_href,
                btn_text
            ));
        }
    }

    // 机器信息小字
    html.push_str(&format!(
        "<p class=\"hero-meta\">{} · {} · {} 核 {} 线程 · 内存 {:.1} GB{}</p>",
        esc(&machine.hostname),
        esc(&machine.os),
        machine.physical_cores,
        machine.logical_cores,
        machine.total_memory_gb,
        if machine.gpu.is_empty() {
            String::new()
        } else {
            format!(" · {}", esc(&machine.gpu))
        }
    ));

    // 亮点（bento）
    html.push_str(&highlights_band(report));

    // 分项表现
    html.push_str("<section class=\"band\" id=\"items\"><div class=\"band-in\"><p class=\"eyebrow\">测试模块</p><h2>分项测试结果</h2><div class=\"grid2\">");
    match rating_ref {
        Some(r) => {
            for it in &r.items {
                html.push_str(&item_card(it, report));
            }
        }
        None => {
            for sec in &report.sections {
                if let Some(it) = crate::rating::item_for(sec, &report.machine) {
                    html.push_str(&item_card(&it, report));
                } else {
                    html.push_str(&format!(
                        "<article class=\"card item\"><div class=\"item-top\"><span class=\"icon\" style=\"--tint:var(--blue)\">{}</span><div class=\"item-title\"><h3 class=\"item-name\">{}</h3><div class=\"item-sub\">{}</div></div></div><div class=\"item-score\">{}<span class=\"unit\">分</span></div><p class=\"item-text\">该模块只做读数，不参与评分。</p>{}</article>",
                        icon(&sec.name),
                        esc(zh_name(&sec.name)),
                        item_sub(&sec.name),
                        thousands(sec.score),
                        metrics_disclosure(Some(sec))
                    ));
                }
            }
        }
    }
    html.push_str("</div></div></section>");

    // 曲线（黑底）
    if let Some(c) = &curves {
        html.push_str(c);
    }

    // 建议
    if let Some(r) = rating_ref {
        if !r.items.is_empty() && !r.advice.is_empty() {
            html.push_str("<section class=\"band alt\" id=\"advice\"><div class=\"band-in\"><p class=\"eyebrow\">优化建议</p><h2>改进建议</h2><div class=\"advice-box\">");
            for a in &r.advice {
                html.push_str(&format!(
                    "<div class=\"arow\"><span class=\"aic\"><svg viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\" aria-hidden=\"true\"><path d=\"M5 12.5l4.2 4.2L19 7\"/></svg></span><p>{}</p></div>",
                    esc(a)
                ));
            }
            html.push_str("</div></div></section>");
        }
    }

    // 评分说明
    html.push_str("<section class=\"band\" id=\"about\"><div class=\"band-in\"><p class=\"eyebrow\">评分说明</p><h2>评分标准与结果解读</h2><div class=\"grid2\"><div class=\"card soft\"><h3>评分基准</h3><p>以 1000 分作为参考基准，约相当于 2020 年前后主流四核轻薄本的水平；分数越高代表性能越强。本分数仅用于同一版本内的纵向对比（同一台机器调整配置前后），不可与 3DMark、PCMark 或鲁大师等商业基准成绩直接换算。</p><p>总分采用加权几何平均：CPU 30%、显卡 30%、内存 15%、硬盘 15%；压力测试未通过时总分减半。烤机模块仅判定<strong>通过或未通过</strong>，不评定星级。</p></div><div class=\"card soft\"><h3>等级划分</h3><table class=\"grades\"><thead><tr><th>等级</th><th>单模块</th><th>总评</th></tr></thead><tbody><tr><td><b style=\"color:var(--purple)\">S 卓越</b></td><td>≥ 8000</td><td>≥ 7000</td></tr><tr><td><b style=\"color:var(--indigo)\">A 优秀</b></td><td>≥ 3000</td><td>≥ 3500</td></tr><tr><td><b style=\"color:var(--blue)\">B 良好</b></td><td>≥ 1500</td><td>≥ 1500</td></tr><tr><td><b style=\"color:var(--orange)\">C 主流</b></td><td>≥ 800</td><td>≥ 800</td></tr><tr><td><b style=\"color:var(--gray)\">D 入门</b></td><td>≥ 400</td><td>≥ 400</td></tr><tr><td><b style=\"color:var(--red)\">E 待提升</b></td><td>&lt; 400</td><td>&lt; 400</td></tr></tbody></table></div><div class=\"card soft\"><h3>适用范围与说明</h3><ul class=\"limits\"><li>显卡分数衡量通用计算吞吐能力，不代表实际游戏帧率；游戏表现请以 3DMark 或游戏内置基准测试为参考。</li><li>温度与功耗数据：GPU 来自 NVIDIA NVML（无需管理员权限）；CPU 需管理员权限配合 LibreHardwareMonitor。缺少数据时对应曲线留空并注明，系统不做估算。</li><li>短时压力测试仅用于初步验证；如需完整评估稳定性、散热与超频余量，请执行长时烤机：<code>rust-bench burnin</code>（默认 30 分钟）。</li></ul></div><div class=\"card soft\"><h3>测试项目说明</h3><p>CPU：整数混合、浮点乘加与字节哈希三类负载，分为单核与全线程两项计分。</p><p>内存：256 MB 缓冲区读写与拷贝、多线程读取，以及 64 MB 随机指针追逐延迟测试。</p><p>磁盘：绕过系统缓存（FILE_FLAG_NO_BUFFERING）的顺序读写与 4K 随机读写。</p><p>显卡：基于 wgpu 的离屏计算着色器（不依赖窗口），并对输出结果进行校验。</p></div></div></div></section>");

    // 页脚
    html.push_str(&format!(
        "<footer class=\"gfoot\"><div class=\"gfoot-in\"><p class=\"fn\">1. 本报告分数为相对基准分，1000 分约相当于 2020 年前后主流四核轻薄本水平，仅适用于同版本内横向对比。</p><p class=\"fn\">2. 温度与功耗数据来自 NVIDIA NVML 及可选的 LibreHardwareMonitor；当缺少相应权限或硬件支持时，对应数据为空，系统不做估算或补全。</p><p class=\"fn\">3. {}</p><div class=\"footlinks\"><a href=\"#top\">返回顶部</a><span aria-hidden=\"true\">·</span><a href=\"https://github.com/tangmingze798/rust-bench\" rel=\"noopener\">GitHub 仓库</a><span aria-hidden=\"true\">·</span><span>rust-bench · MIT License</span></div></div></footer>",
        esc(&report.scoring_note)
    ));

    html.push_str("</main></body></html>");
    html
}

const CSS: &str = r#"
:root{
  --bg:#ffffff; --bg-alt:#f5f5f7; --text:#1d1d1f; --text2:#6e6e73; --text3:#86868b;
  --hairline:rgba(0,0,0,.12); --card:#ffffff; --card-soft:#f5f5f7;
  --blue:#0071e3; --link:#0066cc; --red:#ff3b30; --orange:#ff9500; --green:#34c759; --indigo:#5856d6; --purple:#af52de; --teal:#30b0c7; --pink:#ff2d55; --gray:#8e8e93;
}
*{box-sizing:border-box;-webkit-font-smoothing:antialiased;text-rendering:optimizeLegibility}
html{-webkit-text-size-adjust:100%;scroll-behavior:smooth;scroll-padding-top:64px}
body{margin:0;background:var(--bg);color:var(--text);font-family:-apple-system,BlinkMacSystemFont,"SF Pro Display","SF Pro Text","Helvetica Neue","Segoe UI","PingFang SC","Microsoft YaHei",sans-serif;font-size:17px;line-height:1.47;letter-spacing:-.015em}
a{color:var(--link);text-decoration:none}
a:hover{text-decoration:underline}
a:focus-visible,summary:focus-visible,.btn:focus-visible{outline:2px solid var(--blue);outline-offset:3px;border-radius:4px}
h1,h2,h3,p{margin:0}
code{font-family:ui-monospace,"SF Mono",SFMono-Regular,Menlo,Consolas,monospace;font-size:.86em;background:rgba(0,0,0,.06);padding:1px 6px;border-radius:6px}

/* 全局导航：44px、半透明毛玻璃、12px */
.gnav{position:sticky;top:0;z-index:50;height:44px;background:rgba(251,251,253,.8);backdrop-filter:saturate(180%) blur(20px);-webkit-backdrop-filter:saturate(180%) blur(20px);border-bottom:.5px solid rgba(0,0,0,.16)}
.gnav-in{max-width:1024px;height:100%;margin:0 auto;padding:0 22px;display:flex;align-items:center;gap:28px}
.gnav-brand{display:inline-flex;align-items:center;gap:6px;color:rgba(0,0,0,.8);font-size:15px;font-weight:600;letter-spacing:-.02em}
.gnav-brand svg{width:18px;height:18px}
.gnav-brand:hover{text-decoration:none;color:#000}
.gnav-links{flex:1;display:flex;gap:32px;justify-content:center;overflow:hidden}
.gnav-links a{color:rgba(0,0,0,.8);font-size:12px;font-weight:400;letter-spacing:-.01em;white-space:nowrap}
.gnav-links a:hover{color:#000;text-decoration:none}
.gnav-score{font-size:12px;font-weight:500;color:var(--text);white-space:nowrap}

/* 基础区块 */
.band{padding:clamp(56px,8vw,104px) 0}
.band.alt{background:var(--bg-alt)}
.band.dark{background:#000;color:#f5f5f7;--text:#f5f5f7;--text2:#a1a1a6;--text3:#86868b;--hairline:rgba(255,255,255,.16);--card:#000;--blue:#2997ff;--link:#2997ff;--red:#ff453a;--orange:#ff9f0a;--green:#30d158;--indigo:#7d7aff;--purple:#bf5af2;--teal:#40c8e0;--pink:#ff375f}
.band-in{max-width:1024px;margin:0 auto;padding:0 22px}
.eyebrow{font-size:17px;font-weight:600;color:var(--text2);letter-spacing:-.01em;margin-bottom:6px}
.band.dark .eyebrow{color:#86868b}
h2{font-size:clamp(32px,4.6vw,56px);line-height:1.07;font-weight:700;letter-spacing:-.028em;color:var(--text)}

/* Hero */
.hero{max-width:1024px;margin:0 auto;padding:clamp(48px,7vw,88px) 22px 22px;text-align:center}
.hero .eyebrow{margin-bottom:12px}
.hero h1{font-size:clamp(40px,6.6vw,78px);line-height:1.05;font-weight:700;letter-spacing:-.032em}
.grad{background:linear-gradient(90deg,#0071e3 0%,#2997ff 45%,#8e5bff 100%);-webkit-background-clip:text;background-clip:text;color:transparent}
.grad-dark{background:linear-gradient(90deg,#2997ff 0%,#8e5bff 55%,#ff375f 100%);-webkit-background-clip:text;background-clip:text;color:transparent}
.hero-sub{font-size:clamp(19px,2.3vw,26px);line-height:1.32;color:var(--text2);max-width:760px;margin:16px auto 0;letter-spacing:-.02em;font-weight:400}
.heroscore{margin:26px auto 0;display:inline-flex;align-items:baseline;gap:10px}
.hs-num{font-size:clamp(52px,8vw,88px);font-weight:700;letter-spacing:-.04em;line-height:1;font-variant-numeric:tabular-nums}
.hs-lab{font-size:19px;color:var(--text2);font-weight:500}
.hs-stars{color:var(--orange);font-size:19px;letter-spacing:2px;margin-left:4px}
.cta{display:flex;justify-content:center;align-items:center;flex-wrap:wrap;gap:22px;margin-top:30px}
.btn{display:inline-block;background:#0071e3;color:#fff;font-size:17px;line-height:1.2;padding:12px 24px;border-radius:980px;letter-spacing:-.01em;font-weight:400}
.btn:hover{background:#0077ed;text-decoration:none}
.tlink{font-size:17px;color:#0066cc}
.tlink span{margin-left:2px}
.badges{display:flex;flex-wrap:wrap;justify-content:center;gap:8px;margin-top:30px}
.badge{display:inline-flex;align-items:center;gap:7px;font-size:13px;font-weight:400;color:var(--text);background:var(--bg-alt);padding:7px 14px;border-radius:980px;letter-spacing:-.01em;font-variant-numeric:tabular-nums}
.badge:hover{text-decoration:none;background:#e8e8ed}
.badge i{width:8px;height:8px;border-radius:50%;display:inline-block}
.badge b{font-weight:600}
.badge span{color:var(--text2)}
.hero-meta{max-width:1024px;margin:26px auto 0;padding:0 22px;text-align:center;font-size:12px;color:var(--text3);line-height:1.5}

/* 亮点 bento */
.bento{display:grid;grid-template-columns:repeat(12,1fr);gap:12px;margin-top:28px}
.tile{grid-column:span 3;background:var(--card);border-radius:28px;padding:28px;min-height:180px;display:flex;flex-direction:column}
.tile.wide{grid-column:span 6}
.tile.full{grid-column:span 12}
.t-eyebrow{font-size:14px;font-weight:600;color:var(--text2);letter-spacing:-.01em}
.t-big{font-size:clamp(34px,4.6vw,56px);font-weight:700;letter-spacing:-.032em;line-height:1.08;margin-top:auto;padding-top:18px;font-variant-numeric:tabular-nums;overflow-wrap:anywhere}
.tile.wide .t-big,.tile.full .t-big{font-size:clamp(44px,6vw,72px)}
.t-unit{font-size:17px;font-weight:400;color:var(--text2);letter-spacing:-.01em;margin-left:6px}
.t-sub{font-size:14px;color:var(--text2);margin-top:8px;line-height:1.4}

/* 分项卡片 */
.grid2{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:16px;margin-top:28px}
.card{background:var(--bg-alt);border-radius:28px;padding:30px}
.card.soft{background:var(--bg-alt)}
.band.alt .card{background:var(--bg)}
.item{display:flex;flex-direction:column}
.item-top{display:flex;align-items:center;gap:12px}
.icon{width:44px;height:44px;flex:none;border-radius:50%;display:flex;align-items:center;justify-content:center;color:var(--tint);background:color-mix(in srgb,var(--tint) 14%,transparent)}
.icon svg{width:24px;height:24px}
.item-title{flex:1;min-width:0}
.item-name{font-size:21px;font-weight:600;letter-spacing:-.02em;line-height:1.2}
.item-sub{font-size:12px;color:var(--text2);margin-top:2px}
.pill{font-size:12px;font-weight:600;color:var(--tint);background:color-mix(in srgb,var(--tint) 14%,transparent);padding:5px 11px;border-radius:980px;white-space:nowrap}
.item-score{font-size:clamp(44px,4.6vw,56px);font-weight:700;letter-spacing:-.032em;line-height:1.05;margin-top:22px;font-variant-numeric:tabular-nums;display:flex;align-items:baseline;gap:4px}
.item-score .unit{font-size:17px;font-weight:400;color:var(--text2);margin-left:2px;letter-spacing:-.01em}
.item-score .stars{font-size:15px;color:var(--orange);letter-spacing:1.5px;margin-left:8px}
.item-text{font-size:17px;color:var(--text2);margin-top:10px;letter-spacing:-.015em}
.disclosure{margin-top:22px;border-top:1px solid var(--hairline);padding-top:14px}
.disclosure summary{list-style:none;display:flex;justify-content:space-between;align-items:center;font-size:17px;color:var(--link);cursor:pointer;min-height:28px}
.disclosure summary::-webkit-details-marker{display:none}
.disclosure summary:hover{text-decoration:underline}
.chev{font-size:22px;line-height:1;color:var(--text2);transition:transform .2s ease;font-weight:400}
details[open] .chev{transform:rotate(90deg)}
.disc-body{margin-top:12px}
table.kv{width:100%;border-collapse:collapse;font-size:14px}
table.kv td{padding:7px 0;border-bottom:1px solid var(--hairline);color:var(--text2);vertical-align:top}
table.kv td:last-child{text-align:right;color:var(--text);font-variant-numeric:tabular-nums;white-space:nowrap;padding-left:14px;font-weight:500}
table.kv tr:last-child td{border-bottom:none}
ul.notes{margin:10px 0 0;padding-left:18px;font-size:12px;color:var(--text2);line-height:1.5}
ul.notes li{margin:4px 0}

/* 曲线（黑底） */
.dark .band-in{padding-top:0;padding-bottom:0}
.dark h2{margin-bottom:26px}
.dstarts{display:grid;grid-template-columns:repeat(auto-fit,minmax(132px,1fr));gap:12px}
.dstat{background:#1d1d1f;border-radius:20px;padding:16px 18px}
.dstat-l{font-size:12px;color:#a1a1a6;font-weight:500}
.dstat-v{font-size:28px;font-weight:700;letter-spacing:-.025em;margin-top:4px;font-variant-numeric:tabular-nums;line-height:1.15}
.dstat-u{font-size:13px;font-weight:400;color:#86868b;margin-left:4px;letter-spacing:-.01em}
.charts{display:block;margin-top:14px}
.chart-block{padding:26px 0 22px}
.chart-block + .chart-block{border-top:1px solid rgba(255,255,255,.14)}
.chart-head{display:flex;align-items:baseline;gap:10px}
.chart-title{font-size:24px;font-weight:600;letter-spacing:-.022em;color:#f5f5f7}
.chart-unit{font-size:14px;color:#86868b}
.legend{display:flex;flex-wrap:wrap;gap:6px 22px;margin:8px 0 6px;font-size:14px;color:#a1a1a6}
.lg{display:inline-flex;align-items:center;gap:8px}
.lg i{width:10px;height:10px;border-radius:50%;display:inline-block}
.lg b{font-weight:500;color:#f5f5f7;font-variant-numeric:tabular-nums;margin-left:3px}
svg.chart{width:100%;height:auto;display:block;margin-top:4px}
.chart-grid{stroke:rgba(255,255,255,.14);stroke-width:1}
.chart-label{fill:#86868b;font-size:11.5px;font-family:-apple-system,BlinkMacSystemFont,"SF Pro Text","Segoe UI",sans-serif}
.curve-empty{font-size:17px;color:#a1a1a6;margin:18px 0 0}
.curve-notes{margin:8px 0 0;padding:16px 0 0;border-top:1px solid rgba(255,255,255,.14);list-style:none;font-size:12px;color:#86868b;line-height:1.6}
.curve-notes li{margin:5px 0;padding-left:12px;position:relative}
.curve-notes li:before{content:"";position:absolute;left:0;top:7px;width:4px;height:4px;border-radius:50%;background:#6e6e73}

/* 建议 */
.advice-box{background:var(--bg);border-radius:28px;padding:6px 30px;margin-top:28px}
.arow{display:flex;gap:14px;align-items:flex-start;padding:20px 0;border-bottom:1px solid var(--hairline)}
.arow:last-child{border-bottom:none}
.aic{width:26px;height:26px;flex:none;border-radius:50%;display:flex;align-items:center;justify-content:center;color:var(--blue);background:color-mix(in srgb,var(--blue) 13%,transparent);margin-top:1px}
.aic svg{width:15px;height:15px}
.arow p{font-size:17px;line-height:1.47;color:var(--text)}

/* 评分说明 */
.card.soft h3{font-size:21px;font-weight:600;letter-spacing:-.02em;margin-bottom:12px}
.card.soft p{font-size:15px;color:var(--text2);margin:8px 0;line-height:1.5}
.card.soft p strong{color:var(--text);font-weight:600}
table.grades{width:100%;border-collapse:collapse;font-size:14px;margin-top:4px}
table.grades th{text-align:left;font-weight:500;color:var(--text3);font-size:12px;padding:0 0 8px;border-bottom:1px solid var(--hairline)}
table.grades td{padding:8px 0;border-bottom:1px solid var(--hairline);font-variant-numeric:tabular-nums}
table.grades td:nth-child(2),table.grades td:nth-child(3),table.grades th:nth-child(2),table.grades th:nth-child(3){text-align:right}
table.grades tr:last-child td{border-bottom:none}
table.grades b{font-weight:600}
ul.limits{margin:4px 0 0;padding-left:18px;font-size:14px;color:var(--text2);line-height:1.55}
ul.limits li{margin:7px 0}

/* 页脚 */
.gfoot{background:var(--bg-alt);color:var(--text3);font-size:12px;line-height:1.6;padding:24px 0 36px}
.gfoot-in{max-width:1024px;margin:0 auto;padding:0 22px}
.fn{margin:0 0 6px}
.footlinks{margin-top:14px;display:flex;flex-wrap:wrap;align-items:center;gap:8px 12px}
.footlinks a{color:var(--text3)}
.footlinks span{color:var(--text3)}

/* 响应式 */
@media (max-width:1000px){
  .tile{grid-column:span 6}
  .tile.wide{grid-column:span 6}
  .tile.full{grid-column:span 12}
  .gnav-links{gap:22px}
}
@media (max-width:734px){
  .gnav-in{gap:14px}
  .gnav-links{display:none}
  .gnav-brand{flex:1}
  .tile,.tile.wide,.tile.full{grid-column:span 12}
  .tile{min-height:0;border-radius:24px;padding:24px}
  .grid2{grid-template-columns:1fr}
  .card{border-radius:24px;padding:24px}
  .advice-box{padding:2px 22px;border-radius:24px}
  .band.dark h2{margin-bottom:20px}
  .chart-title{font-size:21px}
  .hero{padding-top:56px}
}
@media (prefers-reduced-motion: reduce){
  html{scroll-behavior:auto}
  .chev{transition:none}
}
"#;
