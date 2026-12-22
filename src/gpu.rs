use crate::report::Section;
use std::time::{Duration, Instant};

const SHADER: &str = r#"
struct Params {
    n: u32,
    seed: u32,
    pad0: u32,
    pad1: u32,
}
@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read_write> out: array<u32>;

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {
    var x: u32 = gid.x * 747796405u + params.seed;
    var acc: u32 = 0u;
    let n = params.n;
    for (var i: u32 = 0u; i < n; i = i + 1u) {
        x = x * 1664525u + 1013904223u;
        x = x ^ (x >> 13u);
        x = x * 2246822519u;
        acc = acc + (x ^ (x >> 16u));
    }
    out[gid.x] = acc;
}
"#;

const THREADS: u32 = 64 * 1024;
const WORKGROUPS: u32 = THREADS / 64;
const OPS_PER_ITER: u64 = 6; // mul, add, xor, shift, mul, add

struct GpuCtx {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    params_buf: wgpu::Buffer,
    out_buf: wgpu::Buffer,
    read_buf: wgpu::Buffer,
    bind_group: wgpu::BindGroup,
    name: String,
    backend: String,
    device_type: String,
    driver: String,
    fallback: bool,
}

fn create_ctx() -> Result<GpuCtx, String> {
    pollster::block_on(async {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());

        let mut opts = wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
            ..Default::default()
        };
        let mut fallback = false;
        let adapter = match instance.request_adapter(&opts).await {
            Ok(a) => a,
            Err(_) => {
                opts.force_fallback_adapter = true;
                fallback = true;
                instance
                    .request_adapter(&opts)
                    .await
                    .map_err(|e| format!("无可用 GPU 适配器（含软件回退）: {}", e))?
            }
        };

        let info = adapter.get_info();
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor::default())
            .await
            .map_err(|e| format!("请求 GPU 设备失败: {}", e))?;

        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("rust-bench-gpu"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });

        let bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("rust-bench-bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: false },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("rust-bench-layout"),
            bind_group_layouts: &[Some(&bgl)],
            immediate_size: 0,
        });

        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("rust-bench-pipeline"),
            layout: Some(&layout),
            module: &module,
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        });

        let params_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("params"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let out_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("out"),
            size: (THREADS * 4) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let read_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("read"),
            size: (THREADS * 4) as u64,
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("rust-bench-bg"),
            layout: &bgl,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: params_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: out_buf.as_entire_binding(),
                },
            ],
        });

        Ok(GpuCtx {
            device,
            queue,
            pipeline,
            params_buf,
            out_buf,
            read_buf,
            bind_group,
            name: info.name,
            backend: format!("{:?}", info.backend),
            device_type: format!("{:?}", info.device_type),
            driver: info.driver,
            fallback,
        })
    })
}

fn write_params(ctx: &GpuCtx, n: u32, seed: u32) {
    let mut p = [0u8; 16];
    p[0..4].copy_from_slice(&n.to_le_bytes());
    p[4..8].copy_from_slice(&seed.to_le_bytes());
    ctx.queue.write_buffer(&ctx.params_buf, 0, &p);
}

fn record_dispatch(enc: &mut wgpu::CommandEncoder, ctx: &GpuCtx) {
    let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor {
        label: Some("dispatch"),
        timestamp_writes: None,
    });
    pass.set_pipeline(&ctx.pipeline);
    pass.set_bind_group(0, &ctx.bind_group, &[]);
    pass.dispatch_workgroups(WORKGROUPS, 1, 1);
}

/// 跑一次 dispatch 并把输出读回，返回所有输出之和作为校验值。
fn read_checksum(ctx: &GpuCtx, n: u32, seed: u32) -> Result<u64, String> {
    write_params(ctx, n, seed);
    let mut enc = ctx
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("checksum-enc"),
        });
    record_dispatch(&mut enc, ctx);
    enc.copy_buffer_to_buffer(
        &ctx.out_buf,
        0,
        &ctx.read_buf,
        0,
        (THREADS * 4) as u64,
    );
    ctx.queue.submit(Some(enc.finish()));
    ctx.device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|e| format!("GPU 等待失败: {}", e))?;

    let slice = ctx.read_buf.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    ctx.device
        .poll(wgpu::PollType::wait_indefinitely())
        .map_err(|e| format!("GPU 读回等待失败: {}", e))?;
    let view = slice
        .get_mapped_range()
        .map_err(|e| format!("GPU 缓冲区映射失败: {}", e))?;
    let mut sum = 0u64;
    for c in view.chunks_exact(4) {
        sum = sum.wrapping_add(u32::from_le_bytes([c[0], c[1], c[2], c[3]]) as u64);
    }
    drop(view);
    ctx.read_buf.unmap();
    Ok(sum)
}

pub fn probe_name() -> Option<String> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    pollster::block_on(async {
        let opts = wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        };
        match instance.request_adapter(&opts).await {
            Ok(a) => Some(a.get_info().name),
            Err(_) => None,
        }
    })
}

pub fn run(seconds: u64) -> Section {
    let ctx = match create_ctx() {
        Ok(c) => c,
        Err(e) => return Section::new("GPU").note(format!("GPU 基准不可用: {}", e)),
    };
    let sec = bench(&ctx, seconds);
    sec
}

fn bench(ctx: &GpuCtx, seconds: u64) -> Section {
    let n: u32 = 20_000;
    let seed: u32 = 0x1234_5678;

    // 预热一次
    write_params(ctx, n, seed);
    let mut enc = ctx
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
    record_dispatch(&mut enc, ctx);
    ctx.queue.submit(Some(enc.finish()));
    let _ = ctx.device.poll(wgpu::PollType::wait_indefinitely());

    let c0 = match read_checksum(ctx, n, seed) {
        Ok(v) => v,
        Err(e) => return Section::new("GPU").note(format!("GPU 校验读回失败: {}", e)),
    };

    const BATCH: u64 = 8;
    let dur = Duration::from_secs(seconds.max(1));
    let start = Instant::now();
    let mut batches = 0u64;
    while start.elapsed() < dur {
        write_params(ctx, n, seed);
        let mut enc = ctx
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        for _ in 0..BATCH {
            record_dispatch(&mut enc, ctx);
        }
        ctx.queue.submit(Some(enc.finish()));
        let _ = ctx.device.poll(wgpu::PollType::wait_indefinitely());
        batches += 1;
    }
    let elapsed = start.elapsed().as_secs_f64().max(1e-9);

    let c1 = read_checksum(ctx, n, seed).unwrap_or(0);
    let checksum_ok = c1 == c0;

    let total_ops =
        batches * BATCH * THREADS as u64 * n as u64 * OPS_PER_ITER;
    let gops = total_ops as f64 / elapsed / 1e9;
    // 参考: 1000 G 简单整数运算/秒 => 1000 分
    let score = gops;

    let mut sec = Section::new("GPU");
    sec.score = score;
    sec.metrics.insert("gpu_gops".into(), gops);
    sec.metrics.insert("batches".into(), batches as f64);
    sec.metrics.insert("threads".into(), THREADS as f64);
    sec.metrics.insert("iters_per_thread".into(), n as f64);
    sec.metrics.insert("checksum_ok".into(), if checksum_ok { 1.0 } else { 0.0 });
    sec.metrics.insert("fallback".into(), if ctx.fallback { 1.0 } else { 0.0 });
    sec.notes.push(format!(
        "适配器: {} | 后端: {} | 类型: {}{}",
        ctx.name,
        ctx.backend,
        ctx.device_type,
        if ctx.fallback { " | 软件回退(WARP)分数仅供参考" } else { "" }
    ));
    if !ctx.driver.is_empty() {
        sec.notes.push(format!("驱动: {}", ctx.driver));
    }
    sec.notes.push(format!(
        "wgpu 离屏计算负载（无窗口、不依赖显示器）：每线程 {} 次迭代 × {} 次整数运算；{} 批 × {} 次 dispatch",
        n, OPS_PER_ITER, batches, BATCH
    ));
    if !checksum_ok {
        sec.notes
            .push("警告: 前后校验值不一致，GPU 计算可能出错或驱动异常".to_string());
    }
    sec
}

pub struct GpuStress {
    pub rounds: u64,
    pub mismatches: u64,
    pub device: String,
}

/// GPU 压力测试：反复跑同一负载并周期性读回校验，初始化完成后持续 seconds 秒。
pub fn stress(seconds: u64) -> Result<GpuStress, String> {
    let ctx = create_ctx()?;
    let n: u32 = 40_000;
    let seed: u32 = 0xABCD_1234;
    let expected = read_checksum(&ctx, n, seed)?;
    let deadline = Instant::now() + Duration::from_secs(seconds.max(1));

    let mut rounds = 0u64;
    let mut mismatches = 0u64;
    let mut checked: u64 = 0;

    while Instant::now() < deadline {
        write_params(&ctx, n, seed);
        let mut enc = ctx
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        for _ in 0..4 {
            record_dispatch(&mut enc, &ctx);
        }
        ctx.queue.submit(Some(enc.finish()));
        let _ = ctx.device.poll(wgpu::PollType::wait_indefinitely());
        rounds += 4;

        if rounds - checked >= 200 {
            checked = rounds;
            if let Ok(got) = read_checksum(&ctx, n, seed) {
                if got != expected {
                    mismatches += 1;
                }
            } else {
                mismatches += 1;
            }
        }
    }

    Ok(GpuStress {
        rounds,
        mismatches,
        device: format!("{} [{}]", ctx.name, ctx.backend),
    })
}
