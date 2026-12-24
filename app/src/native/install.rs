//! Waveline is one file. When that file is called "Waveline-Setup" it puts itself where programs belong, for this person
//! only and without asking for an administrator, and opens from there. Windows can take it away again like any other app.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};
use windows::core::{Interface, Result, HSTRING, PCWSTR};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Registry::{
    RegDeleteKeyValueW, RegDeleteTreeW, RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_DWORD, REG_SZ, RRF_RT_REG_SZ,
};
use windows::Win32::UI::Shell::{FOLDERID_LocalAppData, FOLDERID_Programs, IShellLinkW, SHGetKnownFolderPath, ShellLink, KF_FLAG_DEFAULT};

/// No black window for a moment.
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// Where everything goes.
struct Place {
    folder: PathBuf,
    /// In the Start menu.
    link: PathBuf,
    /// Where Windows looks for what is installed.
    entry: String,
    /// Where Windows looks for what to open when somebody signs in.
    run: String,
}

/// Does what the name of this file or its first word asks for. Says whether that was all there was to do.
pub fn asked() -> Result<bool> {
    let me = env::current_exe().map_err(windows::core::Error::from)?;
    let named = me.file_stem().is_some_and(|name| name.to_string_lossy().to_lowercase().contains("setup"));
    let word = env::args().nth(1);
    match word.as_deref() {
        Some("--uninstall") => {
            super::clock::end_other();
            usual()?.leave(true).map(|()| true)
        }
        None if named => {
            super::clock::end_other();
            let app = usual()?.settle(&me)?;
            Command::new(app).spawn()?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

/// The folder for a newer Waveline, if this one is installed and not just a file somewhere.
pub fn newer() -> Option<PathBuf> {
    let place = usual().ok()?;
    let is = env::current_exe().ok()?.canonicalize().ok()? == place.app().canonicalize().ok()?;
    (is || cfg!(feature = "rehearsal")).then(|| if cfg!(feature = "rehearsal") { env::temp_dir().join("waveline-rehearsal-newer") } else { place.newer() })
}

/// Whether Waveline opens when somebody signs in. A test only pretends.
pub fn starts() -> bool {
    !cfg!(feature = "rehearsal") && usual().is_ok_and(|place| place.starts())
}

pub fn set_starts(on: bool) -> Result<()> {
    if cfg!(feature = "rehearsal") {
        return Ok(());
    }
    usual()?.set_starts(on.then(env::current_exe).transpose()?.as_deref())
}

fn usual() -> Result<Place> {
    let of = |id| -> Result<PathBuf> {
        // SAFETY: Windows hands over a text that is ours to give back.
        unsafe {
            let path = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None)?;
            let text = path.to_string();
            CoTaskMemFree(Some(path.0.cast()));
            Ok(PathBuf::from(text?))
        }
    };
    Ok(Place {
        folder: of(&FOLDERID_LocalAppData)?.join("Programs").join("Waveline"),
        link: of(&FOLDERID_Programs)?.join("Waveline.lnk"),
        entry: "Waveline".into(),
        run: r"Software\Microsoft\Windows\CurrentVersion\Run".into(),
    })
}

impl Place {
    fn app(&self) -> PathBuf {
        self.folder.join("Waveline.exe")
    }

    fn newer(&self) -> PathBuf {
        self.folder.join("newer")
    }

    fn old(&self) -> PathBuf {
        self.folder.join("Waveline.old.exe")
    }

    fn key(&self) -> HSTRING {
        format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{}", self.entry).into()
    }

    fn starts(&self) -> bool {
        // SAFETY: only asks whether it is there.
        unsafe { RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(&self.run), &HSTRING::from(&self.entry), RRF_RT_REG_SZ, None, None, None) }.is_ok()
    }

    /// Has Windows open this app when somebody signs in, without a window, or no longer.
    fn set_starts(&self, app: Option<&Path>) -> Result<()> {
        let (key, name) = (HSTRING::from(&self.run), HSTRING::from(&self.entry));
        // SAFETY: the texts outlive the calls, and Windows copies them.
        unsafe {
            match app {
                Some(app) => {
                    let text = HSTRING::from(format!("\"{}\" --quiet", app.display()));
                    RegSetKeyValueW(HKEY_CURRENT_USER, &key, &name, REG_SZ.0, Some(text.as_ptr().cast()), (text.len() as u32 + 1) * 2).ok()
                }
                None if self.starts() => RegDeleteKeyValueW(HKEY_CURRENT_USER, &key, &name).ok(),
                None => Ok(()),
            }
        }
    }

    /// Puts the app there, over an older one if there is one, and says where it is.
    fn settle(&self, from: &Path) -> Result<PathBuf> {
        let app = self.app();
        fs::create_dir_all(&self.folder)?;
        // An app that is open can't be written over, but it can step aside.
        let _ = fs::remove_file(self.old());
        if app.exists() {
            fs::rename(&app, self.old())?;
        }
        if let Err(error) = fs::copy(from, &app) {
            let _ = fs::rename(self.old(), &app);
            return Err(error.into());
        }
        // What came from the internet carries a mark that would make Windows ask again.
        let _ = fs::remove_file(self.folder.join("Waveline.exe:Zone.Identifier"));
        let _ = fs::remove_file(self.old());
        link(&app, &self.link)?;
        self.sign(&app)?;
        Ok(app)
    }

    /// Tells Windows what is here and how it goes away.
    fn sign(&self, app: &Path) -> Result<()> {
        let app = app.display();
        for (name, value) in [
            ("DisplayName", "Waveline".to_string()),
            ("DisplayVersion", env!("CARGO_PKG_VERSION").to_string()),
            ("Publisher", env!("CARGO_PKG_AUTHORS").to_string()),
            ("DisplayIcon", app.to_string()),
            ("InstallLocation", self.folder.display().to_string()),
            ("URLInfoAbout", env!("CARGO_PKG_REPOSITORY").to_string()),
            ("UninstallString", format!("\"{app}\" --uninstall")),
        ] {
            let text = HSTRING::from(value);
            self.write(name, REG_SZ.0, text.as_ptr().cast(), (text.len() as u32 + 1) * 2)?;
        }
        let size = fs::metadata(self.app()).map_or(0, |file| (file.len() / 1024) as u32);
        for (name, value) in [("NoModify", 1u32), ("NoRepair", 1), ("EstimatedSize", size)] {
            self.write(name, REG_DWORD.0, (&raw const value).cast(), 4)?;
        }
        Ok(())
    }

    fn write(&self, name: &str, kind: u32, from: *const core::ffi::c_void, long: u32) -> Result<()> {
        // SAFETY: `from` is good for `long` bytes, and Windows copies them before this returns.
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &self.key(), &HSTRING::from(name), kind, Some(from), long).ok() }
    }

    /// Takes everything away that `settle` put there. What somebody chose in the app stays, for when it comes back.
    fn leave(&self, running: bool) -> Result<()> {
        let _ = fs::remove_file(&self.link);
        // SAFETY: only ever the one key that is ours.
        let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &self.key()) };
        let _ = fs::remove_file(self.old());
        let _ = fs::remove_dir_all(self.newer());
        let _ = self.set_starts(None);
        if !running {
            fs::remove_file(self.app())?;
            return Ok(fs::remove_dir(&self.folder)?);
        }
        // This is the file itself, and it can only go once it has ended.
        let (app, folder) = (self.app(), &self.folder);
        let words = format!(r#"/d /c "ping -n 3 127.0.0.1 >nul & del "{}" & rd "{}"""#, app.display(), folder.display());
        Command::new("cmd").raw_arg(words).current_dir(env::temp_dir()).creation_flags(CREATE_NO_WINDOW).spawn()?;
        Ok(())
    }
}

fn link(app: &Path, to: &Path) -> Result<()> {
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder)?;
    }
    // SAFETY: plain calls on objects that live until the end of this function, with texts that do too.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        let path = HSTRING::from(app);
        link.SetPath(PCWSTR(path.as_ptr()))?;
        link.SetDescription(&HSTRING::from("See what you’re hearing."))?;
        link.cast::<IPersistFile>()?.Save(&HSTRING::from(to), true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_moves_in_and_out_without_a_trace() {
        let here = env::temp_dir().join(format!("waveline-setup-{}", std::process::id()));
        fs::create_dir_all(&here).unwrap();
        let from = here.join("Waveline-Setup.exe");
        fs::write(&from, b"one").unwrap();
        let entry = format!("WavelineTest{}", std::process::id());
        // Not where Windows would really start it from.
        let run = format!(r"Software\{entry}");
        let place = Place { folder: here.join("app"), link: here.join("menu").join("Waveline.lnk"), entry, run: run.clone() };
        let app = place.settle(&from).unwrap();
        assert_eq!(fs::read(&app).unwrap(), b"one");
        assert!(place.link.exists());
        let known = || Command::new("reg").args(["query", &format!("HKCU\\{}", place.key())]).output().unwrap();
        let said = String::from_utf8_lossy(&known().stdout).into_owned();
        assert!(said.contains("DisplayName") && said.contains("--uninstall"), "{said}");
        assert!(!place.starts());
        place.set_starts(Some(&app)).unwrap();
        assert!(place.starts());
        fs::create_dir_all(place.newer()).unwrap();
        // A newer one takes its place.
        fs::write(&from, b"two").unwrap();
        place.settle(&from).unwrap();
        assert_eq!(fs::read(&app).unwrap(), b"two");
        place.leave(false).unwrap();
        assert!(!place.folder.exists() && !place.link.exists() && !known().status.success() && !place.starts());
        // SAFETY: a key of this test and nothing else.
        let _ = unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(run)) };
        fs::remove_dir_all(here).unwrap();
    }
}
