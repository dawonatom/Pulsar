//! Firmas digitales (Ed25519) para los archivos `.pws` compartidos.
//!
//! Cada instalación tiene una **identidad** (nombre + par de claves) guardada en
//! `identity.json` dentro de la carpeta de trabajo (nunca va dentro de un `.pws`). Quien recibe
//! un `.pws` firmado puede comprobar que no se modificó y reconocer al autor por su **huella**
//! (SHA-256 de la clave pública). Las huellas en las que confías se guardan en `trusted.json`.

use ed25519_dalek::{Signature, Signer, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) || !s.is_ascii() {
        return None;
    }
    (0..s.len() / 2)
        .map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok())
        .collect()
}

/// Huella legible de una clave pública (hex): `ABCD-1234-…`.
pub fn fingerprint_of(public_hex: &str) -> String {
    let d = Sha256::digest(unhex(public_hex).unwrap_or_default());
    let h = hex(&d[..8]).to_uppercase();
    h.as_bytes()
        .chunks(4)
        .map(|c| String::from_utf8_lossy(c).into_owned())
        .collect::<Vec<_>>()
        .join("-")
}

/// Comprueba una firma (hex) de `payload` hecha con la clave pública (hex).
pub fn verify(public_hex: &str, payload: &[u8], sig_hex: &str) -> bool {
    let (Some(pk), Some(sig)) = (unhex(public_hex), unhex(sig_hex)) else {
        return false;
    };
    let (Ok(pk), Ok(sig)) = (<[u8; 32]>::try_from(pk), <[u8; 64]>::try_from(sig)) else {
        return false;
    };
    let Ok(key) = VerifyingKey::from_bytes(&pk) else {
        return false;
    };
    key.verify_strict(payload, &Signature::from_bytes(&sig))
        .is_ok()
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Identity {
    pub name: String,
    secret: String,
}

impl std::fmt::Debug for Identity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Identity({}, {})", self.name, self.fingerprint())
    }
}

fn identity_file(root: &Path) -> PathBuf {
    root.join("identity.json")
}

impl Identity {
    /// Carga la identidad o crea una nueva (con clave aleatoria) la primera vez.
    pub fn load_or_create(root: &Path) -> Identity {
        if let Some(id) = fs::read(identity_file(root))
            .ok()
            .and_then(|b| serde_json::from_slice::<Identity>(&b).ok())
            .filter(|i| unhex(&i.secret).is_some_and(|s| s.len() == 32))
        {
            return id;
        }
        let mut secret = [0u8; 32];
        getrandom::fill(&mut secret).expect("sin generador de números aleatorios");
        let name = std::env::var("USERNAME")
            .or_else(|_| std::env::var("USER"))
            .unwrap_or_else(|_| "Pulsar".into());
        let id = Identity {
            name,
            secret: hex(&secret),
        };
        id.save(root);
        id
    }

    pub fn save(&self, root: &Path) {
        let _ = fs::create_dir_all(root);
        let _ = fs::write(
            identity_file(root),
            serde_json::to_vec_pretty(self).unwrap_or_default(),
        );
    }

    fn key(&self) -> SigningKey {
        let mut b = [0u8; 32];
        b.copy_from_slice(&unhex(&self.secret).unwrap_or_else(|| vec![0; 32]));
        SigningKey::from_bytes(&b)
    }

    pub fn public_hex(&self) -> String {
        hex(&self.key().verifying_key().to_bytes())
    }

    pub fn fingerprint(&self) -> String {
        fingerprint_of(&self.public_hex())
    }

    /// Firma `payload`; devuelve la firma en hex.
    pub fn sign(&self, payload: &[u8]) -> String {
        hex(&self.key().sign(payload).to_bytes())
    }
}

/// Un autor en el que se confía.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Trusted {
    pub fingerprint: String,
    pub name: String,
}

pub fn load_trusted(root: &Path) -> Vec<Trusted> {
    fs::read(root.join("trusted.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

pub fn save_trusted(root: &Path, list: &[Trusted]) {
    let _ = fs::write(
        root.join("trusted.json"),
        serde_json::to_vec_pretty(list).unwrap_or_default(),
    );
}

pub fn trust(root: &Path, fingerprint: &str, name: &str) {
    let mut v = load_trusted(root);
    if !v.iter().any(|t| t.fingerprint == fingerprint) {
        v.push(Trusted {
            fingerprint: fingerprint.into(),
            name: name.into(),
        });
        save_trusted(root, &v);
    }
}

pub fn untrust(root: &Path, fingerprint: &str) {
    let mut v = load_trusted(root);
    v.retain(|t| t.fingerprint != fingerprint);
    save_trusted(root, &v);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sign_verify_and_tamper() {
        let dir = std::env::temp_dir().join(format!("pulsar-sign-{}", crate::model::new_id()));
        let id = Identity::load_or_create(&dir);
        assert_eq!(
            Identity::load_or_create(&dir).public_hex(),
            id.public_hex(),
            "persistente"
        );
        let sig = id.sign(b"hola");
        assert!(verify(&id.public_hex(), b"hola", &sig));
        assert!(!verify(&id.public_hex(), b"hola!", &sig));
        let other = Identity::load_or_create(&dir.join("otra"));
        assert!(!verify(&other.public_hex(), b"hola", &sig));
        assert_eq!(id.fingerprint().len(), 19);
        trust(&dir, &id.fingerprint(), "Yo");
        assert_eq!(load_trusted(&dir).len(), 1);
        untrust(&dir, &id.fingerprint());
        assert!(load_trusted(&dir).is_empty());
        let _ = fs::remove_dir_all(dir);
    }
}
