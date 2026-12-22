use crate::report::Section;
use crate::util::{geo_mean, mix64, Rng};
use std::time::{Duration, Instant};

const BUF_BYTES: usize = 256 << 20; // 256 MB，超过绝大多数桌面 CPU 的 L3
const LAT_ENTRIES: usize = 8 << 20; // 8M 个 u64 = 64 MB，测主存访问延迟

fn timed<F: FnMut() -> u64>(ms: u64, mut f: F) -> (u64, f64) {
    let dur = Duration::from_millis(ms);
    let start = Instant::now();
    let mut passes = 0u64;
    let mut acc = 0u64;
    loop {
        acc ^= std::hint::black_box(f());
        passes += 1;
        if start.elapsed() >= dur {
            break;
        }
    }
    std::hint::black_box(acc);
    (passes, start.elapsed().as_secs_f64().max(1e-9))
}

pub fn run(seconds: u64) -> Section {
    let ms = (seconds * 1000 / 4).max(150);
    let n = BUF_BYTES / 8;

    let mut buf = vec![0u64; n];
    for (i, x) in buf.iter_mut().enumerate() {
        *x = mix64(i as u64 ^ 0xABCD_EF01);
    }
    let mut dst = vec![0u64; n];

    // 单线程读
    let (passes, secs) = timed(ms, || {
        let mut s = 0u64;
        for &v in buf.iter() {
            s = s.wrapping_add(v);
        }
        s
    });
    let read_gbs = passes as f64 * BUF_BYTES as f64 / secs / 1e9;

    // 单线程写
    let (passes, secs) = timed(ms, || {
        let mut v = 0x9E37_79B9_7F4A_7C15u64;
        for x in buf.iter_mut() {
            v = v.wrapping_add(0x9E37_79B9_7F4A_7C15);
            *x = v;
        }
        v
    });
    let write_gbs = passes as f64 * BUF_BYTES as f64 / secs / 1e9;

    // 单线程拷贝（读写都算进字节数）
    let (passes, secs) = timed(ms, || {
        dst.copy_from_slice(&buf);
        dst[0]
    });
    let copy_gbs = passes as f64 * (BUF_BYTES * 2) as f64 / secs / 1e9;

    // 多线程读
    let threads = std::thread::available_parallelism()
        .map(|x| x.get())
        .unwrap_or(1)
        .min(16);
    let share = n / threads;
    let dur = Duration::from_millis(ms);
    let start = Instant::now();
    let deadline = start + dur;
    let total_bytes: u64 = std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads)
            .map(|t| {
                let slice = &buf[t * share..(t + 1) * share];
                s.spawn(move || {
                    let mut total = 0u64;
                    let mut acc = 0u64;
                    while Instant::now() < deadline {
                        let mut sum = 0u64;
                        for &v in slice {
                            sum = sum.wrapping_add(v);
                        }
                        acc ^= sum;
                        total += (slice.len() * 8) as u64;
                    }
                    std::hint::black_box(acc);
                    total
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).sum()
    });
    let mt_gbs = total_bytes as f64 / start.elapsed().as_secs_f64().max(1e-9) / 1e9;
    drop(dst);

    // 主存延迟：随机置换 + 指针追逐（依赖链，编译器无法乱序或消除）
    let mut perm: Vec<u64> = (0..LAT_ENTRIES as u64).collect();
    let mut r = Rng::new(0x0BAD_F00D);
    for i in (1..LAT_ENTRIES).rev() {
        let j = r.below((i + 1) as u64) as usize;
        perm.swap(i, j);
    }
    let steps = 2_000_000u64;
    let t0 = Instant::now();
    let mut idx = 0usize;
    for _ in 0..steps {
        idx = perm[idx] as usize;
    }
    let elapsed = t0.elapsed().as_secs_f64().max(1e-9);
    std::hint::black_box(idx);
    let lat_ns = elapsed / steps as f64 * 1e9;

    // 参考基准（2020 年前后 DDR4 双通道主流台式/笔记本）
    let score = 1000.0
        * geo_mean(&[
            read_gbs / 12.0,
            write_gbs / 10.0,
            copy_gbs / 10.0,
            mt_gbs / 35.0,
            90.0 / lat_ns,
        ]);

    let mut sec = Section::new("MEMORY");
    sec.score = score;
    sec.metrics.insert("read_gbs".into(), read_gbs);
    sec.metrics.insert("write_gbs".into(), write_gbs);
    sec.metrics.insert("copy_gbs".into(), copy_gbs);
    sec.metrics.insert("read_mt_gbs".into(), mt_gbs);
    sec.metrics.insert("latency_ns".into(), lat_ns);
    sec.metrics.insert("buffer_mb".into(), (BUF_BYTES / (1 << 20)) as f64);
    sec.notes.push(format!(
        "带宽用 {} MB 缓冲区（超过 L3）；copy 计入读+写总量；延迟为 {} MB 随机指针追逐，{} 步",
        BUF_BYTES / (1 << 20),
        (LAT_ENTRIES * 8) / (1 << 20),
        steps
    ));
    sec
}
