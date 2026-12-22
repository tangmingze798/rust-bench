use crate::report::Sample;
use serde::Deserialize;
use std::io::{BufRead, BufReader};
use std::os::raw::{c_int, c_uint, c_void};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use sysinfo::System;

// ---------------------------------------------------------------------------
// NVIDIA NVML（nvml.dll，NVIDIA 显卡驱动自带，普通权限即可读取 GPU 温度/功耗/频率）
// ---------------------------------------------------------------------------

type NvmlTempFn = unsafe extern "C" fn(*mut c_void, c_uint, *mut c_uint) -> c_int;
type NvmlPowerFn = unsafe extern "C" fn(*mut c_void, *mut c_uint) -> c_int;
type NvmlClockFn = unsafe extern "C" fn(*mut c_void, c_uint, *mut c_uint) -> c_int;
type NvmlFanFn = unsafe extern "C" fn(*mut c_void, *mut c_uint) -> c_int;
type NvmlUtilFn = unsafe extern "C" fn(*mut c_void, *mut NvmlUtilization) -> c_int;

#[repr(C)]
#[derive(Default)]
struct NvmlUtilization {
    gpu: c_uint,
    memory: c_uint,
}

const NVML_SUCCESS: c_int = 0;
const NVML_TEMPERATURE_GPU: c_uint = 0;
const NVML_CLOCK_GRAPHICS: c_uint = 0;

struct Nvml {
    _lib: libloading::Library,
    handle: *mut c_void,
    get_temp: NvmlTempFn,
    get_power: Option<NvmlPowerFn>,
    get_clock: Option<NvmlClockFn>,
    get_fan: Option<NvmlFanFn>,
    get_util: Option<NvmlUtilFn>,
}

// 只在压力测试的采样线程里使用
unsafe impl Send for Nvml {}

struct GpuReading {
    temp_c: Option<f64>,
    power_w: Option<f64>,
    clock_mhz: Option<f64>,
    util_pct: Option<f64>,
    fan_pct: Option<f64>,
}

impl Nvml {
    fn open() -> Option<Nvml> {
        if cfg!(not(windows)) {
            return None;
        }
        unsafe {
            let lib = libloading::Library::new("nvml.dll")
                .or_else(|_| libloading::Library::new(r"C:\Windows\System32\nvml.dll"))
                .ok()?;
            let init: libloading::Symbol<unsafe extern "C" fn() -> c_int> = lib
                .get(b"nvmlInit_v2\0")
                .or_else(|_| lib.get(b"nvmlInit\0"))
                .ok()?;
            if init() != NVML_SUCCESS {
                return None;
            }
            let get_count: libloading::Symbol<unsafe extern "C" fn(*mut c_uint) -> c_int> =
                lib.get(b"nvmlDeviceGetCount_v2\0").ok()?;
            let mut count: c_uint = 0;
            if get_count(&mut count) != NVML_SUCCESS || count == 0 {
                return None;
            }
            let get_handle: libloading::Symbol<
                unsafe extern "C" fn(c_uint, *mut *mut c_void) -> c_int,
            > = lib
                .get(b"nvmlDeviceGetHandleByIndex_v2\0")
                .or_else(|_| lib.get(b"nvmlDeviceGetHandleByIndex\0"))
                .ok()?;
            let mut handle: *mut c_void = std::ptr::null_mut();
            if get_handle(0, &mut handle) != NVML_SUCCESS {
                return None;
            }
            let get_temp: NvmlTempFn = {
                let s: libloading::Symbol<NvmlTempFn> =
                    lib.get(b"nvmlDeviceGetTemperature\0").ok()?;
                *s
            };
            let get_power: Option<NvmlPowerFn> = lib
                .get::<NvmlPowerFn>(b"nvmlDeviceGetPowerUsage\0")
                .ok()
                .map(|s| *s);
            let get_clock: Option<NvmlClockFn> = lib
                .get::<NvmlClockFn>(b"nvmlDeviceGetClockInfo\0")
                .ok()
                .map(|s| *s);
            let get_fan: Option<NvmlFanFn> = lib
                .get::<NvmlFanFn>(b"nvmlDeviceGetFanSpeed\0")
                .ok()
                .map(|s| *s);
            let get_util: Option<NvmlUtilFn> = lib
                .get::<NvmlUtilFn>(b"nvmlDeviceGetUtilizationRates\0")
                .ok()
                .map(|s| *s);

            Some(Nvml {
                _lib: lib,
                handle,
                get_temp,
                get_power,
                get_clock,
                get_fan,
                get_util,
            })
        }
    }

    fn read(&self) -> GpuReading {
        let mut r = GpuReading {
            temp_c: None,
            power_w: None,
            clock_mhz: None,
            util_pct: None,
            fan_pct: None,
        };
        unsafe {
            let mut t: c_uint = 0;
            if (self.get_temp)(self.handle, NVML_TEMPERATURE_GPU, &mut t) == NVML_SUCCESS {
                r.temp_c = Some(t as f64);
            }
            if let Some(f) = self.get_power {
                let mut v: c_uint = 0;
                if f(self.handle, &mut v) == NVML_SUCCESS {
                    r.power_w = Some(v as f64 / 1000.0);
                }
            }
            if let Some(f) = self.get_clock {
                let mut v: c_uint = 0;
                if f(self.handle, NVML_CLOCK_GRAPHICS, &mut v) == NVML_SUCCESS {
                    r.clock_mhz = Some(v as f64);
                }
            }
            if let Some(f) = self.get_util {
                let mut u = NvmlUtilization::default();
                if f(self.handle, &mut u) == NVML_SUCCESS {
                    r.util_pct = Some(u.gpu as f64);
                }
            }
            if let Some(f) = self.get_fan {
                let mut v: c_uint = 0;
                if f(self.handle, &mut v) == NVML_SUCCESS {
                    r.fan_pct = Some(v as f64);
                }
            }
        }
        r
    }
}

// ---------------------------------------------------------------------------
// CPU 温度 / 功耗：通过 PowerShell 桥接 LibreHardwareMonitorLib（可选，需管理员）
// ---------------------------------------------------------------------------

const LHM_SCRIPT: &str = r#"param([string]$Dll, [int]$IntervalMs = 1000)
$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
function J($v) { if ($null -eq $v) { 'null' } else { ([double]$v).ToString([System.Globalization.CultureInfo]::InvariantCulture) } }
try {
  Add-Type -Path $Dll
  $c = New-Object LibreHardwareMonitor.Hardware.Computer
  $c.IsCpuEnabled = $true
  $c.IsMotherboardEnabled = $true
  $c.IsGpuEnabled = $true
  $c.Open()
} catch {
  $m = ($_.Exception.Message -replace '"','\"' -replace '\\','/')
  [Console]::Out.WriteLine('{"error":"' + $m + '"}')
  exit 1
}
while ($true) {
  $cpuTemp = $null; $cpuPower = $null
  foreach ($h in $c.Hardware) {
    try { $h.Update() } catch {}
    foreach ($s in $h.Sensors) {
      if ($null -eq $s.Value) { continue }
      $v = [double]$s.Value
      if ([string]$h.HardwareType -eq 'Cpu') {
        if ([string]$s.SensorType -eq 'Temperature') {
          if ($null -eq $cpuTemp) { $cpuTemp = $v }
          if ($s.Name -match 'Package|Tctl|Tdie') { $cpuTemp = $v }
        }
        if ([string]$s.SensorType -eq 'Power' -and $s.Name -match 'Package') { $cpuPower = $v }
      }
    }
  }
  [Console]::Out.WriteLine('{"cpu_temp":' + (J $cpuTemp) + ',"cpu_power":' + (J $cpuPower) + '}')
  [Console]::Out.Flush()
  Start-Sleep -Milliseconds $IntervalMs
}
"#;

#[derive(Deserialize, Default)]
struct LhmLine {
    cpu_temp: Option<f64>,
    cpu_power: Option<f64>,
    error: Option<String>,
}

#[derive(Default)]
struct LhmState {
    cpu_temp: Option<f64>,
    cpu_power: Option<f64>,
    at: Option<Instant>,
    error: Option<String>,
}

struct LhmBridge {
    state: Arc<Mutex<LhmState>>,
    child: Child,
}

impl Drop for LhmBridge {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn find_lhm_dll() -> Option<PathBuf> {
    let mut cands: Vec<PathBuf> = Vec::new();
    if let Some(dir) = std::env::var_os("RUST_BENCH_LHM") {
        cands.push(PathBuf::from(dir));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.parent() {
            cands.push(d.join("vendor").join("lhm").join("LibreHardwareMonitorLib.dll"));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        cands.push(cwd.join("vendor").join("lhm").join("LibreHardwareMonitorLib.dll"));
    }
    cands.into_iter().find(|p| p.exists())
}

fn spawn_lhm(interval_ms: u64, dll: &std::path::Path) -> Option<LhmBridge> {
    let script_path = std::env::temp_dir().join(format!("rust-bench-lhm-{}.ps1", std::process::id()));
    std::fs::write(&script_path, LHM_SCRIPT).ok()?;

    let mut cmd = Command::new("powershell");
    cmd.args([
        "-NoProfile",
        "-NonInteractive",
        "-ExecutionPolicy",
        "Bypass",
        "-File",
    ])
    .arg(&script_path)
    .arg("-Dll")
    .arg(dll)
    .arg("-IntervalMs")
    .arg(interval_ms.to_string())
    .stdin(Stdio::null())
    .stdout(Stdio::piped())
    .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = cmd.spawn().ok()?;
    let stdout = child.stdout.take()?;
    let state = Arc::new(Mutex::new(LhmState::default()));
    let st = state.clone();
    std::thread::spawn(move || {
        let reader = BufReader::new(stdout);
        for line in reader.lines() {
            let Ok(line) = line else { break };
            let Ok(v) = serde_json::from_str::<LhmLine>(&line) else { continue };
            let mut s = st.lock().unwrap();
            if let Some(e) = v.error {
                s.error = Some(e);
                break;
            }
            if v.cpu_temp.is_some() {
                s.cpu_temp = v.cpu_temp;
            }
            if v.cpu_power.is_some() {
                s.cpu_power = v.cpu_power;
            }
            s.at = Some(Instant::now());
        }
    });
    Some(LhmBridge { state, child })
}

// ---------------------------------------------------------------------------
// Sampler
// ---------------------------------------------------------------------------

pub struct Sampler {
    nvml: Option<Nvml>,
    lhm: Option<LhmBridge>,
    sys: System,
    lhm_tried: bool,
}

impl Sampler {
    pub fn new(enable_lhm: bool) -> Self {
        let mut sys = System::new();
        sys.refresh_cpu();
        sys.refresh_memory();
        let nvml = Nvml::open();
        let lhm = if enable_lhm {
            find_lhm_dll().and_then(|dll| spawn_lhm(1000, &dll))
        } else {
            None
        };
        Sampler {
            nvml,
            lhm,
            sys,
            lhm_tried: enable_lhm,
        }
    }

    pub fn sample(&mut self) -> Sample {
        self.sys.refresh_cpu();
        self.sys.refresh_memory();
        let cpus = self.sys.cpus();
        let cpu_usage_pct = if cpus.is_empty() {
            None
        } else {
            Some(cpus.iter().map(|c| c.cpu_usage()).sum::<f32>() as f64 / cpus.len() as f64)
        };
        let cpu_freq_mhz = if cpus.is_empty() {
            None
        } else {
            Some(cpus.iter().map(|c| c.frequency()).sum::<u64>() as f64 / cpus.len() as f64)
        };
        let mem_used_gb = Some(self.sys.used_memory() as f64 / (1024.0 * 1024.0 * 1024.0));

        let (mut cpu_temp_c, mut cpu_power_w) = (None, None);
        if let Some(b) = &self.lhm {
            if let Ok(st) = b.state.lock() {
                if let Some(at) = st.at {
                    if at.elapsed() < Duration::from_secs(6) {
                        cpu_temp_c = st.cpu_temp;
                        cpu_power_w = st.cpu_power;
                    }
                }
            }
        }

        let mut s = Sample {
            cpu_temp_c,
            cpu_power_w,
            cpu_freq_mhz,
            cpu_usage_pct,
            mem_used_gb,
            ..Default::default()
        };
        if let Some(n) = &self.nvml {
            let g = n.read();
            s.gpu_temp_c = g.temp_c;
            s.gpu_power_w = g.power_w;
            s.gpu_clock_mhz = g.clock_mhz;
            s.gpu_usage_pct = g.util_pct;
            s.gpu_fan_pct = g.fan_pct;
        }
        s
    }

    /// 说明当前实际启用的传感器数据源（写给用户看的大白话）。
    pub fn describe(&self) -> Vec<String> {
        let mut v = Vec::new();
        if self.nvml.is_some() {
            v.push("GPU 温度 / 功耗 / 频率 / 占用：NVIDIA NVML（显卡驱动自带，无需管理员）".to_string());
        } else {
            v.push("GPU 温度 / 功耗：未检测到 NVIDIA NVML（AMD / Intel 显卡暂未接入，曲线里会缺这一项）".to_string());
        }
        match &self.lhm {
            Some(b) => {
                let st = b.state.lock().unwrap();
                if let Some(e) = &st.error {
                    v.push(format!(
                        "CPU 温度 / 功耗：LibreHardwareMonitor 启动失败（{}）；通常是没有管理员权限，或 vendor\\lhm 目录缺少依赖 DLL",
                        e
                    ));
                } else if st.at.is_some() {
                    v.push("CPU 温度 / 功耗：LibreHardwareMonitor（PowerShell 桥接）".to_string());
                } else {
                    v.push("CPU 温度 / 功耗：已启动 LibreHardwareMonitor，但尚未读到数据（多半需要管理员权限）".to_string());
                }
            }
            None => {
                if self.lhm_tried {
                    v.push("CPU 温度 / 功耗：未找到 vendor\\lhm\\LibreHardwareMonitorLib.dll，本项未采集（配置方法见 README）".to_string());
                }
            }
        }
        v
    }

    pub fn source_bits(&self) -> (bool, bool) {
        (self.nvml.is_some(), self.lhm.is_some())
    }
}
