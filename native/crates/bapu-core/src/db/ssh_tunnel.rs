//! Pure-Rust async SSH bastion/jump-host TCP port forwarding via `russh`.
//! Opens a local `127.0.0.1:<ephemeral_port>` TCP listener and forwards every accepted
//! connection through `direct-tcpip` over the SSH session to the target database host:port.
//!
//! Host-key verification follows OpenSSH `known_hosts` + Trust-On-First-Use (TOFU):
//! - Checks `~/.ssh/known_hosts` and Bapu Studio's app-data `known_hosts` file.
//! - Rejects connections immediately if a known host presents a different key (MITM protection).
//! - Records previously unseen hosts into Bapu Studio's `known_hosts` on first connection.

use crate::types::DatabaseConnection;
use anyhow::{bail, Context, Result};
use russh::keys::key::PrivateKeyWithHashAlg;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;

struct ClientHandler {
    host: String,
    port: u16,
    mismatch_error: Arc<Mutex<Option<String>>>,
}

#[derive(Debug, PartialEq, Eq)]
enum HostKeyStatus {
    Matched,
    Unknown,
    Mismatch { expected_key_type: String },
}

fn known_hosts_host_token(host: &str, port: u16) -> String {
    let lower = host.trim().to_ascii_lowercase();
    if port == 22 {
        lower
    } else {
        format!("[{lower}]:{port}")
    }
}

fn parse_openssh_key_parts(openssh: &str) -> Option<(&str, &str)> {
    let mut parts = openssh.split_whitespace();
    let key_type = parts.next()?;
    let key_blob = parts.next()?;
    Some((key_type, key_blob))
}

fn check_known_hosts_file(
    path: &Path,
    host_token: &str,
    presented_type: &str,
    presented_blob: &str,
) -> HostKeyStatus {
    let Ok(contents) = fs::read_to_string(path) else {
        return HostKeyStatus::Unknown;
    };

    let mut found_host_with_other_key: Option<String> = None;

    for raw_line in contents.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('@') {
            continue;
        }
        let mut cols = line.split_whitespace();
        let Some(hosts_col) = cols.next() else {
            continue;
        };
        let Some(key_type) = cols.next() else {
            continue;
        };
        let Some(key_blob) = cols.next() else {
            continue;
        };

        // Skip hashed known_hosts entries (`|1|...`) for plain-host matching; they don't match
        // literal host tokens and shouldn't trigger false mismatches.
        if hosts_col.starts_with("|1|") {
            continue;
        }

        let host_matches = hosts_col
            .split(',')
            .any(|entry| entry.eq_ignore_ascii_case(host_token));
        if !host_matches {
            continue;
        }

        if key_type == presented_type && key_blob == presented_blob {
            return HostKeyStatus::Matched;
        }
        if found_host_with_other_key.is_none() {
            found_host_with_other_key = Some(key_type.to_string());
        }
    }

    match found_host_with_other_key {
        Some(expected_key_type) => HostKeyStatus::Mismatch { expected_key_type },
        None => HostKeyStatus::Unknown,
    }
}

fn bapu_known_hosts_path() -> PathBuf {
    directories::ProjectDirs::from("dev", "bapustudio", "Bapu Studio")
        .map(|d| d.data_dir().join("known_hosts"))
        .unwrap_or_else(|| std::env::temp_dir().join("bapu-studio-known_hosts"))
}

fn user_ssh_known_hosts_path() -> Option<PathBuf> {
    directories::BaseDirs::new().map(|d| d.home_dir().join(".ssh").join("known_hosts"))
}

fn verify_or_record_host_key(
    host_token: &str,
    presented_openssh: &str,
    user_kh: Option<&Path>,
    bapu_kh: &Path,
) -> std::result::Result<(), String> {
    let Some((presented_type, presented_blob)) = parse_openssh_key_parts(presented_openssh) else {
        return Err("Failed to parse presented SSH server public key".into());
    };

    let mut mismatch: Option<String> = None;
    for path in user_kh.into_iter().chain(std::iter::once(bapu_kh)) {
        match check_known_hosts_file(path, host_token, presented_type, presented_blob) {
            HostKeyStatus::Matched => return Ok(()),
            HostKeyStatus::Mismatch { expected_key_type } => {
                mismatch = Some(format!(
                    "SSH host key mismatch for {host_token} (stored {expected_key_type} in {}, received {presented_type}). \
                     Connection refused to protect against MITM attacks. If the server key intentionally changed, remove the stale entry from known_hosts.",
                    path.display()
                ));
            }
            HostKeyStatus::Unknown => {}
        }
    }

    if let Some(err) = mismatch {
        return Err(err);
    }

    // Trust-On-First-Use: persist the verified first-seen host key into Bapu Studio's known_hosts.
    if let Some(parent) = bapu_kh.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(bapu_kh) {
        let _ = writeln!(file, "{host_token} {presented_type} {presented_blob}");
    }
    Ok(())
}

#[async_trait::async_trait]
impl russh::client::Handler for ClientHandler {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        server_public_key: &russh::keys::ssh_key::PublicKey,
    ) -> Result<bool, Self::Error> {
        let host_token = known_hosts_host_token(&self.host, self.port);
        let Ok(openssh) = server_public_key.to_openssh() else {
            if let Ok(mut slot) = self.mismatch_error.lock() {
                *slot = Some(format!("Unable to encode SSH server key for {host_token}"));
            }
            return Ok(false);
        };

        let user_kh = user_ssh_known_hosts_path();
        let bapu_kh = bapu_known_hosts_path();
        match verify_or_record_host_key(&host_token, &openssh, user_kh.as_deref(), &bapu_kh) {
            Ok(()) => Ok(true),
            Err(msg) => {
                if let Ok(mut slot) = self.mismatch_error.lock() {
                    *slot = Some(msg);
                }
                Ok(false)
            }
        }
    }
}

/// Dropping this guard stops the local TCP forwarding loop and closes the SSH session.
pub struct SshTunnelGuard {
    pub local_port: u16,
    accept_task: JoinHandle<()>,
}

impl Drop for SshTunnelGuard {
    fn drop(&mut self) {
        self.accept_task.abort();
    }
}

/// Returns `(target_host, target_port, optional_tunnel_guard)`.
/// If SSH tunneling is disabled (or a raw connection string is used), returns the configured
/// host/port directly with `None`.
pub async fn effective_target(
    config: &DatabaseConnection,
    default_port: u16,
) -> Result<(String, u16, Option<SshTunnelGuard>)> {
    let dst_host = config.host.as_deref().unwrap_or("localhost").to_string();
    let dst_port: u16 = config
        .port
        .as_deref()
        .and_then(|p| p.parse().ok())
        .unwrap_or(default_port);

    let has_conn_str = config
        .connection_string
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty());

    if !config.ssh_enabled || has_conn_str {
        return Ok((dst_host, dst_port, None));
    }

    let ssh_host = config
        .ssh_host
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .context("SSH tunnel enabled, but SSH host is empty")?;
    let ssh_port: u16 = config
        .ssh_port
        .as_deref()
        .and_then(|p| p.parse().ok())
        .unwrap_or(22);
    let ssh_user = config
        .ssh_username
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .context("SSH tunnel enabled, but SSH username is empty")?;

    let guard = open_ssh_tunnel(
        ssh_host,
        ssh_port,
        ssh_user,
        config.ssh_password.as_deref(),
        config.ssh_private_key.as_deref(),
        config.ssh_passphrase.as_deref(),
        dst_host,
        dst_port,
    )
    .await?;

    let port = guard.local_port;
    Ok(("127.0.0.1".to_string(), port, Some(guard)))
}

#[allow(clippy::too_many_arguments)]
async fn open_ssh_tunnel(
    ssh_host: &str,
    ssh_port: u16,
    ssh_user: &str,
    ssh_password: Option<&str>,
    ssh_private_key: Option<&str>,
    ssh_passphrase: Option<&str>,
    dst_host: String,
    dst_port: u16,
) -> Result<SshTunnelGuard> {
    let client_cfg = Arc::new(russh::client::Config {
        inactivity_timeout: Some(std::time::Duration::from_secs(60)),
        ..Default::default()
    });

    let mismatch_error = Arc::new(Mutex::new(None));
    let handler = ClientHandler {
        host: ssh_host.to_string(),
        port: ssh_port,
        mismatch_error: Arc::clone(&mismatch_error),
    };

    let mut handle = match russh::client::connect(client_cfg, (ssh_host, ssh_port), handler).await {
        Ok(h) => h,
        Err(e) => {
            if let Ok(slot) = mismatch_error.lock() {
                if let Some(ref msg) = *slot {
                    bail!("{msg}");
                }
            }
            return Err(e).with_context(|| format!("connecting to SSH bastion {ssh_host}:{ssh_port}"));
        }
    };

    let authed = if let Some(key_pem) = ssh_private_key.filter(|s| !s.trim().is_empty()) {
        let passphrase = ssh_passphrase.filter(|s| !s.is_empty());
        let secret_key = russh::keys::decode_secret_key(key_pem, passphrase)
            .context("decoding SSH private key PEM")?;
        let key_with_alg = PrivateKeyWithHashAlg::new(Arc::new(secret_key), None)
            .context("preparing SSH public-key authenticator")?;
        handle
            .authenticate_publickey(ssh_user, key_with_alg)
            .await
            .context("SSH public-key authentication failed")?
    } else if let Some(pw) = ssh_password.filter(|s| !s.is_empty()) {
        handle
            .authenticate_password(ssh_user, pw)
            .await
            .context("SSH password authentication failed")?
    } else {
        handle
            .authenticate_none(ssh_user)
            .await
            .context("SSH authentication failed")?
    };

    if !authed {
        bail!("SSH authentication rejected by {ssh_host}:{ssh_port} for user \"{ssh_user}\"");
    }

    let listener = TcpListener::bind(("127.0.0.1", 0))
        .await
        .context("binding local SSH tunnel listener")?;
    let local_port = listener.local_addr()?.port();
    let handle = Arc::new(handle);

    let accept_task = tokio::spawn(async move {
        while let Ok((mut local_stream, peer_addr)) = listener.accept().await {
            let ssh = Arc::clone(&handle);
            let target_host = dst_host.clone();
            tokio::spawn(async move {
                if let Ok(channel) = ssh
                    .channel_open_direct_tcpip(
                        target_host,
                        dst_port as u32,
                        peer_addr.ip().to_string(),
                        peer_addr.port() as u32,
                    )
                    .await
                {
                    let mut remote_stream = channel.into_stream();
                    let _ = tokio::io::copy_bidirectional(&mut local_stream, &mut remote_stream)
                        .await;
                }
            });
        }
    });

    Ok(SshTunnelGuard {
        local_port,
        accept_task,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verifies_records_and_rejects_mismatched_ssh_host_keys() {
        let dir = std::env::temp_dir().join(format!("bapu_ssh_kh_{}", uuid::Uuid::new_v4()));
        let bapu_kh = dir.join("known_hosts");
        let host = known_hosts_host_token("bastion.example.com", 2222);
        assert_eq!(host, "[bastion.example.com]:2222");

        let key_a = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAITestKeyBlobAAAAAAAAAAAAAAAAAAAAAA";
        let key_b = "ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIDifferentKeyBlobBBBBBBBBBBBBBBBBB";

        // First connection records via TOFU
        assert!(verify_or_record_host_key(&host, key_a, None, &bapu_kh).is_ok());
        // Subsequent connection with same key succeeds
        assert!(verify_or_record_host_key(&host, key_a, None, &bapu_kh).is_ok());
        // Connection with changed key is rejected
        let err = verify_or_record_host_key(&host, key_b, None, &bapu_kh).unwrap_err();
        assert!(err.contains("mismatch"), "unexpected error: {err}");

        let _ = fs::remove_dir_all(&dir);
    }
}
