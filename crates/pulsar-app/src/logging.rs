//! Registro de la app en %APPDATA%\Pulsar\pulsar.log.
//!
//! La app no tiene consola, así que todo lo importante (inicio, cierres, errores de
//! guardado, avisos de egui/eframe, fallos) queda en un archivo que se puede seguir en
//! vivo con `Pulsar-Registro.bat`. Si la sesión anterior no se cerró bien (por ejemplo
//! un cierre forzoso que no pasa por el gestor de pánicos), se avisa al arrancar.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Tamaño a partir del cual el registro se archiva como pulsar.old.log.
const MAX_BYTES: u64 = 2 * 1024 * 1024;

struct FileLog {
    file: Mutex<File>,
}

impl log::Log for FileLog {
    fn enabled(&self, m: &log::Metadata) -> bool {
        // Nuestro código con detalle; las bibliotecas solo avisos y errores.
        if m.target().starts_with("pulsar") {
            m.level() <= log::Level::Info
        } else {
            m.level() <= log::Level::Warn
        }
    }

    fn log(&self, r: &log::Record) {
        if !self.enabled(r.metadata()) {
            return;
        }
        let line = format!(
            "[{}] {:<5} {}: {}\n",
            chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f"),
            r.level(),
            r.target(),
            r.args()
        );
        if let Ok(mut f) = self.file.lock() {
            let _ = f.write_all(line.as_bytes());
            let _ = f.flush();
        }
    }

    fn flush(&self) {
        if let Ok(mut f) = self.file.lock() {
            let _ = f.flush();
        }
    }
}

pub fn log_path(dir: &Path) -> PathBuf {
    dir.join("pulsar.log")
}

fn marker(dir: &Path) -> PathBuf {
    dir.join("running.lock")
}

/// Abre el registro (archivando el anterior si es grande) y apunta la sesión.
pub fn init(dir: &Path) {
    let _ = fs::create_dir_all(dir);
    let path = log_path(dir);
    if fs::metadata(&path).is_ok_and(|m| m.len() > MAX_BYTES) {
        let _ = fs::rename(&path, dir.join("pulsar.old.log"));
    }
    let Ok(file) = OpenOptions::new().create(true).append(true).open(&path) else {
        return;
    };
    if log::set_boxed_logger(Box::new(FileLog {
        file: Mutex::new(file),
    }))
    .is_ok()
    {
        log::set_max_level(log::LevelFilter::Info);
    }
    log::info!(
        "──── Pulsar {} iniciado ({} {}) · datos en {}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        dir.display()
    );
    let lock = marker(dir);
    if lock.exists() {
        log::warn!(
            "La sesión anterior no se cerró correctamente (cierre forzoso o fallo). \
             Si hubo un pánico, el detalle está en crash.log."
        );
    }
    let _ = fs::write(&lock, std::process::id().to_string());
}

/// Cierre normal: quita la marca de sesión abierta.
pub fn clean_exit(dir: &Path) {
    log::info!("Pulsar cerrado correctamente");
    let _ = fs::remove_file(marker(dir));
}
