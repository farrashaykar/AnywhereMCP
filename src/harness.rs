//! The owner registers executable paths and complete argument vectors outside
//! the workspace. An agent can select a job by name but cannot supply argv.
use anyhow::{Result, bail, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{io::AsyncReadExt, process::Command, time::timeout};

#[derive(Deserialize, Serialize, Clone)]
#[serde(deny_unknown_fields)]
pub struct Job {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub connector: Option<crate::connectors::Connector>,
    #[serde(default)]
    pub program: PathBuf,
    #[serde(default)]
    pub args: Vec<String>,
    pub tool: String,
    pub seconds: u64,
    #[serde(default)]
    pub workflow_only: bool,
    pub container: Option<crate::container::Container>,
}

pub type Jobs = BTreeMap<String, Job>;

pub fn load(home: &Path) -> Result<Jobs> {
    let Some(raw) = crate::config::read_optional_private_file(home, "jobs.toml", false)? else {
        return Ok(Jobs::new());
    };
    let jobs: Jobs = toml::from_str(&raw)?;
    for (name, job) in &jobs {
        if let Some(container) = &job.container {
            container.validate(&job.args)?;
        }
        ensure!(
            !name.is_empty()
                && name.len() <= 48
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "_-".contains(c)),
            "Invalid job name"
        );
        if let Some(spec) = &job.connector {
            ensure!(
                job.tool == "connector_call"
                    && job.args.is_empty()
                    && job.program.as_os_str().is_empty()
                    && job.container.is_none()
                    && job.seconds == 10,
                "Use connector_call, seconds=10 and no executable for native connectors"
            );
            spec.validate()?;
            continue;
        }
        ensure!(
            job.program.is_absolute() && job.program.is_file() && (1..=120).contains(&job.seconds),
            "Check program and timeout for {name}"
        );
        ensure!(
            matches!(
                job.tool.as_str(),
                "run_task" | "browser_snapshot" | "connector_call"
            ),
            "Invalid job type"
        );
    }
    Ok(jobs)
}

pub async fn run(app: &crate::App, tool: &str, args: &Value) -> Result<Value> {
    if tool == "connector_call"
        && let Some(name) = args["name"].as_str()
        && let Some(spec) = app.jobs.get(name).and_then(|job| job.connector.as_ref())
    {
        return crate::connectors::run(app, name, spec).await;
    }
    run_process(&app.config.workspace, &app.jobs, tool, args).await
}

pub(super) async fn run_process(
    workspace: &Path,
    jobs: &Jobs,
    tool: &str,
    args: &Value,
) -> Result<Value> {
    let mut command;
    let mut cleanup = None;
    let seconds = match tool {
        "git_status" | "git_diff" | "git_log" => {
            command = Command::new("git");
            command.args([
                "--no-optional-locks",
                "-c",
                "core.fsmonitor=false",
                "-c",
                "core.hooksPath=",
                "-c",
                "submodule.recurse=false",
            ]);
            if tool == "git_log" {
                command.args([
                    "log",
                    "--no-show-signature",
                    "--no-decorate",
                    "--format=%h %s",
                    "-10",
                ]);
            } else if tool == "git_status" {
                command.args(["status", "--short", "--ignore-submodules=all"]);
            } else {
                command.args([
                    "diff",
                    "--no-ext-diff",
                    "--no-textconv",
                    "--ignore-submodules=all",
                    "--stat",
                ]);
            }
            ensure!(
                workspace.join(".git").is_dir(),
                "Select the root of a trusted Git checkout"
            );
            10
        }
        "run_task" | "browser_snapshot" | "connector_call" => {
            let name = args["name"].as_str().unwrap_or("");
            let Some(job) = jobs.get(name).filter(|j| j.tool == tool) else {
                bail!("Job not registered")
            };
            if let Some(container) = &job.container {
                let (process, guard) = container.start(&job.program, &job.args, job.seconds);
                command = process;
                cleanup = Some(guard);
            } else {
                command = Command::new(&job.program);
                command.args(&job.args);
            }
            job.seconds
        }
        _ => bail!("Unknown job type"),
    };
    command
        .env_clear()
        .current_dir(workspace)
        .kill_on_drop(true)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    for key in ["PATH", "SystemRoot", "TEMP", "TMP", "TMPDIR", "LANG"] {
        if let Some(v) = std::env::var_os(key) {
            command.env(key, v);
        }
    }
    command
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_TERMINAL_PROMPT", "0");
    #[cfg(unix)]
    command.process_group(0);
    #[cfg(windows)]
    command.creation_flags(win_job::CREATE_SUSPENDED);
    let mut child = command.spawn()?;
    #[cfg(unix)]
    let mut group = ProcessGroup(
        child
            .id()
            .and_then(|id| rustix::process::Pid::from_raw(id as i32)),
    );
    #[cfg(windows)]
    let mut process_job = {
        let raw = child
            .raw_handle()
            .ok_or_else(|| anyhow::anyhow!("Process handle unavailable"))?;
        let pid = child
            .id()
            .ok_or_else(|| anyhow::anyhow!("Process id unavailable"))?;
        let job = win_job::Job::attach(raw)?;
        win_job::resume(pid)?;
        job
    };
    let mut pipe = child.stdout.take().unwrap().take(96 * 1024 + 1);
    let mut bytes = Vec::new();
    let work = async {
        pipe.read_to_end(&mut bytes).await?;
        ensure!(bytes.len() <= 96 * 1024, "Output limit reached");
        let status = child.wait().await?;
        #[cfg(unix)]
        {
            group.0 = None;
        }
        #[cfg(windows)]
        process_job.disarm();
        if let Some(guard) = cleanup.as_mut() {
            guard.done = status.success();
        }
        Ok::<_, anyhow::Error>(
            json!({"ok":status.success(),"exit_code":status.code(),"stdout":String::from_utf8_lossy(&bytes)}),
        )
    };
    timeout(Duration::from_secs(seconds), work)
        .await
        .map_err(|_| anyhow::anyhow!("Job timed out"))?
}

// Each Unix job leads its own process group. On cancellation, also stop
// children that stayed in the group, such as compilers launched by a build.
#[cfg(unix)]
struct ProcessGroup(Option<rustix::process::Pid>);

#[cfg(unix)]
impl Drop for ProcessGroup {
    fn drop(&mut self) {
        if let Some(pid) = self.0 {
            let _ = rustix::process::kill_process_group(pid, rustix::process::Signal::KILL);
        }
    }
}

// Windows jobs terminate the whole process tree, including grandchildren
// spawned by the registered command, when the job is dropped on timeout or
// emergency stop. Successful runs close the handle without terminating.
#[cfg(windows)]
mod win_job {
    use std::{ffi::c_void, io, mem::size_of, ptr};

    type Handle = *mut c_void;

    pub(super) const CREATE_SUSPENDED: u32 = 0x0000_0004;
    const TH32CS_SNAPTHREAD: u32 = 0x0000_0004;
    const THREAD_SUSPEND_RESUME: u32 = 0x0002;
    const SNAPSHOT_ERROR: isize = -1;

    #[repr(C)]
    #[allow(dead_code)]
    struct ThreadEntry32 {
        size: u32,
        usage: u32,
        thread_id: u32,
        owner_pid: u32,
        base_pri: i32,
        delta_pri: i32,
        flags: u32,
    }

    #[link(name = "kernel32")]
    #[allow(non_snake_case)]
    unsafe extern "system" {
        fn CreateJobObjectW(attributes: *mut c_void, name: *const u16) -> Handle;
        fn AssignProcessToJobObject(job: Handle, process: Handle) -> i32;
        fn TerminateJobObject(job: Handle, exit_code: u32) -> i32;
        fn CloseHandle(object: Handle) -> i32;
        fn CreateToolhelp32Snapshot(flags: u32, process_id: u32) -> Handle;
        fn Thread32First(snapshot: Handle, entry: *mut ThreadEntry32) -> i32;
        fn Thread32Next(snapshot: Handle, entry: *mut ThreadEntry32) -> i32;
        fn OpenThread(access: u32, inherit: i32, thread_id: u32) -> Handle;
        fn ResumeThread(thread: Handle) -> u32;
    }

    pub(super) struct Job(Option<isize>);

    impl Job {
        pub(super) fn attach(process: *mut c_void) -> io::Result<Self> {
            // SAFETY: null attributes and name are accepted by CreateJobObjectW.
            let handle = unsafe { CreateJobObjectW(ptr::null_mut(), ptr::null()) };
            if handle.is_null() {
                return Err(io::Error::last_os_error());
            }
            // SAFETY: handle is a fresh job object and process is the spawned child.
            if unsafe { AssignProcessToJobObject(handle, process) } == 0 {
                let error = io::Error::last_os_error();
                // SAFETY: handle was created above and is not owned by anyone else.
                unsafe { CloseHandle(handle) };
                return Err(error);
            }
            Ok(Self(Some(handle as isize)))
        }

        pub(super) fn disarm(&mut self) {
            if let Some(handle) = self.0.take() {
                // SAFETY: handle came from CreateJobObjectW and is closed once.
                unsafe { CloseHandle(handle as Handle) };
            }
        }
    }

    impl Drop for Job {
        fn drop(&mut self) {
            if let Some(handle) = self.0.take() {
                // SAFETY: handle is a live job object. Terminate all attached
                // processes, then release the handle once.
                unsafe {
                    TerminateJobObject(handle as Handle, 1);
                    CloseHandle(handle as Handle);
                }
            }
        }
    }

    // Spawned with CREATE_SUSPENDED so no user code can create descendants
    // before assignment to the job object. Resume the (single) initial thread
    // once the job owns the process.
    pub(super) fn resume(pid: u32) -> io::Result<()> {
        // SAFETY: snapshot handle is checked and closed below.
        let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
        if snapshot as isize == SNAPSHOT_ERROR {
            return Err(io::Error::last_os_error());
        }
        let result = resume_threads(snapshot, pid);
        // SAFETY: snapshot came from CreateToolhelp32Snapshot and is closed once.
        unsafe { CloseHandle(snapshot) };
        result
    }

    fn resume_threads(snapshot: Handle, pid: u32) -> io::Result<()> {
        let mut entry = ThreadEntry32 {
            size: size_of::<ThreadEntry32>() as u32,
            usage: 0,
            thread_id: 0,
            owner_pid: 0,
            base_pri: 0,
            delta_pri: 0,
            flags: 0,
        };
        let mut resumed = 0usize;
        // SAFETY: entry is valid and sized as required by Thread32First.
        let mut more = unsafe { Thread32First(snapshot, &mut entry) } != 0;
        while more {
            if entry.owner_pid == pid {
                // SAFETY: thread id came from the snapshot; handle is closed below.
                let thread = unsafe { OpenThread(THREAD_SUSPEND_RESUME, 0, entry.thread_id) };
                if thread.is_null() {
                    return Err(io::Error::last_os_error());
                }
                // SAFETY: thread is a valid thread handle opened above.
                let previous = unsafe { ResumeThread(thread) };
                let error = if previous == u32::MAX {
                    Some(io::Error::last_os_error())
                } else {
                    None
                };
                // SAFETY: thread handle was opened above and is closed once.
                unsafe { CloseHandle(thread) };
                if let Some(error) = error {
                    return Err(error);
                }
                resumed += 1;
            }
            // SAFETY: entry is valid and reused as required by Thread32Next.
            more = unsafe { Thread32Next(snapshot, &mut entry) } != 0;
        }
        if resumed == 0 {
            return Err(io::Error::other("No thread found to resume"));
        }
        Ok(())
    }
}
