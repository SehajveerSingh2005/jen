//! Versioned process boundary; the UI never blocks on inference or microphone I/O.
use serde::Deserialize;
use serde_json::json;
use std::{
    io::{self, BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
};

#[derive(Debug, Deserialize)]
pub struct Event {
    pub version: u8,
    #[serde(default)]
    pub id: u64,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub phase: String,
    #[serde(default)]
    pub route: String,
    #[serde(default)]
    pub ok: bool,
    #[serde(default)]
    pub generation: u64,
    #[serde(default)]
    pub level: f32,
    #[serde(default)]
    pub percent: f32,
    #[serde(default)]
    pub score: f32,
    #[serde(default)]
    pub rms: f32,
}

impl Event {
    fn error(id: u64, message: String) -> Self {
        Self {
            version: 1,
            id,
            kind: "error".into(),
            text: message,
            phase: String::new(),
            route: String::new(),
            ok: false,
            generation: 0,
            level: 0.0,
            percent: 0.0,
            score: 0.0,
            rms: 0.0,
        }
    }
}

type Sink = Arc<dyn Fn(Event) + Send + Sync>;

#[derive(Clone, Copy)]
pub struct Voice {
    pub speak: bool,
    pub online: bool,
    pub prepare_only: bool,
    pub pause_seconds: f32,
    pub listen_timeout: f32,
    pub followup: bool,
}

#[derive(Clone, Copy)]
pub struct WakeConfig {
    pub online: bool,
    pub peak: f32,
    pub frame: f32,
    pub frames: u8,
    pub pause: f32,
}

#[derive(Default)]
pub struct Bridge {
    session: Mutex<Option<Session>>,
    generation: AtomicU64,
    wake: Mutex<Option<Session>>,
    wake_generation: AtomicU64,
}

struct Session {
    child: Child,
    last_request: Arc<AtomicU64>,
    #[cfg(windows)]
    _job: Job,
}
impl Drop for Session {
    fn drop(&mut self) {
        // Only this owned process tree is stopped; never kill executables by name.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Bridge {
    pub fn stop(&self) {
        self.stop_main();
        self.stop_wake();
    }

    pub fn stop_main(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
        if let Ok(mut session) = self.session.lock() {
            session.take();
        }
    }

    pub fn stop_wake(&self) {
        self.wake_generation.fetch_add(1, Ordering::SeqCst);
        if let Ok(mut wake) = self.wake.lock() {
            wake.take();
        }
    }

    fn wake_alive(&self) -> bool {
        self.wake
            .lock()
            .ok()
            .and_then(|mut wake| {
                wake.as_mut()
                    .map(|s| s.child.try_wait().ok().is_some_and(|r| r.is_none()))
            })
            .unwrap_or(false)
    }

    fn write_wake_control(&self, payload: serde_json::Value) -> io::Result<()> {
        let mut wake = self
            .wake
            .lock()
            .map_err(|_| io::Error::other("Wake session lock unavailable"))?;
        let session = wake
            .as_mut()
            .ok_or_else(|| io::Error::other("Wake worker unavailable"))?;
        let input = session
            .child
            .stdin
            .as_mut()
            .ok_or_else(|| io::Error::other("Wake worker input closed"))?;
        writeln!(input, "{payload}")?;
        input.flush()
    }

    pub fn pause_wake(&self) {
        let _ = self.write_wake_control(json!({"type": "pause"}));
    }

    /// Resume the existing wake worker immediately, or start one when absent.
    pub fn arm_wake(self: &Arc<Self>, config: WakeConfig, sink: Sink) -> u64 {
        if self.wake_alive()
            && self
                .write_wake_control(json!({
                    "type": "resume",
                    "peak": config.peak,
                    "frame": config.frame,
                    "frames": config.frames,
                    "pause": config.pause,
                    "online": config.online,
                }))
                .is_ok()
        {
            return self.wake_generation.load(Ordering::SeqCst);
        }
        self.watch(config, sink)
    }

    pub fn watch(self: &Arc<Self>, config: WakeConfig, sink: Sink) -> u64 {
        self.stop_wake();
        let generation = self.wake_generation.load(Ordering::SeqCst);
        let bridge = self.clone();
        std::thread::spawn(move || {
            let guarded: Sink = {
                let bridge = bridge.clone();
                Arc::new(move |mut event| {
                    if bridge.wake_generation.load(Ordering::SeqCst) == generation {
                        event.generation = generation;
                        sink(event);
                    }
                })
            };
            if let Ok(mut wake) = bridge.wake.lock() {
                if bridge.wake_generation.load(Ordering::SeqCst) != generation {
                    return;
                }
                match Session::launch(guarded.clone(), true, config) {
                    Ok(session) => *wake = Some(session),
                    Err(error) => {
                        let mut event = Event::error(0, format!("Couldn't start Hey Jen: {error}"));
                        event.kind = "wake_error".into();
                        guarded(event);
                    }
                }
            }
        });
        generation
    }

    /// Start the assistant process and ask it to load the local model in the
    /// background. The session keeps the UI sink for every later request.
    pub fn warm(self: &Arc<Self>, sink: Sink, online: bool, speak: bool) {
        let bridge = self.clone();
        let generation = self.generation.load(Ordering::SeqCst);
        std::thread::spawn(move || {
            let guarded: Sink = {
                let bridge = bridge.clone();
                Arc::new(move |event| {
                    if bridge.generation.load(Ordering::SeqCst) == generation {
                        sink(event);
                    }
                })
            };
            if let Err(error) = bridge.write_warmup(guarded.clone(), generation, online, speak) {
                let mut event =
                    Event::error(0, format!("Couldn't start the local assistant: {error}"));
                event.kind = "warmup".into();
                guarded(event);
            }
        });
    }

    fn write_warmup(
        &self,
        sink: Sink,
        generation: u64,
        online: bool,
        speak: bool,
    ) -> io::Result<()> {
        let mut session = self
            .session
            .lock()
            .map_err(|_| io::Error::other("Assistant session lock unavailable"))?;
        if self.generation.load(Ordering::SeqCst) != generation {
            return Ok(());
        }
        if session
            .as_mut()
            .is_some_and(|s| !matches!(s.child.try_wait(), Ok(None)))
        {
            session.take();
        }
        if session.is_none() {
            *session = Some(Session::start(sink)?);
        }
        let input = session
            .as_mut()
            .and_then(|s| s.child.stdin.as_mut())
            .ok_or_else(|| io::Error::other("Assistant input closed"))?;
        writeln!(
            input,
            "{}",
            json!({
                "version": 1,
                "id": 0,
                "type": "warmup",
                "speech": if online { "online" } else { "local" },
                "speak": speak,
            })
        )?;
        input.flush()
    }

    pub fn submit(self: &Arc<Self>, id: u64, text: String, listen: bool, voice: Voice, sink: Sink) {
        let bridge = self.clone();
        let generation = self.generation.load(Ordering::SeqCst);
        std::thread::spawn(move || {
            let guarded: Sink = {
                let bridge = bridge.clone();
                let sink = sink.clone();
                Arc::new(move |event| {
                    if bridge.generation.load(Ordering::SeqCst) == generation {
                        sink(event);
                    }
                })
            };
            let result = bridge.write(id, text, listen, voice, guarded.clone(), generation);
            if let Err(error) = result {
                guarded(Event::error(
                    id,
                    format!("Couldn't start the assistant: {error}"),
                ));
            }
        });
    }

    fn write(
        &self,
        id: u64,
        text: String,
        listen: bool,
        voice: Voice,
        sink: Sink,
        generation: u64,
    ) -> io::Result<()> {
        let mut session = self
            .session
            .lock()
            .map_err(|_| io::Error::other("Assistant session lock unavailable"))?;
        if self.generation.load(Ordering::SeqCst) != generation {
            return Ok(());
        }
        if session
            .as_mut()
            .is_some_and(|s| !matches!(s.child.try_wait(), Ok(None)))
        {
            session.take();
        }
        if session.is_none() {
            *session = Some(Session::start(sink)?);
        }
        let session = session
            .as_mut()
            .ok_or_else(|| io::Error::other("Assistant unavailable"))?;
        let input = session
            .child
            .stdin
            .as_mut()
            .ok_or_else(|| io::Error::other("Assistant input closed"))?;
        session.last_request.store(id, Ordering::SeqCst);
        let request = json!({
            "version": 1,
            "id": id,
            "type": if voice.prepare_only {"prepare"} else if listen {"listen"} else {"text"},
            "text": text,
            "speak": voice.speak,
            "speech": if voice.online {"online"} else {"local"},
            "pause": voice.pause_seconds,
            "listen_timeout": voice.listen_timeout,
            "followup": voice.followup,
        });
        writeln!(input, "{request}")?;
        input.flush()
    }
}
impl Drop for Bridge {
    fn drop(&mut self) {
        if let Ok(session) = self.session.get_mut() {
            session.take();
        }
        if let Ok(wake) = self.wake.get_mut() {
            wake.take();
        }
    }
}
fn is_executable(path: &Path) -> bool {
    path.is_file()
        && path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"))
}

fn packaged_backend() -> Option<PathBuf> {
    let directory = std::env::current_exe().ok()?.parent()?.to_path_buf();
    [
        "jen-backend.exe",
        "backend/jen-backend.exe",
        "resources/backend/jen-backend.exe",
        "jen-backend/jen-backend.exe",
    ]
    .into_iter()
    .map(|name| directory.join(name))
    .find(|path| path.is_file())
}

impl Session {
    fn start(sink: Sink) -> io::Result<Self> {
        Self::launch(
            sink,
            false,
            WakeConfig {
                online: false,
                peak: 0.5,
                frame: 0.3,
                frames: 2,
                pause: 2.8,
            },
        )
    }
    fn launch(sink: Sink, wake: bool, config: WakeConfig) -> io::Result<Self> {
        // Installed builds carry one backend executable; a source checkout runs
        // the scripts through .venv. JEN_BACKEND can point at either for tests.
        let configured = std::env::var_os("JEN_BACKEND").map(PathBuf::from);
        let packaged = configured
            .as_ref()
            .filter(|path| is_executable(path))
            .cloned()
            .or_else(packaged_backend);
        let mut command = if let Some(program) = packaged {
            let mut command = Command::new(program);
            if wake {
                command.arg("--wake");
            }
            command
        } else {
            let backend = if wake {
                // JEN_BACKEND points at the development assistant entrypoint;
                // wake stays on its dedicated worker unless a packaged exe was
                // selected above.
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("backend/wake_word.py")
            } else {
                configured.unwrap_or_else(|| {
                    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("backend/main.py")
                })
            };
            if !backend.is_file() {
                return Err(io::Error::other(
                    "Backend missing; set JEN_BACKEND to native/backend/main.py",
                ));
            }
            let python = std::env::var_os("JEN_PYTHON").unwrap_or_else(|| {
                let local =
                    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(".venv/Scripts/python.exe");
                if local.is_file() {
                    local.into_os_string()
                } else {
                    "python".into()
                }
            });
            let mut command = Command::new(python);
            command.arg("-u").arg(backend).env("PYTHONUTF8", "1");
            command
        };
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        if wake {
            let peak = config.peak.to_string();
            let frame = config.frame.to_string();
            let frames = config.frames.to_string();
            let pause = config.pause.to_string();
            command.args(["--provider", if config.online { "online" } else { "local" }]);
            command.args([
                "--peak", &peak, "--frame", &frame, "--frames", &frames, "--pause", &pause,
            ]);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let mut child = command.spawn()?;
        #[cfg(windows)]
        let job = match Job::attach(&child) {
            Ok(job) => job,
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(error);
            }
        };
        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| io::Error::other("Assistant output unavailable"))?;
        let last_request = Arc::new(AtomicU64::new(0));
        let reader_request = last_request.clone();
        std::thread::spawn(move || {
            // Bound each message so a broken subprocess cannot grow the UI indefinitely.
            let mut reader = BufReader::new(stdout);
            let fail = |id, message| {
                let mut event = Event::error(id, message);
                if wake {
                    event.kind = "wake_error".into();
                }
                event
            };
            let mut finished = false;
            loop {
                let mut line = Vec::new();
                let read = (&mut reader).take(65_537).read_until(b'\n', &mut line);
                match read {
                    Ok(0) => break,
                    Ok(_) if line.len() <= 65_536 => match serde_json::from_slice::<Event>(&line) {
                        Ok(event) if event.version == 1 => {
                            if matches!(
                                event.kind.as_str(),
                                "wake_transcript" | "wake_empty" | "wake_error"
                            ) {
                                finished = true;
                            }
                            sink(event);
                        }
                        _ => {
                            sink(fail(
                                reader_request.load(Ordering::SeqCst),
                                "Assistant sent an invalid protocol event.".into(),
                            ));
                            break;
                        }
                    },
                    _ => {
                        sink(fail(
                            reader_request.load(Ordering::SeqCst),
                            "Assistant connection failed.".into(),
                        ));
                        break;
                    }
                }
            }
            if !wake || !finished {
                sink(fail(
                    reader_request.load(Ordering::SeqCst),
                    "Assistant stopped. Send a request to reconnect.".into(),
                ));
            }
        });
        Ok(Self {
            child,
            last_request,
            #[cfg(windows)]
            _job: job,
        })
    }
}

#[cfg(windows)]
struct Job(windows_sys::Win32::Foundation::HANDLE);
#[cfg(windows)]
// Owned kernel handle; use is synchronized through the session mutex.
unsafe impl Send for Job {}
#[cfg(windows)]
impl Job {
    fn attach(child: &Child) -> io::Result<Self> {
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::System::JobObjects::*;
        // SAFETY: valid owned process handle, zero-initialized POD configuration,
        // and an owned job handle that is closed exactly once by Drop.
        unsafe {
            let handle = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if handle.is_null() {
                return Err(io::Error::last_os_error());
            }
            let job = Self(handle);
            let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            if SetInformationJobObject(
                handle,
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                std::mem::size_of_val(&limits) as u32,
            ) == 0
                || AssignProcessToJobObject(handle, child.as_raw_handle()) == 0
            {
                return Err(io::Error::last_os_error());
            }
            Ok(job)
        }
    }
}
#[cfg(windows)]
impl Drop for Job {
    fn drop(&mut self) {
        // SAFETY: this handle was returned by CreateJobObjectW and is owned here.
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(self.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn events_reject_wrong_types_and_decode_unicode() -> Result<(), serde_json::Error> {
        let event: Event = serde_json::from_str(
            r#"{"version":1,"id":8,"type":"reply","text":"Hello 👋","ok":true}"#,
        )?;
        assert_eq!(event.text, "Hello 👋");
        assert!(serde_json::from_str::<Event>(r#"{"version":1,"id":"8","type":"reply"}"#).is_err());
        Ok(())
    }
    #[cfg(windows)]
    #[test]
    fn closing_the_owned_job_stops_its_child_processes() -> Result<(), Box<dyn std::error::Error>> {
        use std::os::windows::process::CommandExt;
        use windows_sys::Win32::{
            Foundation::CloseHandle,
            System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject},
        };
        let mut child=Command::new("python").args(["-u","-c",
            "import subprocess,sys,time; sys.stdin.readline(); c=subprocess.Popen([sys.executable,'-c','import time; time.sleep(30)']); print(c.pid,flush=True); time.sleep(30)"])
            .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(0x0800_0000).spawn()?;
        let job = Job::attach(&child)?;
        child
            .stdin
            .as_mut()
            .ok_or("missing pipe")?
            .write_all(b"start\n")?;
        let mut line = String::new();
        BufReader::new(child.stdout.take().ok_or("missing output")?).read_line(&mut line)?;
        let pid = line.trim().parse::<u32>()?;
        // SAFETY: the PID comes from this test's owned child. The process handle
        // requests synchronization only and is closed after the bounded wait.
        let process = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
        if process.is_null() {
            return Err(io::Error::last_os_error().into());
        }
        drop(job);
        let stopped = unsafe { WaitForSingleObject(process, 3000) };
        unsafe {
            CloseHandle(process);
        }
        let _ = child.wait();
        assert_eq!(stopped, 0, "closing the job must stop the descendant");
        Ok(())
    }
}
