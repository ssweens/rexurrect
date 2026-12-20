//! Replays scrollback from zsh startup inside a block that Rex carried over.
//! This never sends terminal input or starts a program.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::process::ExitCode;

use crate::config::Config;
use crate::create::typed_command;
use crate::error::{Context, Result};
use crate::rex::Rex;
use crate::scrollback::ScrollbackStore;
use crate::settings::{self, BLOCK_VAR};
use crate::state::StateDir;
use crate::store::SnapshotStore;

pub fn run() -> Result<ExitCode> {
    let Some(block_id) = settings::env_non_empty(BLOCK_VAR).and_then(|id| id.into_string().ok())
    else {
        return Ok(ExitCode::SUCCESS);
    };
    let state = StateDir::from_env()?;
    let snapshots = SnapshotStore::new(&state);
    let rex = Rex::from_env()?;
    let server = rex.server_status()?;
    let Some(snapshot) = snapshots.before(server.started_at)? else {
        return Ok(ExitCode::SUCCESS);
    };
    let Some((session, block)) = snapshot.sessions.iter().find_map(|session| {
        session
            .blocks()
            .find(|block| block.block_id.as_deref() == Some(block_id.as_str()))
            .map(|block| (session, block))
    }) else {
        return Ok(ExitCode::SUCCESS);
    };
    let config = Config::load()?;
    let excluded = &config.exclude_sessions;
    if !excluded.is_empty()
        && (excluded.contains(&session.label)
            || rex
                .session_label_for_block(&block_id)?
                .is_none_or(|label| excluded.contains(&label)))
    {
        return Ok(ExitCode::SUCCESS);
    }

    if let Some(file) = block
        .scrollback
        .as_deref()
        .and_then(|path| ScrollbackStore::new(&state).file(path))
    {
        let mut tty = OpenOptions::new()
            .write(true)
            .open("/dev/tty")
            .with_context(|| "opening this shell's terminal")?;
        let mut scrollback =
            File::open(&file).with_context(|| format!("opening {}", file.display()))?;
        io::copy(&mut scrollback, &mut tty).with_context(|| "printing saved scrollback")?;
        tty.write_all(b"\x1b[0m")
            .with_context(|| "resetting terminal style")?;
    }
    // Only offer the old shell command; Rex owns native resume.
    if let Some(command) = typed_command(block) {
        println!("{command}");
    }
    Ok(ExitCode::SUCCESS)
}
