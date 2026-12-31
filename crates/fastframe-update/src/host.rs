//! Everything that talks to the operating system beyond reading and writing
//! files: environment variables, other programs, processes. Tests replace it
//! with a fake, so the update logic runs on every platform without spawning
//! anything.

use std::ffi::OsString;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::Result;

/// A process the updater started.
pub(crate) trait Child: Send {
    /// How it ended, in words (`exit status: 1`, `signal: 9`), once it has
    /// exited.
    fn try_wait(&mut self) -> Result<Option<String>>;
    /// Stops it and reaps it.
    fn kill(&mut self);
}

/// How long the helper waits for each step, and how often it looks.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Timing {
    /// For the helper to report that it is watching the app.
    pub(crate) helper_ready: Duration,
    /// For the app to exit after the handoff.
    pub(crate) parent_exit: Duration,
    /// For the relaunched app to acknowledge its start.
    pub(crate) app_start: Duration,
    /// For a downloaded executable to answer `--version`.
    pub(crate) version_probe: Duration,
    /// Between looks.
    pub(crate) poll: Duration,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            helper_ready: Duration::from_secs(10),
            parent_exit: Duration::from_secs(60),
            app_start: Duration::from_secs(60),
            version_probe: Duration::from_secs(10),
            poll: Duration::from_millis(50),
        }
    }
}

pub(crate) trait Host: Send + Sync {
    fn timing(&self) -> Timing {
        Timing::default()
    }
    /// The running executable, canonicalized.
    fn current_exe(&self) -> std::io::Result<PathBuf>;
    fn var(&self, key: &str) -> Option<OsString>;
    /// The user this process runs as, where the system says (Linux).
    fn user_id(&self) -> Option<u32>;
    /// Whether `program flag path` succeeds: the package manager owns `path`.
    fn package_owner(&self, program: &str, flag: &str, path: &Path) -> bool;
    /// What `program args` printed, trimmed, when it ran and succeeded with
    /// some output: a package's name, say.
    fn query(&self, program: &str, args: &[&std::ffi::OsStr]) -> Option<String>;
    /// A small text file, such as `/etc/os-release`.
    fn read_text(&self, path: &Path) -> Option<String>;
    /// Writes the archive member `entry` to the new file `destination`.
    fn extract(&self, archive: &Path, entry: &str, destination: &Path) -> Result<()>;
    /// What `executable --version` printed, trimmed.
    ///
    /// `libraries` is the folder the executable will run from, for a
    /// portable copy that replaces only its executable: the libraries
    /// beside the installed one (Solco's Dawn) are found there, as they
    /// will be once it is installed.
    fn version_output(&self, executable: &Path, libraries: Option<&Path>) -> Result<String>;
    /// Starts `executable` with `arguments` in the working `directory`. With
    /// a `log`, standard input and output are closed and standard error goes
    /// to the log; without one the child inherits them.
    fn spawn(
        &self,
        executable: &Path,
        arguments: &[OsString],
        directory: &Path,
        log: Option<File>,
    ) -> Result<Box<dyn Child>>;
    /// Writes `ready` once process `parent` is being watched, then returns
    /// when it has exited.
    fn wait_for_parent(&self, parent: u32, ready: &Path) -> Result<()>;
    /// Runs a setup program to completion; its exit code.
    fn run_installer(&self, installer: &Path, arguments: &[String]) -> Result<Option<i32>>;
    /// Windows: runs `msiexec` from the system folder with `command_line`
    /// as written, to completion; its exit code.
    fn run_msiexec(&self, command_line: &str) -> Result<Option<i32>>;
    /// Windows: points the `.lnk` shortcuts in `folders` and below whose
    /// target is `old` at `new`.
    fn repoint_windows_shortcuts(&self, folders: &[PathBuf], old: &Path, new: &Path) -> Result<()>;

    // macOS tools.
    /// A key of the bundle's Info.plist.
    fn plist(&self, bundle: &Path, key: &str) -> Result<String>;
    /// Verifies the bundle's code signature strictly and returns its team,
    /// if signed by one. For a bundle about to be installed.
    fn signing_team(&self, bundle: &Path) -> Result<Option<String>>;
    /// The team the bundle's code signature names, read without checking
    /// the bundle's files. For the installed copy, which the update
    /// replaces: Finder metadata on it, or any other change to it, fails
    /// strict verification but says nothing about the update.
    fn installed_team(&self, bundle: &Path) -> Result<Option<String>>;
    /// Whether Gatekeeper would let the bundle run.
    fn assess(&self, bundle: &Path) -> Result<bool>;
    /// Mounts a disk image read-only at `mountpoint`. The caller must have
    /// verified the image's SHA-256 before mounting it.
    fn attach(&self, image: &Path, mountpoint: &Path) -> Result<()>;
    /// Unmounts the volume at `mountpoint`, retrying and then forcing while
    /// macOS still holds it; whether nothing is mounted there now. A folder
    /// with no volume on it counts as detached.
    fn detach(&self, mountpoint: &Path) -> bool;
    /// Copies a bundle with its signature, quarantine, other extended
    /// attributes and links, removing unsigned Finder/resource-fork metadata
    /// that strict signature verification rejects from the new copy only.
    fn copy_bundle(&self, source: &Path, destination: &Path) -> Result<()>;
}

/// The real operating system.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct OsHost;

// Finder can add these unsigned attributes to an otherwise valid bundle.
// Keep quarantine, provenance and every unrelated attribute on the new copy.
fn clean_copied_bundle_metadata(mut remove: impl FnMut(&str) -> Result<()>) -> Result<()> {
    for attribute in ["com.apple.FinderInfo", "com.apple.ResourceFork"] {
        remove(attribute)?;
    }
    Ok(())
}

mod os {
    use std::ffi::OsString;
    use std::fs::{self, File, OpenOptions};
    use std::io::Read;
    use std::path::{Path, PathBuf};
    use std::process::{Command, Stdio};
    use std::time::Instant;

    use anyhow::{Context, Result, bail, ensure};

    use super::{Child, Host, OsHost};
    use crate::stage::LIMIT;

    /// Stops a query and, on Unix, the process group it leads.
    fn stop_group(child: &mut std::process::Child) {
        #[cfg(unix)]
        {
            // /bin/kill, not one from PATH: macOS and Linux both have it.
            let mut kill = Command::new("/bin/kill");
            kill.arg("-KILL")
                .arg(format!("-{}", child.id()))
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            let _ = kill.status();
        }
        let _ = child.kill();
        let _ = child.wait();
    }

    /// Keeps a console window from flashing up on Windows.
    fn hidden(command: &mut Command) {
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        #[cfg(not(windows))]
        let _ = command;
    }

    /// An AppImage started with `--appimage-extract-and-run`, where FUSE is
    /// missing, runs from a folder the runtime unpacked it to. The helper,
    /// the version probe and the relaunch are AppImages too, so they are
    /// asked to unpack themselves the same way, which the runtime reads from
    /// `APPIMAGE_EXTRACT_AND_RUN`. Everything else starts as before.
    fn extracted_like_this_one(command: &mut Command) {
        if super::runs_extracted(std::env::var_os("APPDIR").as_deref()) {
            command.env("APPIMAGE_EXTRACT_AND_RUN", "1");
        }
    }

    struct Process(std::process::Child);

    impl Child for Process {
        fn try_wait(&mut self) -> Result<Option<String>> {
            Ok(self.0.try_wait()?.map(|status| status.to_string()))
        }

        fn kill(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    impl Host for OsHost {
        fn current_exe(&self) -> std::io::Result<PathBuf> {
            std::env::current_exe()?.canonicalize()
        }

        fn var(&self, key: &str) -> Option<OsString> {
            std::env::var_os(key)
        }

        fn user_id(&self) -> Option<u32> {
            // procfs gives /proc/self the process's effective user.
            #[cfg(target_os = "linux")]
            {
                use std::os::unix::fs::MetadataExt;
                fs::metadata("/proc/self").ok().map(|proc| proc.uid())
            }
            #[cfg(not(target_os = "linux"))]
            None
        }

        fn package_owner(&self, program: &str, flag: &str, path: &Path) -> bool {
            let mut command = Command::new(program);
            command
                .arg(flag)
                .arg(path)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            hidden(&mut command);
            command.status().is_ok_and(|status| status.success())
        }

        fn query(&self, program: &str, args: &[&std::ffi::OsStr]) -> Option<String> {
            let mut command = Command::new(program);
            command
                .args(args)
                .env("LC_ALL", "C")
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null());
            hidden(&mut command);
            // Its own process group, so a timeout stops whatever it started
            // too, and the reader below sees its output close.
            #[cfg(unix)]
            std::os::unix::process::CommandExt::process_group(&mut command, 0);
            let mut child = command.spawn().ok()?;
            // A package manager that doesn't answer (a held lock, or a
            // descendant keeping its output open) gives no answer rather than
            // holding the app up: the output is read on a thread of its own,
            // and both wait under one deadline.
            let timing = self.timing();
            let start = Instant::now();
            let mut stdout = child.stdout.take()?;
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let mut output = String::new();
                let read = (&mut stdout)
                    .take(64 * 1024)
                    .read_to_string(&mut output)
                    .map(|_| output);
                let _ = tx.send(read);
            });
            let status = loop {
                if let Some(status) = child.try_wait().ok()? {
                    break status;
                }
                if start.elapsed() >= timing.version_probe {
                    stop_group(&mut child);
                    return None;
                }
                std::thread::sleep(timing.poll);
            };
            let left = timing.version_probe.saturating_sub(start.elapsed());
            let Ok(read) = rx.recv_timeout(left) else {
                // A descendant still holds the output: stop the group.
                stop_group(&mut child);
                return None;
            };
            let output = read.ok()?;
            let text = output.trim().to_owned();
            (status.success() && !text.is_empty()).then_some(text)
        }

        fn read_text(&self, path: &Path) -> Option<String> {
            let mut text = String::new();
            fs::File::open(path)
                .ok()?
                .take(LIMIT.min(4 * 1024 * 1024))
                .read_to_string(&mut text)
                .ok()?;
            Some(text)
        }

        fn extract(&self, archive: &Path, entry: &str, destination: &Path) -> Result<()> {
            let file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(destination)?;
            let mut command = Command::new("tar");
            command
                .arg("-xOf")
                .arg(archive)
                .arg(entry)
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null());
            hidden(&mut command);
            let mut child = command
                .spawn()
                .context("Cannot run tar to unpack the update")?;
            let result = (|| -> Result<()> {
                let mut stdout = child
                    .stdout
                    .take()
                    .context("Missing archive stream")?
                    .take(LIMIT + 1);
                let mut file = file;
                let count = std::io::copy(&mut stdout, &mut file)?;
                ensure!(
                    count > 0 && count <= LIMIT,
                    "The update executable has an invalid size"
                );
                ensure!(
                    child.wait()?.success(),
                    "Cannot unpack the update executable"
                );
                file.sync_all()?;
                Ok(())
            })();
            if result.is_err() {
                let _ = child.kill();
                let _ = child.wait();
            }
            result
        }

        fn version_output(&self, executable: &Path, libraries: Option<&Path>) -> Result<String> {
            let mut command = Command::new(executable);
            extracted_like_this_one(&mut command);
            if let Some(folder) = libraries {
                // Windows looks in the working folder and on PATH; Linux
                // only on its library path. The executable's own folder
                // (its `$ORIGIN`) is the staging folder, which holds no
                // libraries.
                command.current_dir(folder);
                let variable = if cfg!(windows) {
                    Some("PATH")
                } else if cfg!(target_os = "linux") {
                    Some("LD_LIBRARY_PATH")
                } else {
                    None
                };
                if let Some(variable) = variable {
                    let mut paths = vec![folder.to_path_buf()];
                    if let Some(existing) = std::env::var_os(variable) {
                        paths.extend(std::env::split_paths(&existing));
                    }
                    if let Ok(joined) = std::env::join_paths(paths) {
                        command.env(variable, joined);
                    }
                }
            }
            command
                .arg("--version")
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null());
            hidden(&mut command);
            let mut child = command
                .spawn()
                .context("The downloaded app cannot run on this computer")?;
            let timing = self.timing();
            let start = Instant::now();
            loop {
                if let Some(status) = child.try_wait()? {
                    ensure!(
                        status.success(),
                        "The downloaded app failed its startup check"
                    );
                    let mut version = String::new();
                    child
                        .stdout
                        .take()
                        .context("Missing version output")?
                        .take(4096)
                        .read_to_string(&mut version)?;
                    return Ok(version.trim().to_owned());
                }
                if start.elapsed() >= timing.version_probe {
                    let _ = child.kill();
                    let _ = child.wait();
                    bail!("The downloaded app did not answer its startup check");
                }
                std::thread::sleep(timing.poll);
            }
        }

        fn spawn(
            &self,
            executable: &Path,
            arguments: &[OsString],
            directory: &Path,
            log: Option<File>,
        ) -> Result<Box<dyn Child>> {
            let mut command = Command::new(executable);
            extracted_like_this_one(&mut command);
            command.args(arguments).current_dir(directory);
            if let Some(log) = log {
                command
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(log);
            }
            hidden(&mut command);
            Ok(Box::new(Process(command.spawn()?)))
        }

        fn wait_for_parent(&self, parent: u32, ready: &Path) -> Result<()> {
            wait_for_parent(parent, ready, self.timing())
        }

        fn run_installer(&self, installer: &Path, arguments: &[String]) -> Result<Option<i32>> {
            let mut command = Command::new(installer);
            command.args(arguments);
            hidden(&mut command);
            Ok(command.status()?.code())
        }

        fn run_msiexec(&self, command_line: &str) -> Result<Option<i32>> {
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                // From the system folder, never one found on the search path.
                let system = std::env::var_os("SystemRoot").context("SystemRoot is not set")?;
                let mut command =
                    Command::new(Path::new(&system).join("System32").join("msiexec.exe"));
                // msiexec parses its own command line: `PROPERTY="value"`
                // does not survive the quoting `args` applies.
                command.raw_arg(command_line);
                hidden(&mut command);
                Ok(command.status()?.code())
            }
            #[cfg(not(windows))]
            {
                let _ = command_line;
                bail!("Windows Installer packages install only on Windows")
            }
        }

        fn repoint_windows_shortcuts(
            &self,
            folders: &[PathBuf],
            old: &Path,
            new: &Path,
        ) -> Result<()> {
            ensure!(cfg!(windows), "Shortcuts are only repointed on Windows");
            // Shortcuts are COM objects; Windows PowerShell ships with every
            // supported Windows and reaches them without another crate.
            let mut folder_list = OsString::new();
            for folder in folders {
                folder_list.push(folder);
                folder_list.push("\n");
            }
            let mut command = Command::new("powershell.exe");
            command
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-Command",
                    crate::shortcuts::WINDOWS_SCRIPT,
                ])
                .env("FASTFRAME_OLD", old)
                .env("FASTFRAME_NEW", new)
                .env("FASTFRAME_FOLDERS", folder_list)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            hidden(&mut command);
            ensure!(
                command.status()?.success(),
                "Could not repoint the shortcuts"
            );
            Ok(())
        }

        fn plist(&self, bundle: &Path, key: &str) -> Result<String> {
            let output = Command::new("/usr/libexec/PlistBuddy")
                .args(["-c", &format!("Print :{key}")])
                .arg(bundle.join("Contents/Info.plist"))
                .output()?;
            ensure!(output.status.success(), "The app bundle is missing {key}");
            Ok(String::from_utf8(output.stdout)?.trim().to_owned())
        }

        fn signing_team(&self, bundle: &Path) -> Result<Option<String>> {
            let verify = Command::new("/usr/bin/codesign")
                .args(["--verify", "--deep", "--strict"])
                .arg(bundle)
                .output()?;
            ensure!(
                verify.status.success(),
                "The app signature could not be verified"
            );
            self.installed_team(bundle)
        }

        fn installed_team(&self, bundle: &Path) -> Result<Option<String>> {
            let output = Command::new("/usr/bin/codesign")
                .args(["--display", "--verbose=4"])
                .arg(bundle)
                .output()?;
            ensure!(
                output.status.success(),
                "Cannot read the app signing identity"
            );
            Ok(crate::macos::team_identifier(&String::from_utf8(
                output.stderr,
            )?))
        }

        fn assess(&self, bundle: &Path) -> Result<bool> {
            Ok(Command::new("/usr/sbin/spctl")
                .args(["--assess", "--type", "execute"])
                .arg(bundle)
                .output()?
                .status
                .success())
        }

        fn attach(&self, image: &Path, mountpoint: &Path) -> Result<()> {
            // Download and helper both verify the package's signed SHA-256
            // before mounting. Avoid a second full-image checksum pass;
            // bundle identity, code-signature and Gatekeeper checks follow.
            let output = Command::new("/usr/bin/hdiutil")
                .args([
                    "attach",
                    "-readonly",
                    "-nobrowse",
                    "-noverify",
                    "-mountpoint",
                ])
                .arg(mountpoint)
                .arg(image)
                .output()?;
            ensure!(
                output.status.success(),
                "macOS could not open the downloaded disk image"
            );
            Ok(())
        }

        fn detach(&self, mountpoint: &Path) -> bool {
            super::detach_volume(
                || super::is_mount_point(mountpoint),
                |force| {
                    let mut command = Command::new("/usr/bin/hdiutil");
                    command.arg("detach");
                    if force {
                        command.arg("-force");
                    }
                    command
                        .arg(mountpoint)
                        .output()
                        .is_ok_and(|output| output.status.success())
                },
                std::thread::sleep,
            )
        }

        fn copy_bundle(&self, source: &Path, destination: &Path) -> Result<()> {
            let copy = Command::new("/usr/bin/ditto")
                .arg(source)
                .arg(destination)
                .output()?;
            ensure!(copy.status.success(), "Could not copy the app bundle");
            super::clean_copied_bundle_metadata(|attribute| {
                let clean = Command::new("/usr/bin/xattr")
                    .args(["-r", "-s", "-d", attribute])
                    .arg(destination)
                    .output()?;
                ensure!(
                    clean.status.success(),
                    "Could not remove Finder metadata from the copied app bundle"
                );
                Ok(())
            })
        }
    }

    #[cfg(windows)]
    #[allow(
        unsafe_code,
        reason = "Win32 process handles have no safe wrapper in windows-sys"
    )]
    fn wait_for_parent(parent: u32, ready: &Path, timing: super::Timing) -> Result<()> {
        use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
        };
        // SAFETY: OpenProcess takes plain values and returns a handle or null.
        let process = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, parent) };
        ensure!(!process.is_null(), "Cannot watch the running app");
        let result = fs::write(ready, b"ready");
        if result.is_err() {
            // SAFETY: `process` is a handle this function opened and owns.
            unsafe {
                CloseHandle(process);
            }
        }
        result?;
        let milliseconds = u32::try_from(timing.parent_exit.as_millis()).unwrap_or(u32::MAX);
        // SAFETY: `process` is open; the wait does not take ownership.
        let outcome = unsafe { WaitForSingleObject(process, milliseconds) };
        // SAFETY: closed exactly once, after the wait.
        unsafe {
            CloseHandle(process);
        }
        ensure!(
            outcome == WAIT_OBJECT_0,
            "The app did not close within one minute"
        );
        Ok(())
    }

    #[cfg(target_os = "linux")]
    fn wait_for_parent(parent: u32, ready: &Path, timing: super::Timing) -> Result<()> {
        let process = PathBuf::from(format!("/proc/{parent}/stat"));
        let original = fs::read_to_string(&process).context("Cannot watch the running app")?;
        let identity =
            crate::host::process_identity(&original).context("Cannot identify the running app")?;
        fs::write(ready, b"ready")?;
        let start = Instant::now();
        loop {
            let current = match fs::read_to_string(&process) {
                Ok(current) => current,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => break,
                Err(error) => return Err(error).context("Cannot watch the running app"),
            };
            if crate::host::process_identity(&current) != Some(identity)
                || crate::host::is_zombie(&current)
            {
                break;
            }
            ensure!(
                start.elapsed() < timing.parent_exit,
                "The app did not close within one minute"
            );
            std::thread::sleep(timing.poll);
        }
        Ok(())
    }

    #[cfg(not(any(windows, target_os = "linux")))]
    fn wait_for_parent(parent: u32, ready: &Path, timing: super::Timing) -> Result<()> {
        fs::write(ready, b"ready")?;
        let start = Instant::now();
        while Command::new("/bin/kill")
            .args(["-0", &parent.to_string()])
            .stderr(Stdio::null())
            .status()?
            .success()
        {
            ensure!(
                start.elapsed() < timing.parent_exit,
                "The app did not close within one minute"
            );
            std::thread::sleep(timing.poll);
        }
        Ok(())
    }
}

/// Whether `$APPDIR` is a folder the AppImage runtime unpacked the app to
/// (`appimage_extracted_<digest>`), rather than its FUSE mount.
pub(crate) fn runs_extracted(appdir: Option<&std::ffi::OsStr>) -> bool {
    appdir
        .and_then(|appdir| Path::new(appdir).file_name())
        .is_some_and(|name| name.to_string_lossy().starts_with("appimage_extracted_"))
}

/// The start time field of `/proc/<pid>/stat`, which tells a process from a
/// later one that reused its id. The name field may hold spaces and
/// parentheses, so fields are counted from the last `)`.
#[cfg_attr(
    not(target_os = "linux"),
    allow(dead_code, reason = "Linux reads /proc")
)]
pub(crate) fn process_identity(stat: &str) -> Option<&str> {
    stat.rsplit_once(')')?.1.split_whitespace().nth(19)
}

#[cfg_attr(
    not(target_os = "linux"),
    allow(dead_code, reason = "Linux reads /proc")
)]
pub(crate) fn is_zombie(stat: &str) -> bool {
    stat.rsplit_once(')')
        .is_some_and(|(_, fields)| fields.trim_start().starts_with('Z'))
}

/// How often a busy disk image is asked to detach before it is forced.
const DETACH_ATTEMPTS: u32 = 5;
const DETACH_RETRY: Duration = Duration::from_secs(1);

/// Whether another volume is mounted at `path`: it sits on a different
/// device than its parent folder.
fn is_mount_point(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let parent = path
            .parent()
            .and_then(|parent| std::fs::metadata(parent).ok());
        match (std::fs::symlink_metadata(path), parent) {
            (Ok(metadata), Some(parent)) => metadata.is_dir() && metadata.dev() != parent.dev(),
            _ => false,
        }
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        false
    }
}

/// Detaches a volume with `detach(force)`, whether nothing is mounted
/// there afterwards. `mounted` is asked before every attempt, and a folder
/// with no volume on it is left to its owner: `hdiutil detach` would look
/// for the volume holding the folder instead. Gatekeeper can keep a volume
/// busy for a moment after the version probe and spctl are done with it, so
/// plain detaches are retried with `wait` between them, and only then
/// forced. The volume is
/// the updater's own: read-only, never shown in Finder, and nothing it
/// started still runs from it.
fn detach_volume(
    mut mounted: impl FnMut() -> bool,
    mut detach: impl FnMut(bool) -> bool,
    mut wait: impl FnMut(Duration),
) -> bool {
    for attempt in 1..=DETACH_ATTEMPTS {
        if !mounted() || detach(false) {
            return true;
        }
        if attempt < DETACH_ATTEMPTS {
            wait(DETACH_RETRY);
        }
    }
    !mounted() || detach(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs `detach_volume` against mount checks that answer `mounted` and
    /// detaches that answer `results` in turn, and returns its answer, the
    /// detaches asked for (true when forced), and the waits between them.
    fn detach_run(mounted: &[bool], results: &[bool]) -> (bool, Vec<bool>, Vec<Duration>) {
        let mut checks = mounted.iter().copied();
        let mut answers = results.iter().copied();
        let mut calls = Vec::new();
        let mut waits = Vec::new();
        let detached = detach_volume(
            || checks.next().expect("an unexpected mount check"),
            |force| {
                calls.push(force);
                answers.next().expect("an unexpected detach")
            },
            |pause| waits.push(pause),
        );
        (detached, calls, waits)
    }

    #[test]
    fn a_folder_without_a_volume_is_not_detached() {
        assert_eq!(detach_run(&[false], &[]), (true, vec![], vec![]));
    }

    #[test]
    fn a_volume_that_lets_go_is_detached_without_force() {
        assert_eq!(detach_run(&[true], &[true]), (true, vec![false], vec![]));
        assert_eq!(
            detach_run(&[true; 3], &[false, false, true]),
            (true, vec![false; 3], vec![DETACH_RETRY; 2])
        );
    }

    #[test]
    fn a_volume_gone_after_a_failed_detach_is_not_detached_again() {
        assert_eq!(
            detach_run(&[true, false], &[false]),
            (true, vec![false], vec![DETACH_RETRY])
        );
    }

    #[test]
    fn a_volume_that_stays_busy_is_forced_after_every_retry() {
        let attempts = DETACH_ATTEMPTS as usize;
        let mut calls = vec![false; attempts];
        calls.push(true);
        let waits = vec![DETACH_RETRY; attempts - 1];
        for forced in [true, false] {
            let mut results = vec![false; attempts];
            results.push(forced);
            assert_eq!(
                detach_run(&vec![true; attempts + 1], &results),
                (forced, calls.clone(), waits.clone())
            );
        }
    }

    #[test]
    fn only_a_folder_with_another_volume_on_it_is_a_mount_point() {
        let directory = tempfile::tempdir().unwrap();
        let folder = directory.path().join("mounted-0000000000000000");
        assert!(!is_mount_point(&folder), "missing");
        std::fs::create_dir(&folder).unwrap();
        assert!(!is_mount_point(&folder), "a plain folder");
        let file = directory.path().join("mounted-file");
        std::fs::write(&file, b"file").unwrap();
        assert!(!is_mount_point(&file), "a file");
        // devfs on macOS and devtmpfs on Linux are mounted at /dev.
        #[cfg(unix)]
        assert!(is_mount_point(Path::new("/dev")));
    }

    #[test]
    fn copied_bundle_cleanup_keeps_quarantine_and_other_attributes() {
        let mut attributes = std::collections::HashMap::from([
            ("com.apple.FinderInfo", "finder bytes"),
            ("com.apple.ResourceFork", "resource bytes"),
            ("com.apple.quarantine", "quarantine bytes"),
            ("com.apple.provenance", "provenance bytes"),
            ("app.custom", "other bytes"),
        ]);
        clean_copied_bundle_metadata(|attribute| {
            attributes.remove(attribute);
            Ok(())
        })
        .unwrap();
        assert_eq!(attributes.len(), 3);
        assert_eq!(attributes["com.apple.quarantine"], "quarantine bytes");
        assert_eq!(attributes["com.apple.provenance"], "provenance bytes");
        assert_eq!(attributes["app.custom"], "other bytes");
        clean_copied_bundle_metadata(|attribute| {
            attributes.remove(attribute);
            Ok(())
        })
        .unwrap();
        assert_eq!(attributes.len(), 3);
    }

    #[test]
    fn copied_bundle_cleanup_errors_stop_the_copy() {
        let mut calls = 0;
        let error = clean_copied_bundle_metadata(|_| {
            calls += 1;
            anyhow::bail!("permission denied")
        })
        .unwrap_err();
        assert_eq!(error.to_string(), "permission denied");
        assert_eq!(calls, 1);
    }

    #[test]
    fn process_identity_handles_spaces_and_parentheses_in_names() {
        let fields = "S 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 98765 20";
        assert_eq!(
            process_identity(&format!("42 (app (test)) {fields}")),
            Some("98765")
        );
        assert_eq!(process_identity("42 (app) S"), None);
        assert!(!is_zombie(&format!("42 (app (Z)) {fields}")));
        assert!(is_zombie("42 (app) Z 1 2"));
    }

    #[test]
    fn an_extracted_appimage_is_told_from_a_mounted_one() {
        use std::ffi::OsStr;
        assert!(runs_extracted(Some(OsStr::new(
            "/tmp/appimage_extracted_0123456789abcdef0123456789abcdef"
        ))));
        assert!(!runs_extracted(Some(OsStr::new("/tmp/.mount_spotifXyZ12"))));
        assert!(!runs_extracted(Some(OsStr::new("/"))));
        assert!(!runs_extracted(None));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn this_process_has_an_identity() {
        let current =
            std::fs::read_to_string(format!("/proc/{}/stat", std::process::id())).unwrap();
        assert!(process_identity(&current).unwrap().parse::<u64>().is_ok());
    }
}
