//! The owner registers executable paths and complete argument vectors outside
//! the workspace. An agent can select a job by name but cannot supply argv.
use anyhow::{Context, Result, bail, ensure};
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub container: Option<crate::container::Container>,
}

pub type Jobs = BTreeMap<String, Job>;

const MAX_JOBS_FILE_BYTES: usize = 256 * 1024;
static SAVE_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn validate_job(name: &str, job: &Job) -> Result<()> {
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
        return Ok(());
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
    Ok(())
}

pub fn load(home: &Path) -> Result<Jobs> {
    let Some(raw) = crate::config::read_optional_private_file(home, "jobs.toml", false)? else {
        return Ok(Jobs::new());
    };
    let jobs: Jobs = toml::from_str(&raw)?;
    for (name, job) in &jobs {
        validate_job(name, job)?;
    }
    Ok(jobs)
}

pub fn save(home: &Path, workspace: &Path, args: &Value) -> Result<Value> {
    let object = args.as_object().context("Expected job settings")?;
    ensure!(
        object.keys().all(|key| matches!(
            key.as_str(),
            "id" | "program" | "args" | "tool" | "seconds" | "workflow_only"
        )),
        "Unknown job setting"
    );
    let id = object
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    ensure!(!id.is_empty(), "Invalid job name");
    ensure!(
        object.get("program").is_some_and(Value::is_string),
        "Enter the full path to the program"
    );
    let program = PathBuf::from(
        object
            .get("program")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim(),
    );
    ensure!(
        program.is_absolute() && program.is_file(),
        "Program not found at that path"
    );
    let canonical_program = program
        .canonicalize()
        .context("Program not found at that path")?;
    let canonical_workspace = workspace
        .canonicalize()
        .unwrap_or_else(|_| workspace.to_path_buf());
    ensure!(
        !canonical_program.starts_with(&canonical_workspace) && !program.starts_with(workspace),
        "Choose a program outside the workspace"
    );
    let values = match object.get("args") {
        None | Some(Value::Null) => &[] as &[Value],
        Some(Value::Array(values)) => values.as_slice(),
        Some(_) => bail!("Arguments must be a list of text values"),
    };
    ensure!(values.len() <= 64, "Use 64 arguments or fewer");
    let mut arguments = Vec::with_capacity(values.len());
    for value in values {
        let argument = value.as_str().context("Each argument must be text")?;
        ensure!(
            argument.len() <= 4096 && !argument.contains('\0'),
            "An argument is too long or contains an invalid character"
        );
        arguments.push(argument.to_owned());
    }
    let tool = match object.get("tool") {
        None | Some(Value::Null) => "run_task",
        Some(Value::String(value)) => value.as_str(),
        Some(_) => bail!("Choose a fixed-command or browser job"),
    };
    ensure!(
        matches!(tool, "run_task" | "browser_snapshot"),
        "Choose a fixed-command or browser job"
    );
    let seconds = object
        .get("seconds")
        .and_then(Value::as_u64)
        .context("Timeout must be 1 to 120 seconds")?;
    ensure!(
        (1..=120).contains(&seconds),
        "Timeout must be 1 to 120 seconds"
    );
    let workflow_only = match object.get("workflow_only") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(value)) => *value,
        Some(_) => bail!("Expected workflow_only to be true or false"),
    };
    let job = Job {
        connector: None,
        program: canonical_program,
        args: arguments,
        tool: tool.to_owned(),
        seconds,
        workflow_only,
        container: None,
    };
    validate_job(id, &job)?;
    let _save = SAVE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let raw =
        crate::config::read_optional_private_file(home, "jobs.toml", false)?.unwrap_or_default();
    let existing: Jobs = if raw.trim().is_empty() {
        Jobs::new()
    } else {
        toml::from_str(&raw).context("Fix the existing jobs.toml before saving from the console")?
    };
    ensure!(
        !existing.contains_key(id),
        "A job with this ID already exists"
    );
    let mut addition = String::new();
    if !raw.is_empty() && !raw.ends_with('\n') {
        addition.push('\n');
    }
    if !raw.trim().is_empty() && !raw.ends_with("\n\n") {
        addition.push('\n');
    }
    addition.push_str(&format!("[{id}]\n{}", toml::to_string(&job)?));
    let combined = format!("{raw}{addition}");
    ensure!(
        combined.len() <= MAX_JOBS_FILE_BYTES,
        "jobs.toml would exceed its size limit"
    );
    let parsed: Jobs =
        toml::from_str(&combined).context("The new job could not be added safely")?;
    for (name, existing_job) in &parsed {
        validate_job(name, existing_job).with_context(|| {
            format!("Fix existing job {name} in jobs.toml before saving from the console")
        })?;
    }
    validate_job(
        id,
        parsed
            .get(id)
            .context("The new job could not be validated")?,
    )?;
    crate::config::write_private_atomic(home, "jobs.toml", combined.as_bytes())?;
    Ok(json!({"saved": true, "restart_required": true, "id": id}))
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
                let (process, guard) = container.start(&job.program, &job.args, job.seconds)?;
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
pub(crate) mod win_job {
    use std::{ffi::c_void, io, mem::size_of, ptr};

    type Handle = *mut c_void;

    pub(crate) const CREATE_SUSPENDED: u32 = 0x0000_0004;
    const TH32CS_SNAPTHREAD: u32 = 0x0000_0004;
    const THREAD_SUSPEND_RESUME: u32 = 0x0002;
    const SNAPSHOT_ERROR: isize = -1;
    const JOB_OBJECT_EXTENDED_LIMIT_INFORMATION: i32 = 9;
    const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x0000_2000;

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

    #[repr(C)]
    #[derive(Default)]
    #[allow(dead_code)]
    struct BasicLimitInformation {
        per_process_user_time_limit: i64,
        per_job_user_time_limit: i64,
        limit_flags: u32,
        minimum_working_set_size: usize,
        maximum_working_set_size: usize,
        active_process_limit: u32,
        affinity: usize,
        priority_class: u32,
        scheduling_class: u32,
    }

    #[repr(C)]
    #[derive(Default)]
    #[allow(dead_code)]
    struct IoCounters {
        read_operation_count: u64,
        write_operation_count: u64,
        other_operation_count: u64,
        read_transfer_count: u64,
        write_transfer_count: u64,
        other_transfer_count: u64,
    }

    #[repr(C)]
    #[derive(Default)]
    #[allow(dead_code)]
    struct ExtendedLimitInformation {
        basic: BasicLimitInformation,
        io: IoCounters,
        process_memory_limit: usize,
        job_memory_limit: usize,
        peak_process_memory_used: usize,
        peak_job_memory_used: usize,
    }

    #[link(name = "kernel32")]
    #[allow(non_snake_case)]
    unsafe extern "system" {
        fn CreateJobObjectW(attributes: *mut c_void, name: *const u16) -> Handle;
        fn AssignProcessToJobObject(job: Handle, process: Handle) -> i32;
        fn SetInformationJobObject(job: Handle, class: i32, info: *mut c_void, length: u32) -> i32;
        fn TerminateJobObject(job: Handle, exit_code: u32) -> i32;
        fn CloseHandle(object: Handle) -> i32;
        fn CreateToolhelp32Snapshot(flags: u32, process_id: u32) -> Handle;
        fn Thread32First(snapshot: Handle, entry: *mut ThreadEntry32) -> i32;
        fn Thread32Next(snapshot: Handle, entry: *mut ThreadEntry32) -> i32;
        fn OpenThread(access: u32, inherit: i32, thread_id: u32) -> Handle;
        fn ResumeThread(thread: Handle) -> u32;
    }

    pub(crate) struct Job(Option<isize>);

    impl Job {
        pub(crate) fn attach(process: *mut c_void) -> io::Result<Self> {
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

        pub(crate) fn disarm(&mut self) {
            if let Some(handle) = self.0.take() {
                // SAFETY: handle came from CreateJobObjectW and is closed once.
                unsafe { CloseHandle(handle as Handle) };
            }
        }

        pub(crate) fn set_kill_on_close(&self) -> io::Result<()> {
            let Some(handle) = self.0 else {
                return Err(io::Error::other("Job handle is closed"));
            };
            let mut info = ExtendedLimitInformation::default();
            info.basic.limit_flags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            // SAFETY: handle is a live job object and info is a sized local struct.
            let ok = unsafe {
                SetInformationJobObject(
                    handle as Handle,
                    JOB_OBJECT_EXTENDED_LIMIT_INFORMATION,
                    (&mut info as *mut ExtendedLimitInformation).cast::<c_void>(),
                    size_of::<ExtendedLimitInformation>() as u32,
                )
            };
            if ok == 0 {
                Err(io::Error::last_os_error())
            } else {
                Ok(())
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
    pub(crate) fn resume(pid: u32) -> io::Result<()> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn program() -> String {
        std::env::current_exe()
            .unwrap()
            .to_string_lossy()
            .into_owned()
    }

    fn temp_state() -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
        let root = tempfile::tempdir().unwrap();
        let home = root.path().join("state");
        let workspace = root.path().join("workspace");
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&workspace).unwrap();
        (root, home, workspace)
    }

    #[test]
    fn save_appends_valid_job_and_preserves_existing_file() {
        let (_root, home, workspace) = temp_state();
        let first = save(
            &home,
            &workspace,
            &json!({"id":"first","program":program(),"args":["-I","-V"],"tool":"run_task","seconds":15,"workflow_only":true}),
        )
        .unwrap();
        assert!(first["saved"].as_bool().unwrap());
        assert!(first["restart_required"].as_bool().unwrap());
        let jobs = load(&home).unwrap();
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs["first"].args, vec!["-I", "-V"]);
        assert!(jobs["first"].workflow_only);
        let before = std::fs::read_to_string(home.join("jobs.toml")).unwrap();
        let second = save(
            &home,
            &workspace,
            &json!({"id":"second","program":program(),"tool":"browser_snapshot","seconds":120}),
        )
        .unwrap();
        assert_eq!(second["id"].as_str(), Some("second"));
        let after = std::fs::read_to_string(home.join("jobs.toml")).unwrap();
        assert!(after.starts_with(&before));
        let jobs = load(&home).unwrap();
        assert_eq!(jobs.len(), 2);
        assert_eq!(jobs["second"].tool, "browser_snapshot");
        assert!(jobs["second"].args.is_empty());
        let error = save(
            &home,
            &workspace,
            &json!({"id":"second","program":program(),"tool":"run_task","seconds":5}),
        )
        .unwrap_err();
        assert!(error.to_string().contains("already exists"));
    }

    #[test]
    fn save_rejects_bad_inputs_without_writing() {
        let (root, home, workspace) = temp_state();
        let inside = workspace.join("tool.bin");
        std::fs::write(&inside, "not a real program").unwrap();
        let cases = [
            json!({"id":"bad name","program":program(),"tool":"run_task","seconds":5}),
            json!({"id":"missing","program":root.path().join("missing"),"tool":"run_task","seconds":5}),
            json!({"id":"inside","program":inside,"tool":"run_task","seconds":5}),
            json!({"id":"timeout","program":program(),"tool":"run_task","seconds":0}),
            json!({"id":"tool","program":program(),"tool":"read_file","seconds":5}),
            json!({"id":"toolnum","program":program(),"tool":7,"seconds":5}),
            json!({"id":"args","program":program(),"args":["ok", 2],"tool":"run_task","seconds":5}),
            json!({"id":"extra","program":program(),"tool":"run_task","seconds":5,"unknown":true}),
        ];
        for case in cases {
            assert!(save(&home, &workspace, &case).is_err(), "{case}");
        }
        assert!(!home.join("jobs.toml").exists());
        std::fs::write(home.join("jobs.toml"), "not toml =").unwrap();
        assert!(
            save(
                &home,
                &workspace,
                &json!({"id":"good","program":program(),"tool":"run_task","seconds":5}),
            )
            .is_err()
        );
        assert_eq!(
            std::fs::read_to_string(home.join("jobs.toml")).unwrap(),
            "not toml ="
        );
    }

    #[test]
    fn save_stores_canonical_program_and_rejects_invalid_existing_jobs() {
        let (root, home, workspace) = temp_state();
        let bin = root.path().join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let executable = bin.join(if cfg!(windows) { "tool.exe" } else { "tool" });
        std::fs::write(&executable, b"not executed").unwrap();
        let noncanonical = bin
            .join("..")
            .join("bin")
            .join(executable.file_name().unwrap());
        save(
            &home,
            &workspace,
            &json!({"id":"canon","program":noncanonical,"tool":"run_task","seconds":5}),
        )
        .unwrap();
        let jobs = load(&home).unwrap();
        assert_eq!(jobs["canon"].program, executable.canonicalize().unwrap());

        let path = home.join("jobs.toml");
        let broken = std::fs::read_to_string(&path)
            .unwrap()
            .replace("\"run_task\"", "\"read_file\"");
        std::fs::write(&path, &broken).unwrap();
        let error = save(
            &home,
            &workspace,
            &json!({"id":"new","program":program(),"tool":"run_task","seconds":5}),
        )
        .unwrap_err();
        assert!(error.to_string().contains("Fix existing job"), "{error}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), broken);
    }

    #[test]
    fn concurrent_saves_keep_both_jobs() {
        let (_root, home, workspace) = temp_state();
        let handles: Vec<_> = ["one", "two"]
            .into_iter()
            .map(|id| {
                let home = home.clone();
                let workspace = workspace.clone();
                std::thread::spawn(move || {
                    save(
                        &home,
                        &workspace,
                        &json!({"id":id,"program":program(),"tool":"run_task","seconds":5}),
                    )
                    .unwrap();
                })
            })
            .collect();
        for handle in handles {
            handle.join().unwrap();
        }
        let jobs = load(&home).unwrap();
        assert_eq!(jobs.len(), 2);
        assert!(jobs.contains_key("one") && jobs.contains_key("two"));
    }
}
