//! Starts the packaged client as a separate process against the fake 1.8 server.

#![cfg(windows)]

use std::{process::Stdio, time::Duration};

use cindral_testkit::fake_server::{start, FakeServerConfig};

#[tokio::test]
#[ignore = "run explicitly with CINDRAL_SMOKE_EXE and CINDRAL_SMOKE_PROFILE"]
async fn packaged_client_reaches_play_and_answers_keepalive() {
    let server = start(FakeServerConfig::default()).await.unwrap();
    let exe = std::env::var_os("CINDRAL_SMOKE_EXE").expect("absolute client path");
    let profile = std::env::var_os("CINDRAL_SMOKE_PROFILE").expect("isolated APPDATA");
    let mut command = tokio::process::Command::new(exe);
    command
        .arg("127.0.0.1")
        .arg(server.addr.port().to_string())
        .args(["--headless", "--name", "WindowsSmoke", "--play-secs", "3"])
        .env("APPDATA", profile)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    let output = tokio::time::timeout(Duration::from_secs(25), command.output())
        .await
        .expect("client process timed out")
        .expect("start the client");
    assert!(output.status.success(), "{:?}", output);
    let observed = server.observed().snapshot();
    assert!(observed.play_started);
    assert_eq!(observed.login_usernames, ["WindowsSmoke"]);
    assert!(!observed.keepalive_echoes.is_empty());
}
