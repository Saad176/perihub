use perihub::model::Prefs;
use std::io;
use winreg::{enums::*, RegKey};
const KEY: &str = r"Software\PeriHub\Rust";
const LEGACY: &str = r"Software\Devices\Device Control";
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
fn root() -> RegKey {
    RegKey::predef(HKEY_CURRENT_USER)
}
pub fn load() -> Prefs {
    let root = root();
    let Ok(key) = root.open_subkey(KEY).or_else(|_| root.open_subkey(LEGACY)) else {
        return Prefs::default();
    };
    Prefs::load(|path| {
        let Some((group, name)) = path.split_once('/') else {
            return String::new();
        };
        let Ok(sub) = key.open_subkey(group) else {
            return String::new();
        };
        sub.get_value::<String, _>(name)
            .or_else(|_| sub.get_value::<u32, _>(name).map(|n| n.to_string()))
            .unwrap_or_default()
    })
}
pub fn save(p: &Prefs) -> io::Result<()> {
    let (key, _) = root().create_subkey(KEY)?;
    for (path, v) in p.entries() {
        let (group, name) = path.split_once('/').unwrap();
        let (sub, _) = key.create_subkey(group)?;
        if sub.get_value::<String, _>(name).ok().as_ref() != Some(&v) {
            sub.set_value(name, &v)?
        }
    }
    Ok(())
}
fn command() -> io::Result<String> {
    Ok(format!("\"{}\" --tray", std::env::current_exe()?.display()))
}
pub fn startup() -> bool {
    root()
        .open_subkey(RUN)
        .and_then(|k| k.get_value::<String, _>("Devices"))
        .is_ok_and(|s| command().is_ok_and(|c| c.eq_ignore_ascii_case(&s)))
}
pub fn toggle_startup() -> io::Result<()> {
    let (key, _) = root().create_subkey(RUN)?;
    let cmd = command()?;
    match key.get_value::<String,_>("Devices"){
 Ok(old) if old.eq_ignore_ascii_case(&cmd)=>key.delete_value("Devices"),
 Ok(_)=>Err(io::Error::new(io::ErrorKind::AlreadyExists,"A different Devices copy is set to start with Windows. Disable its startup option first.")),
 Err(e) if e.kind()==io::ErrorKind::NotFound=>key.set_value("Devices",&cmd),
 Err(e)=>Err(e)
 }
}
