//! The backend as a child process, ended together with everything it started.

use std::ffi::OsStr;
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use crate::config::LaunchConfig;

pub const HOST: &str = "127.0.0.1";

pub struct Launch<'a> {
    pub config: &'a LaunchConfig,
    pub base: &'a Path,
    pub port: u16,
    pub token: &'a str,
    /// Pages with these addresses may call the backend.
    pub origins: &'a str,
    pub data: &'a Path,
    pub log: &'a Path,
}

pub struct Process {
    child: Child,
    #[cfg(windows)]
    job: job::Job,
}

impl Process {
    pub fn start(launch: &Launch) -> io::Result<Self> {
        let config = launch.config;
        let folder = launch.base.join(&config.dir);
        if !folder.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("no folder {}", folder.display()),
            ));
        }
        let mut command = Command::new(find(&config.program, launch.base));
        let log = File::create(launch.log)?;
        command
            .args(config.args.iter().map(|arg| launch.fill(arg)))
            .current_dir(folder)
            .envs(&config.env)
            .env("APP_HOST", HOST)
            .env("APP_PORT", launch.port.to_string())
            .env("APP_TOKEN", launch.token)
            .env("APP_ORIGINS", launch.origins)
            .env("APP_DATA_DIR", launch.data)
            .env("PYTHONUTF8", "1")
            .env("PYTHONUNBUFFERED", "1")
            .stdin(Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(log);
        clean_environment(&mut command);
        Self::spawn(command, &config.program)
    }

    fn spawn(mut command: Command, program: &str) -> io::Result<Self> {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt as _;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt as _;
            command.process_group(0);
        }
        #[cfg(target_os = "linux")]
        {
            use std::os::unix::process::CommandExt as _;
            // If the app itself is killed, the kernel ends the backend.
            // SAFETY: prctl is a plain system call, allowed between fork and exec.
            unsafe {
                command.pre_exec(|| {
                    if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) == -1 {
                        return Err(io::Error::last_os_error());
                    }
                    Ok(())
                });
            }
        }
        #[cfg(windows)]
        let job = job::Job::new()?;
        #[cfg_attr(not(windows), expect(unused_mut))]
        let mut child = command
            .spawn()
            .map_err(|error| io::Error::new(error.kind(), format!("{program}: {error}")))?;
        #[cfg(windows)]
        if let Err(error) = job.add(&child) {
            let _ = child.kill();
            return Err(error);
        }
        Ok(Self {
            child,
            #[cfg(windows)]
            job,
        })
    }

    pub fn exited(&mut self) -> Option<ExitStatus> {
        self.child.try_wait().ok().flatten()
    }

    /// Gives the backend time to finish on its own. The rest is ended on drop.
    pub fn wait(&mut self, limit: Duration) {
        let deadline = Instant::now() + limit;
        while self.exited().is_none() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        #[cfg(windows)]
        self.job.end();
        #[cfg(unix)]
        // SAFETY: the group was created for this child and holds only its processes.
        unsafe {
            libc::kill(-(self.child.id() as i32), libc::SIGKILL);
        }
        let _ = self.child.wait();
    }
}

impl Launch<'_> {
    fn fill(&self, argument: &str) -> String {
        argument
            .replace("{host}", HOST)
            .replace("{port}", &self.port.to_string())
            .replace("{data}", &self.data.display().to_string())
    }
}

/// A path starts from the base folder, a bare name is searched in PATH.
fn find(program: &str, base: &Path) -> PathBuf {
    if program.contains(['/', '\\']) {
        return base.join(program.strip_prefix("./").unwrap_or(program));
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    search(program, &path).unwrap_or_else(|| program.into())
}

/// `npm`, `pnpm`, and `yarn` are `.cmd` files on Windows. The system does not
/// find them by a bare name.
fn search(program: &str, path: &OsStr) -> Option<PathBuf> {
    let endings: &[&str] = if cfg!(windows) && Path::new(program).extension().is_none() {
        &[".exe", ".cmd", ".bat"]
    } else {
        &[""]
    };
    std::env::split_paths(path).find_map(|folder| {
        endings
            .iter()
            .map(|ending| folder.join(format!("{program}{ending}")))
            .find(|file| file.is_file())
    })
}

/// An AppImage points these variables at its own libraries. They do not fit the
/// programs of the system, such as Python or Node.js.
fn clean_environment(command: &mut Command) {
    if cfg!(target_os = "linux") && std::env::var_os("APPIMAGE").is_some() {
        for name in ["LD_LIBRARY_PATH", "PYTHONHOME", "PYTHONPATH"] {
            command.env_remove(name);
        }
    }
}

#[cfg(windows)]
mod job {
    //! A job object ends the whole process tree, even if the app itself crashes:
    //! `uv` and `npm` start the real server as their own child.

    use std::io;
    use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle};
    use std::process::Child;

    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject, TerminateJobObject,
    };

    pub struct Job(OwnedHandle);

    impl Job {
        pub fn new() -> io::Result<Self> {
            // SAFETY: both arguments are optional; the result is checked before use.
            let handle = unsafe { CreateJobObjectW(std::ptr::null(), std::ptr::null()) };
            if handle.is_null() {
                return Err(io::Error::last_os_error());
            }
            // SAFETY: the handle is valid and has no other owner.
            let job = Self(unsafe { OwnedHandle::from_raw_handle(handle) });
            let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            // SAFETY: the pointer and the size describe `limits`, which outlives the call.
            let done = unsafe {
                SetInformationJobObject(
                    job.0.as_raw_handle(),
                    JobObjectExtendedLimitInformation,
                    (&raw const limits).cast(),
                    size_of_val(&limits) as u32,
                )
            };
            check(done)?;
            Ok(job)
        }

        pub fn add(&self, child: &Child) -> io::Result<()> {
            // SAFETY: both handles are open for the duration of the call.
            check(unsafe {
                AssignProcessToJobObject(self.0.as_raw_handle(), child.as_raw_handle())
            })
        }

        pub fn end(&self) {
            // SAFETY: the job handle is open.
            unsafe { TerminateJobObject(self.0.as_raw_handle(), 1) };
        }
    }

    fn check(done: i32) -> io::Result<()> {
        if done == 0 {
            Err(io::Error::last_os_error())
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_starts_from_the_base_folder() {
        let base = Path::new("base");
        assert_eq!(find("./backend.exe", base), base.join("backend.exe"));
        assert_eq!(find("bin/server", base), base.join("bin/server"));
    }

    #[test]
    fn an_unknown_name_is_left_for_the_error_message() {
        assert_eq!(
            find("no-such-program", Path::new("base")),
            Path::new("no-such-program")
        );
    }

    #[test]
    fn a_script_is_found_by_its_bare_name() {
        let folder = tempfile::tempdir().unwrap();
        let name = if cfg!(windows) { "tool.cmd" } else { "tool" };
        std::fs::write(folder.path().join(name), "").unwrap();
        assert_eq!(
            search("tool", folder.path().as_os_str()),
            Some(folder.path().join(name))
        );
        assert_eq!(search("other", folder.path().as_os_str()), None);
    }
}
