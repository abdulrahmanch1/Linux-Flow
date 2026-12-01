mod clipboard;
mod error;
mod inject_backends;
mod keymap;
mod keys;
mod scancode;
mod server;
mod terminal;
mod text_injector;
mod uinput;
mod uinput_inner;
mod vk_util;
mod wayland_clipboard;
mod wayland_focus;
mod wayland_shortcut;
mod wayland_vk;
mod x11_shortcut;

use std::sync::Arc;

use tokio::signal::unix::{signal, SignalKind};

#[tokio::main]
async fn main() -> Result<(), error::DaemonError> {
    let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel::<()>();

    let mut sigterm = signal(SignalKind::terminate())
        .map_err(|e| error::DaemonError::SocketPath(format!("SIGTERM handler: {e}")))?;
    let mut sigint = signal(SignalKind::interrupt())
        .map_err(|e| error::DaemonError::SocketPath(format!("SIGINT handler: {e}")))?;

    tokio::spawn(async move {
        tokio::select! {
            _ = sigterm.recv() => {}
            _ = sigint.recv() => {}
        }
        let _ = shutdown_tx.send(());
    });

    let injector: Arc<dyn server::KeyInjector> =
        if std::env::var("LINUX_FLOW_INJECTION_METHOD").as_deref() == Ok("clipboard") {
            eprintln!("linux-flow-helper: text injector = clipboard");
            Arc::new(clipboard::ClipboardInjector::default())
        } else {
            Arc::new(uinput::UinputInjector::new().inspect_err(|e| {
                eprintln!("linux-flow-helper: failed to open /dev/uinput: {e}");
            })?)
        };

    match server::run_server(shutdown_rx, injector).await {
        Err(error::DaemonError::AlreadyRunning) => {
            eprintln!("linux-flow-helper: already running — exiting");
            Ok(())
        }
        r => r,
    }
}
