# rust-bench

[![License: MIT](https://img.shields.io/badge/license-MIT-0071e3.svg)](LICENSE)
![Rust](https://img.shields.io/badge/Rust-1.100%2B-1d1d1f)
![Platform](https://img.shields.io/badge/Windows%2010%2F11-x64-6e6e73)

**自研的 Rust 电脑性能基准套件**，覆盖 **CPU / 内存 / 磁盘 / GPU / 烤机稳定性 / 监控读数** 六个模块。一条 `rust-bench all` 跑完，得到终端评级卡、JSON 数据和一份自包含 HTML 报告。

- **报告界面有独立的设计语言**：以"测试台铭牌 / 校准记录"为主题 —— 工程图式标题栏（报告字段分栏）、宋体大标题与 DIN 风格读数、深松绿色读数板 + 橙色评级印章、逐行可展开的测试数据台账、深色方格纸绘图区的 4 张时序曲线、带标尺的等级刻度；同时做齐键盘焦点、窄屏布局与减弱动效适配。
- **通俗评分**：不做"只扔数字"，先给等级（S/A/B/C/D/E + 星级）、一句大白话结论和升级建议。
- **温度 / 功耗曲线**：烤机时按秒采样，HTML 里画成温度、功耗、频率、占用率 4 张图，自动判断后段是否降频。
- **示例报告**（下载到本地双击即可打开，无需联网）：[docs/sample-report.html](docs/sample-report.html) · [docs/sample-burnin.html](docs/sample-burnin.html)

> **干净自研声明**：本项目不包含、不复制任何商业基准软件的代码或素材。
> 3DMark、AIDA64、Cinebench、Geekbench、OCCT、FurMark 等为商业或专有授权软件，本项目只参考了它们公开的**测试方法论**（比如"单核/多核渲染类负载""无缓冲顺序读写 + 4K 随机读写""指针追逐测延迟""同种子重复计算比对校验值"这些通用做法），所有负载、着色器、计分公式均为独立实现。
> CrystalDiskMark / CrystalDiskInfo 是 MIT 开源项目，仅作为"无缓冲 I/O 测试"思路的合法参照，未拷贝其代码。

## 下载与安装

- **直接用成品**：到 [Releases](https://github.com/tangmingze798/rust-bench/releases) 下载 `rust-bench-v0.1.0-windows-x64.zip`，解压后直接运行里面的 `rust-bench.exe`（单个文件，无需安装、无需运行库）。未做代码签名，首次运行 Windows SmartScreen 可能提示"未知发布者"，点"更多信息 → 仍要运行"即可；源码全部在本仓库，可自行审计或编译。
- **从源码编译**：见下一节。

## 构建

需要 Rust 工具链（Windows 下 MSVC 或 GNU 均可）：

```bash
git clone https://github.com/tangmingze798/rust-bench.git
cd rust-bench
cargo build --release
# 产物: target\release\rust-bench.exe
```

依赖：`wgpu`（GPU 离屏计算）、`sysinfo`（硬件读数）、`libloading`（加载 NVIDIA `nvml.dll`）、`serde` / `serde_json`（JSON 报告）、`pollster`（阻塞异步）。

> 工具链提示：用 `x86_64-pc-windows-gnu` 工具链编译时，`windows` / `libloading` 等 crate 的 build script 会调用 `dlltool`，而 rustup 白带的 rust-mingw 里只有 dlltool 没有 `as.exe`，会报 `dlltool: CreateProcess`。
> 解决办法二选一：用 MSVC 工具链；或装一份 MinGW-w64 binutils（把其中的 `dlltool.exe`、`as.exe`、`ld.exe` 连同 `libintl-8.dll` / `libzstd.dll` / `zlib1.dll` / `libiconv-2.dll` 放到 `~/.cargo/bin`）。
> 本机已按第二种方法处理（来源：清华镜像的 MSYS2 `mingw-w64-x86_64-binutils` 包 + Git for Windows 的 mingw64 DLL）。

## 用法

```
rust-bench <命令> [选项]

命令:
  cpu       CPU 单核/多核跑分（整数、浮点、哈希三类负载）
  mem       内存带宽与延迟
  disk      磁盘顺序读写 + 4K 随机读写
  gpu       GPU 计算基准（wgpu 离屏 WGSL 计算）
  stress    烤机稳定性测试 + 温度/功耗/频率/占用曲线 [--mode cpu|gpu|mixed] [--seconds N 默认 60] [--interval MS 默认 1000]
  burnin    长时烤机（默认 30 分钟 = 1800 秒），出曲线 + 降频判断 [同 stress]
  monitor   硬件状态读数 [--seconds N 连续采样]
  all       依次跑全部模块并计算总分（默认写 rust-bench-report.json + .html）

选项:
  --seconds N         每个基准模块的测试时长（默认 6 秒）
  --stress-seconds N  all 里压力测试时长（默认 15 秒）
  --dir PATH          磁盘测试目录（默认当前目录）
  --size MB           磁盘测试文件大小（默认 512 MB，最小 16 MB）
  --threads N         磁盘随机读写队列深度 / 线程数（默认 4）
  --mode cpu|gpu|mixed
  --json FILE         输出 JSON 报告（含 series 时间序列采样点）
  --html FILE         生成 HTML 评级报告（all 默认写 rust-bench-report.html；stress/burnin 默认写 rust-bench-stress-report.html / rust-bench-burnin.html）
  --interval MS       烤机采样间隔（默认 1000 ms，范围 250~60000）
```

示例：

```bash
rust-bench all                               # 全套评测，约 1 分钟
rust-bench cpu --seconds 10
rust-bench disk --dir D:\ --size 1024
rust-bench gpu --seconds 8 --json gpu.json
rust-bench stress --mode mixed --seconds 300
rust-bench burnin --mode mixed                  # 30 分钟长时烤机，出温度/功耗曲线
rust-bench burnin --seconds 600 --interval 2000 # 10 分钟，每 2 秒采一次
rust-bench monitor --seconds 30
```

## 各模块做了什么

| 模块 | 负载 | 主要指标 | 计分参考（=1000 分） |
|---|---|---|---|
| CPU | 单线程 & 全线程：splitmix64 整数链、8 路 f64 乘加、8MB 字节哈希 | Mops/s、MFLOP/s、MB/s，单核分/多核分 | 单核 250 Mops / 2500 MFLOP/s / 600 MB/s；多核 1200 / 15000 / 3000 |
| MEMORY | 256 MB 缓冲：读、写、拷贝、16 线程读；64 MB 随机置换指针追逐 | GB/s、ns/次 | 读 12 GB/s、写 10、拷贝 10、多线程读 35、延迟 90 ns |
| DISK | 无缓冲（`FILE_FLAG_NO_BUFFERING`）顺序写/读，4K 随机读/写（QD 可调） | MB/s、IOPS | 顺序读 1500 MB/s、顺序写 1000、随机读 80k IOPS、随机写 40k |
| GPU | WGSL 计算着色器：65536 线程 × 每线程 n 次整数迭代，分批 dispatch，读回校验 | Gops、校验一致性、适配器/后端 | 1000 Gops |
| STRESS | CPU 全线程满载 + GPU 满载（可单测），所有线程同种子比对校验值 | 错误次数、最大 CPU 占用、峰值内存 | 通过 = 1000，有错 = 0（总分减半） |
| MONITOR | sysinfo 读数 | CPU 占用、频率、内存、交换区、进程数、开机时长 | 不计分 |

**总分**：CPU 30% / GPU 30% / 内存 15% / 磁盘 15% 的加权几何平均；压力测试通过不加分，未通过总分 ×0.5。

### 设计说明与边界

- **分数是相对分**：以 2020 年前后主流 4 核轻薄本/主流 DDR4 双通道为 1000 分锚点，适合在同一版本内、同一台机器改配置前后做横向对比，不要和 3DMark/PCMark 等商业分数换算。
- **磁盘**：默认用 `FILE_FLAG_NO_BUFFERING` 绕过系统缓存，真实反映盘速；若目录所在文件系统不支持（如部分网络盘），会自动回退到带缓存 I/O 并在结果里注明。测试用临时文件测完即删。
- **GPU**：通过 wgpu 走 DX12 离屏计算，不需要窗口和显示器；无独显时会退到系统软件适配器（WARP），结果会注明"分数仅供参考"。测的是 **GPU 通用计算吞吐**，不是游戏帧率，所以不要拿它和 3DMark Time Spy 分数直接比。
- **温度 / 功耗采集（2026-12-21 起）**：
  - **GPU**：直接用 NVIDIA 驱动自带的 `nvml.dll`（NVML）读温度、功耗、核心频率、占用、风扇，**普通权限即可**。AMD / Intel 显卡暂未接入（这两家的曲线会缺 GPU 曲线）。
  - **CPU**：需要管理员权限 + LibreHardwareMonitor（底层要读 MSR）。把 LibreHardwareMonitor 的 `LibreHardwareMonitorLib.dll`（及其依赖 DLL，如 `HidSharp.dll` 等）放到 `vendor\lhm\`（可执行文件旁边或当前目录），然后用**管理员身份**运行；也可以用环境变量 `RUST_BENCH_LHM` 指向 DLL 路径。找不到或没权限时，结果里会明确写出"CPU 温度/功耗未采集"，不会乱编数字。
  - 没有温度时仍会记录 **CPU 频率、CPU/GPU 占用、内存占用**（sysinfo + NVML），这些不需要管理员。
- **曲线与降频判断**：烤机时按 `--interval` 采样，写入 JSON 的 `series` 字段；HTML 里画成 4 张图（温度 / 功耗 / 频率 / 占用）。"后段频率变化"取去掉开头 10% 后前 20% 与最后 20% 的均值对比，下降 ≥8% 记为疑似降频；GPU 只统计占用 ≥50% 的满载采样点，避免把初始化阶段误判成降频。
- **压测时长 / mixed 计时**：`all` 默认压力测试 15 秒，只做冒烟；认真验证稳定性请跑 `burnin`（默认 1800 秒）。`mixed` 模式下 GPU 要先编译着色器（CPU 满载时要 5~15 秒），这段时间里 GPU 频率和占用都低；本工具会把采样延长到 GPU 真正跑完，所以曲线覆盖全程，但总时长 ≈ 设定值 + GPU 初始化时间。
- **压力测试的"错误检测"**用校验值比对（同种子同迭代次数必须得到同一结果），能发现计算错误，但不能替代 OCCT/Prime95 那种长时间多负载组合验证。
- **压测时长**：`all` 默认 15 秒烤机只是冒烟，真正验证稳定性用 `burnin`（30 分钟）。

## 通俗评分体系

跑完会输出两样东西：终端里的「跑分评级卡」和 `rust-bench-report.html`（双击用浏览器打开）。核心原则是**先给结论，再给数字**。

**1）总分（只用于 all）**
- 加权几何平均：CPU 30% / 显卡 30% / 内存 15% / 硬盘 15%；烤机通过不加分，不通过总分 ×0.5。
- 总评等级：**S 卓越 ≥7000 ｜ A 优秀 ≥3500 ｜ B 良好 ≥1500 ｜ C 主流 ≥800 ｜ D 入门 ≥400 ｜ E 待提升 <400**。

**2）单模块等级**（1000 分 ≈ 2020 年前后主流 4 核轻薄本）
- **S 卓越 ≥8000 ｜ A 优秀 ≥3000 ｜ B 良好 ≥1500 ｜ C 主流 ≥800 ｜ D 入门 ≥400 ｜ E 待提升 <400**。
- 烤机模块不打星级，只有 **P 通过 / F 未通过**。

**3）每个模块配一句大白话 + 星级 + 改进建议**

| 模块 | 通俗结论怎么来 | 示例 |
|---|---|---|
| CPU | 单核分说日常/游戏响应；多核分说剪辑/渲染/编译 | "单核很强，游戏和日常操作都很跟手；多核很强，视频剪辑、3D 渲染都轻松" |
| 内存 | 多线程读带宽 + 延迟 | "多线程读取 54.9 GB/s，延迟 103 ns；带宽充足，延迟正常" |
| 硬盘 | 顺序读写 + 4K 随机读，自动归类盘型 | "高速 NVMe SSD（PCIe 4.0 级别），开机、加载软件都很利索" |
| 显卡 | 通用计算 Gops 分档（不是游戏帧率） | "中端独显，1080p 主流游戏、轻度剪辑够用" |
| 烤机 | 校验错误次数 | "满载 10 秒没有发现计算错误，短时稳定性通过" |

**4）升级建议自动生成**：哪项低于门槛就给出对应建议（例如内存分 <900 提示开 XMP/EXPO 并检查双通道、硬盘分 <1200 提示换 NVMe、烤机失败提示恢复默认频率查散热）；各项都不低时给"配置均衡"结论。

> 分数是相对分，不能和 3DMark / 鲁大师 / PCMark 的分数直接换算；它只适合同一版本内对比自己的机器或改配置前后。

## HTML 报告的界面设计（测试台铭牌 / 校准记录）

报告是单文件、无外部依赖、无 JavaScript 的静态页面。视觉方向取自硬件测量的真实语汇——工程图纸的标题栏、仪器的数字读数、校准标签上的等级印章、绘图仪的方格记录纸，而不是通用后台卡片模板：

| 元素 | 做法 |
|---|---|
| 配色 | 冷色"搪瓷"底 `#EDF0EE`、墨绿黑文字 `#12201C`、深松绿读数板 `#132C26`、信号橙 `#F2571B`（只用于印章、指针与提示标记）|
| 字体 | 标题用宋体大字号（Songti SC / 华文中宋 / SimSun），正文与数字用 Bahnschrift（DIN 风格）+ 等线；数字全部等宽表格数字 |
| 抬头 | 工程图式标题栏：品牌与目录一行，下方 6 格字段栏（生成时间 / 主机 / 系统 / 处理器 / 显卡 / 内存）以刻度线分隔 |
| 首屏 | 左：宋体两行大标题（整机性能 / 评级为良好）+ 结论与操作；右：深松绿读数板显示超大总分、星级与标尺刻度，右上角压一枚橙色「B 良好」评级印章（唯一入场动效）|
| 分项评级 | 一条横向评级带：每格顶边用等级色标出，格内是模块名、等级字母与得分 |
| 关键测试数据 | 逐行数据台账（非卡片网格）：模块名 / 大号主读数 / 次要读数 / 等级 / 展开符号；点击整行展开完整指标表与说明 |
| 曲线区 | 深色方格纸绘图台：摘要读数带 + 4 张内联 SVG 曲线（温度 / 功耗 / 频率 / 占用率），曲线用笔式配色，图例同时给出最高与最新值 |
| 评分标准 | 带刻度的等级标尺（E–S 分段，橙色指针标出当前总分）+ 双栏说明（基准 / 等级表 / 适用范围 / 测试项目）|
| 响应式与可访问性 | 1040 / 880 / 680px 三档断点；`<details>` 原生折叠、键盘可操作、`:focus-visible` 橙色焦点环、`prefers-reduced-motion` 关闭印章动效 |

设计记录：先用 Apple HIG 风格做过一版；后按 frontend-design 方法论重做为上面这套"测量仪器"语言，并去掉了通用 AI 页面常见的圆角卡片阵列、渐变标题、小标签眉题（eyebrow）与装饰性图标。

## 支持机型与运行条件

| 项目 | 支持范围 | 不支持 / 说明 |
|---|---|---|
| 操作系统 | **Windows 10 / 11 64 位（x86_64）** | 不支持 Windows 7/8、32 位系统、Windows on ARM；Linux/macOS 代码有分支但未测试编译 |
| CPU | 任意 x86_64 处理器（Intel / AMD 均可，无需 AVX） | 32 位或 ARM 处理器跑不了本二进制 |
| 内存 | 建议 ≥4 GB 可用；内存测试会临时申请约 0.6 GB（256 MB 缓冲 ×2 + 64 MB 延迟测试） | 低于 2 GB 可用内存时内存测试可能失败/被系统换页，分数失真 |
| 磁盘 | 任意本地盘（HDD / SATA SSD / NVMe 均可），目标目录需 ≥600 MB 剩余（`--size` 可调小到 16 MB） | 网络盘/移动盘可测，但无缓冲 I/O 可能失败并自动回退到带缓存模式（结果会注明）；无光驱/软驱无关 |
| 显卡 | 任何 DX12 或 Vulkan 可用的独显/核显；完全无 GPU 时自动用 Windows 软件渲染（WARP）跑完，但会标注"仅供参考" | 显卡模块测的是通用计算，不是游戏帧率；老旧仅支持 DX11 的显卡会走 WARP 或 Vulkan（如果驱动有）|
| 笔记本 / 台式机 / 迷你主机 / 一体机 | 均可跑；笔记本建议插电、电源模式选"最佳性能"再测 | 电池模式/省电模式会显著拉低分数；笔记本温度墙会限频，属正常 |
| 虚拟机 | 可跑，但磁盘和显卡分数受虚拟化影响，烤机不反映真实散热 | 建议只看 CPU 单/多核相对值 |

补充：需要系统里有 `vcruntime`？—— wgpu/rustc 生成的可执行文件只依赖系统 DLL，实测 Windows 11 24H2 直接运行；Windows 10 1809 以上应该都可以（rustc 1.100 的最低支持是 Win10）。若在没有 Vulkan 驱动的机器上，wgpu 会优先 DX12 或回退 WARP。

## 目录结构

```
src/
  main.rs     CLI 解析与调度、总分计算、JSON/HTML 输出
  cpu.rs      CPU 跑分
  memory.rs   内存带宽与延迟
  disk.rs     磁盘测试（无缓冲 I/O）
  gpu.rs      GPU 计算基准 + GPU 压力测试（wgpu）
  stress.rs   综合烤机与错误校验
  monitor.rs  sysinfo 读数与机器信息
  report.rs   Report / Section 数据结构与打印
  rating.rs   通俗评分：等级、星级、大白话评价、建议
  html.rs     测量仪器风格 HTML 评级报告（自包含：标题栏 / 读数板 / 数据台账 / 深色曲线区 / 刻度标尺）
  chart.rs    内联 SVG 折线图生成（面积 + 折线 + 末端圆点 + 文字图例）
  sensors.rs  传感器读取：NVIDIA NVML + 可选 LibreHardwareMonitor（脚本桥接）
  util.rs     对齐缓冲、RNG、几何平均、时间格式化
```

## 已知限制 / 后续可加

- CPU 负载没有用 AVX/FMA intrinsics，浮点分更接近"编译器默认代码生成"的水平；
- 没有 GUI，只有命令行输出 + 静态 HTML 报告；
- 温度、功耗：GPU 已有（NVIDIA NVML），**CPU 仍需管理员 + LibreHardwareMonitor**（AMD / Intel 显卡温度也未接入）；风扇转速只有 NVML 的 GPU 百分比，没有 CPU 风扇；
- GPU 测试只有一个整数计算着色器，没有光栅化/光追场景（要测游戏性能请用 3DMark 和游戏自带 benchmark）；
- 没有云端分数排行榜 / "击败全国 xx% 用户"，因为目前没有用户数据库，不编造百分比；
- 结果没做机型数据库比对（比如"同款 8745H 平均 7600 分"）——需要先积累样本。
