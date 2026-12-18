//! Sound devices: the outputs and inputs by port come from `glove_config::audio`
//! (PipeWire, or OSS on FreeBSD); volume and mute go through `wpctl` or `mixer`.

pub use glove_config::audio::{Direction, Port, Snapshot};

/// `audio::snapshot` in a thread (`pw-dump` takes a while and would freeze the window).
pub fn status_async() -> std::sync::mpsc::Receiver<Option<Snapshot>> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(glove_config::audio::snapshot());
    });
    rx
}

/// Makes `port` the default in a thread (it may switch the card profile and wait for
/// the new sink); the receiver gets whether it worked.
pub fn select_async(port: Port, dir: Direction) -> std::sync::mpsc::Receiver<bool> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(glove_config::audio::select(&port, dir));
    });
    rx
}

use glove_config::audio::Change;

/// Mudanças de volume, feitas uma de cada vez numa thread (`wpctl` com o PipeWire,
/// `mixer` no FreeBSD). Enquanto uma roda, os volumes pedidos se acumulam e só o
/// último vale: arrastar o slider não abre dezenas de processos nem fica para trás.
fn worker() -> &'static std::sync::mpsc::Sender<(Direction, Change)> {
    static TX: std::sync::OnceLock<std::sync::mpsc::Sender<(Direction, Change)>> = std::sync::OnceLock::new();
    TX.get_or_init(|| {
        let (tx, rx) = std::sync::mpsc::channel::<(Direction, Change)>();
        std::thread::spawn(move || {
            while let Ok(first) = rx.recv() {
                let mut batch = vec![first];
                batch.extend(rx.try_iter());
                // Volumes: só o último de cada alvo.
                let mut run: Vec<(Direction, Change)> = Vec::new();
                for (dir, change) in batch {
                    if matches!(change, Change::Volume(_)) {
                        run.retain(|(d, c)| !(*d == dir && matches!(c, Change::Volume(_))));
                    }
                    run.push((dir, change));
                }
                for (dir, change) in run {
                    let _ = glove_config::audio::change_command(dir, change).status();
                }
            }
        });
        tx
    })
}

fn direction(target: &str) -> Direction {
    if target.contains("SOURCE") {
        Direction::Input
    } else {
        Direction::Output
    }
}

/// `target`: "@DEFAULT_AUDIO_SINK@" ou "@DEFAULT_AUDIO_SOURCE@".
pub fn set_volume(target: &str, v: f32) {
    let _ = worker().send((direction(target), Change::Volume(v.clamp(0.0, 1.0))));
}

pub fn set_mute(target: &str, muted: bool) {
    let _ = worker().send((direction(target), Change::Mute(muted)));
}
