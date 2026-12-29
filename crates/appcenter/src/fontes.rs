//! De onde vêm os apps: o apt (pacotes do sistema) e o Flatpak (Flathub); no Glove OS
//! BSD, o pkg (os pacotes do sistema base e dos ports).
//! Tudo pelas ferramentas de linha de comando, em threads; a janela só lê.

use glove_config::senha::{Credential, Output};
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Origem {
    Apt,
    Flatpak,
    /// O pkg do Glove OS BSD.
    Pkg,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pacote {
    pub origem: Origem,
    /// Nome do pacote (apt) ou id do app (Flatpak).
    pub id: String,
    pub nome: String,
    pub resumo: String,
    pub versao: String,
    pub instalado: bool,
    /// Remoto do Flatpak (flathub…).
    pub remoto: String,
}

pub fn has(cmd: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(cmd).is_file()))
}

fn output(args: &[&str]) -> String {
    Command::new(args[0]).args(&args[1..]).env("LC_ALL", "C").stderr(Stdio::null()).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

/// Pacotes do apt já instalados.
pub fn apt_installed() -> HashSet<String> {
    output(&["dpkg-query", "-W", "-f=${Package}\t${Status}\n"]).lines().filter(|l| l.ends_with("installed") && !l.contains("not-installed") && !l.contains("config-files")).filter_map(|l| l.split('\t').next()).map(|p| p.split(':').next().unwrap_or(p).to_string()).collect()
}

pub fn apt_search(q: &str, installed: &HashSet<String>) -> Vec<Pacote> {
    let mut v: Vec<Pacote> = output(&["apt-cache", "search", "--", q])
        .lines()
        .filter_map(|l| l.split_once(" - "))
        .map(|(id, resumo)| Pacote { origem: Origem::Apt, id: id.to_string(), nome: id.to_string(), resumo: resumo.to_string(), versao: String::new(), instalado: installed.contains(id), remoto: String::new() })
        .collect();
    // O nome que começa com a busca primeiro; bibliotecas e símbolos de depuração por último.
    let ql = q.to_lowercase();
    let peso = |p: &Pacote| {
        let n = p.id.to_lowercase();
        let lixo = n.starts_with("lib") || n.ends_with("-dev") || n.ends_with("-dbg") || n.ends_with("-doc") || n.ends_with("-dbgsym");
        (lixo, !n.starts_with(&ql), !n.contains(&ql), n.len())
    };
    v.sort_by_key(|p| peso(p));
    v.truncate(150);
    v
}

pub fn flatpak_installed() -> Vec<Pacote> {
    output(&["flatpak", "list", "--app", "--columns=application,name,version,origin"])
        .lines()
        .filter_map(|l| {
            let c: Vec<&str> = l.split('\t').collect();
            (c.len() >= 2).then(|| Pacote { origem: Origem::Flatpak, id: c[0].into(), nome: c[1].into(), resumo: String::new(), versao: c.get(2).unwrap_or(&"").to_string(), instalado: true, remoto: c.get(3).unwrap_or(&"").to_string() })
        })
        .collect()
}

pub fn flatpak_search(q: &str, installed: &HashSet<String>) -> Vec<Pacote> {
    output(&["flatpak", "search", "--columns=application,name,description,version,remotes", q])
        .lines()
        .filter_map(|l| {
            let c: Vec<&str> = l.split('\t').collect();
            (c.len() >= 3 && c[0].contains('.')).then(|| Pacote {
                origem: Origem::Flatpak,
                id: c[0].into(),
                nome: c[1].into(),
                resumo: c[2].into(),
                versao: c.get(3).unwrap_or(&"").to_string(),
                instalado: installed.contains(c[0]),
                remoto: c.get(4).unwrap_or(&"flathub").split(',').next().unwrap_or("flathub").to_string(),
            })
        })
        .take(100)
        .collect()
}

/// O pkg do Glove OS BSD, como usuário: os catálogos numa pasta do usuário (com uma cópia do
/// que está instalado), renovados no máximo a cada hora; INSTALL_AS_USER deixa o pkg usar
/// uma pasta que não é do root. Os argumentos vão depois dos de sempre.
fn pkg_user(args: &[&str]) -> String {
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_default();
    let d = std::env::var_os("XDG_CACHE_HOME").map(std::path::PathBuf::from).unwrap_or_else(|| home.join(".cache")).join("glove/pkg");
    let db = d.join("db");
    let _ = std::fs::create_dir_all(&db);
    let _ = std::fs::create_dir_all(d.join("cache"));
    let _ = std::fs::copy("/var/db/pkg/local.sqlite", db.join("local.sqlite"));
    let o = |k: &str, p: &Path| format!("{k}={}", p.display());
    let base = [o("PKG_DBDIR", &db), o("PKG_CACHEDIR", &d.join("cache"))];
    let stamp = d.join("updated");
    let fresh = std::fs::metadata(&stamp).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e.as_secs() < 3600));
    let run = |extra: &[&str]| {
        let mut c = Command::new("pkg");
        for b in &base {
            c.args(["-o", b]);
        }
        c.args(extra).env("INSTALL_AS_USER", "1").env("LC_ALL", "C").stderr(Stdio::null()).output().map(|o| (o.status.success(), String::from_utf8_lossy(&o.stdout).into_owned())).unwrap_or_default()
    };
    if !fresh && run(&["update", "-q"]).0 {
        let _ = std::fs::write(&stamp, "");
    }
    run(args).1
}

/// Pacotes do pkg já instalados.
pub fn pkg_installed() -> HashSet<String> {
    output(&["pkg", "query", "%n"]).lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()
}

/// A busca no pkg: o nome com o que foi digitado (em minúsculas, como os nomes dos pacotes).
pub fn pkg_search(q: &str, installed: &HashSet<String>) -> Vec<Pacote> {
    let q: String = q.to_lowercase().chars().filter(|c| c.is_ascii_alphanumeric() || "-_+.".contains(*c)).collect();
    if q.is_empty() {
        return Vec::new();
    }
    let mut v: Vec<Pacote> = pkg_user(&["rquery", "-U", "-e", &format!("%n ~ *{q}*"), "%n\t%v\t%c"])
        .lines()
        .filter_map(|l| {
            let c: Vec<&str> = l.split('\t').collect();
            (c.len() == 3).then(|| Pacote { origem: Origem::Pkg, id: c[0].into(), nome: c[0].into(), resumo: c[2].into(), versao: c[1].into(), instalado: installed.contains(c[0]), remoto: String::new() })
        })
        .collect();
    v.sort_by(|a, b| a.id.cmp(&b.id));
    v.dedup_by(|a, b| a.id == b.id);
    let peso = |p: &Pacote| {
        let n = p.id.as_str();
        let lixo = n.starts_with("lib") || n.starts_with("p5-") || n.starts_with("py3") || n.starts_with("rubygem-") || n.ends_with("-doc");
        (lixo, !n.starts_with(&q), n.len())
    };
    v.sort_by_key(|p| peso(p));
    v.truncate(150);
    v
}

/// Apps com janela instalados pelo pkg: os donos dos `.desktop` de /usr/local.
pub fn pkg_apps() -> Vec<Pacote> {
    let Ok(rd) = std::fs::read_dir("/usr/local/share/applications") else { return Vec::new() };
    let mut seen = HashSet::new();
    let mut v = Vec::new();
    for e in rd.flatten() {
        let p = e.path();
        if p.extension().is_none_or(|x| x != "desktop") {
            continue;
        }
        let t = std::fs::read_to_string(&p).unwrap_or_default();
        if t.lines().any(|l| l.trim() == "NoDisplay=true") {
            continue;
        }
        let pkg = output(&["pkg", "which", "-q", &p.to_string_lossy()]).trim().to_string();
        // "nome-versão": o nome é tudo antes do último hífen.
        let Some((name, _)) = pkg.rsplit_once('-') else { continue };
        if !seen.insert(name.to_string()) {
            continue;
        }
        let get = |k: &str| t.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("").to_string();
        let nome = get("Name=");
        v.push(Pacote { origem: Origem::Pkg, id: name.into(), nome: if nome.is_empty() { name.into() } else { nome }, resumo: get("Comment="), versao: String::new(), instalado: true, remoto: String::new() });
    }
    v
}

/// O primeiro .desktop de um pacote do pkg, pelo Exec dele.
pub fn pkg_exec(id: &str) -> Option<String> {
    output(&["pkg", "info", "-l", id])
        .lines()
        .map(str::trim)
        .filter(|l| l.starts_with("/usr/local/share/applications/") && l.ends_with(".desktop"))
        .find_map(|f| std::fs::read_to_string(f).ok().and_then(|t| t.lines().find_map(|l| l.strip_prefix("Exec=").map(String::from))))
}

/// Há algum remoto do Flatpak configurado (Flathub)?
pub fn flatpak_remotes() -> bool {
    !output(&["flatpak", "remotes", "--columns=name"]).trim().is_empty()
}

/// Apps com janela instalados pelo apt: os donos dos `.desktop` do sistema.
pub fn apt_apps() -> Vec<Pacote> {
    let dir = Path::new("/usr/share/applications");
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut names: HashMap<String, (String, String)> = HashMap::new();
    let mut files = Vec::new();
    for e in rd.flatten() {
        let p = e.path();
        if p.extension().is_none_or(|x| x != "desktop") {
            continue;
        }
        let t = std::fs::read_to_string(&p).unwrap_or_default();
        if t.lines().any(|l| l.trim() == "NoDisplay=true") {
            continue;
        }
        let get = |k: &str| t.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("").to_string();
        names.insert(p.to_string_lossy().into_owned(), (get("Name="), get("Comment=")));
        files.push(p.to_string_lossy().into_owned());
    }
    if files.is_empty() {
        return Vec::new();
    }
    let mut args = vec!["dpkg", "-S"];
    args.extend(files.iter().map(String::as_str));
    let mut seen = HashSet::new();
    let mut v = Vec::new();
    for l in output(&args).lines() {
        let Some((pkgs, path)) = l.split_once(": ") else { continue };
        let pkg = pkgs.split(',').next().unwrap_or(pkgs).split(':').next().unwrap_or(pkgs).trim().to_string();
        if !seen.insert(pkg.clone()) {
            continue;
        }
        let (nome, resumo) = names.get(path.trim()).cloned().unwrap_or_default();
        v.push(Pacote { origem: Origem::Apt, id: pkg.clone(), nome: if nome.is_empty() { pkg } else { nome }, resumo, versao: String::new(), instalado: true, remoto: String::new() });
    }
    v
}

/// Atualizações disponíveis (apt e Flatpak).
pub fn updates() -> Vec<Pacote> {
    let mut v: Vec<Pacote> = Vec::new();
    if has("apt") {
        for l in output(&["apt", "list", "--upgradable"]).lines() {
            if let Some((id, rest)) = l.split_once('/') {
                let versao = rest.split_whitespace().nth(1).unwrap_or("").to_string();
                v.push(Pacote { origem: Origem::Apt, id: id.into(), nome: id.into(), resumo: String::new(), versao, instalado: true, remoto: String::new() });
            }
        }
    }
    if has("pkg") && cfg!(target_os = "freebsd") {
        // "\tnome: 1.0 -> 1.1 [repositório]", do que o `pkg upgrade` faria.
        for l in pkg_user(&["upgrade", "-n", "-U"]).lines() {
            let Some((id, rest)) = l.trim().split_once(": ") else { continue };
            let Some((_, nova)) = rest.split_once(" -> ") else { continue };
            let versao = nova.split_whitespace().next().unwrap_or("").to_string();
            v.push(Pacote { origem: Origem::Pkg, id: id.into(), nome: id.into(), resumo: String::new(), versao, instalado: true, remoto: String::new() });
        }
    }
    if has("flatpak") {
        for l in output(&["flatpak", "remote-ls", "--updates", "--app", "--columns=application,name,version"]).lines() {
            let c: Vec<&str> = l.split('\t').collect();
            if c.len() >= 2 {
                v.push(Pacote { origem: Origem::Flatpak, id: c[0].into(), nome: c[1].into(), resumo: String::new(), versao: c.get(2).unwrap_or(&"").to_string(), instalado: true, remoto: String::new() });
            }
        }
    }
    v
}

/// Trabalho em andamento: a saída das ferramentas e o resultado.
#[derive(Default)]
pub struct Trabalho {
    pub linhas: Mutex<Vec<String>>,
    pub fim: Mutex<Option<Result<(), String>>>,
}

impl Trabalho {
    fn push(&self, l: &str) {
        let mut v = self.linhas.lock().unwrap();
        v.push(l.trim_end().to_string());
        if v.len() > 300 {
            v.drain(..100);
        }
    }

    pub fn ultima(&self) -> String {
        self.linhas.lock().unwrap().iter().rev().find(|l| !l.trim().is_empty()).cloned().unwrap_or_default()
    }
}

/// Um passo: o comando e se precisa de administrador (sudo).
pub struct Passo {
    pub args: Vec<String>,
    pub admin: bool,
}

pub fn passo(args: &[&str], admin: bool) -> Passo {
    Passo { args: args.iter().map(|s| s.to_string()).collect(), admin }
}

/// Confere a senha de administrador (sudo -v).
pub fn senha_ok(senha: &str) -> bool {
    let Ok(mut c) = Command::new("sudo").args(["-S", "-k", "-v", "-p", ""]).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() else { return false };
    if let Some(mut i) = c.stdin.take() {
        let _ = writeln!(i, "{senha}");
    }
    c.wait().is_ok_and(|s| s.success())
}

/// Roda os passos numa thread. A senha (se houver) vai só pela entrada do sudo.
pub fn rodar(passos: Vec<Passo>, senha: Option<Credential>) -> Arc<Trabalho> {
    let t = Arc::new(Trabalho::default());
    let tt = t.clone();
    std::thread::spawn(move || {
        let mut r = Ok(());
        let (senha, mut session) = match senha {
            Some(Credential::Password(s)) => (Some(s), None),
            Some(Credential::Finger(s)) => (None, Some(s)),
            None => (None, None),
        };
        for p in passos {
            if let (true, Some(s)) = (p.admin, &mut session) {
                let mut last = String::new();
                let ok = s.run(&p.args, |o| match o {
                    Output::Out(l) => tt.push(l),
                    Output::Err(l) => {
                        tt.push(l);
                        last = l.to_string();
                    }
                });
                if !ok.is_ok_and(|ok| ok) {
                    r = Err(if last.is_empty() { tt.ultima() } else { last });
                    break;
                }
                continue;
            }
            let mut cmd = if p.admin {
                let mut c = Command::new("sudo");
                c.args(["-S", "-p", ""]).args(&p.args);
                c
            } else {
                let mut c = Command::new(&p.args[0]);
                c.args(&p.args[1..]);
                c
            };
            cmd.env("DEBIAN_FRONTEND", "noninteractive").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
            let Ok(mut child) = cmd.spawn() else {
                r = Err(format!("{}: não encontrado", p.args[0]));
                break;
            };
            if let (true, Some(s), Some(mut i)) = (p.admin, &senha, child.stdin.take()) {
                let _ = writeln!(i, "{s}");
            }
            let err = child.stderr.take();
            let t2 = tt.clone();
            let errs = std::thread::spawn(move || {
                let mut last = String::new();
                if let Some(e) = err {
                    for l in BufReader::new(e).lines().map_while(Result::ok) {
                        t2.push(&l);
                        last = l;
                    }
                }
                last
            });
            if let Some(o) = child.stdout.take() {
                for l in BufReader::new(o).lines().map_while(Result::ok) {
                    tt.push(&l);
                }
            }
            let last_err = errs.join().unwrap_or_default();
            match child.wait() {
                Ok(s) if s.success() => {}
                _ => {
                    r = Err(if last_err.is_empty() { tt.ultima() } else { last_err });
                    break;
                }
            }
        }
        *tt.fim.lock().unwrap() = Some(r);
    });
    t
}

#[cfg(test)]
mod tests {
    #[test]
    fn caminho() {
        assert!(super::has("sh"));
        assert!(!super::has("nao-existe-esse-programa-glove"));
    }
}
