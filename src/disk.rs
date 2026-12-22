use crate::report::Section;
use crate::util::{geo_mean, AlignedBuf, Rng};
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub struct DiskOpts {
    pub dir: PathBuf,
    pub size_mb: u64,
    pub queue_depth: usize,
}

#[cfg(windows)]
const FILE_FLAG_NO_BUFFERING: u32 = 0x2000_0000;

#[cfg(windows)]
fn mark_unbuffered(o: &mut OpenOptions) {
    use std::os::windows::fs::OpenOptionsExt;
    o.custom_flags(FILE_FLAG_NO_BUFFERING);
}

#[cfg(not(windows))]
fn mark_unbuffered(_o: &mut OpenOptions) {}

fn open_file(path: &Path, write: bool, create: bool, unbuffered: bool) -> io::Result<File> {
    let mut o = OpenOptions::new();
    o.read(!write);
    if write {
        o.write(true);
    }
    if create {
        o.create(true).truncate(true);
    }
    if unbuffered {
        mark_unbuffered(&mut o);
    }
    o.open(path)
}

#[cfg(windows)]
fn read_at(f: &File, buf: &mut [u8], off: u64) -> io::Result<usize> {
    use std::os::windows::fs::FileExt;
    f.seek_read(buf, off)
}

#[cfg(unix)]
fn read_at(f: &File, buf: &mut [u8], off: u64) -> io::Result<usize> {
    use std::os::unix::fs::FileExt;
    f.read_at(buf, off)
}

#[cfg(windows)]
fn write_at(f: &File, buf: &[u8], off: u64) -> io::Result<usize> {
    use std::os::windows::fs::FileExt;
    f.seek_write(buf, off)
}

#[cfg(unix)]
fn write_at(f: &File, buf: &[u8], off: u64) -> io::Result<usize> {
    use std::os::unix::fs::FileExt;
    f.write_at(buf, off)
}

/// QD 线程并发做 4K 随机读写，固定跑 ms 毫秒，返回 (IOPS, 错误次数)。
fn random_pass(
    path: &Path,
    blocks: usize,
    qd: usize,
    write: bool,
    unbuffered: bool,
    ms: u64,
) -> io::Result<(f64, u64)> {
    let dur = Duration::from_millis(ms);
    let start = Instant::now();
    let deadline = start + dur;
    let hp = path.to_path_buf();

    let out: Vec<(u64, u64)> = std::thread::scope(|s| -> io::Result<Vec<(u64, u64)>> {
        let handles: Vec<_> = (0..qd)
            .map(|tid| {
                let p = hp.clone();
                s.spawn(move || -> io::Result<(u64, u64)> {
                    let f = open_file(&p, write, false, unbuffered)?;
                    let mut buf = AlignedBuf::new(4096);
                    let mut rng = Rng::new(0x51D0_0000 + tid as u64);
                    let mut ops = 0u64;
                    let mut errs = 0u64;
                    while Instant::now() < deadline {
                        let off = rng.below(blocks as u64) * 4096;
                        let res = if write {
                            write_at(&f, buf.as_slice(), off)
                        } else {
                            read_at(&f, buf.as_mut_slice(), off)
                        };
                        match res {
                            Ok(_) => ops += 1,
                            Err(_) => {
                                errs += 1;
                                break;
                            }
                        }
                    }
                    std::hint::black_box(buf.as_slice()[0]);
                    Ok((ops, errs))
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().unwrap())
            .collect::<io::Result<Vec<_>>>()
    })?;

    let elapsed = start.elapsed().as_secs_f64().max(1e-9);
    let ops: u64 = out.iter().map(|x| x.0).sum();
    let errs: u64 = out.iter().map(|x| x.1).sum();
    Ok((ops as f64 / elapsed, errs))
}

fn run_with(opts: &DiskOpts, unbuffered: bool) -> io::Result<Section> {
    std::fs::create_dir_all(&opts.dir)?;
    let path = opts
        .dir
        .join(format!("rust-bench-{}.tmp", std::process::id()));
    let hp = path.clone();

    let res = (|| -> io::Result<Section> {
        let size_mb = opts.size_mb.max(16);
        let size = ((size_mb as usize) * 1024 * 1024).div_ceil(4096) * 4096;
        let chunk = (4 * 1024 * 1024usize).min(size);

        let mut buf = AlignedBuf::new(chunk);
        {
            let mut r = Rng::new(0x1234_5678);
            for c in buf.as_mut_slice().chunks_exact_mut(8) {
                c.copy_from_slice(&r.next_u64().to_le_bytes());
            }
        }

        // 顺序写
        let mut f = open_file(&hp, true, true, unbuffered)?;
        let t0 = Instant::now();
        let mut passes = 0u64;
        loop {
            f.seek(SeekFrom::Start(0))?;
            let mut off = 0usize;
            while off < size {
                let n = chunk.min(size - off);
                f.write_all(&buf.as_slice()[..n])?;
                off += n;
            }
            passes += 1;
            if t0.elapsed() >= Duration::from_millis(800) || passes >= 4 {
                break;
            }
        }
        f.sync_all()?;
        let seq_write_mbs =
            passes as f64 * size as f64 / t0.elapsed().as_secs_f64().max(1e-9) / 1e6;
        drop(f);

        // 顺序读
        let mut f = open_file(&hp, false, false, unbuffered)?;
        let t0 = Instant::now();
        let mut passes = 0u64;
        loop {
            f.seek(SeekFrom::Start(0))?;
            let mut off = 0usize;
            while off < size {
                let n = chunk.min(size - off);
                f.read_exact(&mut buf.as_mut_slice()[..n])?;
                off += n;
            }
            passes += 1;
            if t0.elapsed() >= Duration::from_millis(800) || passes >= 4 {
                break;
            }
        }
        let seq_read_mbs =
            passes as f64 * size as f64 / t0.elapsed().as_secs_f64().max(1e-9) / 1e6;
        drop(f);

        // 4K 随机读 / 写
        let qd = opts.queue_depth.clamp(1, 32);
        let blocks = size / 4096;
        let (rand_read_iops, rr_errs) = random_pass(&hp, blocks, qd, false, unbuffered, 3000)?;
        let (rand_write_iops, rw_errs) = random_pass(&hp, blocks, qd, true, unbuffered, 3000)?;

        let score = 1000.0
            * geo_mean(&[
                seq_read_mbs / 1500.0,
                seq_write_mbs / 1000.0,
                rand_read_iops / 80_000.0,
                rand_write_iops / 40_000.0,
            ]);

        let mut sec = Section::new("DISK");
        sec.score = score;
        sec.metrics.insert("seq_read_mbs".into(), seq_read_mbs);
        sec.metrics.insert("seq_write_mbs".into(), seq_write_mbs);
        sec.metrics.insert("rand_read_iops".into(), rand_read_iops);
        sec.metrics.insert("rand_write_iops".into(), rand_write_iops);
        sec.metrics.insert("queue_depth".into(), qd as f64);
        sec.metrics.insert("file_mb".into(), size_mb as f64);
        if rr_errs > 0 || rw_errs > 0 {
            sec.notes.push(format!(
                "随机读写出现 I/O 错误: 读 {} 次, 写 {} 次",
                rr_errs, rw_errs
            ));
        }
        Ok(sec)
    })();

    let _ = std::fs::remove_file(&path);
    res
}

pub fn run(opts: &DiskOpts) -> Section {
    let size_mb = opts.size_mb.max(16);
    let dir_disp = opts.dir.display().to_string();
    match run_with(opts, true) {
        Ok(mut s) => {
            s.notes.push(format!(
                "I/O 模式: 无缓冲 (FILE_FLAG_NO_BUFFERING)；测试文件 {} MB，位于 {}；测完已删除",
                size_mb, dir_disp
            ));
            s
        }
        Err(e1) => match run_with(opts, false) {
            Ok(mut s) => {
                s.notes.push(format!(
                    "无缓冲 I/O 不可用（{}），已回退到带缓存 I/O，读写数字会偏高；测试文件 {} MB，位于 {}",
                    e1, size_mb, dir_disp
                ));
                s
            }
            Err(e2) => Section::new("DISK").note(format!("磁盘测试失败: {}", e2)),
        },
    }
}
