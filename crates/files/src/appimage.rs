//! AppImage: abrir com duplo clique e instalar arrastando, como as janelas de
//! instalação do Mac (o ícone do app, uma seta e a pasta Aplicativos).
//!
//! A janela é a do `installer`. Aqui: ler o AppImage sem rodá-lo, rodá-lo, instalá-lo.
//!
//! - **Abrir sem instalar:** torna o arquivo executável e roda.
//! - **Instalar** (arrastar o ícone para Aplicativos): copia para
//!   `~/Aplicativos`, tira o ícone e o nome de dentro do AppImage e cria o atalho
//!   (`~/.local/share/applications`): o app aparece em Todos os Apps, na Busca Rápida
//!   e pode ir para o Dock.
//!
//! O AppImage roda pelo FUSE (libfuse2); sem ele, com `APPIMAGE_EXTRACT_AND_RUN=1`.

use glove_config::tr;
use std::path::{Path, PathBuf};
use std::process::Command;


/// É um AppImage? (pela extensão, ou pela marca "AI" 2 no cabeçalho do ELF)
pub fn is_appimage(p: &Path) -> bool {
    if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("appimage")) {
        return true;
    }
    let mut head = [0u8; 11];
    std::fs::File::open(p).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut head)).is_ok() && &head[..4] == b"\x7fELF" && &head[8..11] == b"AI\x02"
}

/// O FUSE de que o AppImage precisa para rodar montado (senão, extrai e roda).
fn has_fuse2() -> bool {
    ["/usr/lib/x86_64-linux-gnu/libfuse.so.2", "/lib/x86_64-linux-gnu/libfuse.so.2", "/usr/lib/libfuse.so.2", "/usr/lib64/libfuse.so.2"].iter().any(|p| Path::new(p).exists())
}

fn make_exec(p: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut perm = std::fs::metadata(p)?.permissions();
    perm.set_mode(perm.mode() | 0o111);
    std::fs::set_permissions(p, perm)
}

/// Roda o AppImage (desligado do Arquivos: continua aberto se o Arquivos fechar).
pub fn run_appimage(p: &Path) -> Result<(), String> {
    make_exec(p).map_err(|e| tr!("Não foi possível torná-lo executável: {}", e))?;
    let mut c = Command::new(p);
    if !has_fuse2() {
        c.env("APPIMAGE_EXTRACT_AND_RUN", "1");
    }
    if let Some(d) = p.parent() {
        c.current_dir(d);
    }
    c.spawn().map(|mut ch| {
        std::thread::spawn(move || ch.wait());
    }).map_err(|e| e.to_string())
}

/// O que vem dentro do AppImage: o nome do app (do .desktop), as categorias e o ícone
/// (.DirIcon), tirados para `dir` (apagada quando a janela fecha).
pub struct Inside {
    pub name: Option<String>,
    pub categories: Option<String>,
    pub icon: Option<PathBuf>,
    pub dir: Option<PathBuf>,
}

/// Where the AppImage's own files begin: right after its ELF part (the end of the section
/// headers, which come last in the runtime). None if it is not a 64-bit ELF.
fn squashfs_offset(p: &Path) -> Option<u64> {
    use std::io::Read;
    let mut h = [0u8; 64];
    std::fs::File::open(p).ok()?.read_exact(&mut h).ok()?;
    if &h[..4] != b"\x7fELF" || h[4] != 2 || h[5] != 1 {
        return None;
    }
    let shoff = u64::from_le_bytes(h[0x28..0x30].try_into().ok()?);
    let shentsize = u16::from_le_bytes([h[0x3a], h[0x3b]]) as u64;
    let shnum = u16::from_le_bytes([h[0x3c], h[0x3d]]) as u64;
    Some(shoff + shentsize * shnum)
}

/// A new folder of our own for what comes out of an AppImage: in the session's private
/// folder (not in /tmp, where another user could have made it first), with a name not used.
pub fn private_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_nanos());
    let d = base.join(format!("glove-appimage-{}-{nanos}", std::process::id()));
    // create_dir fails if it is there already: never a folder someone else prepared.
    std::fs::create_dir(&d).ok()?;
    Some(d)
}

/// Tira o .desktop e o ícone de dentro do AppImage numa pasta temporária, sem montar e sem
/// executá-lo: o `unsquashfs` lê o sistema de arquivos que vem depois da parte ELF. (Rodar o
/// AppImage com `--appimage-extract` executava o app antes de a pessoa escolher Abrir.)
pub fn look_inside(p: &Path) -> Inside {
    let mut out = Inside { name: None, categories: None, icon: None, dir: None };
    let (Some(offset), Some(tmp)) = (squashfs_offset(p), private_dir()) else { return out };
    out.dir = Some(tmp.clone());
    let root = tmp.join("squashfs-root");
    let extract = |pat: &str| {
        let _ = Command::new("unsquashfs")
            .args(["-q", "-n", "-f", "-o", &offset.to_string(), "-d"])
            .arg(&root)
            .arg(p)
            .arg(pat)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    };
    extract("*.desktop");
    extract(".DirIcon");
    if let Ok(rd) = std::fs::read_dir(&root) {
        for e in rd.flatten() {
            if e.path().extension().is_some_and(|x| x == "desktop") {
                let t = std::fs::read_to_string(e.path()).unwrap_or_default();
                out.name = t.lines().find_map(|l| l.strip_prefix("Name=")).map(|s| s.trim().to_string());
                out.categories = t.lines().find_map(|l| l.strip_prefix("Categories=")).map(|s| s.trim().to_string());
                break;
            }
        }
    }
    let dir_icon = root.join(".DirIcon");
    // O .DirIcon costuma ser um atalho para o PNG do app: tira também o alvo.
    if let Ok(target) = std::fs::read_link(&dir_icon) {
        extract(&target.to_string_lossy());
        let real = root.join(&target);
        // Only a file inside what came out (a link to "../../etc/…" is not the icon).
        let inside_root = real.canonicalize().ok().zip(root.canonicalize().ok()).is_some_and(|(r, base)| r.starts_with(base));
        if inside_root && real.is_file() {
            out.icon = Some(real);
        }
    } else if dir_icon.is_file() {
        out.icon = Some(dir_icon);
    }
    out
}

/// The folder of `home` where installed AppImages are copied. An `Aplicativos` that is already
/// there (older versions always created it) stays in use, and so do the apps installed in it;
/// otherwise an existing `Applications`. Only when there is neither, the folder to create takes
/// `translated`, its name in the language in use.
fn apps_folder_in(home: &Path, translated: &str) -> PathBuf {
    if let Some(existing) = ["Aplicativos", "Applications"].iter().map(|n| home.join(n)).find(|p| p.is_dir()) {
        return existing;
    }
    // A translation that is not a plain file name cannot name the folder.
    let plain = !translated.is_empty() && !translated.starts_with('.') && !translated.contains('/');
    home.join(if plain { translated } else { "Applications" })
}

pub fn apps_folder() -> PathBuf {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    apps_folder_in(&home, &glove_config::tr_dyn("Aplicativos"))
}

/// Installs: copies into the apps folder (see `apps_folder_in`), keeps the icon and creates the
/// app's launcher.
pub fn install(src: &Path, inside: &Inside, progress: &dyn Fn(f32)) -> Result<PathBuf, String> {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    let dir = apps_folder();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let file = src.file_name().ok_or("nome")?;
    let dest = dir.join(file);
    if dest != src {
        copy_with_progress(src, &dest, progress).map_err(|e| tr!("Não foi possível copiar: {}", e))?;
    }
    make_exec(&dest).map_err(|e| e.to_string())?;
    let id: String = file.to_string_lossy().trim_end_matches(".AppImage").trim_end_matches(".appimage").chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect();
    let icons = home.join(".local/share/glove/appimages");
    let _ = std::fs::create_dir_all(&icons);
    let icon = inside.icon.as_ref().and_then(|i| {
        let to = icons.join(format!("{id}.png"));
        std::fs::copy(i, &to).ok().map(|_| to.display().to_string())
    });
    let name = inside.name.clone().unwrap_or_else(|| id.replace('-', " "));
    let apps = home.join(".local/share/applications");
    std::fs::create_dir_all(&apps).map_err(|e| e.to_string())?;
    let exec = format!("\"{}\" %U", dest.display());
    let exec = if has_fuse2() { exec } else { format!("env APPIMAGE_EXTRACT_AND_RUN=1 {exec}") };
    let entry = format!(
        "[Desktop Entry]\nType=Application\nName={name}\nExec={exec}\nIcon={}\nTerminal=false\n{}Comment={}\nX-Glove-AppImage={}\n",
        icon.unwrap_or_else(|| "application-x-executable".into()),
        categories_line(inside.categories.as_deref()),
        tr!("AppImage instalado pelo Glove"),
        dest.display()
    );
    std::fs::write(apps.join(format!("appimage-{id}.desktop")), entry).map_err(|e| e.to_string())?;
    Ok(dest)
}

/// The app's own categories, without the ones that put it in the Utilities folder of All
/// Apps (a game or a browser is not a utility of the system).
fn categories_line(own: Option<&str>) -> String {
    let kept: Vec<&str> = own.unwrap_or("").split(';').map(str::trim).filter(|c| !c.is_empty() && !matches!(*c, "System" | "Utility" | "Settings" | "Monitor")).collect();
    if kept.is_empty() {
        String::new()
    } else {
        format!("Categories={};\n", kept.join(";"))
    }
}

/// Copies in pieces, saying how far it went (0 to 1); a half copy does not stay.
fn copy_with_progress(src: &Path, dest: &Path, progress: &dyn Fn(f32)) -> std::io::Result<()> {
    use std::io::{Read, Write};
    let total = std::fs::metadata(src)?.len().max(1);
    let r = (|| {
        let mut from = std::fs::File::open(src)?;
        let mut to = std::fs::File::create(dest)?;
        let mut buf = vec![0u8; 1 << 20];
        let mut done = 0u64;
        loop {
            let n = from.read(&mut buf)?;
            if n == 0 {
                break;
            }
            to.write_all(&buf[..n])?;
            done += n as u64;
            progress(done as f32 / total as f32);
        }
        to.sync_all()
    })();
    if r.is_err() {
        let _ = std::fs::remove_file(dest);
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The name and the icon come out of an AppImage without running it: an ELF (here
    /// /bin/true's) followed by a squashfs with the .desktop and the .DirIcon.
    #[test]
    fn looks_inside_without_running_it() {
        if Command::new("mksquashfs").arg("-version").output().is_err() {
            return;
        }
        let d = temp("look");
        let content = d.join("content");
        std::fs::create_dir_all(&content).unwrap();
        std::fs::write(content.join("app.desktop"), "[Desktop Entry]\nName=Barco Teste\nExec=x\n").unwrap();
        std::fs::write(content.join("app.png"), b"png").unwrap();
        std::os::unix::fs::symlink("app.png", content.join(".DirIcon")).unwrap();
        let sq = d.join("fs.sqfs");
        assert!(Command::new("mksquashfs").arg(&content).arg(&sq).args(["-quiet", "-noappend"]).status().unwrap().success());
        let img = d.join("Teste.AppImage");
        let mut bytes = std::fs::read("/bin/true").unwrap();
        // The ELF part ends where its section headers end (true has them at the end).
        let elf_end = squashfs_offset(Path::new("/bin/true")).unwrap() as usize;
        bytes.truncate(elf_end);
        bytes.extend(std::fs::read(&sq).unwrap());
        std::fs::write(&img, &bytes).unwrap();
        let inside = look_inside(&img);
        assert_eq!(inside.name.as_deref(), Some("Barco Teste"));
        assert_eq!(std::fs::read(inside.icon.unwrap()).unwrap(), b"png");
        // Never made executable just to look.
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&img).unwrap().permissions().mode() & 0o111, 0);
    }

    /// An empty folder for one test, under the system's temporary folder.
    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("glove-appimage-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn apps_folder_keeps_an_existing_one() {
        let home = temp("existing");
        // Neither exists: the name comes from the translation, and nothing is created here.
        assert_eq!(apps_folder_in(&home, "Applications"), home.join("Applications"));
        assert_eq!(apps_folder_in(&home, "Aplicativos"), home.join("Aplicativos"));
        assert_eq!(apps_folder_in(&home, "Anwendungen"), home.join("Anwendungen"));
        assert_eq!(std::fs::read_dir(&home).unwrap().count(), 0);
        // An existing Applications is used whatever the language.
        std::fs::create_dir(home.join("Applications")).unwrap();
        assert_eq!(apps_folder_in(&home, "Aplicativos"), home.join("Applications"));
        assert_eq!(apps_folder_in(&home, "Anwendungen"), home.join("Applications"));
        // The folder older versions created comes first, and is not renamed.
        std::fs::create_dir(home.join("Aplicativos")).unwrap();
        assert_eq!(apps_folder_in(&home, "Applications"), home.join("Aplicativos"));
        assert!(home.join("Aplicativos").is_dir() && home.join("Applications").is_dir());
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn apps_folder_needs_a_plain_name() {
        let home = temp("plain");
        // A file of that name is not the folder.
        std::fs::write(home.join("Aplicativos"), "x").unwrap();
        assert_eq!(apps_folder_in(&home, "Applications"), home.join("Applications"));
        for bad in ["", "/etc", "a/b", ".hidden", ".."] {
            assert_eq!(apps_folder_in(&home, bad), home.join("Applications"));
        }
        let _ = std::fs::remove_dir_all(&home);
    }
}
