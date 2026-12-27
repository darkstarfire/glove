//! As definições dos serviços: o formato próprio (`/usr/lib/glove/services/*.toml`) e o
//! subconjunto das unidades do systemd (`*.service` do Debian), as duas viram uma `Unidade`.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub enum Tipo {
    /// Pronto ao iniciar (`simple`, `exec`, `idle`).
    Simples,
    /// O processo inicial termina e o serviço continua (`forking`).
    Bifurca,
    /// Roda até terminar (`oneshot`).
    UmaVez,
    /// Pronto ao mandar READY=1 pelo NOTIFY_SOCKET.
    Notify,
    /// Pronto quando o nome aparece no D-Bus do sistema.
    Dbus(String),
    /// Pronto quando o arquivo aparece (o socket do D-Bus, o do glove-seat).
    Caminho(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Reiniciar {
    Nunca,
    NaFalha,
    Sempre,
}

/// Um comando com os prefixos do systemd (`-` ignora a falha, `@` muda o argv[0], `+`/`!` roda
/// como root).
#[derive(Debug, Clone, PartialEq)]
pub struct Comando {
    pub args: Vec<String>,
    pub ignorar_falha: bool,
    pub argv0: Option<String>,
    pub root: bool,
}

#[derive(Debug, Clone, Default)]
pub struct Unidade {
    pub nome: String,
    pub descricao: String,
    pub tipo: Option<Tipo>,
    pub antes_de_iniciar: Vec<Comando>,
    pub iniciar: Vec<Comando>,
    pub depois_de_iniciar: Vec<Comando>,
    pub parar: Vec<Comando>,
    pub usuario: Option<String>,
    pub grupo: Option<String>,
    pub ambiente: Vec<(String, String)>,
    /// Arquivos de ambiente (o bool: opcional, o `-` na frente).
    pub arquivos_ambiente: Vec<(String, bool)>,
    pub diretorio: Option<String>,
    pub reiniciar: Option<Reiniciar>,
    pub reiniciar_ms: u64,
    pub prazo_iniciar_ms: u64,
    pub prazo_parar_ms: u64,
    pub pidfile: Option<String>,
    pub diretorios_run: Vec<String>,
    pub diretorios_estado: Vec<String>,
    pub depois: Vec<String>,
    pub precisa: Vec<String>,
    pub quer: Vec<String>,
    pub conflita: Vec<String>,
    pub condicoes: Vec<String>,
    pub permanece: bool,
    /// O que não é entendido e muda o comportamento: o serviço fica "não suportado".
    pub nao_suportado: Vec<String>,
    /// O que só restringe o serviço (o sandbox do systemd): é ignorado, com aviso no log.
    pub ignorado: Vec<String>,
}

impl Unidade {
    pub fn tipo(&self) -> Tipo {
        self.tipo.clone().unwrap_or(Tipo::Simples)
    }
}

/// O que só restringe (sem o systemd, o serviço roda com menos isolamento, não errado).
fn so_restringe(k: &str) -> bool {
    ["Protect", "Private", "Restrict", "NoNewPrivileges", "Capability", "AmbientCapabilities", "SystemCall", "ReadWrite", "ReadOnly", "Inaccessible", "LockPersonality", "MemoryDeny", "DevicePolicy", "DeviceAllow", "IPAddress", "Limit", "Nice", "IOScheduling", "CPU", "Memory", "Tasks", "OOM", "UMask", "KeyringMode", "Slice", "Delegate", "Standard", "SyslogIdentifier", "SyslogFacility", "SyslogLevel", "LogLevelMax", "LogsDirectory", "CacheDirectory", "ConfigurationDirectory", "RuntimeDirectoryMode", "RuntimeDirectoryPreserve", "StateDirectoryMode", "BindPaths", "BindReadOnlyPaths", "TemporaryFileSystem", "SupplementaryGroups", "Personality", "RemoveIPC", "NotifyAccess", "KillSignal", "SendSIGKILL", "SendSIGHUP", "FinalKillSignal", "SuccessExitStatus", "RestartPreventExitStatus", "RestartForceExitStatus", "StartLimit", "TimeoutSec", "TimeoutAbortSec", "WatchdogSec", "FileDescriptorStoreMax", "ExecCondition", "ExecStopPost", "ExecReload", "GuessMainPID", "Sockets", "PAMName", "UtmpIdentifier", "UtmpMode", "TTY", "IgnoreSIGPIPE", "ExecSearchPath", "ProcSubset", "MountAPIVFS", "Documentation", "DefaultDependencies", "OnFailure", "PartOf", "BindsTo", "Upholds", "PropagatesReloadTo", "ReloadPropagatedFrom", "JoinsNamespaceOf", "RequiresMountsFor", "StopWhenUnneeded", "RefuseManual", "AllowIsolate", "IgnoreOnIsolate", "JobTimeout", "CollectMode", "SurviveFinalKillSignal", "Assert", "Condition", "SourcePath", "Also", "DefaultInstance", "Requisite", "OOMPolicy"]
        .iter()
        .any(|p| k.starts_with(p))
}

/// Lê uma unidade do systemd pelo subconjunto. `instancia` é o `%i` (de `getty@tty2`).
pub fn ler_systemd(nome: &str, texto: &str, instancia: &str) -> Unidade {
    let mut u = Unidade { nome: nome.trim_end_matches(".service").to_string(), reiniciar_ms: 100, prazo_iniciar_ms: 90_000, prazo_parar_ms: 10_000, ..Default::default() };
    let mut secao = String::new();
    let mut tipo_txt = String::from("simple");
    let mut bus = None;
    // As linhas continuadas com "\" no fim.
    let mut linhas: Vec<String> = Vec::new();
    let mut acum = String::new();
    for l in texto.lines() {
        let t = l.trim_end();
        if let Some(s) = t.strip_suffix('\\') {
            acum.push_str(s);
            acum.push(' ');
            continue;
        }
        acum.push_str(t);
        linhas.push(std::mem::take(&mut acum));
    }
    for l in linhas {
        let l = l.trim();
        if l.is_empty() || l.starts_with('#') || l.starts_with(';') {
            continue;
        }
        if l.starts_with('[') {
            secao = l.trim_matches(|c| c == '[' || c == ']').to_string();
            continue;
        }
        let Some((k, v)) = l.split_once('=') else { continue };
        let (k, v) = (k.trim(), especificadores(v.trim(), &u.nome, instancia));
        let lista = |v: &str| v.split_whitespace().map(|s| s.trim_end_matches(".service").to_string()).collect::<Vec<_>>();
        match (secao.as_str(), k) {
            ("Unit", "Description") => u.descricao = v,
            ("Unit", "After") => u.depois.extend(lista(&v)),
            ("Unit", "Requires") => u.precisa.extend(lista(&v)),
            ("Unit", "Wants") => u.quer.extend(lista(&v)),
            ("Unit", "Conflicts") => u.conflita.extend(lista(&v)),
            ("Unit", "Before") => {}
            ("Unit", "ConditionPathExists") | ("Unit", "ConditionFileIsExecutable") | ("Unit", "ConditionPathIsDirectory") | ("Unit", "ConditionDirectoryNotEmpty") => {
                if v.is_empty() {
                    u.condicoes.clear();
                } else {
                    u.condicoes.push(v)
                }
            }
            ("Service", "Type") => tipo_txt = v,
            ("Service", "BusName") => bus = Some(v),
            ("Service", "ExecStartPre") => u.antes_de_iniciar.extend(comando(&v)),
            ("Service", "ExecStart") => {
                if v.is_empty() {
                    u.iniciar.clear();
                } else {
                    u.iniciar.extend(comando(&v))
                }
            }
            ("Service", "ExecStartPost") => u.depois_de_iniciar.extend(comando(&v)),
            ("Service", "ExecStop") => u.parar.extend(comando(&v)),
            ("Service", "User") => u.usuario = Some(v),
            ("Service", "Group") => u.grupo = Some(v),
            ("Service", "DynamicUser") if v == "yes" || v == "true" => u.nao_suportado.push(k.to_string()),
            ("Service", "Environment") => u.ambiente.extend(palavras(&v).into_iter().filter_map(|p| p.split_once('=').map(|(a, b)| (a.to_string(), b.to_string())))),
            ("Service", "EnvironmentFile") => {
                let opcional = v.starts_with('-');
                u.arquivos_ambiente.push((v.trim_start_matches('-').to_string(), opcional))
            }
            ("Service", "WorkingDirectory") => u.diretorio = Some(v.trim_start_matches('-').to_string()),
            ("Service", "Restart") => {
                u.reiniciar = Some(match v.as_str() {
                    "always" => Reiniciar::Sempre,
                    "no" => Reiniciar::Nunca,
                    _ => Reiniciar::NaFalha,
                })
            }
            ("Service", "RestartSec") => u.reiniciar_ms = duracao_ms(&v).unwrap_or(100),
            ("Service", "TimeoutStartSec") => u.prazo_iniciar_ms = duracao_ms(&v).unwrap_or(90_000),
            ("Service", "TimeoutStopSec") => u.prazo_parar_ms = duracao_ms(&v).unwrap_or(10_000),
            ("Service", "PIDFile") => u.pidfile = Some(v),
            ("Service", "RemainAfterExit") => u.permanece = v == "yes" || v == "true",
            ("Service", "RuntimeDirectory") => u.diretorios_run.extend(v.split_whitespace().map(str::to_string)),
            ("Service", "StateDirectory") => u.diretorios_estado.extend(v.split_whitespace().map(str::to_string)),
            ("Service", "KillMode") => {}
            ("Install", _) => {}
            (_, k) if so_restringe(k) => u.ignorado.push(k.to_string()),
            (_, k) => u.nao_suportado.push(k.to_string()),
        }
    }
    u.tipo = Some(match tipo_txt.as_str() {
        "forking" => Tipo::Bifurca,
        "oneshot" => Tipo::UmaVez,
        "notify" | "notify-reload" => Tipo::Notify,
        "dbus" => match bus {
            Some(b) => Tipo::Dbus(b),
            None => Tipo::Simples,
        },
        "simple" | "exec" | "idle" => Tipo::Simples,
        outro => {
            u.nao_suportado.push(format!("Type={outro}"));
            Tipo::Simples
        }
    });
    if u.iniciar.is_empty() && u.tipo() != Tipo::UmaVez {
        u.nao_suportado.push("ExecStart".into());
    }
    u
}

/// `%i`, `%I`, `%n`, `%N`, `%t` e `%%`.
fn especificadores(v: &str, nome: &str, inst: &str) -> String {
    let mut out = String::new();
    let mut it = v.chars();
    while let Some(c) = it.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('i') | Some('I') => out.push_str(inst),
            Some('n') => out.push_str(&format!("{nome}.service")),
            Some('N') | Some('p') => out.push_str(nome.split('@').next().unwrap_or(nome)),
            Some('t') => out.push_str("/run"),
            Some('%') => out.push('%'),
            Some(o) => {
                out.push('%');
                out.push(o)
            }
            None => out.push('%'),
        }
    }
    out
}

/// "90", "90s", "5min", "100ms", "1min 30s", "infinity".
pub fn duracao_ms(v: &str) -> Option<u64> {
    if v == "infinity" {
        return Some(u64::MAX / 4);
    }
    let mut total = 0u64;
    for parte in v.split_whitespace() {
        let n: String = parte.chars().take_while(|c| c.is_ascii_digit() || *c == '.').collect();
        let unidade = &parte[n.len()..];
        let n: f64 = n.parse().ok()?;
        let mult = match unidade {
            "" | "s" | "sec" | "second" | "seconds" => 1000.0,
            "ms" | "msec" => 1.0,
            "m" | "min" | "minute" | "minutes" => 60_000.0,
            "h" | "hr" | "hour" | "hours" => 3_600_000.0,
            "us" | "usec" => 0.001,
            _ => return None,
        };
        total += (n * mult) as u64;
    }
    Some(total)
}

/// As palavras de uma linha, com as aspas do systemd (`"a b"` e `'a b'` são uma palavra só).
pub fn palavras(v: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut tem = false;
    let mut aspa: Option<char> = None;
    let mut it = v.chars().peekable();
    while let Some(c) = it.next() {
        match (aspa, c) {
            (Some(q), c) if c == q => aspa = None,
            (Some(_), '\\') => {
                if let Some(n) = it.next() {
                    cur.push(n)
                }
            }
            (Some(_), c) => cur.push(c),
            (None, '"') | (None, '\'') => {
                aspa = Some(c);
                tem = true
            }
            (None, '\\') => {
                if let Some(n) = it.next() {
                    cur.push(n);
                    tem = true
                }
            }
            (None, c) if c.is_whitespace() => {
                if tem || !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                    tem = false
                }
            }
            (None, c) => cur.push(c),
        }
    }
    if tem || !cur.is_empty() {
        out.push(cur)
    }
    out
}

/// Um `Exec*=`, com os prefixos. (Vazio: nenhum comando.)
fn comando(v: &str) -> Option<Comando> {
    let mut c = Comando { args: Vec::new(), ignorar_falha: false, argv0: None, root: false };
    let mut resto = v;
    let mut argv0 = false;
    while let Some(p) = resto.chars().next() {
        match p {
            '-' => c.ignorar_falha = true,
            '@' => argv0 = true,
            '+' | '!' => c.root = true,
            ':' => {}
            _ => break,
        }
        resto = &resto[1..];
    }
    let mut ps = palavras(resto);
    if ps.is_empty() {
        return None;
    }
    if argv0 && ps.len() >= 2 {
        c.argv0 = Some(ps.remove(1));
    }
    c.args = ps;
    Some(c)
}

/// Os `$VAR` e `${VAR}` de um comando: `$VAR` sozinho vira várias palavras (separadas por
/// espaço), `${VAR}` fica uma só.
pub fn expandir(args: &[String], amb: &BTreeMap<String, String>) -> Vec<String> {
    let mut out = Vec::new();
    for a in args {
        if let Some(nome) = a.strip_prefix('$').filter(|n| !n.starts_with('{') && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')) {
            out.extend(amb.get(nome).map(|v| v.split_whitespace().map(str::to_string).collect::<Vec<_>>()).unwrap_or_default());
            continue;
        }
        let mut s = String::new();
        let b: Vec<char> = a.chars().collect();
        let mut i = 0;
        while i < b.len() {
            if b[i] == '$' && i + 1 < b.len() && b[i + 1] == '{' {
                if let Some(fim) = b[i..].iter().position(|c| *c == '}') {
                    let nome: String = b[i + 2..i + fim].iter().collect();
                    s.push_str(amb.get(&nome).map(String::as_str).unwrap_or(""));
                    i += fim + 1;
                    continue;
                }
            }
            if b[i] == '$' && i + 1 < b.len() && b[i + 1] == '$' {
                s.push('$');
                i += 2;
                continue;
            }
            if b[i] == '$' && i + 1 < b.len() && (b[i + 1].is_ascii_alphabetic() || b[i + 1] == '_') {
                let n: String = b[i + 1..].iter().take_while(|c| c.is_ascii_alphanumeric() || **c == '_').collect();
                s.push_str(amb.get(&n).map(String::as_str).unwrap_or(""));
                i += 1 + n.len();
                continue;
            }
            s.push(b[i]);
            i += 1;
        }
        out.push(s);
    }
    out
}

/// Um arquivo de ambiente (`KEY=valor`, `export KEY="valor"`, comentários).
pub fn ler_ambiente(texto: &str) -> Vec<(String, String)> {
    texto
        .lines()
        .filter_map(|l| {
            let l = l.trim();
            if l.is_empty() || l.starts_with('#') || l.starts_with(';') {
                return None;
            }
            let l = l.strip_prefix("export ").unwrap_or(l);
            let (k, v) = l.split_once('=')?;
            let k = k.trim();
            if k.is_empty() || !k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                return None;
            }
            let v = v.trim();
            let v = palavras(v).join(" ");
            Some((k.to_string(), v))
        })
        .collect()
}

/// O formato próprio do Glove.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Proprio {
    description: String,
    exec: Vec<String>,
    user: Option<String>,
    after: Vec<String>,
    needs: Vec<String>,
    restart: Option<String>,
    ready: Option<String>,
    environment: BTreeMap<String, String>,
    condition: Vec<String>,
    stop_timeout: Option<u64>,
}

pub fn ler_proprio(nome: &str, texto: &str) -> Result<Unidade, String> {
    let p: Proprio = toml::from_str(texto).map_err(|e| format!("{nome}: {e}"))?;
    if p.exec.is_empty() {
        return Err(format!("{nome}: sem exec"));
    }
    let tipo = match p.ready.as_deref().unwrap_or("started") {
        "started" => Tipo::Simples,
        "notify" => Tipo::Notify,
        "exit" => Tipo::UmaVez,
        "forking" => Tipo::Bifurca,
        d if d.starts_with("dbus:") => Tipo::Dbus(d[5..].to_string()),
        d if d.starts_with("path:") => Tipo::Caminho(d[5..].to_string()),
        o => return Err(format!("{nome}: ready = {o}?")),
    };
    Ok(Unidade {
        nome: nome.to_string(),
        descricao: p.description,
        tipo: Some(tipo),
        iniciar: vec![Comando { args: p.exec, ignorar_falha: false, argv0: None, root: false }],
        usuario: p.user,
        ambiente: p.environment.into_iter().collect(),
        reiniciar: Some(match p.restart.as_deref().unwrap_or("on-failure") {
            "always" => Reiniciar::Sempre,
            "never" => Reiniciar::Nunca,
            _ => Reiniciar::NaFalha,
        }),
        reiniciar_ms: 1000,
        prazo_iniciar_ms: 90_000,
        prazo_parar_ms: p.stop_timeout.unwrap_or(10) * 1000,
        depois: p.after.clone(),
        precisa: p.needs,
        condicoes: p.condition,
        ..Default::default()
    })
}

/// As condições (`ConditionPathExists`): `!` nega.
pub fn condicoes_ok(u: &Unidade) -> bool {
    u.condicoes.iter().all(|c| match c.strip_prefix('!') {
        Some(p) => !Path::new(p.trim_start_matches('|')).exists(),
        None => Path::new(c.trim_start_matches('|')).exists(),
    })
}

/// Onde procurar as unidades do systemd (a primeira que existir vale, como no systemd).
pub fn achar_systemd(nome: &str, usuario: bool) -> Option<(PathBuf, String)> {
    let dirs: &[&str] = if usuario { &["/etc/systemd/user", "/usr/lib/systemd/user", "/lib/systemd/user"] } else { &["/etc/systemd/system", "/usr/lib/systemd/system", "/lib/systemd/system"] };
    let (base, inst) = match nome.split_once('@') {
        Some((b, i)) => (format!("{b}@.service"), i.trim_end_matches(".service").to_string()),
        None => (format!("{}.service", nome.trim_end_matches(".service")), String::new()),
    };
    let mut cands = vec![format!("{}.service", nome.trim_end_matches(".service"))];
    if !inst.is_empty() {
        cands.push(base);
    }
    let mut extra_dirs: Vec<String> = Vec::new();
    if usuario {
        if let Ok(h) = std::env::var("HOME") {
            extra_dirs.push(format!("{h}/.config/systemd/user"));
        }
    }
    for c in &cands {
        for d in extra_dirs.iter().map(String::as_str).chain(dirs.iter().copied()) {
            let p = Path::new(d).join(c);
            if p.exists() {
                return Some((std::fs::canonicalize(&p).unwrap_or(p), inst));
            }
        }
    }
    None
}

/// Uma unidade do systemd lida do disco, com os `*.d/*.conf` por cima (os drop-ins).
pub fn carregar_systemd(nome: &str, usuario: bool) -> Option<Unidade> {
    let (p, inst) = achar_systemd(nome, usuario)?;
    let mut texto = std::fs::read_to_string(&p).ok()?;
    let fname = p.file_name()?.to_string_lossy().to_string();
    let dirs: &[&str] = if usuario { &["/usr/lib/systemd/user", "/etc/systemd/user"] } else { &["/usr/lib/systemd/system", "/etc/systemd/system", "/run/systemd/system"] };
    for d in dirs {
        let dd = Path::new(d).join(format!("{}.d", nome_unidade(nome)));
        let dd2 = Path::new(d).join(format!("{fname}.d"));
        for dir in [dd, dd2] {
            if let Ok(rd) = std::fs::read_dir(&dir) {
                let mut fs: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "conf")).collect();
                fs.sort();
                for f in fs {
                    if let Ok(t) = std::fs::read_to_string(f) {
                        texto.push('\n');
                        texto.push_str(&t);
                    }
                }
            }
        }
    }
    Some(ler_systemd(nome.trim_end_matches(".service"), &texto, &inst))
}

pub fn nome_unidade(nome: &str) -> String {
    format!("{}.service", nome.trim_end_matches(".service"))
}

/// Os serviços ativados num `*.wants` (nomes sem o `.service`; os `.socket` viram o serviço de
/// mesmo nome).
pub fn ativados(dirs: &[PathBuf]) -> Vec<String> {
    let mut out = Vec::new();
    for d in dirs {
        let Ok(rd) = std::fs::read_dir(d) else { continue };
        let mut ns: Vec<String> = rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        ns.sort();
        for n in ns {
            let s = if let Some(s) = n.strip_suffix(".service") {
                s.to_string()
            } else if let Some(s) = n.strip_suffix(".socket") {
                s.to_string()
            } else {
                continue;
            };
            if !out.contains(&s) {
                out.push(s);
            }
        }
    }
    out
}

/// A ordem de início pelas dependências (`After`, `Requires`). Um ciclo é recusado inteiro:
/// as unidades do ciclo vêm no `Err`, o resto na ordem.
pub fn ordem(us: &[Unidade]) -> (Vec<String>, Vec<String>) {
    let nomes: Vec<&str> = us.iter().map(|u| u.nome.as_str()).collect();
    let mut feitos: Vec<String> = Vec::new();
    let mut resto: Vec<&Unidade> = us.iter().collect();
    loop {
        let antes = resto.len();
        let mut i = 0;
        while i < resto.len() {
            let u = resto[i];
            let pronto = u.depois.iter().chain(u.precisa.iter()).filter(|d| nomes.contains(&d.as_str()) && **d != u.nome).all(|d| feitos.contains(d));
            if pronto {
                feitos.push(u.nome.clone());
                resto.remove(i);
            } else {
                i += 1;
            }
        }
        if resto.is_empty() || resto.len() == antes {
            break;
        }
    }
    (feitos, resto.iter().map(|u| u.nome.clone()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const NM: &str = "[Unit]\nDescription=Network Manager\nWants=network.target\nAfter=network-pre.target dbus.service\nBefore=network.target\n\n[Service]\nType=dbus\nBusName=org.freedesktop.NetworkManager\nExecReload=/usr/bin/busctl call org.freedesktop.NetworkManager\nExecStart=/usr/sbin/NetworkManager --no-daemon\nRestart=on-failure\nKillMode=process\nCapabilityBoundingSet=CAP_NET_ADMIN CAP_DAC_OVERRIDE\nProtectSystem=true\nProtectHome=read-only\n\n[Install]\nWantedBy=multi-user.target\n";

    #[test]
    fn o_networkmanager() {
        let u = ler_systemd("NetworkManager", NM, "");
        assert_eq!(u.tipo(), Tipo::Dbus("org.freedesktop.NetworkManager".into()));
        assert_eq!(u.iniciar[0].args, ["/usr/sbin/NetworkManager", "--no-daemon"]);
        assert_eq!(u.reiniciar, Some(Reiniciar::NaFalha));
        assert!(u.depois.contains(&"dbus".to_string()));
        assert!(u.nao_suportado.is_empty(), "{:?}", u.nao_suportado);
        assert!(u.ignorado.contains(&"ProtectSystem".to_string()));
    }

    #[test]
    fn o_cron_com_o_arquivo_de_ambiente() {
        let u = ler_systemd("cron", "[Service]\nEnvironmentFile=-/etc/default/cron\nExecStart=/usr/sbin/cron -f $EXTRA_OPTS\nIgnoreSIGPIPE=false\nKillMode=process\nRestart=on-failure\nSyslogFacility=cron\n", "");
        assert_eq!(u.arquivos_ambiente, vec![("/etc/default/cron".to_string(), true)]);
        let mut amb = BTreeMap::new();
        assert_eq!(expandir(&u.iniciar[0].args, &amb), ["/usr/sbin/cron", "-f"]);
        amb.insert("EXTRA_OPTS".to_string(), "-L 15 -n".to_string());
        assert_eq!(expandir(&u.iniciar[0].args, &amb), ["/usr/sbin/cron", "-f", "-L", "15", "-n"]);
        assert!(u.nao_suportado.is_empty());
    }

    #[test]
    fn o_getty_com_instancia_e_prefixos() {
        let t = "[Service]\nExecStart=-/sbin/agetty -o '-- \\\\u' --noclear - $TERM\nType=idle\nRestart=always\nRestartSec=0\nUtmpIdentifier=%I\nTTYPath=/dev/%I\n";
        let u = ler_systemd("getty@tty2", t, "tty2");
        let c = &u.iniciar[0];
        assert!(c.ignorar_falha);
        assert_eq!(c.args, ["/sbin/agetty", "-o", "-- \\u", "--noclear", "-", "$TERM"]);
        assert_eq!(u.reiniciar, Some(Reiniciar::Sempre));
    }

    #[test]
    fn o_que_nao_e_suportado() {
        let u = ler_systemd("x", "[Service]\nExecStart=/bin/x\nDynamicUser=yes\nType=forking\nPIDFile=/run/x.pid\n", "");
        assert_eq!(u.nao_suportado, ["DynamicUser"]);
        assert_eq!(u.tipo(), Tipo::Bifurca);
        let u = ler_systemd("y", "[Unit]\nAfter=a\n[Service]\nType=oneshot\n", "");
        assert!(u.nao_suportado.is_empty());
    }

    #[test]
    fn as_duracoes() {
        assert_eq!(duracao_ms("90"), Some(90_000));
        assert_eq!(duracao_ms("100ms"), Some(100));
        assert_eq!(duracao_ms("1min 30s"), Some(90_000));
        assert_eq!(duracao_ms("2h"), Some(7_200_000));
        assert_eq!(duracao_ms("x"), None);
    }

    #[test]
    fn as_palavras_e_o_ambiente() {
        assert_eq!(palavras(r#"a "b c" 'd e' f\ g"#), ["a", "b c", "d e", "f g"]);
        assert_eq!(palavras(r#"x "" y"#), ["x", "", "y"]);
        let a = ler_ambiente("# c\nEXTRA_OPTS=\"-L 15\"\nexport LANG=pt_BR.UTF-8\nruim linha\n");
        assert_eq!(a, vec![("EXTRA_OPTS".into(), "-L 15".into()), ("LANG".into(), "pt_BR.UTF-8".into())]);
    }

    #[test]
    fn o_formato_proprio() {
        let u = ler_proprio("glove-seat", "description = \"O assento\"\nexec = [\"/usr/lib/glove/glove-init\", \"seat\"]\nrestart = \"always\"\nready = \"notify\"\nafter = [\"udev\"]\n").unwrap();
        assert_eq!(u.tipo(), Tipo::Notify);
        assert_eq!(u.reiniciar, Some(Reiniciar::Sempre));
        assert!(ler_proprio("x", "exec = []").is_err());
        assert!(ler_proprio("x", "exec = [\"a\"]\nready = \"talvez\"").is_err());
    }

    #[test]
    fn a_ordem_e_os_ciclos() {
        let u = |n: &str, d: &[&str]| Unidade { nome: n.into(), depois: d.iter().map(|s| s.to_string()).collect(), ..Default::default() };
        let (ok, ciclo) = ordem(&[u("nm", &["dbus", "network-pre.target"]), u("dbus", &[]), u("udisks2", &["dbus"]), u("a", &["b"]), u("b", &["a"])]);
        let pos = |n: &str| ok.iter().position(|x| x == n).unwrap();
        assert_eq!(ok.len(), 3);
        assert!(pos("dbus") < pos("nm") && pos("dbus") < pos("udisks2"));
        assert_eq!(ciclo, ["a", "b"]);
    }

    #[test]
    fn os_especificadores() {
        assert_eq!(especificadores("/dev/%I %n %t/x 100%%", "getty@tty2", "tty2"), "/dev/tty2 getty@tty2.service /run/x 100%");
    }
}
