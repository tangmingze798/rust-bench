use crate::chart::{render as chart_render, ChartSeries};
use crate::rating::zh_name;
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

fn gvar(g: &str) -> &'static str {
    match g {
        "S" => "var(--g-s)",
        "A" => "var(--g-a)",
        "B" => "var(--g-b)",
        "C" => "var(--g-c)",
        "D" => "var(--g-d)",
        "E" => "var(--g-e)",
        "P" => "var(--g-p)",
        "F" => "var(--g-f)",
        _ => "var(--g-b)",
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
        "read_gbs" => "单线程读取 (GB/s)",
        "write_gbs" => "单线程写入 (GB/s)",
        "copy_gbs" => "拷贝 (GB/s)",
        "read_mt_gbs" => "多线程读取 (GB/s)",
        "latency_ns" => "访问延迟 (ns)",
        "buffer_mb" => "缓冲大小 (MB)",
        "seq_read_mbs" => "顺序读取 (MB/s)",
        "seq_write_mbs" => "顺序写入 (MB/s)",
        "rand_read_iops" => "4K 随机读取 (IOPS)",
        "rand_write_iops" => "4K 随机写入 (IOPS)",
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

fn kv_block(sec: &Section) -> String {
    let mut out = String::new();
    if !sec.metrics.is_empty() {
        out.push_str("<table class=\"kv\">");
        for (k, v) in &sec.metrics {
            out.push_str(&format!(
                "<tr><td>{}</td><td>{}</td></tr>",
                esc(&metric_label(k)),
                esc(&fmt_num(*v))
            ));
        }
        out.push_str("</table>");
    }
    if !sec.notes.is_empty() {
        out.push_str("<ul class=\"notes\">");
        for n in &sec.notes {
            out.push_str(&format!("<li>{}</li>", esc(n)));
        }
        out.push_str("</ul>");
    }
    out
}

fn tape_item(label: &str, value: &str, unit: &str, color: &str) -> String {
    format!(
        "<div class=\"tape-item\"><dt>{}</dt><dd style=\"color:{}\">{}<span class=\"tape-unit\">{}</span></dd></div>",
        esc(label),
        color,
        esc(value),
        esc(unit)
    )
}

fn header_html(report: &Report, has_curves: bool, rated: bool) -> String {
    let m = &report.machine;
    let gpu = if m.gpu.is_empty() {
        "—".to_string()
    } else {
        m.gpu.clone()
    };
    let mut links = String::from("<a href=\"#ledger\">测试数据</a>");
    if has_curves {
        links.push_str("<a href=\"#curves\">温度与功耗</a>");
    }
    if rated {
        links.push_str("<a href=\"#advice\">改进建议</a>");
    }
    links.push_str("<a href=\"#standard\">评分标准</a>");
    format!(
        r##"<header class="sheet"><div class="sheet-top"><a class="brand" href="#top"><svg class="brand-mark" viewBox="0 0 24 24" aria-hidden="true"><rect x="3.5" y="3.5" width="17" height="17" fill="none" stroke="currentColor" stroke-width="2"/><path d="M12 8v8M8 12h8" stroke="currentColor" stroke-width="1.4" fill="none"/></svg><span class="brand-name">rust-bench</span><span class="brand-doc">电脑性能测试报告</span></a><nav class="index" aria-label="报告目录">{}</nav></div><dl class="spec-grid"><div><dt>生成时间</dt><dd>{}</dd></div><div><dt>主机</dt><dd>{}</dd></div><div><dt>系统</dt><dd>{}</dd></div><div><dt>处理器</dt><dd>{}</dd></div><div><dt>显卡</dt><dd>{}</dd></div><div><dt>内存</dt><dd>{:.1} GB，{} 核 {} 线程</dd></div></dl></header>"##,
        links,
        esc(&report.generated_at_utc),
        esc(&m.hostname),
        esc(&m.os),
        esc(&m.cpu_brand),
        esc(&gpu),
        m.total_memory_gb,
        m.physical_cores,
        m.logical_cores
    )
}

fn hero_html(report: &Report, rating_ref: Option<&crate::rating::Rating>, has_curves: bool) -> String {
    match rating_ref {
        Some(r) => {
            let detail = r
                .headline
                .split_once('：')
                .map(|(_, b)| b.trim().to_string())
                .unwrap_or_else(|| r.headline.clone());
            let (btn_href, btn_text) = if has_curves {
                ("#curves", "查看温度与功耗曲线")
            } else {
                ("#ledger", "查看分项测试数据")
            };
            let (link_href, link_text) = if has_curves {
                ("#ledger", "查看测试数据")
            } else {
                ("#standard", "查看评分标准")
            };
            let mut rail = String::new();
            for it in &r.items {
                rail.push_str(&format!(
                    "<div class=\"rail-cell\" style=\"--g:{}\"><span class=\"rail-name\">{}</span><span class=\"rail-line\"><b>{}</b> {}<span class=\"rail-score\">{} 分</span></span></div>",
                    gvar(&it.grade),
                    esc(zh_name(&it.name)),
                    it.grade,
                    esc(&it.label),
                    thousands(it.score)
                ));
            }
            format!(
                r##"<section class="hero"><div class="hero-copy"><h1><span class="h1-line">整机性能</span><span class="h1-line">评级为{}</span></h1><p class="verdict">{}</p><div class="actions"><a class="btn" href="{}">{}</a><a class="tlink" href="{}">{}</a></div></div><div class="readout"><div class="readout-top"><span>综合得分</span></div><div class="digits">{}</div><div class="readout-foot"><span>总分</span><span class="stars" aria-label="评级星级">{}</span></div><div class="ruler" aria-hidden="true"></div><div class="stamp" aria-hidden="true"><span class="stamp-big">{}</span><span class="stamp-text">{}</span></div></div></section><div class="rail" role="list" aria-label="分项评级">%RAIL%</div>"##,
                esc(&r.label),
                esc(&detail),
                btn_href,
                btn_text,
                link_href,
                link_text,
                thousands(r.total_score),
                esc(&r.stars),
                r.grade,
                esc(&r.label)
            )
            .replace("%RAIL%", &rail)
        }
        None => {
            let (name, score) = report
                .sections
                .first()
                .map(|s| (s.name.clone(), s.score))
                .unwrap_or(("MONITOR".to_string(), report.total_score));
            let is_stress = name == "STRESS";
            let (title, big, foot_label) = if is_stress {
                (
                    "烤机稳定性测试".to_string(),
                    if score > 0.0 { "通过".to_string() } else { "未通过".to_string() },
                    "测试结论".to_string(),
                )
            } else {
                (
                    format!("{} 性能测试", zh_name(&name)),
                    thousands(score),
                    "模块得分".to_string(),
                )
            };
            let cn_cls = if big.chars().any(|c| c.is_ascii_digit()) {
                "digits"
            } else {
                "digits digits-cn"
            };
            let verdict = if is_stress {
                "压力测试期间的计算校验结果，以及温度、功耗与频率曲线见下方。"
            } else {
                "以下为本次测试的关键数据、时序曲线与原始读数。"
            };
            let (btn_href, btn_text) = if has_curves {
                ("#curves", "查看温度与功耗曲线")
            } else {
                ("#ledger", "查看测试数据")
            };
            format!(
                r##"<section class="hero"><div class="hero-copy"><h1>{}</h1><p class="verdict">{}</p><div class="actions"><a class="btn" href="{}">{}</a><a class="tlink" href="#standard">查看评分标准</a></div></div><div class="readout"><div class="readout-top"><span>本次测试结果</span><span>单项报告</span></div><div class="{}">{}</div><div class="readout-foot"><span>{}</span></div><div class="ruler" aria-hidden="true"></div></div></section>"##,
                esc(&title),
                verdict,
                btn_href,
                btn_text,
                cn_cls,
                esc(&big),
                foot_label
            )
        }
    }
}

fn known_row(sec: &Section, report: &Report) -> (String, String, String) {
    let m = |k: &str| metric(sec, k);
    match sec.name.as_str() {
        "CPU" => {
            let val = m("multi_score").map(thousands).unwrap_or_else(|| "—".into());
            let single = m("single_score").map(thousands).unwrap_or_else(|| "—".into());
            (
                val,
                "多核分".into(),
                format!(
                    "单核 {} 分，{} 核 {} 线程",
                    single, report.machine.physical_cores, report.machine.logical_cores
                ),
            )
        }
        "MEMORY" => {
            let val = m("read_mt_gbs").map(|v| format!("{:.1}", v)).unwrap_or_else(|| "—".into());
            let sub = format!(
                "访问延迟 {:.0} ns，单线程读取 {:.1} GB/s",
                m("latency_ns").unwrap_or(0.0),
                m("read_gbs").unwrap_or(0.0)
            );
            (val, "GB/s 多线程读取".into(), sub)
        }
        "DISK" => {
            let val = m("seq_read_mbs").map(thousands).unwrap_or_else(|| "—".into());
            let sub = format!(
                "顺序写入 {} MB/s，4K 随机读取 {:.0} IOPS",
                m("seq_write_mbs").map(thousands).unwrap_or_else(|| "—".into()),
                m("rand_read_iops").unwrap_or(0.0)
            );
            (val, "MB/s 顺序读取".into(), sub)
        }
        "GPU" => {
            let val = m("gpu_gops").map(thousands).unwrap_or_else(|| "—".into());
            let dev = if report.machine.gpu.is_empty() {
                "wgpu 离屏计算".to_string()
            } else {
                report.machine.gpu.clone()
            };
            (val, "Gops 通用计算".into(), dev)
        }
        "STRESS" => {
            let temp = m("max_gpu_temp_c")
                .map(|v| ("°C GPU 最高温度", v))
                .or_else(|| m("max_cpu_temp_c").map(|v| ("°C CPU 最高温度", v)));
            if let Some((unit, t)) = temp {
                let mut parts: Vec<String> = Vec::new();
                if let Some(p) = m("max_gpu_power_w").or_else(|| m("max_cpu_power_w")) {
                    parts.push(format!("最高功耗 {} W", short(p)));
                }
                if let Some(d) = m("cpu_freq_drop_pct") {
                    if d >= 8.0 {
                        parts.push(format!("CPU 后段频率下降 {}%", short(d)));
                    }
                }
                if let Some(d) = m("gpu_clock_drop_pct") {
                    if d >= 8.0 {
                        parts.push(format!("GPU 后段频率下降 {}%", short(d)));
                    }
                }
                parts.push(format!(
                    "{} 个采样点",
                    m("samples").map(|v| format!("{:.0}", v)).unwrap_or_else(|| "0".into())
                ));
                (short(t), unit.into(), parts.join("，"))
            } else {
                (
                    if sec.score > 0.0 { "通过".into() } else { "未通过".into() },
                    "测试结论".into(),
                    format!(
                        "{} 个采样点",
                        m("samples").map(|v| format!("{:.0}", v)).unwrap_or_else(|| "0".into())
                    ),
                )
            }
        }
        _ => ("—".into(), String::new(), String::new()),
    }
}

fn ledger_html(report: &Report) -> String {
    let mut rows = String::new();
    for sec in &report.sections {
        let known = matches!(sec.name.as_str(), "CPU" | "MEMORY" | "DISK" | "GPU" | "STRESS");
        if !known {
            continue;
        }
        let item = crate::rating::item_for(sec, &report.machine);
        let (val, unit, sub) = known_row(sec, report);
        let (grade, label, text) = match &item {
            Some(it) => (it.grade.clone(), it.label.clone(), it.text.clone()),
            None => (String::new(), String::new(), String::new()),
        };
        let val_cls = if val.chars().any(|c| c.is_ascii_digit()) {
            "l-val"
        } else {
            "l-val cn"
        };
        let grade_html = if grade.is_empty() {
            String::new()
        } else {
            format!(
                "<span class=\"l-grade\" style=\"color:{}\">{} {}</span>",
                gvar(&grade),
                grade,
                esc(&label)
            )
        };
        rows.push_str(&format!(
            "<details class=\"lrow\"><summary><span class=\"l-tag\">{}</span><span class=\"l-main\"><span class=\"{}\">{}</span>{}</span><span class=\"l-sub\">{}</span>{}<span class=\"l-toggle\" aria-hidden=\"true\"></span></summary><div class=\"l-body\">{}{}</div></details>",
            esc(zh_name(&sec.name)),
            val_cls,
            esc(&val),
            if unit.is_empty() {
                String::new()
            } else {
                format!("<span class=\"l-unit\">{}</span>", esc(&unit))
            },
            esc(&sub),
            grade_html,
            if text.is_empty() {
                String::new()
            } else {
                format!("<p class=\"l-text\">{}</p>", esc(&text))
            },
            kv_block(sec)
        ));
    }
    if rows.is_empty() {
        for sec in &report.sections {
            rows.push_str(&format!(
                "<details class=\"lrow\"><summary><span class=\"l-tag\">{}</span><span class=\"l-main\"><span class=\"l-val\">{}</span><span class=\"l-unit\">分</span></span><span class=\"l-sub\">读数模块</span><span class=\"l-toggle\" aria-hidden=\"true\"></span></summary><div class=\"l-body\"><p class=\"l-text\">该模块仅提供读数，不参与评分。</p>{}</div></details>",
                esc(zh_name(&sec.name)),
                thousands(sec.score),
                kv_block(sec)
            ));
        }
    }
    format!(
        "<section class=\"section\" id=\"ledger\"><div class=\"sec-head\"><h2>关键测试数据</h2><p>每行对应一个测试模块，点击行首可展开完整读数与测试说明。</p></div><div class=\"ledger\">{}</div></section>",
        rows
    )
}

fn plot_band_html(report: &Report) -> Option<String> {
    let sec = report.sections.iter().find(|s| !s.series.is_empty())?;
    let samples = &sec.series;
    let m = |k: &str| metric(sec, k);
    let interval = m("sample_interval_ms").unwrap_or(1000.0);

    let mut tape = String::new();
    if let Some(v) = m("max_cpu_temp_c") {
        let tone = if v >= 95.0 {
            "#FF7043"
        } else if v >= 85.0 {
            "#F5B73B"
        } else {
            ""
        };
        tape.push_str(&tape_item("CPU 最高温度", &short(v), "°C", tone));
    }
    if let Some(v) = m("max_gpu_temp_c") {
        let tone = if v >= 86.0 {
            "#FF7043"
        } else if v >= 78.0 {
            "#F5B73B"
        } else {
            ""
        };
        tape.push_str(&tape_item("GPU 最高温度", &short(v), "°C", tone));
    }
    if let Some(v) = m("max_cpu_power_w") {
        tape.push_str(&tape_item("CPU 最高功耗", &short(v), "W", ""));
    }
    if let Some(v) = m("max_gpu_power_w") {
        tape.push_str(&tape_item("GPU 最高功耗", &short(v), "W", ""));
    }
    for (key, label) in [
        ("cpu_freq_drop_pct", "CPU 后段频率"),
        ("gpu_clock_drop_pct", "GPU 后段频率"),
    ] {
        if let Some(v) = m(key) {
            let (text, unit, tone) = if v >= 8.0 {
                (format!("-{}", short(v)), "%", "#F5B73B")
            } else if v <= -8.0 {
                (format!("+{}", short(-v)), "%", "")
            } else {
                ("持平".to_string(), "", "#8BD86B")
            };
            tape.push_str(&tape_item(label, &text, unit, tone));
        }
    }
    tape.push_str(&tape_item(
        "采样点",
        &format!("{}", samples.len()),
        "个",
        "",
    ));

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

    let mut html = String::new();
    html.push_str("<section class=\"plot-band\" id=\"curves\"><div class=\"wrap\">");
    html.push_str(&format!(
        "<div class=\"plot-head\"><h2>温度与功耗曲线</h2><p>压力测试期间按 {:.0} ms 间隔采样，共 {} 个采样点；横轴为测试开始后的秒数。</p></div>",
        interval,
        samples.len()
    ));
    html.push_str(&format!("<dl class=\"tape\">{}</dl>", tape));
    if charts.is_empty() {
        html.push_str("<p class=\"plot-empty\">本次未采集到可用于绘图的数据（温度、功耗、频率与占用率均为空）。</p>");
    } else {
        html.push_str(&format!("<div class=\"plots\">{}</div>", charts));
    }
    let sensor_notes: Vec<&String> = sec
        .notes
        .iter()
        .filter(|n| {
            n.starts_with("传感器：")
                || n.contains("降频")
                || n.contains("没有读到温度")
                || n.contains("没有采集到")
                || n.contains("初始化")
        })
        .collect();
    if !sensor_notes.is_empty() {
        html.push_str("<ul class=\"plot-notes\">");
        for n in sensor_notes {
            html.push_str(&format!("<li>{}</li>", esc(n)));
        }
        html.push_str("</ul>");
    }
    html.push_str("</div></section>");
    Some(html)
}

fn advice_html(rating_ref: Option<&crate::rating::Rating>) -> String {
    let Some(r) = rating_ref else {
        return String::new();
    };
    if r.items.is_empty() || r.advice.is_empty() {
        return String::new();
    }
    let mut lis = String::new();
    for a in &r.advice {
        lis.push_str(&format!("<li>{}</li>", esc(a)));
    }
    format!(
        "<section class=\"section\" id=\"advice\"><div class=\"sec-head\"><h2>改进建议</h2></div><ul class=\"advice\">{}</ul></section>",
        lis
    )
}

fn standard_html(rating_ref: Option<&crate::rating::Rating>) -> String {
    let mut scale = String::new();
    if let Some(r) = rating_ref {
        let pos = (r.total_score / 8000.0 * 100.0).clamp(1.5, 98.5);
        scale = format!(
            r##"<div class="scale-block"><p class="scale-caption">总评等级刻度：当前总分 {} 分，位于 {}</p><div class="scale" role="img" aria-label="总评等级刻度，当前 {} 分"><div class="scale-bar"><span class="seg s-e" style="flex:400">E</span><span class="seg s-d" style="flex:400">D</span><span class="seg s-c" style="flex:700">C</span><span class="seg s-b" style="flex:2000">B</span><span class="seg s-a" style="flex:3500">A</span><span class="seg s-s" style="flex:1000">S</span></div><span class="pin" style="left:{:.1}%"><b>{}</b></span></div><div class="ticks" aria-hidden="true"><span style="left:0%">0</span><span style="left:5%">400</span><span style="left:10%">800</span><span style="left:18.75%">1500</span><span style="left:43.75%">3500</span><span style="left:87.5%">7000</span><span style="left:100%">8000</span></div></div>"##,
            thousands(r.total_score),
            esc(&format!("{} 区间", r.label)),
            thousands(r.total_score),
            pos,
            thousands(r.total_score)
        );
    }
    format!(
        r##"<section class="section" id="standard"><div class="sec-head"><h2>评分标准</h2></div>{scale}<div class="std-grid"><div class="std-col"><h3>评分基准</h3><p>以 1000 分作为参考基准，约相当于 2020 年前后主流四核轻薄本的水平；分数越高代表性能越强。本分数仅用于同一版本内的纵向对比（同一台机器调整配置前后），不可与 3DMark、PCMark 或鲁大师等商业基准成绩直接换算。</p><p class="formula">总分 = 加权几何平均<br>CPU 30%　显卡 30%　内存 15%　硬盘 15%</p><p>压力测试未通过时总分减半。烤机模块仅判定<strong>通过或未通过</strong>，不评定星级。</p></div><div class="std-col"><h3>等级划分</h3><table class="grades"><thead><tr><th>等级</th><th>单模块</th><th>总评</th></tr></thead><tbody><tr><td><b style="color:var(--g-s)">S 卓越</b></td><td>≥ 8000</td><td>≥ 7000</td></tr><tr><td><b style="color:var(--g-a)">A 优秀</b></td><td>≥ 3000</td><td>≥ 3500</td></tr><tr><td><b style="color:var(--g-b)">B 良好</b></td><td>≥ 1500</td><td>≥ 1500</td></tr><tr><td><b style="color:var(--g-c)">C 主流</b></td><td>≥ 800</td><td>≥ 800</td></tr><tr><td><b style="color:var(--g-d)">D 入门</b></td><td>≥ 400</td><td>≥ 400</td></tr><tr><td><b style="color:var(--g-e)">E 待提升</b></td><td>&lt; 400</td><td>&lt; 400</td></tr></tbody></table><h3>适用范围与说明</h3><ul class="limits"><li>显卡分数衡量通用计算吞吐能力，不代表实际游戏帧率；游戏表现请以 3DMark 或游戏内置基准测试为参考。</li><li>温度与功耗数据：GPU 来自 NVIDIA NVML（无需管理员权限）；CPU 需管理员权限配合 LibreHardwareMonitor。缺少数据时对应曲线留空并注明，系统不做估算。</li><li>短时压力测试仅用于初步验证；如需完整评估稳定性、散热与超频余量，请执行长时烤机 <code>rust-bench burnin</code>（默认 30 分钟）。</li></ul><h3>测试项目</h3><dl class="tests"><dt>CPU</dt><dd>整数混合、浮点乘加与字节哈希三类负载，分单核与全线程计分。</dd><dt>内存</dt><dd>256 MB 缓冲区读写与拷贝、多线程读取，以及 64 MB 随机指针追逐延迟测试。</dd><dt>磁盘</dt><dd>绕过系统缓存（FILE_FLAG_NO_BUFFERING）的顺序读写与 4K 随机读写。</dd><dt>显卡</dt><dd>基于 wgpu 的离屏计算着色器（不依赖窗口），并对输出结果进行校验。</dd></dl></div></div></section>"##,
        scale = scale
    )
}

pub fn render(report: &Report) -> String {
    let rating_ref = report.rating.as_ref();
    let plot = plot_band_html(report);
    let has_curves = plot.is_some();
    let rated = rating_ref.is_some();

    let mut html = String::new();
    html.push_str("<!doctype html>\n<html lang=\"zh-CN\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><meta name=\"color-scheme\" content=\"light\"><title>rust-bench 电脑性能测试报告</title><style>\n");
    html.push_str(CSS);
    html.push_str("\n</style></head><body id=\"top\">");

    html.push_str(&header_html(report, has_curves, rated));
    html.push_str("<main>");
    html.push_str(&hero_html(report, rating_ref, has_curves));
    html.push_str(&ledger_html(report));
    if let Some(p) = &plot {
        html.push_str(p);
    }
    html.push_str(&advice_html(rating_ref));
    html.push_str(&standard_html(rating_ref));
    html.push_str("</main>");

    html.push_str(&format!(
        "<footer class=\"colophon\"><div class=\"wrap\"><p>1. 本报告分数为相对基准分，1000 分约相当于 2020 年前后主流四核轻薄本水平，仅适用于同版本内横向对比。</p><p>2. 温度与功耗数据来自 NVIDIA NVML 及可选的 LibreHardwareMonitor；当缺少相应权限或硬件支持时，对应数据为空，系统不做估算或补全。</p><p>3. {}</p><div class=\"colophon-line\"><span>rust-bench {}　MIT License</span><a href=\"https://github.com/tangmingze798/rust-bench\" rel=\"noopener\">GitHub 仓库</a></div></div></footer>",
        esc(&report.scoring_note),
        env!("CARGO_PKG_VERSION")
    ));

    html.push_str("</body></html>");
    html
}

const CSS: &str = r##"
:root{
  --paper:#EDF0EE; --paper-2:#F7F9F7; --ink:#12201C; --ink-2:#3C4F49; --ink-3:#5F716B;
  --rule:#B7C4BF; --panel:#132C26; --panel-ink:#EEF2EC; --panel-mute:#9FB5AC;
  --signal:#F2571B; --signal-deep:#C43D09;
  --g-s:#6B3FA0; --g-a:#2A4FC9; --g-b:#0C677E; --g-c:#A94E0B; --g-d:#56645F; --g-e:#B3261E; --g-p:#1E7A40; --g-f:#B3261E;
  --font-display:"Songti SC","STZhongsong","STSong","SimSun","Noto Serif CJK SC",serif;
  --font-ui:"Bahnschrift","DengXian","PingFang SC","Microsoft YaHei",sans-serif;
  --font-num:"Bahnschrift","DIN Alternate","Segoe UI",sans-serif;
}
*{box-sizing:border-box}
html{-webkit-text-size-adjust:100%;scroll-behavior:smooth;scroll-padding-top:20px}
body{margin:0;background:var(--paper);color:var(--ink);font-family:var(--font-ui);font-size:15px;line-height:1.72;font-variant-numeric:tabular-nums}
a{color:var(--ink);text-decoration:none}
a:hover{text-decoration:underline;text-underline-offset:3px}
:focus-visible{outline:2px solid var(--signal-deep);outline-offset:3px}
h1,h2,h3,p,dl,dd,dt{margin:0}
code{font-family:var(--font-num);font-size:.92em;background:rgba(18,32,28,.07);padding:1px 6px;border-radius:2px;white-space:nowrap}
.wrap{max-width:1180px;margin:0 auto;padding:0 28px}

/* 报告抬头：工程图标题栏 */
.sheet{max-width:1180px;margin:0 auto;padding:0 28px}
.sheet-top{display:flex;align-items:baseline;justify-content:space-between;gap:18px 28px;flex-wrap:wrap;padding:22px 0 14px}
.brand{display:inline-flex;align-items:center;gap:10px}
.brand-mark{width:19px;height:19px;color:var(--ink);flex:none;align-self:center}
.brand-name{font-family:var(--font-num);font-weight:700;font-size:20px;letter-spacing:-.01em}
.brand-doc{font-family:var(--font-display);font-weight:700;font-size:17px;letter-spacing:.04em}
.index{display:flex;flex-wrap:wrap;gap:4px 22px;font-size:13.5px}
.index a{color:var(--ink-2);border-bottom:1px solid transparent;padding:2px 0}
.index a:hover{color:var(--ink);border-bottom-color:var(--ink);text-decoration:none}
.spec-grid{display:grid;grid-template-columns:repeat(6,minmax(0,1fr));border-top:2px solid var(--ink);border-bottom:1px solid var(--rule)}
.spec-grid>div{padding:10px 14px 12px;border-left:1px solid var(--rule);min-width:0}
.spec-grid>div:first-child{border-left:none;padding-left:0}
.spec-grid dt{font-size:11.5px;color:var(--ink-3);letter-spacing:.03em}
.spec-grid dd{font-size:13px;line-height:1.5;margin-top:2px;overflow-wrap:anywhere}

/* 首屏：评级与读数 */
.hero{max-width:1180px;margin:0 auto;padding:clamp(34px,5vw,68px) 28px 34px;display:grid;grid-template-columns:minmax(0,6.6fr) minmax(280px,4.4fr);gap:clamp(26px,5vw,68px);align-items:end}
.hero h1{font-family:var(--font-display);font-weight:700;font-size:clamp(38px,5.6vw,80px);line-height:1.12;letter-spacing:.01em;margin-bottom:20px}
.h1-line{display:block}
.verdict{font-size:16.5px;line-height:1.85;color:var(--ink-2);max-width:31em}
.actions{display:flex;flex-wrap:wrap;align-items:center;gap:14px 26px;margin-top:28px}
.btn{display:inline-block;background:var(--ink);color:var(--paper-2);font-size:14.5px;line-height:1.2;padding:12px 20px;border-radius:4px;letter-spacing:.01em}
.btn:hover{background:var(--signal-deep);text-decoration:none}
.tlink{font-size:14.5px;color:var(--ink);border-bottom:1px solid var(--ink);padding-bottom:1px}
.tlink:hover{text-decoration:none;color:var(--signal-deep);border-bottom-color:var(--signal-deep)}
.readout{position:relative;background:var(--panel);color:var(--panel-ink);border-radius:5px;padding:22px 24px 18px;min-height:236px;display:flex;flex-direction:column}
.readout-top{display:flex;justify-content:flex-start;gap:12px;font-size:12.5px;color:var(--panel-mute)}
.digits{font-family:var(--font-num);font-weight:700;font-size:clamp(64px,8.2vw,124px);line-height:1;letter-spacing:-.04em;margin:auto 0 6px;color:#F3F5EF}
.digits-cn{font-family:var(--font-display);font-size:clamp(44px,5.4vw,72px);letter-spacing:.06em;line-height:1.15}
.readout-foot{display:flex;align-items:center;gap:12px;font-size:13px;color:var(--panel-mute)}
.stars{color:#F5B73B;font-size:15px;letter-spacing:2px}
.ruler{height:12px;margin-top:12px;border-bottom:1px solid rgba(238,242,236,.5);background:repeating-linear-gradient(90deg,rgba(238,242,236,.45) 0 1px,transparent 1px 10%)}
.stamp{position:absolute;top:-20px;right:-12px;transform:rotate(-5deg);display:flex;align-items:baseline;gap:8px;padding:5px 12px 6px;border:2px solid var(--signal);border-radius:3px;box-shadow:inset 0 0 0 1px var(--signal);background:var(--paper);color:var(--signal-deep);animation:stamp-in .5s cubic-bezier(.2,.9,.25,1.05) both}
.stamp-big{font-family:var(--font-num);font-weight:700;font-size:40px;line-height:1}
.stamp-text{font-family:var(--font-display);font-weight:700;font-size:18px;letter-spacing:.08em}
@keyframes stamp-in{from{opacity:0;transform:rotate(-13deg) scale(1.22)}to{opacity:1;transform:rotate(-5deg) scale(1)}}

/* 分项评级条 */
.rail{max-width:1180px;margin:0 auto;padding:0 28px;display:grid;grid-template-columns:repeat(auto-fit,minmax(168px,1fr));border-top:1px solid var(--ink);border-bottom:1px solid var(--ink)}
.rail-cell{padding:13px 16px 14px 0;border-top:3px solid var(--g);display:flex;flex-direction:column;gap:2px}
.rail-cell+.rail-cell{border-left:1px solid var(--rule);padding-left:16px}
.rail-name{font-size:12.5px;color:var(--ink-3)}
.rail-line{font-size:14px;display:flex;align-items:baseline;gap:6px;flex-wrap:wrap}
.rail-line b{font-family:var(--font-num);font-size:22px;font-weight:700;color:var(--g);line-height:1.1}
.rail-score{font-family:var(--font-num);font-size:14px;color:var(--ink-2);margin-left:auto}

/* 章节标题 */
.section{max-width:1180px;margin:0 auto;padding:clamp(40px,5.5vw,68px) 28px 0}
.sec-head{display:flex;align-items:baseline;justify-content:space-between;gap:10px 24px;flex-wrap:wrap;padding-bottom:12px;border-bottom:2px solid var(--ink)}
h2{font-family:var(--font-display);font-size:clamp(24px,2.8vw,34px);font-weight:700;line-height:1.25;letter-spacing:.02em}
.sec-head p{font-size:13px;color:var(--ink-3)}

/* 数据台账（可展开行） */
.ledger{border-bottom:1px solid var(--rule)}
.lrow{border-bottom:1px solid var(--rule)}
.lrow:last-child{border-bottom:none}
.lrow summary{list-style:none;display:grid;grid-template-columns:88px minmax(0,1.05fr) minmax(0,1.35fr) 86px 18px;align-items:center;gap:14px;padding:18px 6px;cursor:pointer}
.lrow summary::-webkit-details-marker{display:none}
.lrow summary:hover{background:var(--paper-2)}
.l-tag{font-family:var(--font-display);font-size:19px;font-weight:700;letter-spacing:.03em;align-self:start;padding-top:8px}
.l-main{display:flex;align-items:baseline;gap:8px;min-width:0;flex-wrap:wrap}
.l-val{font-family:var(--font-num);font-size:40px;font-weight:700;line-height:1;letter-spacing:-.025em}
.l-val.cn{font-family:var(--font-display);font-size:27px;letter-spacing:.05em}
.l-unit{font-size:12.5px;color:var(--ink-2);white-space:nowrap}
.l-sub{font-size:13px;line-height:1.55;color:var(--ink-2)}
.l-grade{font-size:13.5px;font-weight:600;white-space:nowrap;text-align:right}
.l-toggle{position:relative;width:14px;height:14px;justify-self:end}
.l-toggle::before,.l-toggle::after{content:"";position:absolute;left:1px;right:1px;top:6px;height:1.6px;background:var(--ink)}
.l-toggle::after{transform:rotate(90deg);transition:transform .18s ease}
details[open] .l-toggle::after{transform:rotate(0)}
.l-body{padding:2px 6px 26px 102px}
.l-text{font-size:14.5px;line-height:1.8;color:var(--ink-2);max-width:44em;margin-bottom:12px}
table.kv{width:100%;border-collapse:collapse;font-size:13px}
table.kv td{padding:6px 0;border-bottom:1px solid var(--rule);color:var(--ink-2);vertical-align:top}
table.kv td:last-child{text-align:right;font-family:var(--font-num);color:var(--ink);white-space:nowrap;padding-left:14px;font-size:13.5px}
table.kv tr:last-child td{border-bottom:none}
ul.notes{margin:10px 0 0;padding-left:16px;font-size:12.5px;line-height:1.7;color:var(--ink-3)}
ul.notes li{margin:3px 0}

/* 曲线记录：深色绘图台 */
.plot-band{margin-top:clamp(40px,5.5vw,68px);padding:clamp(36px,4.5vw,56px) 0 34px;background-color:var(--panel);background-image:linear-gradient(rgba(238,242,236,.045) 1px,transparent 1px),linear-gradient(90deg,rgba(238,242,236,.045) 1px,transparent 1px);background-size:28px 28px;color:var(--panel-ink);--card:#132C26;--red:#FF7043;--orange:#F5B73B;--purple:#C7A0FF;--blue:#7FA3FF;--green:#8BD86B;--indigo:#B3A2FF;--teal:#57D6C7;--pink:#FF86B3}
.plot-head{display:flex;align-items:baseline;justify-content:space-between;gap:8px 24px;flex-wrap:wrap;padding-bottom:12px;border-bottom:1px solid rgba(238,242,236,.32)}
.plot-band h2{color:var(--panel-ink)}
.plot-head p{font-size:12.5px;color:var(--panel-mute)}
.tape{display:flex;flex-wrap:wrap;margin:22px 0 4px;border-top:1px solid rgba(238,242,236,.24);border-bottom:1px solid rgba(238,242,236,.24);padding:12px 0}
.tape-item{padding:0 24px;border-left:1px solid rgba(238,242,236,.16);min-width:112px}
.tape-item:first-child{border-left:none;padding-left:0}
.tape-item dt{font-size:11.5px;color:var(--panel-mute)}
.tape-item dd{font-family:var(--font-num);font-size:23px;font-weight:600;line-height:1.3;margin-top:2px;color:var(--panel-ink)}
.tape-unit{font-size:11.5px;font-weight:400;color:var(--panel-mute);margin-left:4px}
.plots{margin-top:8px}
.chart-block{padding:24px 0 16px}
.chart-block+.chart-block{border-top:1px solid rgba(238,242,236,.16)}
.chart-head{display:flex;align-items:baseline;gap:10px}
.chart-title{font-family:var(--font-ui);font-weight:600;font-size:19px;letter-spacing:.02em;color:var(--panel-ink)}
.chart-unit{font-size:12px;color:var(--panel-mute)}
.legend{display:flex;flex-wrap:wrap;gap:5px 22px;margin:7px 0 2px;font-size:12.5px;color:var(--panel-mute)}
.lg{display:inline-flex;align-items:center;gap:7px}
.lg i{width:9px;height:9px;border-radius:50%;display:inline-block}
.lg b{font-family:var(--font-num);font-weight:600;color:var(--panel-ink);margin-left:2px}
svg.chart{width:100%;height:auto;display:block;margin-top:4px}
.chart-grid{stroke:rgba(238,242,236,.15);stroke-width:1}
.chart-label{fill:#9FB5AC;font-size:11px;font-family:var(--font-num)}
.plot-empty{font-size:14px;color:var(--panel-mute);margin:16px 0 0}
.plot-notes{margin:10px 0 0;padding:14px 0 0;border-top:1px solid rgba(238,242,236,.2);list-style:none;font-size:12px;line-height:1.7;color:var(--panel-mute)}
.plot-notes li{padding-left:12px;position:relative;margin:4px 0}
.plot-notes li::before{content:"";position:absolute;left:0;top:.72em;width:4px;height:4px;background:var(--panel-mute)}

/* 建议 */
.advice{list-style:none;margin:6px 0 0;padding:0;border-bottom:1px solid var(--rule)}
.advice li{position:relative;padding:15px 0 15px 24px;border-bottom:1px solid var(--rule);font-size:15px;line-height:1.8}
.advice li:last-child{border-bottom:none}
.advice li::before{content:"";position:absolute;left:2px;top:1.5em;width:8px;height:8px;background:var(--signal)}

/* 评分标准 */
.scale-block{margin-top:22px;padding-bottom:8px}
.scale-caption{font-size:13px;color:var(--ink-2)}
.scale{position:relative;margin-top:34px}
.scale-bar{display:flex;height:28px}
.seg{display:flex;align-items:center;justify-content:center;font-family:var(--font-num);font-size:12px;font-weight:600;color:var(--ink)}
.s-e{background:#D6DFDB;color:var(--ink-2)}
.s-d{background:#BACBC4;color:var(--ink)}
.s-c{background:#95B4AA;color:var(--ink)}
.s-b{background:#5E9386;color:#F3F5EF}
.s-a{background:#2C6E62;color:#F3F5EF}
.s-s{background:var(--panel);color:#F3F5EF}
.pin{position:absolute;top:-24px;bottom:0;width:0;border-left:1.5px solid var(--signal-deep)}
.pin b{position:absolute;top:0;left:0;transform:translateX(-50%);background:var(--signal-deep);color:#F7F9F7;font-family:var(--font-num);font-weight:600;font-size:12.5px;line-height:1;padding:4px 7px;border-radius:2px;white-space:nowrap}
.ticks{position:relative;height:20px;margin-top:5px;font-family:var(--font-num);font-size:11px;color:var(--ink-3)}
.ticks span{position:absolute;transform:translateX(-50%)}
.ticks span:first-child{transform:none}
.ticks span:last-child{transform:translateX(-100%)}
.std-grid{display:grid;grid-template-columns:minmax(0,5fr) minmax(0,7fr);gap:clamp(26px,5vw,64px);margin-top:30px;padding-top:24px;border-top:2px solid var(--ink)}
.std-col h3{font-family:var(--font-display);font-size:19px;font-weight:700;letter-spacing:.02em;margin:26px 0 8px}
.std-col h3:first-child{margin-top:0}
.std-col p{font-size:14.5px;line-height:1.85;color:var(--ink-2);margin:8px 0}
.std-col p strong{color:var(--ink);font-weight:600}
.formula{margin:14px 0;padding:10px 0 10px 16px;border-left:3px solid var(--ink);font-family:var(--font-num);font-size:15.5px;line-height:1.75;color:var(--ink)}
table.grades{width:100%;border-collapse:collapse;font-size:13.5px}
table.grades th{text-align:left;font-size:11.5px;font-weight:500;color:var(--ink-3);padding:0 0 7px;border-bottom:1px solid var(--ink);letter-spacing:.03em}
table.grades td{padding:8px 0;border-bottom:1px solid var(--rule)}
table.grades td:nth-child(2),table.grades td:nth-child(3),table.grades th:nth-child(2),table.grades th:nth-child(3){text-align:right;font-family:var(--font-num);font-size:13.5px}
table.grades b{font-family:var(--font-ui);font-weight:600}
ul.limits{margin:4px 0 0;padding-left:17px;font-size:14px;line-height:1.8;color:var(--ink-2)}
ul.limits li{margin:5px 0}
dl.tests{display:grid;grid-template-columns:auto 1fr;gap:7px 18px;margin-top:4px;font-size:14px;line-height:1.75}
dl.tests dt{font-weight:600;color:var(--ink);white-space:nowrap}
dl.tests dd{color:var(--ink-2)}

/* 页脚 */
.colophon{margin-top:clamp(40px,5.5vw,68px);padding:22px 0 34px;border-top:1px solid var(--rule);font-size:12px;line-height:1.75;color:var(--ink-3)}
.colophon p{margin:0 0 4px}
.colophon-line{display:flex;justify-content:space-between;flex-wrap:wrap;gap:4px 18px;margin-top:14px;padding-top:10px;border-top:1px solid var(--rule)}
.colophon-line a{color:var(--ink-2);border-bottom:1px solid var(--rule)}

/* 响应式 */
@media (max-width:1040px){
  .spec-grid{grid-template-columns:repeat(3,minmax(0,1fr))}
  .spec-grid>div:nth-child(4){border-left:none;padding-left:0}
  .spec-grid>div:nth-child(n+4){border-top:1px solid var(--rule)}
  .lrow summary{grid-template-columns:76px minmax(0,1fr) minmax(0,1fr) 80px 18px;gap:10px}
  .l-body{padding-left:86px}
}
@media (max-width:880px){
  .hero{grid-template-columns:1fr;align-items:start}
  .readout{min-height:190px}
  .digits{font-size:clamp(64px,14vw,104px)}
  .std-grid{grid-template-columns:1fr}
  .stamp{right:8px}
}
@media (max-width:680px){
  .wrap,.sheet,.rail{padding-left:18px;padding-right:18px}
  .hero{padding-left:18px;padding-right:18px}
  .section{padding-left:18px;padding-right:18px}
  .spec-grid{grid-template-columns:repeat(2,minmax(0,1fr))}
  .spec-grid>div:nth-child(3),.spec-grid>div:nth-child(5){border-left:none;padding-left:0}
  .spec-grid>div:nth-child(4){border-left:1px solid var(--rule);padding-left:14px}
  .spec-grid>div:nth-child(n+3){border-top:1px solid var(--rule)}
  .lrow summary{grid-template-columns:64px minmax(0,1fr) 18px;grid-template-areas:"tag main toggle" "tag sub sub" "tag grade grade";row-gap:4px;align-items:start;padding:16px 4px}
  .l-tag{grid-area:tag;padding-top:4px;font-size:17px}
  .l-main{grid-area:main;flex-wrap:nowrap}
  .l-val{font-size:32px}
  .l-sub{grid-area:sub;font-size:12.5px}
  .l-grade{grid-area:grade;text-align:left}
  .l-toggle{grid-area:toggle;margin-top:8px}
  .l-body{padding:2px 4px 22px 4px}
  .tape{padding:8px 0}
  .tape-item{padding:6px 16px;border-left:none;min-width:50%}
  .tape-item:nth-child(odd){padding-left:0}
  .tape-item:nth-child(even){border-left:1px solid rgba(238,242,236,.16)}
  .rail{grid-template-columns:repeat(2,minmax(0,1fr))}
  .rail-cell{padding:11px 12px 12px 0}
  .rail-cell+.rail-cell{border-left:none;padding-left:0}
  .rail-cell:nth-child(even){border-left:1px solid var(--rule);padding-left:12px}
  .digits{font-size:clamp(56px,17vw,88px)}
}
@media (prefers-reduced-motion: reduce){
  html{scroll-behavior:auto}
  .stamp{animation:none}
  .l-toggle::after{transition:none}
}
@media print{
  .plot-band{-webkit-print-color-adjust:exact;print-color-adjust:exact}
  .stamp{animation:none}
}
"##;
