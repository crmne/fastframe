//! Handing a staged update to the helper, the helper itself, and the
//! relaunched app's acknowledgement.

use std::ffi::OsString;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail, ensure};

use crate::detect::Kind;
use crate::host::Host;
use crate::stage::{
    self, HELPER_LOG, Handoff, INSTALLER_LOG, JOB, MsiExit, PREVIOUS, Prepared, READY, RESULT,
    STARTED, Staged,
};
use crate::{
    APPLY_UPDATE_FLAG, UPDATE_ERROR_FLAG, UPDATE_FAILURE_FLAG, UPDATE_RECEIPT_FLAG, UpdateConfig,
};

/// What a restored app is told.
pub(crate) const RESTORED: &str =
    "The update did not finish, so nothing changed. Restart to try again.";

/// What the previous app is told when Windows finishes the update as it
/// restarts.
pub(crate) const RESTART_TO_FINISH: &str =
    "The update is installed. Restart your computer to finish it.";

/// Starts the helper and returns once it is watching this process. The app
/// must quit soon after: the helper waits one minute.
pub(crate) fn handoff(
    config: &UpdateConfig,
    host: &dyn Host,
    prepared: Prepared,
    arguments: Vec<String>,
) -> Result<()> {
    ensure!(!prepared.sample, "A sample update cannot be installed");
    let staged = prepared.staged;
    ensure!(
        stage::unused(&staged.directory),
        "This update was already tried. Download it again."
    );
    ensure!(
        stage::hash(&staged.payload)? == staged.sha256,
        "The staged update changed. Download it again."
    );
    let helper = match staged.installation.kind {
        Kind::MacBundle => crate::macos::helper(config, host, &staged)?,
        Kind::AppImage => {
            // The running executable lives inside the AppImage's mount,
            // which goes when the app quits, so the helper is a copy of
            // the AppImage itself.
            let helper = staged.file("helper");
            fs::copy(&staged.installation.executable, &helper)
                .context("Could not prepare the update helper")?;
            helper
        }
        Kind::Portable | Kind::WindowsInstaller => {
            // Windows locks a running executable, so the helper cannot be
            // the file it replaces.
            let helper = staged.file(if cfg!(windows) {
                "helper.exe"
            } else {
                "helper"
            });
            let running = host.current_exe()?;
            fs::copy(&running, &helper).context("Could not prepare the update helper")?;
            // Its libraries come along: Windows looks beside the program,
            // and a Linux program linked with `$ORIGIN` does too.
            if cfg!(any(windows, target_os = "linux")) {
                copy_libraries(&running, &staged.directory)
                    .context("Could not prepare the update helper")?;
            }
            helper
        }
    };
    let job = staged.file(JOB);
    stage::create_handoff(
        &job,
        &Handoff {
            prepared: staged.clone(),
            parent: std::process::id(),
            arguments,
        },
    )?;
    let log = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(staged.file(HELPER_LOG))?;
    // The helper runs in the staging folder, so nothing it loads or holds
    // open is a file in the app's folder that the update replaces.
    let mut child = host
        .spawn(
            &helper,
            &[APPLY_UPDATE_FLAG.into(), job.into_os_string()],
            &staged.directory,
            Some(log),
        )
        .context("Cannot start the update helper")?;
    let timing = host.timing();
    let ready = staged.file(READY);
    let start = Instant::now();
    while start.elapsed() < timing.helper_ready {
        if ready.exists() {
            return Ok(());
        }
        if child.try_wait()?.is_some() {
            bail!(
                "The update helper exited before it was ready. See {}",
                staged.file(HELPER_LOG).display()
            );
        }
        std::thread::sleep(timing.poll);
    }
    child.kill();
    bail!("The update helper did not start. Try again.")
}

/// A shared library this system loads from beside a program: `.dll` on
/// Windows, `.so` (or a versioned `.so.1`) on Linux.
fn is_library(name: &str) -> bool {
    if cfg!(windows) {
        name.to_ascii_lowercase().ends_with(".dll")
    } else {
        name.ends_with(".so") || name.contains(".so.")
    }
}

/// Copies the shared libraries beside the running `executable` into
/// `directory`, beside the helper's copy. Windows looks for a program's DLLs
/// in its own folder, then the system's, then the working directory, so
/// without them the helper either fails to start or loads the app's own DLLs
/// from its working directory and holds them while the installer has to
/// replace them. A Linux program linked with an `$ORIGIN` run path (Solco's
/// Dawn) finds its libraries only beside itself.
fn copy_libraries(executable: &Path, directory: &Path) -> Result<()> {
    let Some(folder) = executable.parent() else {
        return Ok(());
    };
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let path = entry.path();
        let library = is_library(&entry.file_name().to_string_lossy());
        if library && entry.file_type()?.is_file() {
            fs::copy(&path, directory.join(entry.file_name()))?;
        }
    }
    Ok(())
}

/// Where a launched app runs: its own folder, as its shortcut starts it, and
/// never the helper's staging folder, which a process working there would
/// keep Windows from removing.
fn app_directory(executable: &Path) -> &Path {
    executable.parent().unwrap_or(executable)
}

/// The helper: waits for the app to exit, replaces it, relaunches it with a
/// receipt and waits for its acknowledgement. Any failure after the app has
/// exited restores the previous version and restarts it with an error.
pub(crate) fn run(config: &UpdateConfig, host: &dyn Host, job: &Path) -> Result<()> {
    let mut handoff = stage::read_handoff(job)?;
    // Kept aside for rollback: replacing can rename the executable inside a
    // macOS bundle, and a rollback restores the previous bundle, which still
    // has the old name.
    let original = handoff.prepared.clone();
    original.check_layout(config, job)?;
    ensure!(
        stage::hash(&original.payload)? == original.sha256,
        "The staged update checksum changed"
    );
    for stale in [READY, STARTED, RESULT, PREVIOUS] {
        ensure!(
            !original.file(stale).exists(),
            "This update was already tried. Download it again."
        );
    }
    host.wait_for_parent(handoff.parent, &original.file(READY))?;
    // From here on something may have changed on disk, so every failure
    // rolls back to `original` and restarts the previous app.
    // `installed` is what `replace` put in place, when it got that far: an
    // update that renamed the app is undone under both names.
    let fail = |error: anyhow::Error,
                message: &str,
                arguments: &[String],
                installed: Option<&Path>|
     -> Result<()> {
        let restored = restore(config, &original, installed, host.timing().parent_exit);
        let mut failure = format!("{message}: {error:#}");
        if let Err(restoring) = &restored {
            failure.push_str(&format!("; {restoring:#}"));
            // A failed restore still restarts the app when the executable in
            // place is the previous one anyway: a Windows Installer package
            // rolls its own files back, and the copy over it may only have
            // been refused because something held the file (zapfast #1388).
            // Anything else would be restarted as "nothing changed" when the
            // update is still installed, so it stops here as before.
            if !is_previous(&original) {
                bail!(failure);
            }
        } else {
            // Only a finished rollback is marked done: the next download
            // sweeps marked folders at once, and one whose restore failed
            // keeps its backup until it counts as abandoned.
            fs::write(original.file(RESULT), &failure)?;
        }
        // A restart that fails too is added to the failure, which would
        // otherwise be lost with it.
        if let Err(restarting) = restart_with_error(
            host,
            &original.installation.executable,
            arguments,
            RESTORED,
            &failure,
        ) {
            bail!("{failure}; {restarting:#}");
        }
        match restored {
            Ok(()) => Err(error),
            Err(_) => Err(anyhow::anyhow!(failure)),
        }
    };
    let executable = match replace(config, host, &original) {
        Ok(Replaced::Now(executable)) => executable,
        Ok(Replaced::AtRestart(reason)) => {
            // Nothing to roll back: Windows puts the new files in place as
            // it restarts, and the previous app still runs until then.
            let outcome = format!(
                "Restart Windows to finish the update to {}: {reason}",
                original.version
            );
            fs::write(original.file(RESULT), &outcome)?;
            restart_with_error(
                host,
                &original.installation.executable,
                &handoff.arguments,
                RESTART_TO_FINISH,
                &outcome,
            )?;
            return Ok(());
        }
        Ok(Replaced::SetupDidNotInitialize) => {
            let error = anyhow::anyhow!(INSTALLER_FAILED);
            let result = original.file(RESULT);
            if is_previous(&original) {
                let failure = format!("Update failed: {error:#}");
                if fs::write(&result, &failure).is_ok()
                    && restart_with_error(
                        host,
                        &original.installation.executable,
                        &handoff.arguments,
                        RESTORED,
                        &failure,
                    )
                    .is_ok()
                {
                    return Err(error);
                }
                // The job is still active while the fallback restores the app.
                let _ = fs::remove_file(result);
            }
            return fail(error, "Update failed", &handoff.arguments, None);
        }
        Err(error) => return fail(error, "Update failed", &handoff.arguments, None),
    };
    if executable != original.installation.executable {
        // The relaunched app reads this same file as its receipt, so it has
        // to name the executable that is now installed.
        handoff.prepared.installation.executable = executable.clone();
        if let Err(error) = stage::rewrite_handoff(job, &handoff) {
            return fail(
                error,
                "Update failed",
                &handoff.arguments,
                Some(&executable),
            );
        }
    }
    let mut arguments: Vec<OsString> = handoff.arguments.iter().map(OsString::from).collect();
    arguments.push(UPDATE_RECEIPT_FLAG.into());
    arguments.push(job.as_os_str().to_owned());
    let started = original.file(STARTED);
    let timing = host.timing();
    let launch = (|| -> Result<()> {
        let mut child = host
            .spawn(&executable, &arguments, app_directory(&executable), None)
            .context("Could not launch the updated app")?;
        let start = Instant::now();
        loop {
            if started.is_file() {
                return Ok(());
            }
            if let Some(status) = child.try_wait()? {
                bail!("The updated app exited before opening its window ({status})");
            }
            if start.elapsed() >= timing.app_start {
                child.kill();
                bail!("The updated app did not open its window within one minute");
            }
            std::thread::sleep(timing.poll);
        }
    })();
    if let Err(error) = launch {
        return fail(
            error,
            "Update failed; restored the previous app",
            &handoff.arguments,
            Some(&executable),
        );
    }
    // The update is kept; the old name's launchers follow the new one.
    let platform = crate::detect::Platform::current();
    match original.installation.kind {
        Kind::Portable if executable != original.installation.executable => {
            crate::shortcuts::repoint(
                host,
                platform,
                &original.installation.executable,
                &executable,
            );
        }
        Kind::WindowsInstaller => {
            crate::rename::remove_legacy(config, host, platform, &executable);
        }
        _ => {}
    }
    fs::write(
        original.file(RESULT),
        format!("Updated to {}", original.version),
    )?;
    Ok(())
}

/// What `replace` did.
#[derive(Debug, PartialEq, Eq)]
enum Replaced {
    /// Installed; the executable to relaunch.
    Now(PathBuf),
    /// Installed, but Windows puts the new executable in place only as it
    /// restarts. Why, in the helper's words.
    AtRestart(String),
    /// Inno Setup failed before its installation phase.
    SetupDidNotInitialize,
}

/// Replaces the installation.
fn replace(config: &UpdateConfig, host: &dyn Host, staged: &Staged) -> Result<Replaced> {
    ensure!(
        stage::hash(&staged.payload)? == staged.sha256,
        "The staged update checksum changed"
    );
    let target = &staged.installation.executable;
    let backup = staged.file(PREVIOUS);
    match staged.installation.kind {
        Kind::MacBundle => return crate::macos::replace(config, host, staged).map(Replaced::Now),
        Kind::Portable => {
            ensure!(!backup.exists(), "This update was already applied");
            stage::backup_current(target, &backup).context("Cannot back up the current app")?;
            // A copy under a legacy name comes back under the slug.
            let installed =
                crate::rename::portable_target(config, target).unwrap_or_else(|| target.clone());
            // Windows cannot rename over an existing file.
            #[cfg(windows)]
            fs::remove_file(target).context("The app is still running or cannot be replaced")?;
            if let Err(error) = fs::rename(&staged.payload, &installed) {
                #[cfg(windows)]
                fs::copy(&backup, target).context("Could not restore the previous app")?;
                return Err(error).context("Could not replace the app");
            }
            if installed != *target {
                if let Err(error) = crate::rename::retire(target, &installed) {
                    crate::rename::undo_portable(target, &installed, &backup)
                        .context("Could not restore the previous app")?;
                    return Err(error).context("Could not rename the app");
                }
                return Ok(Replaced::Now(installed));
            }
        }
        Kind::AppImage => {
            stage::backup_current(target, &backup).context("Cannot back up the current app")?;
            // The staging folder sits beside the AppImage, on the same file
            // system, so one rename replaces it: whatever starts it
            // meanwhile gets the old file or the new one, never part of
            // either. It keeps the permissions the AppImage has now.
            let permissions = fs::metadata(target)
                .context("Cannot read the current app")?
                .permissions();
            fs::set_permissions(&staged.payload, permissions)
                .context("Could not prepare the update")?;
            fs::rename(&staged.payload, target).context("Could not replace the app")?;
        }
        Kind::WindowsInstaller => {
            stage::backup_current(target, &backup).context("Cannot back up the current app")?;
            let directory = target.parent().context("Missing installation directory")?;
            let log = staged.file(INSTALLER_LOG);
            if stage::is_msi(&staged.payload) {
                if let Some(reason) = install_msi(config, host, staged, directory, &log)? {
                    return Ok(Replaced::AtRestart(reason));
                }
            } else {
                let code = host.run_installer(
                    &staged.payload,
                    &stage::installer_arguments(directory, &log),
                )?;
                // Inno Setup code 1 is an initialization failure, not a rollback:
                // https://jrsoftware.org/ishelp/topic_setupexitcodes.htm
                // A setup script that changes files before returning it is not covered.
                if cfg!(windows) && code == Some(1) {
                    return Ok(Replaced::SetupDidNotInitialize);
                }
                ensure!(code == Some(0), INSTALLER_FAILED);
            }
            // An app still running under a legacy name comes back under its
            // own, which the setup program installed beside it.
            if let Some(own) = crate::rename::own_executable(config, target) {
                return Ok(Replaced::Now(own));
            }
        }
    }
    Ok(Replaced::Now(target.clone()))
}

const INSTALLER_FAILED: &str = "The installer failed. See the update installer log.";

/// Runs a Windows Installer package into `directory`, and checks that the
/// executable it leaves is no longer the one backed up as `previous`, so the
/// relaunch never starts the old app as if it were the update. Returns why,
/// when Windows replaces the executable only as it restarts.
fn install_msi(
    config: &UpdateConfig,
    host: &dyn Host,
    staged: &Staged,
    directory: &Path,
    log: &Path,
) -> Result<Option<String>> {
    let target = &staged.installation.executable;
    let backup = staged.file(PREVIOUS);
    let unchanged = || -> Result<bool> {
        let installed =
            crate::rename::own_executable(config, target).unwrap_or_else(|| target.clone());
        Ok(stage::hash(&installed)? == stage::hash(&backup)?)
    };
    let package = &staged.payload;
    let mut exit =
        stage::msi_exit(host.run_msiexec(&stage::msi_command_line(package, directory, log))?);
    ensure!(exit != MsiExit::Failed, INSTALLER_FAILED);
    if exit == MsiExit::Installed && unchanged()? {
        // Spotifast #1055: Windows Installer has this very package
        // registered already, from an earlier attempt whose rollback put
        // only the previous executable back. Installing it again then
        // checks the product, replaces nothing and succeeds, so it is
        // installed again in full.
        exit = stage::msi_exit(
            host.run_msiexec(&stage::msi_reinstall_command_line(package, directory, log))?,
        );
        ensure!(exit != MsiExit::Failed, INSTALLER_FAILED);
    }
    if !unchanged()? {
        return Ok(None);
    }
    ensure!(
        exit == MsiExit::RestartPending,
        "The installer left the previous version in place. See the update installer log."
    );
    Ok(Some(format!(
        "Windows Installer asked for a restart and replaces {} then",
        target.display()
    )))
}

/// Puts the previous version back, if a backup was taken. `installed` is the
/// executable `replace` returned, if it returned. A copy over an executable
/// another process holds open is retried for up to `patience`.
fn restore(
    config: &UpdateConfig,
    staged: &Staged,
    installed: Option<&Path>,
    patience: Duration,
) -> Result<()> {
    if staged.installation.kind == Kind::MacBundle {
        return crate::macos::restore(config, staged, installed);
    }
    let backup = staged.file(PREVIOUS);
    let target = &staged.installation.executable;
    if staged.installation.kind == Kind::AppImage {
        // A rename, not a copy: the AppImage that failed may still be
        // running, and Linux refuses to write into a running executable.
        if backup.is_file() {
            fs::rename(&backup, target).context("Could not restore the previous app")?;
        }
        return Ok(());
    }
    if staged.installation.kind == Kind::Portable
        && let Some(renamed) = installed.filter(|installed| installed != target)
    {
        return crate::rename::undo_portable(target, renamed, &backup)
            .context("Could not restore the previous app");
    }
    if backup.is_file() {
        copy_when_free(&backup, &staged.installation.executable, patience)
            .context("Could not restore the previous app")?;
    }
    Ok(())
}

/// Whether the installed executable is the backed-up previous one, byte for
/// byte. A missing or unreadable file is not.
fn is_previous(staged: &Staged) -> bool {
    let hash = |path: &Path| stage::hash(path).ok();
    let previous = hash(&staged.file(PREVIOUS));
    previous.is_some() && previous == hash(&staged.installation.executable)
}

/// Copies `from` over `to`, waiting up to `patience` while another process
/// holds `to` open. Right after a failed install, Windows Installer's own
/// rollback or a virus scanner can still have the executable open for a
/// moment (zapfast #1388: os error 32).
fn copy_when_free(from: &Path, to: &Path, patience: Duration) -> std::io::Result<u64> {
    let deadline = Instant::now() + patience;
    loop {
        match fs::copy(from, to) {
            Err(error) if held_open(&error) && Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(50));
            }
            done => return done,
        }
    }
}

/// Windows' sharing and lock violations: another process has the file open.
fn held_open(error: &std::io::Error) -> bool {
    cfg!(windows) && matches!(error.raw_os_error(), Some(32 | 33))
}

/// Starts the previous app again with `message` for the user and `failure`
/// for its log.
fn restart_with_error(
    host: &dyn Host,
    executable: &Path,
    arguments: &[String],
    message: &str,
    failure: &str,
) -> Result<()> {
    let mut arguments: Vec<OsString> = arguments.iter().map(OsString::from).collect();
    arguments.push(UPDATE_ERROR_FLAG.into());
    arguments.push(message.into());
    arguments.push(UPDATE_FAILURE_FLAG.into());
    arguments.push(failure.into());
    host.spawn(executable, &arguments, app_directory(executable), None)
        .context("Could not restart the previous app")?;
    Ok(())
}

/// Tells the waiting helper that the relaunched app is up, by writing
/// `started` next to the receipt. Accepts receipts written by older helpers
/// too, with the same checks.
pub(crate) fn acknowledge(config: &UpdateConfig, host: &dyn Host, job: &Path) -> Result<()> {
    let handoff = stage::read_handoff(job)?;
    let staged = &handoff.prepared;
    staged
        .check_layout(config, job)
        .context("Invalid update receipt")?;
    // An AppImage runs from its mount; the installation is the file.
    let running = if staged.installation.kind == Kind::AppImage {
        PathBuf::from(
            host.var("APPIMAGE")
                .context("The updated app is not running from an AppImage")?,
        )
        .canonicalize()?
    } else {
        host.current_exe()?
    };
    ensure!(
        running == staged.installation.executable.canonicalize()?,
        "The receipt belongs to a different installation"
    );
    ensure!(
        config.current_version == staged.version,
        "The updated app reports the wrong version"
    );
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(staged.file(STARTED))
        .context("The update was already acknowledged")?;
    file.write_all(config.current_version.as_bytes())?;
    // Earlier updates are over; this one's helper is still finishing.
    if let Some(parent) = staged.directory.parent() {
        stage::sweep(config, host, parent, Some(&staged.directory));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::Installation;
    use crate::testing::{Behaviour, FakeHost};
    use crate::tests::ZAPFAST;

    const NEXT: UpdateConfig = UpdateConfig {
        current_version: "0.17.0",
        ..ZAPFAST
    };

    /// An installed portable app and a staged, hashed replacement.
    fn staged(root: &Path) -> Staged {
        let executable = root.join("zapfast");
        fs::write(&executable, b"old executable").unwrap();
        let installation = Installation {
            executable: executable.canonicalize().unwrap(),
            kind: Kind::Portable,
        };
        let directory = stage::staging(&ZAPFAST, &FakeHost::default(), &installation).unwrap();
        let payload = directory.join("zapfast");
        fs::write(&payload, b"new executable").unwrap();
        Staged {
            sha256: stage::hash(&payload).unwrap(),
            installation,
            directory,
            payload,
            version: "0.17.0".into(),
            published_at: None,
        }
    }

    fn prepared(staged: Staged) -> Prepared {
        Prepared {
            staged,
            sample: false,
        }
    }

    fn write_job(staged: &Staged) -> PathBuf {
        let job = staged.file(JOB);
        stage::create_handoff(
            &job,
            &Handoff {
                prepared: staged.clone(),
                parent: 4242,
                arguments: vec!["--verbose".into()],
            },
        )
        .unwrap();
        job
    }

    #[test]
    fn handoff_copies_itself_writes_the_job_and_waits_for_ready() {
        let root = tempfile::tempdir().unwrap();
        let staged = staged(root.path());
        let running = root.path().join("running-app");
        fs::write(&running, b"running app").unwrap();
        let host = FakeHost::default()
            .with_current_exe(&running)
            .on_spawn(Behaviour::WriteReady);
        handoff(
            &ZAPFAST,
            &host,
            prepared(staged.clone()),
            vec!["--verbose".into()],
        )
        .unwrap();
        let helper = staged.file(if cfg!(windows) {
            "helper.exe"
        } else {
            "helper"
        });
        assert_eq!(fs::read(&helper).unwrap(), b"running app");
        let spawned = host.spawned();
        assert_eq!(spawned.len(), 1);
        assert_eq!(spawned[0].executable, helper);
        assert_eq!(
            spawned[0].arguments,
            [OsString::from("--apply-update"), staged.file(JOB).into()]
        );
        assert!(spawned[0].logged, "the helper's errors go to helper.log");
        assert_eq!(
            spawned[0].directory, staged.directory,
            "the helper holds nothing in the app's folder"
        );
        assert!(staged.file(HELPER_LOG).is_file());
        let job = stage::read_handoff(&staged.file(JOB)).unwrap();
        assert_eq!(job.prepared, staged);
        assert_eq!(job.parent, std::process::id());
        assert_eq!(job.arguments, ["--verbose"]);
    }

    /// The helper's copy finds the app's DLLs beside it, so it neither fails
    /// to start nor loads them from the app's folder.
    #[test]
    fn the_helper_takes_copies_of_the_apps_libraries() {
        let root = tempfile::tempdir().unwrap();
        let app = root.path().join("app");
        let staging = root.path().join("staging");
        fs::create_dir_all(app.join("resources.dll")).unwrap();
        fs::create_dir_all(&staging).unwrap();
        fs::write(app.join("solco.exe"), b"app").unwrap();
        fs::write(app.join("webgpu_dawn.dll"), b"dawn").unwrap();
        fs::write(app.join("VCRUNTIME140.DLL"), b"runtime").unwrap();
        fs::write(app.join("solco-installer.txt"), b"marker").unwrap();
        fs::write(app.join("libwebgpu_dawn.so"), b"linux dawn").unwrap();
        fs::write(app.join("libonnx.so.1"), b"versioned").unwrap();
        fs::write(app.join("solco.sources"), b"not a library").unwrap();
        copy_libraries(&app.join("solco.exe"), &staging).unwrap();
        let mut copied: Vec<_> = fs::read_dir(&staging)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        copied.sort();
        if cfg!(windows) {
            assert_eq!(copied, ["VCRUNTIME140.DLL", "webgpu_dawn.dll"]);
            assert_eq!(fs::read(staging.join("webgpu_dawn.dll")).unwrap(), b"dawn");
        } else {
            // A Linux app linked with `$ORIGIN` finds them beside itself.
            assert_eq!(copied, ["libonnx.so.1", "libwebgpu_dawn.so"]);
            assert_eq!(
                fs::read(staging.join("libwebgpu_dawn.so")).unwrap(),
                b"linux dawn"
            );
        }
    }

    #[test]
    fn handoff_reports_a_helper_that_dies_or_never_gets_ready() {
        for (behaviour, message) in [
            (Behaviour::Exit(false), "exited before it was ready"),
            (Behaviour::Hang, "did not start"),
        ] {
            let root = tempfile::tempdir().unwrap();
            let staged = staged(root.path());
            let host = FakeHost::default()
                .with_current_exe(&staged.installation.executable)
                .on_spawn(behaviour);
            let error = handoff(&ZAPFAST, &host, prepared(staged), Vec::new()).unwrap_err();
            assert!(error.to_string().contains(message), "{error:#}");
        }
    }

    #[test]
    fn handoff_into_a_used_folder_cannot_report_success() {
        // PR #185: a stale `ready` would make handoff return before a helper
        // watches the app; a stale `started` would skip rollback.
        for marker in [READY, STARTED, RESULT, PREVIOUS, JOB, HELPER_LOG] {
            let root = tempfile::tempdir().unwrap();
            let staged = staged(root.path());
            fs::write(staged.file(marker), b"stale").unwrap();
            let host = FakeHost::default()
                .with_current_exe(&staged.installation.executable)
                .on_spawn(Behaviour::WriteReady);
            let error = handoff(&ZAPFAST, &host, prepared(staged), Vec::new()).unwrap_err();
            assert!(
                error.to_string().contains("already tried"),
                "{marker}: {error:#}"
            );
            assert!(host.spawned().is_empty(), "{marker}");
        }
    }

    #[test]
    fn handoff_refuses_a_changed_payload_and_samples() {
        let root = tempfile::tempdir().unwrap();
        let staged = staged(root.path());
        fs::write(&staged.payload, b"tampered").unwrap();
        let host = FakeHost::default().on_spawn(Behaviour::WriteReady);
        assert!(handoff(&ZAPFAST, &host, prepared(staged.clone()), Vec::new()).is_err());
        let sample = Prepared::sample(staged.installation.clone(), "0.17.0");
        assert!(handoff(&ZAPFAST, &host, sample, Vec::new()).is_err());
        assert!(host.spawned().is_empty());
    }

    #[test]
    fn the_helper_installs_relaunches_with_a_receipt_and_records_success() {
        let root = tempfile::tempdir().unwrap();
        let staged = staged(root.path());
        let job = write_job(&staged);
        let host = FakeHost::default().on_spawn(Behaviour::Acknowledge);
        run(&ZAPFAST, &host, &job).unwrap();
        assert_eq!(
            fs::read(&staged.installation.executable).unwrap(),
            b"new executable"
        );
        assert_eq!(fs::read(staged.file(PREVIOUS)).unwrap(), b"old executable");
        assert!(staged.file(READY).is_file());
        assert_eq!(
            fs::read_to_string(staged.file(RESULT)).unwrap(),
            "Updated to 0.17.0"
        );
        assert_eq!(host.waited_for(), [4242]);
        let spawned = host.spawned();
        assert_eq!(spawned.len(), 1);
        assert_eq!(spawned[0].executable, staged.installation.executable);
        assert_eq!(
            Some(spawned[0].directory.as_path()),
            staged.installation.executable.parent(),
            "the app runs in its folder, not the staging folder"
        );
        assert_eq!(
            spawned[0].arguments,
            [
                OsString::from("--verbose"),
                "--update-receipt".into(),
                job.clone().into()
            ]
        );
        assert!(!spawned[0].logged);
    }

    /// The app is `zapfast-gui` beside a `zapfast` command-line tool: the
    /// helper installs and rolls back the app only, and the tool is left
    /// alone either way.
    #[test]
    fn a_named_portable_executable_is_installed_and_rolled_back_alone() {
        let config = UpdateConfig {
            portable_executable: Some("zapfast-gui"),
            ..ZAPFAST
        };
        for acknowledged in [true, false] {
            let root = tempfile::tempdir().unwrap();
            let tool = root.path().join("zapfast");
            fs::write(&tool, b"old tool").unwrap();
            let executable = root.path().join("zapfast-gui");
            fs::write(&executable, b"old executable").unwrap();
            let installation = Installation {
                executable: executable.canonicalize().unwrap(),
                kind: Kind::Portable,
            };
            let directory = stage::staging(&config, &FakeHost::default(), &installation).unwrap();
            let payload = directory.join("zapfast-gui");
            fs::write(&payload, b"new executable").unwrap();
            let staged = Staged {
                sha256: stage::hash(&payload).unwrap(),
                installation,
                directory,
                payload,
                version: "0.17.0".into(),
                published_at: None,
            };
            let job = write_job(&staged);
            let host = FakeHost::default().on_spawn(if acknowledged {
                Behaviour::Acknowledge
            } else {
                Behaviour::Exit(true)
            });
            let result = run(&config, &host, &job);
            assert_eq!(result.is_ok(), acknowledged);
            assert_eq!(
                fs::read(&executable).unwrap(),
                if acknowledged {
                    &b"new executable"[..]
                } else {
                    &b"old executable"[..]
                }
            );
            assert_eq!(fs::read(&tool).unwrap(), b"old tool");
            for spawned in host.spawned() {
                assert_eq!(spawned.executable, staged.installation.executable);
            }
        }
    }

    #[test]
    fn an_app_that_never_acknowledges_is_rolled_back_and_told_why() {
        for (behaviour, message) in [
            (Behaviour::Exit(true), "exited before opening its window"),
            (Behaviour::Hang, "within one minute"),
        ] {
            let root = tempfile::tempdir().unwrap();
            let staged = staged(root.path());
            let job = write_job(&staged);
            let host = FakeHost::default().on_spawn(behaviour);
            let error = run(&ZAPFAST, &host, &job).unwrap_err();
            assert!(error.to_string().contains(message), "{error:#}");
            assert_eq!(
                fs::read(&staged.installation.executable).unwrap(),
                b"old executable"
            );
            let result = fs::read_to_string(staged.file(RESULT)).unwrap();
            assert!(
                result.starts_with("Update failed; restored the previous app: "),
                "{result}"
            );
            let spawned = host.spawned();
            assert_eq!(spawned.len(), 2);
            assert_eq!(
                spawned[1].arguments,
                [
                    OsString::from("--verbose"),
                    "--update-error".into(),
                    RESTORED.into(),
                    "--update-failure".into(),
                    result.into()
                ]
            );
            assert_eq!(spawned[1].executable, staged.installation.executable);
            assert_eq!(
                Some(spawned[1].directory.as_path()),
                staged.installation.executable.parent()
            );
        }
    }

    #[test]
    fn a_failed_replacement_restarts_the_untouched_app() {
        let root = tempfile::tempdir().unwrap();
        let staged = staged(root.path());
        let job = write_job(&staged);
        // Something already sits where the backup goes... but not a marker
        // run() checks for: a partial file blocks the backup's create_new.
        fs::write(staged.file("previous.partial"), b"left over").unwrap();
        let host = FakeHost::default().on_spawn(Behaviour::Acknowledge);
        assert!(run(&ZAPFAST, &host, &job).is_err());
        assert_eq!(
            fs::read(&staged.installation.executable).unwrap(),
            b"old executable"
        );
        assert!(
            fs::read_to_string(staged.file(RESULT))
                .unwrap()
                .starts_with("Update failed: ")
        );
        let spawned = host.spawned();
        assert_eq!(spawned.len(), 1, "only the restart");
        assert!(
            spawned[0]
                .arguments
                .contains(&OsString::from("--update-error"))
        );
    }

    #[test]
    fn the_windows_installer_runs_silently_into_the_same_folder() {
        let root = tempfile::tempdir().unwrap();
        let mut staged = staged(root.path());
        staged.installation.kind = Kind::WindowsInstaller;
        let job = write_job(&staged);
        let host = FakeHost::default().on_spawn(Behaviour::Acknowledge);
        run(&ZAPFAST, &host, &job).unwrap();
        let installs = host.installers();
        assert_eq!(installs.len(), 1);
        assert_eq!(installs[0].0, staged.payload);
        assert!(installs[0].1.contains(&"/VERYSILENT".to_owned()));
        assert!(installs[0].1.contains(&format!(
            "/DIR={}",
            stage::installer_path(root.path().canonicalize().unwrap().as_path())
        )));
        assert_eq!(fs::read(staged.file(PREVIOUS)).unwrap(), b"old executable");
        let host = FakeHost::default()
            .on_spawn(Behaviour::Acknowledge)
            .failing_installer();
        let root = tempfile::tempdir().unwrap();
        let mut staged = self::staged(root.path());
        staged.installation.kind = Kind::WindowsInstaller;
        let job = write_job(&staged);
        let error = run(&ZAPFAST, &host, &job).unwrap_err();
        assert!(error.to_string().contains("installer failed"), "{error:#}");
        assert_eq!(
            fs::read(&staged.installation.executable).unwrap(),
            b"old executable"
        );
    }

    #[cfg(windows)]
    #[test]
    fn setup_initialization_failure_restarts_the_held_unchanged_app() {
        use std::os::windows::fs::OpenOptionsExt;

        let root = tempfile::tempdir().unwrap();
        let mut staged = staged(root.path());
        staged.installation.kind = Kind::WindowsInstaller;
        let _held = OpenOptions::new()
            .read(true)
            .share_mode(1) // FILE_SHARE_READ
            .open(&staged.installation.executable)
            .unwrap();
        let host = FakeHost::default().with_installer_exit(1);
        let error = run(&ZAPFAST, &host, &write_job(&staged)).unwrap_err();
        assert_eq!(error.to_string(), INSTALLER_FAILED);
        assert!(staged.file(RESULT).is_file());
        assert_eq!(host.spawned().len(), 1);
    }

    #[cfg(windows)]
    #[test]
    fn setup_initialization_failure_restores_a_retired_legacy_app_if_launch_fails() {
        use std::sync::Mutex;

        let root = tempfile::tempdir().unwrap();
        let mut staged = staged(root.path());
        staged.installation.kind = Kind::WindowsInstaller;
        let legacy = staged
            .installation
            .executable
            .with_file_name("fastsapp.exe");
        fs::rename(&staged.installation.executable, &legacy).unwrap();
        staged.installation.executable = legacy.clone();
        let result = staged.file(RESULT);
        let first = Mutex::new(true);
        let host = FakeHost::default()
            .with_installer_exit(1)
            .before_spawn(move || {
                assert!(result.is_file(), "record the outcome before launching");
                if std::mem::take(&mut *first.lock().unwrap()) {
                    // A concurrently opened current-name app can retire the old name.
                    fs::remove_file(&legacy).unwrap();
                    bail!("legacy executable was retired");
                }
                assert_eq!(fs::read(&legacy).unwrap(), b"old executable");
                Ok(())
            });
        let error = run(&ZAPFAST, &host, &write_job(&staged)).unwrap_err();
        assert_eq!(
            host.spawned().len(),
            2,
            "refused launch, then restart after restore"
        );
        assert_eq!(error.to_string(), INSTALLER_FAILED);
    }

    #[cfg(windows)]
    #[test]
    fn setup_initialization_failure_clears_result_if_restart_and_restore_fail() {
        use std::os::windows::fs::OpenOptionsExt;

        let root = tempfile::tempdir().unwrap();
        let mut staged = staged(root.path());
        staged.installation.kind = Kind::WindowsInstaller;
        let _held = OpenOptions::new()
            .read(true)
            .share_mode(1) // FILE_SHARE_READ
            .open(&staged.installation.executable)
            .unwrap();
        let host = FakeHost::default().with_installer_exit(1).failing_spawn();
        let error = run(&ZAPFAST, &host, &write_job(&staged)).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("Could not restore the previous app"),
            "{error:#}"
        );
        assert_eq!(host.spawned().len(), 2, "shortcut and fallback restart");
        assert!(
            !staged.file(RESULT).exists(),
            "failed restore must not look finished"
        );
    }

    #[cfg(windows)]
    #[test]
    fn setup_preparation_failure_still_attempts_the_restore_before_restart() {
        use std::os::windows::fs::OpenOptionsExt;

        let root = tempfile::tempdir().unwrap();
        let mut staged = staged(root.path());
        staged.installation.kind = Kind::WindowsInstaller;
        let _held = OpenOptions::new()
            .read(true)
            .share_mode(1) // FILE_SHARE_READ
            .open(&staged.installation.executable)
            .unwrap();
        let host = FakeHost::default().with_installer_exit(7);
        let error = run(&ZAPFAST, &host, &write_job(&staged)).unwrap_err();
        assert!(
            error
                .to_string()
                .contains("Could not restore the previous app"),
            "{error:#}"
        );
        assert!(!staged.file(RESULT).exists(), "copy did not finish");
        assert_eq!(host.spawned().len(), 1);
    }

    /// A release with a Windows Installer package: `msiexec` installs it
    /// silently into the same folder, and a failed install, or a start that
    /// never comes, restores the previous app.
    #[test]
    fn a_windows_installer_package_runs_through_msiexec() {
        for code in [Some(0), Some(3010)] {
            let root = tempfile::tempdir().unwrap();
            let staged = msi_update(root.path());
            let job = write_job(&staged);
            let host = FakeHost::default()
                .on_spawn(Behaviour::Acknowledge)
                .then_msiexec(
                    code,
                    Some((&staged.installation.executable, b"new executable")),
                );
            run(&ZAPFAST, &host, &job).unwrap();
            assert!(host.installers().is_empty(), "no setup program");
            let directory = root.path().canonicalize().unwrap();
            assert_eq!(
                host.msiexec_runs(),
                [stage::msi_command_line(
                    &staged.payload,
                    &directory,
                    &staged.file(INSTALLER_LOG)
                )]
            );
            assert_eq!(fs::read(staged.file(PREVIOUS)).unwrap(), b"old executable");
            assert_eq!(
                fs::read_to_string(staged.file(RESULT)).unwrap(),
                "Updated to 0.17.0"
            );
        }
        for (code, behaviour) in [
            (Some(1603), Behaviour::Acknowledge),
            (None, Behaviour::Acknowledge),
            (Some(0), Behaviour::Exit(false)),
        ] {
            let root = tempfile::tempdir().unwrap();
            let staged = msi_update(root.path());
            let job = write_job(&staged);
            let host = FakeHost::default().on_spawn(behaviour).then_msiexec(
                code,
                Some((&staged.installation.executable, b"new executable")),
            );
            assert!(run(&ZAPFAST, &host, &job).is_err(), "{code:?}");
            assert_eq!(
                fs::read(&staged.installation.executable).unwrap(),
                b"old executable"
            );
            let spawned = host.spawned();
            assert_eq!(
                spawned.last().unwrap().arguments[1..3],
                [OsString::from("--update-error"), RESTORED.into()]
            );
        }
    }

    /// zapfast #1388: when putting the previous executable back fails after
    /// a failed install and the update is still in place, the helper stops
    /// as before rather than restart it as "nothing changed". Its error names
    /// both failures, and the folder stays unmarked, keeping its backup.
    #[test]
    fn a_failed_restore_over_the_update_does_not_restart_it() {
        let root = tempfile::tempdir().unwrap();
        let staged = msi_update(root.path());
        let job = write_job(&staged);
        let executable = staged.installation.executable.clone();
        // Whatever sits at the executable's path now cannot be copied over.
        let host = FakeHost::default()
            .on_spawn(Behaviour::Acknowledge)
            .then_msiexec(Some(1603), None)
            .after_msiexec(move || {
                fs::remove_file(&executable).unwrap();
                fs::create_dir(&executable).unwrap();
            });
        let error = run(&ZAPFAST, &host, &job).unwrap_err().to_string();
        assert!(error.starts_with("Update failed: "), "{error}");
        assert!(
            error.contains("Could not restore the previous app"),
            "{error}"
        );
        // Unmarked, so the next download's sweep keeps the backup.
        assert!(!staged.file(RESULT).exists());
        assert!(staged.file(PREVIOUS).is_file());
        assert!(host.spawned().is_empty(), "nothing restarted");
    }

    /// zapfast #1388: a failed restore over an executable that is the previous
    /// one anyway (Windows Installer rolled itself back, and something still
    /// holds the file for writing) restarts the previous app with the
    /// rollback message and both failures, instead of leaving it closed.
    #[cfg(windows)]
    #[test]
    fn a_failed_restore_over_the_previous_app_still_restarts_it() {
        use std::os::windows::fs::OpenOptionsExt;
        use std::sync::{Arc, Mutex};
        let root = tempfile::tempdir().unwrap();
        let staged = msi_update(root.path());
        let job = write_job(&staged);
        let executable = staged.installation.executable.clone();
        let held = Arc::new(Mutex::new(None));
        let holder = Arc::clone(&held);
        let host = FakeHost::default()
            .on_spawn(Behaviour::Acknowledge)
            .then_msiexec(Some(1603), None)
            .after_msiexec(move || {
                // Readable, never writable, for longer than the helper waits.
                const FILE_SHARE_READ: u32 = 1;
                let file = OpenOptions::new()
                    .read(true)
                    .share_mode(FILE_SHARE_READ)
                    .open(&executable)
                    .unwrap();
                *holder.lock().unwrap() = Some(file);
            });
        let error = run(&ZAPFAST, &host, &job).unwrap_err().to_string();
        held.lock().unwrap().take();
        assert!(
            error.contains("Could not restore the previous app"),
            "{error}"
        );
        assert!(!staged.file(RESULT).exists());
        assert!(staged.file(PREVIOUS).is_file());
        let spawned = host.spawned();
        assert_eq!(spawned.len(), 1, "only the restart");
        assert_eq!(spawned[0].executable, staged.installation.executable);
        assert_eq!(
            spawned[0].arguments[1..],
            [
                OsString::from("--update-error"),
                RESTORED.into(),
                "--update-failure".into(),
                error.into()
            ]
        );
    }

    /// A previous app that cannot be restarted either does not hide why the
    /// update failed: the helper returns both failures.
    #[test]
    fn a_failed_restart_keeps_the_update_failure() {
        let root = tempfile::tempdir().unwrap();
        let staged = msi_update(root.path());
        let job = write_job(&staged);
        let host = FakeHost::default()
            .then_msiexec(Some(1603), None)
            .failing_spawn();
        let error = run(&ZAPFAST, &host, &job).unwrap_err().to_string();
        assert!(error.contains(INSTALLER_FAILED), "{error}");
        assert!(
            error.contains("Could not restart the previous app"),
            "{error}"
        );
        assert_eq!(
            fs::read(&staged.installation.executable).unwrap(),
            b"old executable"
        );
    }

    /// zapfast #1388: right after a failed install another process can hold
    /// the executable open for a moment (os error 32). The restore waits for
    /// it and puts the previous version back.
    #[cfg(windows)]
    #[test]
    fn a_restore_waits_for_an_executable_held_open() {
        use std::os::windows::fs::OpenOptionsExt;
        use std::sync::{Arc, Mutex};
        let root = tempfile::tempdir().unwrap();
        let staged = msi_update(root.path());
        let job = write_job(&staged);
        let executable = staged.installation.executable.clone();
        let held = Arc::new(Mutex::new(None));
        let holder = Arc::clone(&held);
        let host = FakeHost::default()
            .on_spawn(Behaviour::Acknowledge)
            .then_msiexec(Some(1603), None)
            .after_msiexec(move || {
                // No sharing: as a scanner holding the file, for 50 ms of
                // the helper's 200 ms patience.
                let file = OpenOptions::new()
                    .read(true)
                    .share_mode(0)
                    .open(&executable)
                    .unwrap();
                *holder.lock().unwrap() = Some(file);
                let release = Arc::clone(&holder);
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(50));
                    release.lock().unwrap().take();
                });
            });
        assert!(run(&ZAPFAST, &host, &job).is_err());
        assert!(held.lock().unwrap().is_none(), "the hold ended");
        assert_eq!(
            fs::read(&staged.installation.executable).unwrap(),
            b"old executable"
        );
        let result = fs::read_to_string(staged.file(RESULT)).unwrap();
        assert!(!result.contains("Could not restore"), "{result}");
    }

    fn msi_update(root: &Path) -> Staged {
        let mut staged = staged(root);
        staged.installation.kind = Kind::WindowsInstaller;
        let payload = staged.file("zapfast-v0.17.0-x86_64-pc-windows-msvc.msi");
        fs::rename(&staged.payload, &payload).unwrap();
        staged.payload = payload;
        staged
    }

    /// Spotifast #1055: a rollback put the previous executable back while
    /// Windows Installer kept the new version registered. Installing the
    /// same package again then exits 0 having replaced nothing, so the
    /// helper relaunched the previous app as the update, which refused the
    /// receipt ("The updated app reports the wrong version") and was rolled
    /// back again, on every attempt. Now the helper sees the executable is
    /// unchanged and installs the package again in full.
    #[test]
    fn a_package_windows_installer_already_registered_is_installed_again() {
        let root = tempfile::tempdir().unwrap();
        let staged = msi_update(root.path());
        let job = write_job(&staged);
        let executable = &staged.installation.executable;
        let host = FakeHost::default()
            .on_spawn(Behaviour::Acknowledge)
            .then_msiexec(Some(0), None)
            .then_msiexec(Some(0), Some((executable, b"new executable")));
        run(&ZAPFAST, &host, &job).unwrap();
        let directory = root.path().canonicalize().unwrap();
        let log = staged.file(INSTALLER_LOG);
        assert_eq!(
            host.msiexec_runs(),
            [
                stage::msi_command_line(&staged.payload, &directory, &log),
                stage::msi_reinstall_command_line(&staged.payload, &directory, &log),
            ]
        );
        assert_eq!(fs::read(executable).unwrap(), b"new executable");
        assert_eq!(
            fs::read_to_string(staged.file(RESULT)).unwrap(),
            "Updated to 0.17.0"
        );
        let spawned = host.spawned();
        assert_eq!(spawned.len(), 1, "only the updated app");
        assert!(
            spawned[0]
                .arguments
                .contains(&OsString::from("--update-receipt"))
        );

        // Installing it again changes nothing either: a failure, rolled
        // back, and never a relaunch of the previous app as the update.
        let root = tempfile::tempdir().unwrap();
        let staged = msi_update(root.path());
        let job = write_job(&staged);
        let host = FakeHost::default()
            .on_spawn(Behaviour::Acknowledge)
            .msiexec_exits_with(Some(0));
        let error = run(&ZAPFAST, &host, &job).unwrap_err();
        assert!(
            error.to_string().contains("left the previous version"),
            "{error:#}"
        );
        assert_eq!(host.msiexec_runs().len(), 2);
        let spawned = host.spawned();
        assert_eq!(spawned.len(), 1, "only the restart");
        assert_eq!(
            spawned[0].arguments[1..3],
            [OsString::from("--update-error"), RESTORED.into()]
        );
    }

    /// Exit code 3010 (or 1641) with the executable unchanged: Windows
    /// replaces it when it restarts. Rolling back would undo nothing and
    /// leave Windows Installer with the new version registered, so the
    /// helper restarts the previous app and says a restart finishes the
    /// update.
    #[test]
    fn an_update_windows_finishes_at_restart_is_not_rolled_back() {
        for script in [
            vec![Some(3010)],
            vec![Some(1641)],
            vec![Some(0), Some(3010)],
        ] {
            let root = tempfile::tempdir().unwrap();
            let staged = msi_update(root.path());
            let job = write_job(&staged);
            let mut host = FakeHost::default().on_spawn(Behaviour::Acknowledge);
            for code in &script {
                host = host.then_msiexec(*code, None);
            }
            run(&ZAPFAST, &host, &job).unwrap();
            assert_eq!(host.msiexec_runs().len(), script.len(), "{script:?}");
            let executable = &staged.installation.executable;
            assert_eq!(fs::read(executable).unwrap(), b"old executable");
            let result = fs::read_to_string(staged.file(RESULT)).unwrap();
            assert!(
                result.starts_with("Restart Windows to finish the update to 0.17.0: "),
                "{result}"
            );
            let spawned = host.spawned();
            assert_eq!(spawned.len(), 1, "{script:?}");
            assert_eq!(&spawned[0].executable, executable);
            assert_eq!(
                spawned[0].arguments,
                [
                    OsString::from("--verbose"),
                    "--update-error".into(),
                    RESTART_TO_FINISH.into(),
                    "--update-failure".into(),
                    result.into(),
                ]
            );
        }
    }

    /// Spotifast #582: an installation still running as `fastpotify.exe`
    /// comes back as the `spotifast.exe` its setup program installed, and
    /// the old file goes once that start succeeds. A failed start restarts
    /// the old name, which still works.
    #[test]
    fn an_installer_update_moves_a_legacy_name_onto_the_slug() {
        const SPOTIFAST: UpdateConfig = UpdateConfig {
            legacy_names: &["fastpotify"],
            ..UpdateConfig::new("crmne/spotifast", "Spotifast", "spotifast", "0.10.3")
        };
        for acknowledges in [true, false] {
            let root = tempfile::tempdir().unwrap();
            let root = root.path().canonicalize().unwrap();
            let legacy = root.join("fastpotify.exe");
            fs::write(&legacy, b"old executable").unwrap();
            // What the setup program leaves beside it.
            let own = root.join("spotifast.exe");
            fs::write(&own, b"new executable").unwrap();
            let installation = Installation {
                executable: legacy.clone(),
                kind: Kind::WindowsInstaller,
            };
            let directory =
                stage::staging(&SPOTIFAST, &FakeHost::default(), &installation).unwrap();
            let payload = directory.join("spotifast-v0.10.4-x86_64-pc-windows-msvc-setup.exe");
            fs::write(&payload, b"setup").unwrap();
            let staged = Staged {
                sha256: stage::hash(&payload).unwrap(),
                installation,
                directory,
                payload,
                version: "0.10.4".into(),
                published_at: None,
            };
            let job = write_job(&staged);
            let host = FakeHost::default().on_spawn(if acknowledges {
                Behaviour::Acknowledge
            } else {
                Behaviour::Exit(false)
            });
            let result = run(&SPOTIFAST, &host, &job);
            let spawned = host.spawned();
            assert_eq!(spawned[0].executable, own);
            if acknowledges {
                result.unwrap();
                assert_eq!(
                    stage::read_handoff(&job)
                        .unwrap()
                        .prepared
                        .installation
                        .executable,
                    own,
                    "the receipt names the executable that starts"
                );
                assert!(!legacy.exists(), "the old name is gone");
                assert!(own.is_file());
            } else {
                assert!(result.is_err());
                assert_eq!(spawned.len(), 2);
                assert_eq!(spawned[1].executable, legacy);
                assert_eq!(fs::read(&legacy).unwrap(), b"old executable");
            }
        }
    }

    /// A portable copy still called `fastpotify` updates to `spotifast`. On
    /// Unix the old name stays as a link for scripts; a failed start puts
    /// the old file back under the old name and removes the new one.
    #[test]
    fn a_portable_copy_moves_off_a_legacy_name() {
        const SPOTIFAST: UpdateConfig = UpdateConfig {
            legacy_names: &["fastpotify"],
            ..UpdateConfig::new("crmne/spotifast", "Spotifast", "spotifast", "0.10.3")
        };
        let extension = std::env::consts::EXE_SUFFIX;
        for acknowledges in [true, false] {
            let root = tempfile::tempdir().unwrap();
            let root = root.path().canonicalize().unwrap();
            let legacy = root.join(format!("fastpotify{extension}"));
            fs::write(&legacy, b"old executable").unwrap();
            let installation = Installation {
                executable: legacy.clone(),
                kind: Kind::Portable,
            };
            let directory =
                stage::staging(&SPOTIFAST, &FakeHost::default(), &installation).unwrap();
            let payload = directory.join(format!("spotifast{extension}"));
            fs::write(&payload, b"new executable").unwrap();
            let staged = Staged {
                sha256: stage::hash(&payload).unwrap(),
                installation,
                directory,
                payload,
                version: "0.10.4".into(),
                published_at: None,
            };
            let job = write_job(&staged);
            let host = FakeHost::default().on_spawn(if acknowledges {
                Behaviour::Acknowledge
            } else {
                Behaviour::Exit(false)
            });
            let result = run(&SPOTIFAST, &host, &job);
            let own = root.join(format!("spotifast{extension}"));
            let spawned = host.spawned();
            assert_eq!(spawned[0].executable, own);
            if acknowledges {
                result.unwrap();
                assert_eq!(fs::read(&own).unwrap(), b"new executable");
                assert_eq!(
                    stage::read_handoff(&job)
                        .unwrap()
                        .prepared
                        .installation
                        .executable,
                    own
                );
                if cfg!(unix) {
                    assert_eq!(fs::read(&legacy).unwrap(), b"new executable", "a link");
                } else {
                    assert!(!legacy.exists());
                }
            } else {
                assert!(result.is_err());
                assert_eq!(spawned[1].executable, legacy);
                assert!(fs::symlink_metadata(&own).is_err());
                assert!(!fs::symlink_metadata(&legacy).unwrap().is_symlink());
                assert_eq!(fs::read(&legacy).unwrap(), b"old executable");
            }
        }
    }

    /// A portable copy keeps its settings in `<slug>-data` beside it (see
    /// `fastframe-dirs`). Installing, rolling back, moving off a legacy name
    /// and sweeping the staging folders all leave that folder as it was.
    #[test]
    fn a_portable_update_keeps_the_data_folder_beside_it() {
        const SPOTIFAST: UpdateConfig = UpdateConfig {
            legacy_names: &["fastpotify"],
            ..UpdateConfig::new("crmne/spotifast", "Spotifast", "spotifast", "0.10.3")
        };
        let extension = std::env::consts::EXE_SUFFIX;
        for (name, acknowledges) in [
            ("spotifast", true),
            ("spotifast", false),
            ("fastpotify", true),
            ("fastpotify", false),
        ] {
            let root = tempfile::tempdir().unwrap();
            let root = root.path().canonicalize().unwrap();
            let data = root.join("spotifast-data");
            fs::create_dir_all(data.join("state")).unwrap();
            fs::write(data.join("state").join("session.json"), b"signed in").unwrap();
            fs::write(
                root.join("spotifast-portable.txt"),
                b"spotifast-portable-v1",
            )
            .unwrap();
            let executable = root.join(format!("{name}{extension}"));
            fs::write(&executable, b"old executable").unwrap();
            let installation = Installation {
                executable: executable.clone(),
                kind: Kind::Portable,
            };
            let directory =
                stage::staging(&SPOTIFAST, &FakeHost::default(), &installation).unwrap();
            let payload = directory.join(format!("spotifast{extension}"));
            fs::write(&payload, b"new executable").unwrap();
            let staged = Staged {
                sha256: stage::hash(&payload).unwrap(),
                installation,
                directory,
                payload,
                version: "0.10.4".into(),
                published_at: None,
            };
            let job = write_job(&staged);
            let host = FakeHost::default().on_spawn(if acknowledges {
                Behaviour::Acknowledge
            } else {
                Behaviour::Exit(false)
            });
            assert_eq!(run(&SPOTIFAST, &host, &job).is_ok(), acknowledges);
            stage::sweep(&SPOTIFAST, &host, &root, None);
            assert!(!staged.directory.exists(), "{name} {acknowledges}");
            assert_eq!(
                fs::read(data.join("state").join("session.json")).unwrap(),
                b"signed in",
                "{name} {acknowledges}"
            );
            assert_eq!(
                fs::read(root.join("spotifast-portable.txt")).unwrap(),
                b"spotifast-portable-v1"
            );
        }
    }

    #[test]
    fn the_helper_refuses_a_job_from_a_used_or_foreign_folder() {
        for marker in [READY, STARTED, RESULT, PREVIOUS] {
            let root = tempfile::tempdir().unwrap();
            let staged = staged(root.path());
            let job = write_job(&staged);
            fs::write(staged.file(marker), b"stale").unwrap();
            let host = FakeHost::default().on_spawn(Behaviour::Acknowledge);
            assert!(run(&ZAPFAST, &host, &job).is_err(), "{marker}");
            assert!(host.waited_for().is_empty(), "{marker}");
            assert_eq!(
                fs::read(&staged.installation.executable).unwrap(),
                b"old executable"
            );
        }
        // A job that points the payload outside its folder.
        let root = tempfile::tempdir().unwrap();
        let mut staged = staged(root.path());
        let outside = root.path().join("elsewhere");
        fs::write(&outside, b"new executable").unwrap();
        staged.payload = outside;
        let job = write_job(&staged);
        let host = FakeHost::default();
        assert!(run(&ZAPFAST, &host, &job).is_err());
        assert!(host.waited_for().is_empty());
    }

    /// Spotifast #538 through the helper: the download renames the bundle's
    /// executable, the receipt names the new one, and a rollback restarts
    /// the old one. Bundles are only accepted on macOS.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_renamed_bundle_executable_is_relaunched_and_rolled_back_by_its_old_name() {
        use crate::testing::bundle;
        const SPOTIFAST: UpdateConfig = UpdateConfig {
            legacy_names: &["fastpotify"],
            macos: crate::MacConfig {
                bundle_ids: &["rocks.spotifast.Spotifast"],
                executable_names: &["fastpotify", "Spotifast"],
                legacy_bundle_names: &["Fastpotify.app"],
            },
            ..UpdateConfig::new("crmne/spotifast", "Spotifast", "spotifast", "0.10.1")
        };
        for acknowledges in [true, false] {
            let root = tempfile::tempdir().unwrap();
            let root = root.path().canonicalize().unwrap();
            let app = root.join("Spotifast.app");
            bundle(&app, "fastpotify", b"old executable", b"old metadata");
            let installation = Installation {
                executable: app.join("Contents/MacOS/fastpotify"),
                kind: Kind::MacBundle,
            };
            let directory =
                stage::staging(&SPOTIFAST, &FakeHost::default(), &installation).unwrap();
            let payload = directory.join("spotifast-v0.11.0-macos-universal.dmg");
            fs::write(&payload, b"disk image").unwrap();
            let staged = Staged {
                sha256: stage::hash(&payload).unwrap(),
                installation: installation.clone(),
                directory,
                payload: payload.clone(),
                version: "0.11.0".into(),
                published_at: None,
            };
            let job = write_job(&staged);
            let host = FakeHost::default()
                .with_image(&payload, |volume| {
                    bundle(
                        &volume.join("Spotifast.app"),
                        "Spotifast",
                        b"new executable",
                        b"new metadata",
                    );
                })
                .with_any_bundle("rocks.spotifast.Spotifast", "Spotifast", "0.11.0")
                .with_version_output("spotifast 0.11.0")
                .on_spawn(if acknowledges {
                    Behaviour::Acknowledge
                } else {
                    Behaviour::Exit(false)
                });
            let result = run(&SPOTIFAST, &host, &job);
            let spawned = host.spawned();
            if acknowledges {
                result.unwrap();
                let renamed = app.join("Contents/MacOS/Spotifast");
                assert_eq!(spawned[0].executable, renamed);
                assert_eq!(
                    stage::read_handoff(&job)
                        .unwrap()
                        .prepared
                        .installation
                        .executable,
                    renamed,
                    "the receipt names the installed executable"
                );
                assert_eq!(fs::read(&renamed).unwrap(), b"new executable");
            } else {
                assert!(result.is_err());
                assert_eq!(spawned.len(), 2);
                assert_eq!(spawned[1].executable, installation.executable);
                assert_eq!(
                    fs::read(&installation.executable).unwrap(),
                    b"old executable"
                );
                assert_eq!(
                    fs::read(staged.file("failed.app/Contents/MacOS/Spotifast")).unwrap(),
                    b"new executable"
                );
            }
        }
    }

    /// A bundle still called `Fastpotify.app` comes back as `Spotifast.app`,
    /// and a failed start puts `Fastpotify.app` back.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_legacy_bundle_name_is_renamed_and_rolled_back() {
        use crate::testing::bundle;
        const SPOTIFAST: UpdateConfig = UpdateConfig {
            legacy_names: &["fastpotify"],
            macos: crate::MacConfig {
                bundle_ids: &["rocks.spotifast.Spotifast"],
                executable_names: &["fastpotify", "Spotifast"],
                legacy_bundle_names: &["Fastpotify.app"],
            },
            ..UpdateConfig::new("crmne/spotifast", "Spotifast", "spotifast", "0.10.3")
        };
        for acknowledges in [true, false] {
            let root = tempfile::tempdir().unwrap();
            let root = root.path().canonicalize().unwrap();
            let legacy = root.join("Fastpotify.app");
            bundle(&legacy, "Spotifast", b"old executable", b"old metadata");
            let installation = Installation {
                executable: legacy.join("Contents/MacOS/Spotifast"),
                kind: Kind::MacBundle,
            };
            let directory =
                stage::staging(&SPOTIFAST, &FakeHost::default(), &installation).unwrap();
            let payload = directory.join("spotifast-v0.10.4-macos-universal.dmg");
            fs::write(&payload, b"disk image").unwrap();
            let staged = Staged {
                sha256: stage::hash(&payload).unwrap(),
                installation: installation.clone(),
                directory,
                payload: payload.clone(),
                version: "0.10.4".into(),
                published_at: None,
            };
            let job = write_job(&staged);
            let host = FakeHost::default()
                .with_image(&payload, |volume| {
                    bundle(
                        &volume.join("Spotifast.app"),
                        "Spotifast",
                        b"new executable",
                        b"new metadata",
                    );
                })
                .with_any_bundle("rocks.spotifast.Spotifast", "Spotifast", "0.10.4")
                .with_version_output("spotifast 0.10.4")
                .on_spawn(if acknowledges {
                    Behaviour::Acknowledge
                } else {
                    Behaviour::Exit(false)
                });
            let result = run(&SPOTIFAST, &host, &job);
            let spawned = host.spawned();
            let renamed = root.join("Spotifast.app/Contents/MacOS/Spotifast");
            assert_eq!(spawned[0].executable, renamed);
            if acknowledges {
                result.unwrap();
                assert_eq!(fs::read(&renamed).unwrap(), b"new executable");
                assert!(!legacy.exists(), "the old bundle name is gone");
            } else {
                assert!(result.is_err());
                assert_eq!(spawned[1].executable, installation.executable);
                assert_eq!(
                    fs::read(&installation.executable).unwrap(),
                    b"old executable"
                );
                assert!(!root.join("Spotifast.app").exists());
            }
        }
    }

    #[test]
    fn a_receipt_is_acknowledged_once_by_the_installed_version() {
        let root = tempfile::tempdir().unwrap();
        let staged = staged(root.path());
        let job = write_job(&staged);
        let host = FakeHost::default().with_current_exe(&staged.installation.executable);
        let error = acknowledge(&ZAPFAST, &host, &job).unwrap_err();
        assert!(error.to_string().contains("wrong version"), "{error:#}");
        let earlier = staged
            .directory
            .with_file_name(".zapfast-update-00000000000000ee");
        fs::create_dir(&earlier).unwrap();
        fs::write(earlier.join(RESULT), b"Updated to 0.16.0").unwrap();
        acknowledge(&NEXT, &host, &job).unwrap();
        assert_eq!(fs::read_to_string(staged.file(STARTED)).unwrap(), "0.17.0");
        assert!(!earlier.exists(), "an earlier update's folder is swept");
        assert!(
            staged.directory.is_dir(),
            "this update's helper still works there"
        );
        assert!(acknowledge(&NEXT, &host, &job).is_err(), "only once");
        let other = root.path().join("other-copy");
        fs::write(&other, b"x").unwrap();
        let host = FakeHost::default().with_current_exe(&other);
        fs::remove_file(staged.file(STARTED)).unwrap();
        let error = acknowledge(&NEXT, &host, &job).unwrap_err();
        assert!(
            error.to_string().contains("different installation"),
            "{error:#}"
        );
        assert!(!staged.file(STARTED).exists());
    }

    /// An installed AppImage and a staged, hashed replacement. The app runs
    /// from inside the AppImage's mount, so the running executable is
    /// another file.
    fn staged_appimage(root: &Path) -> Staged {
        let appimage = root.join("Spotifast.AppImage");
        fs::write(&appimage, b"old appimage").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&appimage, fs::Permissions::from_mode(0o750)).unwrap();
        }
        let installation = Installation {
            executable: appimage.canonicalize().unwrap(),
            kind: Kind::AppImage,
        };
        let directory = stage::staging(&ZAPFAST, &FakeHost::default(), &installation).unwrap();
        let payload = directory.join("zapfast-0.17.0-x86_64.AppImage");
        fs::write(&payload, b"new appimage").unwrap();
        Staged {
            sha256: stage::hash(&payload).unwrap(),
            installation,
            directory,
            payload,
            version: "0.17.0".into(),
            published_at: None,
        }
    }

    #[test]
    fn an_appimages_helper_is_a_copy_of_the_appimage() {
        let root = tempfile::tempdir().unwrap();
        let staged = staged_appimage(root.path());
        let mounted = root.path().join(".mount_spotif/usr/bin/spotifast");
        fs::create_dir_all(mounted.parent().unwrap()).unwrap();
        fs::write(&mounted, b"the program inside").unwrap();
        let host = FakeHost::default()
            .with_current_exe(&mounted)
            .on_spawn(Behaviour::WriteReady);
        handoff(&ZAPFAST, &host, prepared(staged.clone()), Vec::new()).unwrap();
        let helper = staged.file("helper");
        assert_eq!(fs::read(&helper).unwrap(), b"old appimage");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&helper).unwrap().permissions().mode() & 0o777,
                0o750,
                "the helper runs"
            );
        }
        assert_eq!(host.spawned()[0].executable, helper);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn an_appimage_is_renamed_into_place_and_rolled_back_by_rename() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        for acknowledges in [true, false] {
            let root = tempfile::tempdir().unwrap();
            let staged = staged_appimage(root.path());
            let target = &staged.installation.executable;
            let inode = fs::metadata(&staged.payload).unwrap().ino();
            let job = write_job(&staged);
            let host = FakeHost::default().on_spawn(if acknowledges {
                Behaviour::Acknowledge
            } else {
                Behaviour::Exit(false)
            });
            let result = run(&ZAPFAST, &host, &job);
            let spawned = host.spawned();
            assert_eq!(spawned[0].executable, *target, "the AppImage relaunches");
            assert_eq!(Some(spawned[0].directory.as_path()), target.parent());
            if acknowledges {
                result.unwrap();
                assert_eq!(fs::read(target).unwrap(), b"new appimage");
                assert_eq!(
                    fs::metadata(target).unwrap().ino(),
                    inode,
                    "the download itself, renamed over the AppImage"
                );
                assert_eq!(
                    fs::metadata(target).unwrap().permissions().mode() & 0o777,
                    0o750
                );
                assert_eq!(fs::read(staged.file(PREVIOUS)).unwrap(), b"old appimage");
                assert_eq!(
                    fs::read_to_string(staged.file(RESULT)).unwrap(),
                    "Updated to 0.17.0"
                );
            } else {
                assert!(result.is_err());
                assert_eq!(fs::read(target).unwrap(), b"old appimage");
                assert_eq!(
                    fs::metadata(target).unwrap().permissions().mode() & 0o777,
                    0o750
                );
                assert_eq!(spawned.len(), 2);
                assert_eq!(spawned[1].executable, *target);
                assert!(
                    spawned[1]
                        .arguments
                        .contains(&OsString::from("--update-error"))
                );
            }
            // Nothing but the AppImage and its staging folder.
            assert_eq!(fs::read_dir(root.path()).unwrap().count(), 2);
        }
    }

    /// The relaunched app runs from the AppImage's mount: the receipt is
    /// for it when `$APPIMAGE` names the installed file.
    #[cfg(target_os = "linux")]
    #[test]
    fn an_appimage_receipt_is_matched_by_its_file() {
        let root = tempfile::tempdir().unwrap();
        let staged = staged_appimage(root.path());
        let job = write_job(&staged);
        let mounted = root.path().join("inside");
        fs::write(&mounted, b"x").unwrap();
        let without = FakeHost::default().with_current_exe(&mounted);
        assert!(acknowledge(&NEXT, &without, &job).is_err());
        let other = root.path().join("Other.AppImage");
        fs::write(&other, b"x").unwrap();
        let elsewhere = FakeHost::default()
            .with_current_exe(&mounted)
            .with_var("APPIMAGE", other.as_os_str());
        let error = acknowledge(&NEXT, &elsewhere, &job).unwrap_err();
        assert!(
            error.to_string().contains("different installation"),
            "{error:#}"
        );
        let host = FakeHost::default()
            .with_current_exe(&mounted)
            .with_var("APPIMAGE", staged.installation.executable.as_os_str());
        acknowledge(&NEXT, &host, &job).unwrap();
        assert_eq!(fs::read_to_string(staged.file(STARTED)).unwrap(), "0.17.0");
    }
}
