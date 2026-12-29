mod app;
mod audio;
mod engine;
mod feedback;
mod hotkey;
mod media;
mod model;
mod window;
use model::*;
use std::{
    env, fs,
    io::Write,
    os::windows::{io::AsRawHandle, process::CommandExt},
    path::Path,
    process::{Child, Command, Stdio},
};

pub(crate) struct Job(windows::Win32::Foundation::HANDLE);
impl Drop for Job {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

fn attach_job(child: &Child) -> Option<Job> {
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::JobObjects::*;
    unsafe {
        let job = CreateJobObjectW(None, None).ok()?;
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let ok = SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            std::ptr::from_ref(&info).cast(),
            size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        )
        .is_ok()
            && AssignProcessToJobObject(job, HANDLE(child.as_raw_handle())).is_ok();
        if ok {
            Some(Job(job))
        } else {
            let _ = windows::Win32::Foundation::CloseHandle(job);
            None
        }
    }
}

fn sync_file(src: &Path, dst: &Path) -> std::io::Result<()> {
    if let (Ok(sm), Ok(dm)) = (fs::metadata(src), fs::metadata(dst))
        && sm.len() == dm.len()
        && sm.modified().ok() == dm.modified().ok()
    {
        return Ok(());
    }
    match fs::copy(src, dst) {
        Ok(_) => Ok(()),
        Err(e) if dst.is_file() && e.raw_os_error() == Some(32) => Ok(()),
        Err(e) => Err(e),
    }
}

fn spawn_engine(base: &Path, clips: &Path, c: &Config, demo: bool, lang: &str) -> Result<(Child, Option<Job>), String> {
    let bin = obs_bin();
    let en = lang == "en";
    if !bin.join("obs.dll").is_file() {
        return Err(tr(
            en,
            "Установите OBS Studio 32.x или укажите папку в ASTRACLIP_OBS",
            "Install OBS Studio 32.x or set ASTRACLIP_OBS to its folder",
        ).into());
    }
    let stage = base.join("runtime");
    let launch = || -> std::io::Result<(Child, Option<Job>)> {
        fs::create_dir_all(&stage)?;
        fs::create_dir_all(clips)?;
        // libobs searches for its helpers relative to the host EXE, not obs.dll.
        for name in [
            "obs-ffmpeg-mux.exe",
            "obs-amf-test.exe",
            "obs-qsv-test.exe",
            "obs-nvenc-test.exe",
        ] {
            if bin.join(name).exists() {
                sync_file(&bin.join(name), &stage.join(name))?;
            }
        }
        let worker = stage.join("AstraEngine.exe");
        sync_file(&env::current_exe()?, &worker)?;
        let path = format!("{};{}", bin.display(), env::var("PATH").unwrap_or_default());
        let child = Command::new(worker)
            .current_dir(&bin)
            .env("PATH", path)
            .env("ASTRACLIP_HOST_PID", std::process::id().to_string())
            .env("ASTRACLIP_LANG", lang)
            .arg(if demo { "--demo" } else { "--engine" })
            .arg(serde_json::to_string(c)?)
            .arg(clips)
            .stdin(Stdio::piped())
            .stderr(Stdio::piped())
            .stdout(fs::File::create(base.join("engine.log"))?)
            .creation_flags(0x08000000)
            .spawn()?;
        let job = attach_job(&child);
        Ok((child, job))
    };
    launch().map_err(|e| e.to_string())
}
pub fn run() {
    unsafe {
        let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(
            windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        );
    }
    let args: Vec<_> = env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("--engine" | "--demo") if args.len() == 4 => {
            let _com = unsafe {
                windows::Win32::System::Com::CoInitializeEx(
                    None,
                    windows::Win32::System::Com::COINIT_APARTMENTTHREADED,
                )
            };
            let result=serde_json::from_str(&args[2]).map_err(|e|e.to_string()).and_then(|c|engine::run(&c, Path::new(&args[3]),args[1]=="--demo"));
if let Err(e)=result{
eprintln!("ASTRA error {e}");
std::process::exit(1)
}
}Some("--self-test") => {
            use std::io::{BufRead, BufReader};
            let base = env::current_dir().unwrap().join("astra-test");
            let c = Config {
                encoder: args.get(2).cloned().unwrap_or("auto".into()),
                seconds: 5,
                ..Default::default()
            };
            let (mut child, _job) = spawn_engine(&base, &base, &c, true, "en").unwrap();
            let mut log = fs::File::create(base.join("test.log")).unwrap();
            let mut saved = false;
            let mut rec_count = 0u32;
            let mut rec_failed = false;
            for line in BufReader::new(child.stderr.take().unwrap())
                .lines()
                .map_while(Result::ok)
            {
                writeln!(log, "{line}").unwrap();
                if line.starts_with("ASTRA ready") {
                    std::thread::sleep(std::time::Duration::from_secs(7));
                    let _ = child.stdin.as_mut().unwrap().write_all(b"rec_start\n");
                }
                if line.starts_with("ASTRA rec_started ") {
                    std::thread::sleep(std::time::Duration::from_secs(2));
                    if rec_count == 0 {
                        let _ = child.stdin.as_mut().unwrap().write_all(b"save\n");
                    } else {
                        let _ = child.stdin.as_mut().unwrap().write_all(b"rec_stop\n");
                    }
                }
                if line.starts_with("ASTRA saved ") {
                    saved = true;
                    std::thread::sleep(std::time::Duration::from_secs(1));
                    let _ = child.stdin.as_mut().unwrap().write_all(b"rec_stop\n");
                }
                if line.starts_with("ASTRA rec_saved ") {
                    rec_count += 1;
                    if rec_count == 1 {
                        let _ = child.stdin.as_mut().unwrap().write_all(b"rec_start\n");
                    } else {
                        let _ = child.stdin.as_mut().unwrap().write_all(b"stop\n");
                    }
                }
                if line.starts_with("ASTRA rec_error ") || line == "ASTRA timeout" {
                    rec_failed = line.starts_with("ASTRA rec_error ");
                    let _ = child.stdin.as_mut().unwrap().write_all(b"stop\n");
                }
            }
            let status = child.wait().unwrap();
            writeln!(log, "{status}").unwrap();
            if !saved || rec_count < 2 || rec_failed || !status.success() {
                std::process::exit(1)
            }
        }
        _ => {
            if let Err(e) = window::run() {
                window::error(&e.to_string())
            }
        }
    }
}