//! Asociación de los archivos `.pws` con Pulsar (Windows, solo para el usuario actual).

#[cfg(windows)]
mod imp {
    use std::process::Command;

    const CLASS: &str = "Pulsar.Workspace";

    fn reg(args: &[&str]) -> bool {
        use std::os::windows::process::CommandExt;
        Command::new("reg")
            .args(args)
            .creation_flags(0x0800_0000) // sin ventana de consola
            .output()
            .is_ok_and(|o| o.status.success())
    }

    fn exe() -> Option<String> {
        std::env::current_exe()
            .ok()
            .map(|p| p.display().to_string())
    }

    /// ¿Los `.pws` se abren ya con esta copia de Pulsar?
    pub fn is_registered() -> bool {
        use std::os::windows::process::CommandExt;
        let Some(exe) = exe() else { return false };
        Command::new("reg")
            .args([
                "query",
                r"HKCU\Software\Classes\Pulsar.Workspace\shell\open\command",
                "/ve",
            ])
            .creation_flags(0x0800_0000)
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).contains(&exe))
            .unwrap_or(false)
    }

    pub fn register() -> bool {
        let Some(exe) = exe() else { return false };
        let class = format!(r"HKCU\Software\Classes\{CLASS}");
        reg(&[
            "add",
            r"HKCU\Software\Classes\.pws",
            "/ve",
            "/d",
            CLASS,
            "/f",
        ]) && reg(&[
            "add",
            &class,
            "/ve",
            "/d",
            "Espacio de trabajo de Pulsar",
            "/f",
        ]) && reg(&[
            "add",
            &format!(r"{class}\DefaultIcon"),
            "/ve",
            "/d",
            &format!("\"{exe}\",0"),
            "/f",
        ]) && reg(&[
            "add",
            &format!(r"{class}\shell\open\command"),
            "/ve",
            "/d",
            &format!("\"{exe}\" \"%1\""),
            "/f",
        ])
    }
}

#[cfg(not(windows))]
mod imp {
    pub fn is_registered() -> bool {
        false
    }
    pub fn register() -> bool {
        false
    }
}

pub use imp::{is_registered, register};
