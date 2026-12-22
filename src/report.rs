use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 压力测试过程中的一个采样点（时间序列，用于画温度/功耗/频率曲线）。
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Sample {
    /// 距压力测试开始的秒数
    pub t: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu_temp_c: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gpu_temp_c: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu_power_w: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gpu_power_w: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu_freq_mhz: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gpu_clock_mhz: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu_usage_pct: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gpu_usage_pct: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gpu_fan_pct: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mem_used_gb: Option<f64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Section {
    pub name: String,
    pub score: f64,
    pub metrics: BTreeMap<String, f64>,
    pub notes: Vec<String>,
    /// 仅压力测试模块会填充：时间序列采样点
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub series: Vec<Sample>,
}

impl Section {
    pub fn new(name: &str) -> Self {
        Section {
            name: name.to_string(),
            score: 0.0,
            metrics: BTreeMap::new(),
            notes: Vec::new(),
            series: Vec::new(),
        }
    }

    pub fn metric(mut self, key: &str, value: f64) -> Self {
        self.metrics.insert(key.to_string(), value);
        self
    }

    pub fn note(mut self, text: impl Into<String>) -> Self {
        self.notes.push(text.into());
        self
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct MachineInfo {
    pub hostname: String,
    pub os: String,
    pub cpu_brand: String,
    pub physical_cores: usize,
    pub logical_cores: usize,
    pub total_memory_gb: f64,
    pub gpu: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Report {
    pub tool: String,
    pub version: String,
    pub generated_at_utc: String,
    pub machine: MachineInfo,
    pub sections: Vec<Section>,
    pub total_score: f64,
    pub scoring_note: String,
    #[serde(default)]
    pub rating: Option<crate::rating::Rating>,
}

impl Report {
    pub fn new(machine: MachineInfo) -> Self {
        Report {
            tool: "rust-bench".to_string(),
            version: env!("CARGO_PKG_VERSION").to_string(),
            generated_at_utc: crate::util::format_unix_utc(crate::util::unix_now() as i64),
            machine,
            sections: Vec::new(),
            total_score: 0.0,
            scoring_note: String::new(),
            rating: None,
        }
    }

    pub fn print_header(&self) {
        println!("== {} {} ==", self.tool, self.version);
        println!("时间: {}", self.generated_at_utc);
        println!(
            "主机: {} | 系统: {}",
            self.machine.hostname, self.machine.os
        );
        println!(
            "CPU: {} | {} 物理核 / {} 逻辑线程 | 内存: {:.1} GB",
            self.machine.cpu_brand,
            self.machine.physical_cores,
            self.machine.logical_cores,
            self.machine.total_memory_gb
        );
        if !self.machine.gpu.is_empty() {
            println!("GPU: {}", self.machine.gpu);
        }
        println!();
    }

    pub fn print_section(sec: &Section) {
        println!("[{}] 得分 {}", sec.name, crate::util::fmt_num(sec.score));
        for (k, v) in &sec.metrics {
            println!("    {:<24} {}", k, crate::util::fmt_num(*v));
        }
        for n in &sec.notes {
            println!("    注: {}", n);
        }
        println!();
    }
}
