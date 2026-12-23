use crate::report::Sample;

pub struct ChartSeries<'a> {
    pub name: &'a str,
    pub color: &'a str,
    pub get: fn(&Sample) -> Option<f64>,
    pub scale: f64,
}

fn fmt(v: f64, decimals: usize) -> String {
    if decimals == 0 {
        format!("{:.0}", v)
    } else {
        format!("{:.*}", decimals, v)
    }
}

/// 生成一张 Swift Charts 风格的折线图（内联 SVG，无 JS）。
/// 没有可用数据点时返回 None。
pub fn render(
    title: &str,
    unit: &str,
    samples: &[Sample],
    series: &[ChartSeries],
    decimals: usize,
) -> Option<String> {
    if samples.len() < 2 || series.is_empty() {
        return None;
    }
    let mut all_vals: Vec<f64> = Vec::new();
    for s in series {
        for smp in samples {
            if let Some(v) = (s.get)(smp) {
                let v = v * s.scale;
                if v.is_finite() {
                    all_vals.push(v);
                }
            }
        }
    }
    if all_vals.len() < 2 {
        return None;
    }
    let (mut ymin, mut ymax) = (f64::INFINITY, f64::NEG_INFINITY);
    for v in &all_vals {
        ymin = ymin.min(*v);
        ymax = ymax.max(*v);
    }
    let span = ymax - ymin;
    let pad = if span < 1e-9 { ymax.abs().max(1.0) * 0.1 } else { span * 0.14 };
    let mut lo = ymin - pad;
    let mut hi = ymax + pad;
    if ymin >= 0.0 && lo < 0.0 {
        lo = 0.0;
    }
    if unit == "%" && ymax < 100.0 {
        lo = 0.0;
        hi = (ymax + pad).min(100.0);
    }

    let (w, h) = (760.0f64, 230.0f64);
    let (left, right, top, bottom) = (46.0f64, 14.0f64, 14.0f64, 26.0f64);
    let pw = w - left - right;
    let ph = h - top - bottom;
    let tmax = samples.last().map(|s| s.t).unwrap_or(1.0).max(1e-6);

    let x_of = |t: f64| left + (t / tmax).clamp(0.0, 1.0) * pw;
    let y_of = |v: f64| top + (1.0 - (v - lo) / (hi - lo)) * ph;

    let mut svg = String::new();
    svg.push_str(&format!(
        "<div class=\"chart-block\"><div class=\"chart-head\"><span class=\"chart-title\">{}</span><span class=\"chart-unit\">{}</span></div><div class=\"legend\">",
        title, unit
    ));
    for s in series {
        let vals: Vec<f64> = samples
            .iter()
            .filter_map(|smp| (s.get)(smp).map(|v| v * s.scale))
            .filter(|v| v.is_finite())
            .collect();
        if vals.is_empty() {
            continue;
        }
        let mx = vals.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let last = *vals.last().unwrap();
        svg.push_str(&format!(
            "<span class=\"lg\"><i style=\"background:var({})\"></i>{} <b>最高 {}{}，最新 {}{}</b></span>",
            s.color,
            s.name,
            fmt(mx, decimals),
            unit,
            fmt(last, decimals),
            unit
        ));
    }
    svg.push_str("</div>");

    svg.push_str(&format!(
        "<svg class=\"chart\" viewBox=\"0 0 {} {}\" role=\"img\" aria-label=\"{}\">",
        w, h, title
    ));

    // 网格与 Y 轴标签
    for i in 0..=4 {
        let frac = i as f64 / 4.0;
        let v = lo + (hi - lo) * frac;
        let y = top + ph * (1.0 - frac);
        svg.push_str(&format!(
            "<line class=\"chart-grid\" x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\"/><text class=\"chart-label\" x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"end\">{}</text>",
            left,
            y,
            left + pw,
            y,
            left - 8.0,
            y + 3.5,
            fmt(v, decimals)
        ));
    }
    // X 轴标签
    for frac in [0.0f64, 0.5, 1.0] {
        let t = tmax * frac;
        let x = left + pw * frac;
        let anchor = if frac == 0.0 {
            "start"
        } else if frac >= 1.0 {
            "end"
        } else {
            "middle"
        };
        svg.push_str(&format!(
            "<text class=\"chart-label\" x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"{}\">{} s</text>",
            x,
            h - 8.0,
            anchor,
            fmt(t, 0)
        ));
    }

    // 各序列的折线（遇到 None 断开）
    for s in series {
        let mut segments: Vec<Vec<(f64, f64)>> = Vec::new();
        let mut cur: Vec<(f64, f64)> = Vec::new();
        for smp in samples {
            match (s.get)(smp) {
                Some(raw) => {
                    let v = raw * s.scale;
                    if v.is_finite() {
                        cur.push((x_of(smp.t), y_of(v)));
                    } else if !cur.is_empty() {
                        segments.push(std::mem::take(&mut cur));
                    }
                }
                None => {
                    if !cur.is_empty() {
                        segments.push(std::mem::take(&mut cur));
                    }
                }
            }
        }
        if !cur.is_empty() {
            segments.push(cur);
        }

        let base = top + ph;
        for seg in &segments {
            if seg.len() < 2 {
                continue;
            }
            // 面积
            let mut d = format!("M {:.1} {:.1}", seg[0].0, base);
            for (x, y) in seg {
                d.push_str(&format!(" L {:.1} {:.1}", x, y));
            }
            d.push_str(&format!(" L {:.1} {:.1} Z", seg[seg.len() - 1].0, base));
            svg.push_str(&format!(
                "<path d=\"{}\" fill=\"var({})\" fill-opacity=\"0.10\" stroke=\"none\"/>",
                d, s.color
            ));
            // 折线
            let mut pts = String::new();
            for (x, y) in seg {
                pts.push_str(&format!("{:.1},{:.1} ", x, y));
            }
            svg.push_str(&format!(
                "<polyline points=\"{}\" fill=\"none\" stroke=\"var({})\" stroke-width=\"2.5\" stroke-linecap=\"round\" stroke-linejoin=\"round\"/>",
                pts.trim(), s.color
            ));
        }
        // 末端圆点
        if let Some(seg) = segments.last() {
            if let Some((x, y)) = seg.last() {
                svg.push_str(&format!(
                    "<circle cx=\"{:.1}\" cy=\"{:.1}\" r=\"3.6\" fill=\"var({})\" stroke=\"var(--card)\" stroke-width=\"2\"/>",
                    x, y, s.color
                ));
            }
        }
    }
    svg.push_str("</svg></div>");
    Some(svg)
}
