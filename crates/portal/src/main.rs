//! glove-portal: o "escolher arquivo" do sistema (portal FileChooser) atendido
//! pela janela Abrir/Salvar do Glove, e o compartilhamento da tela (ScreenCast).
//! Navegadores e outros apps pedem ao xdg-desktop-portal, que repassa para cá
//! (glove-portals.conf).

#[cfg(all(target_os = "linux", feature = "sharing"))]
mod cast;
#[cfg(not(all(target_os = "linux", feature = "sharing")))]
#[path = "cast_none.rs"]
mod cast;
mod dialog;
#[cfg(all(target_os = "linux", feature = "sharing"))]
mod screen;
#[cfg(not(all(target_os = "linux", feature = "sharing")))]
#[path = "screen_none.rs"]
mod screen;
mod screencast;
mod settings;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use zbus::zvariant::{ObjectPath, OwnedValue, Value};

struct FileChooser;

fn sibling(name: &str) -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join(name))).filter(|p| p.is_file()).unwrap_or_else(|| name.into())
}

fn uri(p: &Path) -> String {
    glove_ui::clipfiles::uri(p)
}

fn string(o: &HashMap<String, OwnedValue>, k: &str) -> Option<String> {
    o.get(k).and_then(|v| String::try_from(v.try_clone().ok()?).ok())
}

fn boolean(o: &HashMap<String, OwnedValue>, k: &str) -> bool {
    o.get(k).and_then(|v| bool::try_from(v.try_clone().ok()?).ok()).unwrap_or(false)
}

/// Caminho em bytes terminado em zero (o formato "ay" do portal).
fn bytes_path(o: &HashMap<String, OwnedValue>, k: &str) -> Option<PathBuf> {
    let v: Vec<u8> = o.get(k).and_then(|v| Vec::<u8>::try_from(v.try_clone().ok()?).ok())?;
    let v: Vec<u8> = v.into_iter().take_while(|b| *b != 0).collect();
    use std::os::unix::ffi::OsStringExt;
    (!v.is_empty()).then(|| PathBuf::from(std::ffi::OsString::from_vec(v)))
}

/// Extensões dos filtros do app ("*.png" → "png"); vazio = tudo.
fn extensions(o: &HashMap<String, OwnedValue>) -> Vec<String> {
    let Some(v) = o.get("filters").and_then(|v| v.try_clone().ok()) else { return Vec::new() };
    let Ok(filters) = <Vec<(String, Vec<(u32, String)>)>>::try_from(v) else { return Vec::new() };
    let mut out = Vec::new();
    for (_, rules) in filters {
        for (kind, pat) in rules {
            if kind == 0 {
                if let Some(ext) = pat.strip_prefix("*.") {
                    if ext.chars().all(|c| c.is_alphanumeric()) {
                        out.push(ext.to_lowercase());
                    }
                } else if pat == "*" {
                    return Vec::new();
                }
            }
        }
    }
    out
}

/// Abre a janela do Glove e espera a escolha.
async fn choose(mode: &str, title: &str, name: Option<String>, dir: Option<PathBuf>, types: &[String]) -> Option<PathBuf> {
    let mut cmd = std::process::Command::new(sibling("glove-chooser"));
    cmd.arg(mode).arg("--title").arg(title);
    if let Some(n) = name {
        cmd.arg("--name").arg(n);
    }
    if let Some(d) = dir {
        cmd.arg("--in").arg(d);
    }
    if !types.is_empty() {
        cmd.arg("--types").arg(types.join(","));
    }
    dialog::Dialog::open(cmd)?.answer().await.map(PathBuf::from)
}

/// Resposta do portal: 0 = escolheu, 1 = cancelou.
fn reply(paths: Option<Vec<PathBuf>>) -> (u32, HashMap<String, OwnedValue>) {
    let mut r = HashMap::new();
    match paths {
        Some(p) => {
            let uris: Vec<String> = p.iter().map(|p| uri(p)).collect();
            if let Ok(v) = OwnedValue::try_from(Value::from(uris)) {
                r.insert("uris".to_string(), v);
            }
            (0, r)
        }
        None => (1, r),
    }
}

#[zbus::interface(name = "org.freedesktop.impl.portal.FileChooser")]
impl FileChooser {
    #[zbus(name = "OpenFile")]
    async fn open_file(&self, _handle: ObjectPath<'_>, _app_id: &str, _parent: &str, title: &str, options: HashMap<String, OwnedValue>) -> (u32, HashMap<String, OwnedValue>) {
        let mode = if boolean(&options, "directory") { "folder" } else { "open" };
        let dir = bytes_path(&options, "current_folder");
        reply(choose(mode, title, None, dir, &extensions(&options)).await.map(|p| vec![p]))
    }

    #[zbus(name = "SaveFile")]
    async fn save_file(&self, _handle: ObjectPath<'_>, _app_id: &str, _parent: &str, title: &str, options: HashMap<String, OwnedValue>) -> (u32, HashMap<String, OwnedValue>) {
        let name = string(&options, "current_name");
        // Sem pasta pedida: Downloads (onde os navegadores costumam salvar).
        let dir = bytes_path(&options, "current_folder").or_else(|| bytes_path(&options, "current_file").and_then(|f| f.parent().map(Path::to_path_buf))).or_else(downloads);
        reply(choose("save", title, name, dir, &[]).await.map(|p| vec![p]))
    }

    /// Vários arquivos de uma vez: escolhe a pasta e devolve pasta/nome de cada um.
    #[zbus(name = "SaveFiles")]
    async fn save_files(&self, _handle: ObjectPath<'_>, _app_id: &str, _parent: &str, title: &str, options: HashMap<String, OwnedValue>) -> (u32, HashMap<String, OwnedValue>) {
        let names: Vec<Vec<u8>> = options.get("files").and_then(|v| <Vec<Vec<u8>>>::try_from(v.try_clone().ok()?).ok()).unwrap_or_default();
        let dir = bytes_path(&options, "current_folder").or_else(downloads);
        reply(choose("folder", title, None, dir, &[]).await.map(|d| {
            use std::os::unix::ffi::OsStringExt;
            names.into_iter().map(|n| d.join(std::ffi::OsString::from_vec(n.into_iter().take_while(|b| *b != 0).collect()))).collect()
        }))
    }

    #[zbus(property, name = "version")]
    fn version(&self) -> u32 {
        4
    }
}

/// O "gerenciador de arquivos" do sistema (org.freedesktop.FileManager1): o
/// "Mostrar na pasta" do Firefox, do VS Code, do Chromium… abre o Arquivos do Glove.
struct FileManager;

/// file:///home/a%20b → /home/a b
fn uri_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let rest = rest.find('/').map(|i| &rest[i..]).unwrap_or(rest);
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(b) = u8::from_str_radix(std::str::from_utf8(&bytes[i + 1..i + 3]).ok()?, 16) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    use std::os::unix::ffi::OsStringExt;
    Some(PathBuf::from(std::ffi::OsString::from_vec(out)))
}

fn files(args: &[&std::ffi::OsStr]) {
    let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("glove-files"))).filter(|p| p.exists()).unwrap_or_else(|| "glove-files".into());
    if let Ok(mut c) = std::process::Command::new(exe).args(args).spawn() {
        std::thread::spawn(move || c.wait());
    }
}

#[zbus::interface(name = "org.freedesktop.FileManager1")]
impl FileManager {
    #[zbus(name = "ShowFolders")]
    fn show_folders(&self, uris: Vec<String>, _startup_id: &str) {
        for p in uris.iter().filter_map(|u| uri_path(u)) {
            files(&[p.as_os_str()]);
        }
    }

    #[zbus(name = "ShowItems")]
    fn show_items(&self, uris: Vec<String>, _startup_id: &str) {
        for p in uris.iter().filter_map(|u| uri_path(u)) {
            files(&[std::ffi::OsStr::new("--show"), p.as_os_str()]);
        }
    }

    #[zbus(name = "ShowItemProperties")]
    fn show_item_properties(&self, uris: Vec<String>, _startup_id: &str) {
        for p in uris.iter().filter_map(|u| uri_path(u)) {
            files(&[std::ffi::OsStr::new("--info"), p.as_os_str()]);
        }
    }
}

fn downloads() -> Option<PathBuf> {
    let h = PathBuf::from(std::env::var_os("HOME")?);
    let text = std::fs::read_to_string(h.join(".config/user-dirs.dirs")).unwrap_or_default();
    let p = text
        .lines()
        .find_map(|l| l.strip_prefix("XDG_DOWNLOAD_DIR="))
        .map(|v| v.trim().trim_matches('"').replace("$HOME", &h.to_string_lossy()))
        .map(PathBuf::from)
        .unwrap_or_else(|| h.join("Downloads"));
    p.is_dir().then_some(p)
}

fn main() -> zbus::Result<()> {
    // Os dois serviços, cada um na sua conexão: o D-Bus pode iniciar este programa por
    // qualquer um deles, e o outro nome pode já estar com outro programa (o Nautilus
    // atende o FileManager1 noutros desktops). O que não der, fica de fora.
    let sessions = screencast::Sessions::default();
    let chooser = zbus::blocking::connection::Builder::session()?
        .name("org.freedesktop.impl.portal.desktop.glove")
        .and_then(|b| b.serve_at("/org/freedesktop/portal/desktop", FileChooser))
        .and_then(|b| b.serve_at(settings::PATH, settings::Settings))
        .and_then(|b| b.serve_at(settings::PATH, screencast::ScreenCast { sessions: sessions.clone() }))
        .and_then(|b| b.build());
    if let Ok(c) = &chooser {
        settings::watch(c.clone());
        screencast::watch(c.clone(), sessions);
    }
    let manager = zbus::blocking::connection::Builder::session()?
        .name("org.freedesktop.FileManager1")
        .and_then(|b| b.serve_at("/org/freedesktop/FileManager1", FileManager))
        .and_then(|b| b.build());
    if chooser.is_err() && manager.is_err() {
        return chooser.map(|_| ());
    }
    let _keep = (chooser, manager);
    // O D-Bus inicia este programa quando precisa; ele fica atendendo.
    loop {
        std::thread::park();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn caminho_do_uri() {
        assert_eq!(super::uri_path("file:///home/ana/Downloads/code%201.98.deb"), Some("/home/ana/Downloads/code 1.98.deb".into()));
        assert_eq!(super::uri_path("file://localhost/tmp/a%C3%A7%C3%A3o"), Some("/tmp/ação".into()));
        assert_eq!(super::uri_path("https://exemplo.com/x"), None);
    }
}
