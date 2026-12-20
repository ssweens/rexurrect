//! The startup window: for two minutes after restore creates a session, its
//! blocks' shells may still be starting. With a slow zsh config (here a
//! `sleep` in `.zshrc`), a block hasn't reported a working directory yet,
//! its startup runs in its foreground, and the scrollback replay may still
//! be printing. A save in that window, whichever process restored, saves
//! such a block as restore created it.
//!
//! The fixture prints a distinct marker as each server's shells start.
//! After another restore, the capture must contain the first and last
//! markers, but not the intermediate one.

mod common;

use common::*;

fn startup_env() -> TestEnv {
    TestEnv::builder()
        .zshrc_line(r#"print -r -- "$RXT_STARTUP_MARKER"; sleep 3"#)
        .build()
}

fn start(env: &TestEnv, marker: &str) -> Server {
    env.server().env("RXT_STARTUP_MARKER", marker).start()
}

/// Saves zz-proj, two blocks side by side, on a server that then stops. The
/// first block's last command is `make test`; the second has none, and
/// `zz-earlier` in its scrollback. No recorder: the first block's recorder
/// file is written by hand.
fn saved_on_an_earlier_server(env: &TestEnv) -> Layout {
    let [proj, other] = ["proj", "other"].map(|name| env.mkdir(name));
    let layout = hsplit(0.7, shell(&proj), shell(&other));
    let before = start(env, "zz-startup-original");
    let fixture = before.create_session("zz-proj", &[window(layout.clone())]);
    before.wait_for_pwds(&fixture);
    let [typed, idle] = [0, 1].map(|i| fixture.block_ids()[i]);
    before.run(&fixture.id, idle, "echo zz-earlier");
    before.wait_for_capture(&fixture.id, idle, "the echo", |c| {
        c.contains("\nzz-earlier")
    });
    env.write_recorder_file(typed, "make test");
    env.save(&before);
    layout
}

/// Waits until the shell of zz-proj's second block on `server` is running
/// its slow startup.
fn wait_for_slow_startup(server: &Server) {
    let restored = server.the_session_labelled("zz-proj");
    let blocks = server.block_ids(&restored);
    let block = &blocks[1];
    server.wait_for_capture(&restored, block, "intermediate startup marker", |c| {
        c.lines().any(|line| line == "zz-startup-intermediate")
    });
    server.wait_for_foreground(&restored, block, "sleep");
}

/// Restores the latest snapshot into a new server, and checks zz-proj
/// comes back as [`saved_on_an_earlier_server`] saved it.
fn assert_restored_as_first_saved(env: &TestEnv, layout: &Layout) {
    let server = start(env, "zz-startup-final");
    env.restore(&server);
    let restored = server.the_session_labelled("zz-proj");
    let blocks = server.block_ids(&restored);
    server.wait_for_typed(&restored, &blocks[0], "make test");
    server.assert_empty_prompt(&restored, &blocks[1]);
    let capture = server.capture(&restored, &blocks[1]);
    assert!(capture.contains("\nzz-earlier"), "{capture}");
    let markers: Vec<_> = capture
        .lines()
        .filter(|line| line.starts_with("zz-startup-"))
        .collect();
    assert_eq!(
        markers,
        ["zz-startup-original", "zz-startup-final"],
        "{capture}"
    );
    assert_eq!(server.window_shapes(&restored), [layout.expected_shape()]);
}

#[test]
fn a_save_right_after_a_restore_in_another_process_saves_the_restored_blocks_as_restore_created_them()
 {
    let env = startup_env();
    let layout = saved_on_an_earlier_server(&env);
    {
        let server = start(&env, "zz-startup-intermediate");
        env.restore(&server);
        wait_for_slow_startup(&server);
        env.save(&server);
    }
    assert_restored_as_first_saved(&env, &layout);
}

/// Restore can't tell which new block is which when `session.create`
/// answers with block IDs that don't match the saved blocks. A save in the
/// window saves such a session as it was in the snapshot it came from.
#[test]
fn a_save_in_the_startup_window_saves_a_session_whose_blocks_restore_couldnt_match_as_it_was_saved()
{
    let env = startup_env();
    let layout = saved_on_an_earlier_server(&env);
    {
        let server = start(&env, "zz-startup-intermediate");
        // session.create creates zz-proj as asked, but answers with no block IDs.
        let stub = RexStub::new(&env).rewrite_when(
            "session.create",
            "zz-proj",
            r#"s/"block_ids":\[[^]]*\]/"block_ids":[]/g"#,
        );
        env.rexurrect(&server)
            .arg("restore")
            .path_prepend(stub.dir())
            .run()
            .assert_failure();
        wait_for_slow_startup(&server);
        env.save(&server);
    }
    assert_restored_as_first_saved(&env, &layout);
}

/// Keeping one snapshot, the first save after a restore removes the
/// snapshot restore used. Its scrollback stays for the startup window: the
/// replay may not have printed it yet, and later saves in the window save
/// the restored blocks' scrollback from it.
#[test]
fn saves_keeping_one_snapshot_keep_the_scrollback_a_restore_in_its_startup_window_uses() {
    let env = startup_env();
    let layout = saved_on_an_earlier_server(&env);
    {
        let server = start(&env, "zz-startup-intermediate");
        env.restore(&server);
        wait_for_slow_startup(&server);
        env.write_config("keep = 1\n");
        for _ in 0..2 {
            env.save(&server);
        }
    }
    assert_restored_as_first_saved(&env, &layout);
}
