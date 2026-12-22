use crate::report::Section;
use crate::util::{geo_mean, mix64, Rng};
use std::time::{Duration, Instant};

const BATCH_INT_OPS: u64 = 100_000;
const BATCH_FP_ITERS: u64 = 100_000;
const BATCH_FP_FLOPS: u64 = BATCH_FP_ITERS * 8 * 2;
const BATCH_HASH_BYTES: usize = 8 << 20;

// 参考基准：大致对应 2020 年前后主流 4 核轻薄本，得分 1000 = 达到参考水平。
const S_REF_INT: f64 = 250.0; // Mops/s
const S_REF_FP: f64 = 2500.0; // MFLOP/s
const S_REF_HASH: f64 = 600.0; // MB/s
const M_REF_INT: f64 = 1200.0;
const M_REF_FP: f64 = 15000.0;
const M_REF_HASH: f64 = 3000.0;

#[inline(never)]
fn work_int(seed: u64, iters: u64) -> u64 {
    let mut x = seed | 1;
    let mut acc = 0u64;
    for _ in 0..iters {
        x = mix64(x ^ acc);
        acc = acc.wrapping_add(x);
    }
    acc ^ x
}

#[inline(never)]
fn work_fp(seed: u64, iters: u64) -> u64 {
    let mut r = Rng::new(seed);
    let mut lanes = [0.5f64; 8];
    for l in lanes.iter_mut() {
        *l += (r.next_u64() >> 11) as f64 / (1u64 << 53) as f64;
    }
    let a = 1.000_000_000_1f64;
    let b = 0.000_000_000_7f64;
    for _ in 0..iters {
        for l in lanes.iter_mut() {
            *l = *l * a + b;
        }
    }
    let mut out = 0u64;
    for l in lanes {
        out ^= l.to_bits();
    }
    out
}

#[inline(never)]
fn work_hash(seed: u64, data: &[u8]) -> u64 {
    let mut h = mix64(seed);
    for chunk in data.chunks_exact(8) {
        let v = u64::from_le_bytes(chunk.try_into().unwrap());
        h = (h.rotate_left(5) ^ v).wrapping_mul(0x0000_0100_0000_01B3);
    }
    h
}

fn hash_buf(seed: u64) -> Vec<u8> {
    let mut v = vec![0u8; BATCH_HASH_BYTES];
    let mut r = Rng::new(seed);
    for c in v.chunks_exact_mut(8) {
        c.copy_from_slice(&r.next_u64().to_le_bytes());
    }
    v
}

/// 固定墙钟时间内反复执行 f(tid) -> (本次工作量单位, 校验值)，返回 (总单位数, 实际耗时秒)。
/// threads=1 即单线程，threads>1 即多线程同时跑。
fn parallel_units<F>(threads: usize, ms: u64, f: F) -> (u64, f64)
where
    F: Fn(usize) -> (u64, u64) + Sync,
{
    let dur = Duration::from_millis(ms);
    let start = Instant::now();
    let deadline = start + dur;
    let counts: Vec<u64> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads)
            .map(|tid| {
                let f = &f;
                s.spawn(move || {
                    let mut n = 0u64;
                    let mut acc = 0u64;
                    while Instant::now() < deadline {
                        let (units, chk) = f(tid);
                        n += units;
                        acc ^= chk;
                    }
                    std::hint::black_box(acc);
                    n
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let elapsed = start.elapsed().as_secs_f64().max(1e-9);
    (counts.iter().sum(), elapsed)
}

pub fn run(seconds: u64) -> Section {
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let ms = (seconds * 1000 / 6).max(150);

    // ---- 单线程 ----
    let (u, t) = parallel_units(1, ms, |_| {
        (BATCH_INT_OPS, work_int(0x1111_2222, BATCH_INT_OPS))
    });
    let s_int_mops = u as f64 / t / 1e6;

    let (u, t) = parallel_units(1, ms, |_| {
        (BATCH_FP_FLOPS, work_fp(0x3333_4444, BATCH_FP_ITERS))
    });
    let s_fp_mflops = u as f64 / t / 1e6;

    let single_buf = hash_buf(0x5555_6666);
    let (u, t) = parallel_units(1, ms, |_| {
        (
            BATCH_HASH_BYTES as u64,
            work_hash(0x7777_8888, &single_buf),
        )
    });
    let s_hash_mbs = u as f64 / t / 1e6;

    // ---- 全线程 ----
    let bufs: Vec<Vec<u8>> = (0..threads)
        .map(|i| hash_buf(0x9999_0000 + i as u64))
        .collect();
    let (u, t) = parallel_units(threads, ms, |_| {
        (BATCH_INT_OPS, work_int(0xAAAA_BBBB, BATCH_INT_OPS))
    });
    let m_int_mops = u as f64 / t / 1e6;

    let (u, t) = parallel_units(threads, ms, |_| {
        (BATCH_FP_FLOPS, work_fp(0xCCCC_DDDD, BATCH_FP_ITERS))
    });
    let m_fp_mflops = u as f64 / t / 1e6;

    let (u, t) = parallel_units(threads, ms, |tid| {
        (
            BATCH_HASH_BYTES as u64,
            work_hash(0xEEEE_0000 + tid as u64, &bufs[tid]),
        )
    });
    let m_hash_mbs = u as f64 / t / 1e6;

    let single_score = geo_mean(&[
        s_int_mops / S_REF_INT,
        s_fp_mflops / S_REF_FP,
        s_hash_mbs / S_REF_HASH,
    ]) * 1000.0;
    let multi_score = geo_mean(&[
        m_int_mops / M_REF_INT,
        m_fp_mflops / M_REF_FP,
        m_hash_mbs / M_REF_HASH,
    ]) * 1000.0;

    let score = 0.35 * single_score + 0.65 * multi_score;
    let mut sec = Section::new("CPU");
    sec.score = score;
    sec.metrics.insert("single_score".into(), single_score);
    sec.metrics.insert("multi_score".into(), multi_score);
    sec.metrics.insert("threads".into(), threads as f64);
    sec.metrics.insert("single_int_mops".into(), s_int_mops);
    sec.metrics.insert("single_fp_mflops".into(), s_fp_mflops);
    sec.metrics.insert("single_hash_mbs".into(), s_hash_mbs);
    sec.metrics.insert("multi_int_mops".into(), m_int_mops);
    sec.metrics.insert("multi_fp_mflops".into(), m_fp_mflops);
    sec.metrics.insert("multi_hash_mbs".into(), m_hash_mbs);
    sec.notes.push(format!(
        "每个负载固定跑 {} ms；负载为纯 Rust 自写的整数混合 / 浮点乘加 / 字节哈希，不依赖任何商业软件代码",
        ms
    ));
    sec
}
