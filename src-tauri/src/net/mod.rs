pub mod apps;
pub mod commands;
pub mod db;
pub mod devices;
pub mod health;
pub mod speedtest;

use db::NetDb;
use std::sync::Arc;

pub struct NetState {
    pub db: Arc<NetDb>,
}

#[cfg(windows)]
pub fn hidden_cmd(program: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let mut cmd = std::process::Command::new(program);
    cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    cmd
}

#[cfg(not(windows))]
pub fn hidden_cmd(program: &str) -> std::process::Command {
    std::process::Command::new(program)
}
