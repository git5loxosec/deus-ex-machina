//! Isolated A/B launcher for the Termux test only. Narrows its own mask
//! before exec and never moves another process or changes Android settings.
use serde_json::{json, Value};
use std::{env, fs, io, mem, os::unix::process::CommandExt, process::Command};
const BYTES: usize = mem::size_of::<libc::cpu_set_t>();
fn current() -> io::Result<Vec<usize>> {
    // SAFETY: storage has the size of the native affinity type. All IDs checked.
    unsafe {
        let mut set = mem::zeroed();
        if libc::sched_getaffinity(0, BYTES, &mut set) != 0 {
            return Err(io::Error::last_os_error());
        }
        Ok((0..BYTES * 8)
            .filter(|&i| libc::CPU_ISSET(i, &set))
            .collect())
    }
}
fn restrict(ids: &[usize]) -> io::Result<()> {
    if ids.len() != 3 || ids.iter().any(|&i| i >= BYTES * 8) {
        return Err(io::Error::other("máscara inválida"));
    }
    // SAFETY: valid IDs in zeroed native storage. pid zero is this thread.
    unsafe {
        let mut set = mem::zeroed();
        for &i in ids {
            libc::CPU_SET(i, &mut set);
        }
        if libc::sched_setaffinity(0, BYTES, &set) != 0 {
            return Err(io::Error::last_os_error());
        }
    }
    if current()? != ids {
        return Err(io::Error::other("máscara no confirmada"));
    }
    Ok(())
}
fn lowest(allowed: &[usize], values: &[(usize, u32)]) -> Vec<usize> {
    let Some(&min) = values.iter().map(|(_, v)| v).min() else {
        return vec![];
    };
    if min == 0
        || values.iter().all(|(_, v)| *v == min)
        || !allowed.iter().all(|id| values.iter().any(|(i, _)| i == id))
    {
        return vec![];
    }
    let ids: Vec<_> = allowed
        .iter()
        .filter(|&&id| values.contains(&(id, min)))
        .copied()
        .take(3)
        .collect();
    if ids.len() == 3 {
        ids
    } else {
        vec![]
    }
}
fn probe() -> Value {
    let allowed = current().unwrap_or_default();
    let mut info = json!({"allowed":allowed,"selected":[],"source":null});
    let mut cpus: Vec<_> = fs::read_dir("/sys/devices/system/cpu")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            e.file_name()
                .to_str()?
                .strip_prefix("cpu")?
                .parse::<usize>()
                .ok()
        })
        .filter(|i| *i < BYTES * 8)
        .collect();
    cpus.sort_unstable();
    if cpus.is_empty() {
        cpus = allowed.clone();
    }
    for field in ["cpu_capacity", "cpufreq/cpuinfo_max_freq"] {
        let values: Vec<_> = cpus
            .iter()
            .filter_map(|&i| {
                Some((
                    i,
                    fs::read_to_string(format!("/sys/devices/system/cpu/cpu{i}/{field}"))
                        .ok()?
                        .trim()
                        .parse::<u32>()
                        .ok()?,
                ))
            })
            .collect();
        let selected = lowest(&allowed, &values);
        info[field] = json!(values);
        if selected.len() == 3 {
            info["selected"] = json!(selected);
            info["source"] = json!(field);
            break;
        }
        // Do not override an authoritative capacity measurement.
        if !allowed.is_empty()
            && allowed
                .iter()
                .all(|id| values.iter().any(|(i, n)| i == id && *n > 0))
            && values.iter().any(|(_, n)| *n != values[0].1)
        {
            break;
        }
    }
    info
}
// One bounded synthetic competitor, active up to 8 ms out of 16. This
// launcher has no project access and never adjusts another process.
fn compete(ids: &[usize]) -> io::Result<()> {
    use std::{
        io::Write,
        time::{Duration, Instant},
    };
    restrict(ids)?;
    println!(
        "{}",
        json!({"selected":current()?,"active_ms":8,"period_ms":16})
    );
    io::stdout().flush()?;
    let mut fd = libc::pollfd {
        fd: 0,
        events: libc::POLLIN,
        revents: 0,
    };
    let start = Instant::now();
    let mut iterations = 0_u64;
    let mut v = 0x1b63_u64;
    while start.elapsed() < Duration::from_secs(240) {
        let t = Instant::now();
        while t.elapsed() < Duration::from_millis(8) {
            for _ in 0..2048 {
                v = v.wrapping_mul(6364136223846793005).wrapping_add(1);
            }
            std::hint::black_box(v);
            iterations += 1;
        }
        let remaining = Duration::from_millis(16).saturating_sub(t.elapsed());
        // SAFETY: one live pollfd. Parent closes the pipe on normal exit,
        // cancellation or error. HUP stops the worker even if Studio crashed.
        let ret = unsafe { libc::poll(&mut fd, 1, remaining.as_millis().max(1) as i32) };
        if ret < 0 && io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
            return Err(io::Error::last_os_error());
        }
        if ret > 0 {
            println!(
                "{}",
                json!({"selected":current()?,"iterations":iterations,"stopped":true})
            );
            return Ok(());
        }
    }
    Err(io::Error::new(io::ErrorKind::TimedOut, "test load expired"))
}

fn main() -> io::Result<()> {
    let arg = env::args().nth(1);
    let info = probe();
    match arg.as_deref() {
        Some("--load") => {
            let ids: Vec<usize> = serde_json::from_value(info["selected"].clone())?;
            compete(&ids)
        }
        #[cfg(target_os = "linux")]
        Some("--load-inherited") => compete(&current()?),
        Some("--probe") => {
            println!("{info}");
            Ok(())
        }
        Some(name @ ("dem" | "ref38")) => {
            let ids: Vec<usize> = serde_json::from_value(info["selected"].clone())?;
            if restrict(&ids).is_err() {
                std::process::exit(78)
            }
            let bin = env::current_exe()?.with_file_name(name);
            Err(Command::new(bin).args(["--serve", "-w", "0"]).exec())
        }
        _ => Err(io::Error::other("eco39 --probe | dem | ref38")),
    }
}
#[test]
fn heterogeneous_sets_only() {
    let v = [(0, 811), (1, 266), (2, 266), (3, 1024), (4, 266)];
    assert_eq!(lowest(&[0, 1, 2, 3, 4], &v), [1, 2, 4]);
    assert_eq!(lowest(&[1, 2, 4], &v), [1, 2, 4]);
    assert!(lowest(&[1, 2, 3], &v).is_empty());
    assert!(lowest(&[0, 1, 2, 3, 4, 5], &v).is_empty());
    assert!(lowest(&[0, 1, 2], &[(0, 1), (1, 1), (2, 1)]).is_empty());
}
