//! Atualizações do Glove pelos repositórios que a CI monta a cada versão (GitHub
//! Pages, assinados): o Glove anda no próprio ritmo, sem esperar a distribuição, que
//! continua vindo dela mesma. Conforme o pacote instalado (`pacote`):
//!
//! - Debian, Ubuntu e o Glove OS: o repositório apt (só o `glove` e o `glove-os`);
//! - Fedora: o repositório dnf (`/etc/yum.repos.d/glove.repo`, índice assinado);
//! - Arch: o repositório do pacman (pacote assinado; a chave entra no chaveiro dele);
//! - Slackware: não há repositório; o pacote da versão vem da release e é conferido
//!   pelo `SHA256SUMS` dela;
//! - Glove OS BSD: o repositório pkg (`/usr/local/etc/pkg/repos/Glove.conf`, assinado com
//!   a chave que vem no pacote glove);
//! - instalado pelo código: o painel diz como atualizar.
//!
//!   glove-prefs --check-updates   fica de fundo na sessão: confere de tempos
//!                                         em tempos o Glove e o resto do sistema e
//!                                         avisa (balão e central de avisos da barra
//!                                         de menu); "Ver" abre o painel

use glove_config::tr;
use std::process::Command;
use std::time::Duration;

/// O repositório (GitHub Pages do projeto).
pub const REPO: &str = "https://fabioaacarneiro.github.io/glove";
/// Onde o pacote glove-os põe o repositório (ou o painel, fora do Glove OS).
pub const SOURCES: &str = "/etc/apt/sources.list.d/glove-os.sources";
const KEYRING: &str = "/usr/share/keyrings/glove-os-repositorio.gpg";
/// A chave do repositório (data/glove-os/glove-os-repositorio.asc): a impressão digital
/// e o arquivo, que vem no pacote do Glove (o dnf e o pacman conferem por ele, sem baixar).
pub const CHAVE: &str = "5F1980D7EC30400DC3DA51AC1909D833C5219461";
const CHAVE_ARQUIVO: &str = "/usr/share/glove/glove-os-repositorio.asc";
const REPO_DNF: &str = "/etc/yum.repos.d/glove.repo";
/// O repositório pkg do Glove OS BSD e a chave dele (que vem no pacote glove).
pub const REPO_PKG: &str = "/usr/local/etc/pkg/repos/Glove.conf";
const CHAVE_PKG: &str = "/usr/local/share/glove/glove-pkg.pub";
const PACMAN_CONF: &str = "/etc/pacman.conf";
/// Os arquivos de cada versão (o pacote do Slackware vem daqui).
const RELEASES: &str = "https://github.com/fabioaacarneiro/glove/releases/download";

/// O endereço do repositório; GLOVE_REPO troca (testes, ou um espelho).
pub fn repo_url() -> String {
    std::env::var("GLOVE_REPO").unwrap_or_else(|_| REPO.into())
}

/// Com que pacote o Glove está instalado: de onde vem a versão instalada e como atualizar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pacote {
    Apt,
    Dnf,
    Pacman,
    Slackware,
    /// O pkg do Glove OS BSD.
    Pkg,
    /// Instalado pelo código (`glove-setup-tool.sh install`), ou de um jeito que não se conhece.
    Nenhum,
}

/// A saída de uma consulta rápida ao gerenciador de pacotes (None se falhou ou demorou).
fn consulta(cmd: &str, args: &[&str]) -> Option<String> {
    let o = glove_config::comando::output_within(Command::new(cmd).args(args), Duration::from_secs(5))?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

pub fn pacote() -> Pacote {
    static P: std::sync::OnceLock<Pacote> = std::sync::OnceLock::new();
    *P.get_or_init(|| {
        if cfg!(target_os = "freebsd") {
            return if consulta("pkg", &["query", "%v", "glove"]).is_some_and(|v| !v.is_empty()) { Pacote::Pkg } else { Pacote::Nenhum };
        }
        if consulta("dpkg-query", &["-W", "-f=${Status}", "glove"]).is_some_and(|s| dpkg_instalado(&s)) {
            Pacote::Apt
        } else if consulta("rpm", &["-q", "glove"]).is_some() {
            Pacote::Dnf
        } else if consulta("pacman", &["-Q", "glove"]).is_some() {
            Pacote::Pacman
        } else if slackware_instalada().is_some() {
            Pacote::Slackware
        } else {
            Pacote::Nenhum
        }
    })
}

/// O estado do dpkg diz que o pacote está instalado? ("install ok installed", ou
/// "hold ok installed" se ele foi segurado). Removido com a configuração guardada
/// ("deinstall ok config-files") não conta: o dpkg ainda dá a versão dele, e o painel
/// mostrava essa versão velha como a instalada.
pub fn dpkg_instalado(status: &str) -> bool {
    status.split_whitespace().nth(2) == Some("installed")
}

/// A versão num nome de pacote do Slackware ("glove-0.12.74-x86_64-1"); None se o
/// pacote é outro ("glove-extras-1.0-x86_64-1").
pub fn versao_slackware(nome: &str) -> Option<String> {
    let mut partes: Vec<&str> = nome.split('-').collect();
    if partes.len() != 4 || partes[0] != "glove" {
        return None;
    }
    Some(partes.swap_remove(1).to_string())
}

/// A versão do pacote do Glove instalado num Slackware (a lista de pacotes do pkgtools).
fn slackware_instalada() -> Option<String> {
    ["/var/lib/pkgtools/packages", "/var/log/packages"].iter().find_map(|d| std::fs::read_dir(d).ok()?.flatten().find_map(|e| versao_slackware(&e.file_name().to_string_lossy())))
}

/// A versão na resposta do `pacman -Q glove` ("glove 0.12.74-1").
pub fn versao_pacman(saida: &str) -> Option<String> {
    let v = saida.split_whitespace().nth(1)?;
    Some(v.rsplit_once('-').map_or(v, |(v, _)| v).to_string())
}

/// Só números e pontos: a versão vem da rede e vai para um comando de administrador.
pub fn versao_valida(v: &str) -> bool {
    !v.is_empty() && v.len() <= 24 && v.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
}

/// A versão nova publicada e o que ela traz.
#[derive(Clone, Debug, PartialEq)]
pub struct Nova {
    pub versao: String,
    pub notas: String,
    pub data: String,
}

/// Lê o `novidades.json` do repositório.
pub fn buscar() -> Result<Nova, String> {
    let repo = repo_url();
    // O GitHub Pages guarda as páginas por até 10 minutos: um número que muda a cada
    // consulta faz ele mandar a versão de agora (logo depois de sair uma versão nova).
    let fresh = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let o = Command::new("curl").args(["-fsSL", "--max-time", "20", "-H", "Cache-Control: no-cache", &format!("{repo}/novidades.json?t={fresh}")]).output().map_err(|e| format!("curl: {e}"))?;
    if !o.status.success() {
        return Err(tr!("Não deu para consultar o repositório do Glove (sem internet, ou o repositório ainda não foi publicado).").into());
    }
    parse(&String::from_utf8_lossy(&o.stdout)).ok_or_else(|| tr!("A resposta do repositório veio num formato inesperado.").into())
}

pub fn parse(json: &str) -> Option<Nova> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let versao = s("versao");
    (!versao.is_empty()).then(|| Nova { versao, notas: s("notas"), data: s("data") })
}

/// A versão do Glove instalada: a do pacote (logo depois de atualizar, este programa
/// ainda é o antigo); sem pacote, a deste programa.
pub fn instalada() -> String {
    let v = match pacote() {
        Pacote::Apt => consulta("dpkg-query", &["-W", "-f=${Version}", "glove"]),
        Pacote::Dnf => consulta("rpm", &["-q", "--qf", "%{VERSION}", "glove"]),
        Pacote::Pacman => consulta("pacman", &["-Q", "glove"]).and_then(|s| versao_pacman(&s)),
        Pacote::Slackware => slackware_instalada(),
        Pacote::Pkg => consulta("pkg", &["query", "%v", "glove"]),
        Pacote::Nenhum => None,
    };
    v.filter(|v| !v.is_empty()).unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string())
}

/// `a` é mais nova que `b`? (números separados por ponto: 0.12.50 > 0.12.9)
pub fn mais_nova(a: &str, b: &str) -> bool {
    let n = |v: &str| v.split(|c: char| !c.is_ascii_digit()).filter(|p| !p.is_empty()).map(|p| p.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    n(a) > n(b)
}

/// O repositório do Glove está configurado neste sistema? (No Slackware não há
/// repositório: o pacote vem da release, sem nada para configurar.)
/// A lista do que o `glove-setup-tool.sh instalar` copiou para /usr/local.
pub const MANIFESTO_LOCAL: &str = "/usr/local/share/glove/instalados.txt";

/// Há o pacote e também uma cópia antiga instalada pelo código em /usr/local: ela
/// vem antes (no PATH e na tela de login), e a sessão continua abrindo a antiga.
pub fn copia_local_sobrando() -> bool {
    pacote() != Pacote::Nenhum && std::path::Path::new(MANIFESTO_LOCAL).is_file()
}

pub fn configurado() -> bool {
    match pacote() {
        Pacote::Apt => std::path::Path::new(SOURCES).exists(),
        Pacote::Dnf => std::path::Path::new(REPO_DNF).exists(),
        Pacote::Pacman => std::fs::read_to_string(PACMAN_CONF).is_ok_and(|t| t.lines().any(|l| l.trim() == "[glove]")),
        Pacote::Slackware => true,
        Pacote::Pkg => std::path::Path::new(REPO_PKG).exists(),
        Pacote::Nenhum => false,
    }
}

/// Acrescenta o repositório do Glove ao gerenciador de pacotes (como administrador).
pub fn comando_repositorio() -> Vec<String> {
    let repo = repo_url();
    let script = match pacote() {
        Pacote::Dnf => script_repo_dnf(&repo),
        Pacote::Pacman => script_repo_pacman(&repo),
        Pacote::Pkg => script_repo_pkg(&repo),
        _ => format!("curl -fsSL {repo}/glove-os-repositorio.gpg -o {KEYRING} && printf 'Types: deb\\nURIs: {repo}\\nSuites: glove\\nComponents: main\\nSigned-By: {KEYRING}\\n' > {SOURCES}"),
    };
    vec!["sh".into(), "-c".into(), script]
}

/// Fedora: o arquivo do repositório. Os pacotes não são assinados um a um; o índice é
/// (`repo_gpgcheck`), e ele traz a soma de cada pacote. A chave é a que veio no pacote
/// do Glove; sem ela (instalação antiga), a do próprio repositório.
pub fn script_repo_dnf(repo: &str) -> String {
    format!(
        "set -e\nif [ -f {CHAVE_ARQUIVO} ]; then chave=file://{CHAVE_ARQUIVO}; else chave={repo}/glove-os-repositorio.asc; fi\n\
         printf '[glove]\\nname=Glove\\nbaseurl={repo}/fedora\\nenabled=1\\ngpgcheck=0\\nrepo_gpgcheck=1\\ngpgkey=%s\\nskip_if_unavailable=True\\nmetadata_expire=6h\\n' \"$chave\" > {REPO_DNF}\n"
    )
}

/// Arch: a chave entra no chaveiro do pacman, assinada localmente pela impressão
/// digital (só ela passa a valer), e o repositório vai para o fim do pacman.conf.
pub fn script_repo_pacman(repo: &str) -> String {
    format!(
        "set -e\nchave={CHAVE_ARQUIVO}\nif [ ! -f \"$chave\" ]; then chave=$(mktemp); curl -fsSL {repo}/glove-os-repositorio.asc -o \"$chave\"; fi\n\
         pacman-key --add \"$chave\"\npacman-key --lsign-key {CHAVE}\n\
         grep -q '^\\[glove\\]' {PACMAN_CONF} || printf '\\n[glove]\\nServer = {repo}/arch\\n' >> {PACMAN_CONF}\n"
    )
}

/// Glove OS BSD: o repositório pkg, só se ele está no ar (um repositório ligado e fora do
/// ar faz o pkg parar em tudo, até nas instalações).
pub fn script_repo_pkg(repo: &str) -> String {
    format!(
        "set -e\nfetch -q -o /dev/null {repo}/bsd/FreeBSD:15:amd64/meta.conf\nmkdir -p {dir}\n\
         printf 'Glove: {{\\n  url: \"{repo}/bsd/${{ABI}}\",\\n  signature_type: \"pubkey\",\\n  pubkey: \"{CHAVE_PKG}\",\\n  enabled: yes,\\n  priority: 10\\n}}\\n' > {REPO_PKG}\n",
        dir = "/usr/local/etc/pkg/repos"
    )
}

/// Atualiza o Glove para a versão `v` fora do apt (como administrador). None se a
/// versão não é só números e pontos, ou se não há o que rodar neste sistema.
/// - Fedora: o dnf, com os índices renovados (e a conferência de que a versão mudou).
/// - Arch: o pacote da versão direto do repositório do Glove, com a assinatura
///   conferida, sem renovar os índices do sistema (isso é do `pacman -Syu`).
/// - Slackware: o pacote da release, conferido pelo SHA256SUMS dela, e o upgradepkg. A
///   Jangada vai junto se a release traz o pacote dela e a instalada é a do -current
///   (2.x em diante; a do 15.0 é a 1.15.1, que não é trocada).
pub fn script_atualizar(p: Pacote, v: &str, repo: &str) -> Option<String> {
    if !versao_valida(v) {
        return None;
    }
    match p {
        // O dnf sai com sucesso mesmo sem achar nada (repositório fora do ar é pulado):
        // confere se a versão instalada passou a ser a nova.
        Pacote::Dnf => Some(format!(
            "dnf -y upgrade --refresh glove && [ \"$(rpm -q --qf '%{{VERSION}}' glove)\" = {v} ] || {{ echo \"{}\" >&2; exit 1; }}",
            tr!("o repositório do Glove não trouxe a versão {}", v)
        )),
        Pacote::Pacman => Some(format!("pacman -U --noconfirm {repo}/arch/glove-{v}-1-$(uname -m).pkg.tar.zst")),
        Pacote::Slackware => Some(format!(
            "set -e\nf=glove-{v}-$(uname -m)-1_glove.tgz\nd=$(mktemp -d)\ncd \"$d\"\n\
             baixar() {{ if command -v curl >/dev/null 2>&1 && curl -fsSL \"$1\" -o \"$2\"; then :; else wget -q -O \"$2\" \"$1\"; fi; }}\n\
             baixar {RELEASES}/v{v}/$f $f\nbaixar {RELEASES}/v{v}/SHA256SUMS SHA256SUMS\n\
             grep \" $f\\$\" SHA256SUMS | sha256sum -c -\n/sbin/upgradepkg --install-new $f\n\
             j=$(grep -o -E \"jangada-[0-9.]+-$(uname -m)-1(_glove)?\\.tgz\" SHA256SUMS | head -1 || true)\n\
             if [ -n \"$j\" ] && ls /var/lib/pkgtools/packages /var/log/packages 2>/dev/null | grep -q '^jangada-[2-9]'; then\n\
             baixar {RELEASES}/v{v}/$j $j\ngrep \" $j\\$\" SHA256SUMS | sha256sum -c -\n/sbin/upgradepkg --install-new $j\nfi\n\
             cd /\nrm -rf \"$d\"\n"
        )),
        // pkg: the Glove comes with everything else (`pkg upgrade`).
        Pacote::Apt | Pacote::Pkg | Pacote::Nenhum => None,
    }
}

/// What was already announced, in the cache folder of Glove: the version of Glove, and the
/// packages of the system.
const UPDATE_NOTIFIED: &str = "update-notified";
const SYSTEM_NOTIFIED: &str = "system-notified";

fn avisada_path() -> std::path::PathBuf {
    let home = std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
    home.join(".cache/glove").join(UPDATE_NOTIFIED)
}

fn sistema_avisado_path() -> std::path::PathBuf {
    avisada_path().with_file_name(SYSTEM_NOTIFIED)
}

/// The two files a version up to Glove 0.15.1 left in `dir` (`atualizacao-avisada` and
/// `sistema-avisado`) take today's names, so that nothing is announced twice. It happens
/// once: after that there is nothing left to move.
fn move_old_notified(dir: &std::path::Path) {
    glove_config::move_stored(&dir.join("atualizacao-avisada"), &dir.join(UPDATE_NOTIFIED));
    glove_config::move_stored(&dir.join("sistema-avisado"), &dir.join(SYSTEM_NOTIFIED));
}

/// Glove OS BSD: o que há para atualizar, buscado agora e sem senha. O pkg baixa os
/// catálogos numa pasta do usuário (~/.cache/glove/pkg, com uma cópia do que está
/// instalado; INSTALL_AS_USER deixa o pkg usar uma pasta que não é do root) e diz o que o
/// `pkg upgrade` faria; o freebsd-update confere o sistema base do mesmo jeito, numa pasta
/// de trabalho própria. Uma linha por pacote ("nome versão-nova") e, havendo correção do
/// sistema base, "FreeBSD versão-nova".
pub const PKG_CHECK: &str = r#"D="${XDG_CACHE_HOME:-$HOME/.cache}/glove/pkg"
mkdir -p "$D/db" "$D/cache" "$D/base"
cp -p /var/db/pkg/local.sqlite "$D/db/local.sqlite" 2>/dev/null
export INSTALL_AS_USER=1
P="pkg -o PKG_DBDIR=$D/db -o PKG_CACHEDIR=$D/cache"
timeout 120 $P update -q >/dev/null 2>&1
$P upgrade -n -U 2>/dev/null | sed -n 's/^[[:space:]]*\([^[:space:]:]*\): [^ ]* -> \([^ ]*\).*$/\1 \2/p'
timeout 300 freebsd-update -d "$D/base" --not-running-from-cron fetch 2>/dev/null | awk '/updating to/ { if ($NF ~ /-p[0-9]+:$/) v = $NF; else getline v; sub(/:$/, "", v); print "FreeBSD " v; exit }'"#;

/// Os pacotes do sistema com versão nova, pela lista que o apt já tem (sem rede e sem
/// senha: o próprio sistema a renova, pelo apt-daily do Debian, que o glove-os liga).
/// O Glove e o glove-os ficam de fora: eles têm o aviso deles, com as novidades.
/// No Glove OS BSD, a consulta do pkg e do freebsd-update (PKG_CHECK), sem o Glove.
pub fn sistema_pendentes() -> Vec<String> {
    if pacote() == Pacote::Pkg {
        let Ok(o) = Command::new("sh").args(["-c", PKG_CHECK]).output() else { return Vec::new() };
        let mut v: Vec<String> = String::from_utf8_lossy(&o.stdout).lines().filter_map(|l| l.split_whitespace().next()).filter(|n| !crate::outros::is_glove_package(n)).map(String::from).collect();
        v.sort();
        v.dedup();
        return v;
    }
    let Ok(o) = Command::new("apt").args(["list", "--upgradable"]).env("LC_ALL", "C").output() else { return Vec::new() };
    pendentes_de(&String::from_utf8_lossy(&o.stdout))
}

/// Os nomes na saída do `apt list --upgradable` ("nome/suite versão arq [upgradable from: …]").
fn pendentes_de(out: &str) -> Vec<String> {
    let mut v: Vec<String> = out
        .lines()
        .filter(|l| l.contains("[upgradable from"))
        .filter_map(|l| l.split('/').next())
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty() && n != "glove" && n != "glove-os")
        .collect();
    v.sort();
    v.dedup();
    v
}

/// Um aviso com "Ver", que abre o painel Atualização de Software. O aviso continua na
/// central de avisos (o balãozinho da barra de menu) depois que o balão some, e clicar
/// nele lá também abre o painel; por isso a espera fica numa linha à parte.
fn avisar(titulo: String, texto: String) {
    std::thread::spawn(move || {
        let out = Command::new("notify-send")
            .args(["-a", tr!("Atualização de Software"), "-i", "system-software-update", "-A", &format!("default={}", tr!("Ver")), "-A", &format!("ver={}", tr!("Ver")), &titulo, &texto])
            .output();
        let escolha = out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
        if escolha == "ver" || escolha == "default" {
            let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("glove-prefs"))).filter(|p| p.exists()).unwrap_or_else(|| "glove-prefs".into());
            crate::spawn_reaped(Command::new(exe).arg("software-update"));
        }
    });
}

/// O verificador de fundo: 2 minutos depois de entrar e depois de hora em hora. O
/// Glove vem do repositório dele (a cada hora, avisa uma vez por versão; a cada 6 horas, uma versão nova que saía logo depois da outra não era vista); o resto do
/// sistema, da lista do apt (avisa quando aparece algo que ainda não foi avisado).
pub fn verificar_em_segundo_plano() {
    if let Some(dir) = avisada_path().parent() {
        move_old_notified(dir);
    }
    std::thread::sleep(Duration::from_secs(120));
    loop {
        {
            if let Ok(n) = buscar() {
                let avisada = std::fs::read_to_string(avisada_path()).unwrap_or_default();
                if mais_nova(&n.versao, &instalada()) && avisada.trim() != n.versao {
                    if let Some(d) = avisada_path().parent() {
                        let _ = std::fs::create_dir_all(d);
                    }
                    let _ = std::fs::write(avisada_path(), &n.versao);
                    let resumo = n.notas.lines().find(|l| !l.trim().is_empty()).unwrap_or("").to_string();
                    avisar(tr!("Glove OS {} disponível", n.versao), resumo);
                }
            }
        }
        let pend = sistema_pendentes();
        let ja: Vec<String> = std::fs::read_to_string(sistema_avisado_path()).unwrap_or_default().lines().map(String::from).collect();
        if pend.iter().any(|p| !ja.contains(p)) {
            if let Some(d) = sistema_avisado_path().parent() {
                let _ = std::fs::create_dir_all(d);
            }
            let _ = std::fs::write(sistema_avisado_path(), pend.join("\n"));
            let titulo = if pend.len() == 1 { tr!("1 atualização do sistema disponível").to_string() } else { tr!("{} atualizações do sistema disponíveis", pend.len()) };
            let mut texto = pend.iter().take(4).cloned().collect::<Vec<_>>().join(", ");
            if pend.len() > 4 {
                texto.push_str(&tr!(" e mais {}", pend.len() - 4));
            }
            avisar(titulo, texto);
        }
        std::thread::sleep(Duration::from_secs(3600));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versoes_e_novidades() {
        assert!(mais_nova("0.12.50", "0.12.9"));
        assert!(mais_nova("0.13.0", "0.12.99"));
        assert!(!mais_nova("0.12.49", "0.12.49"));
        assert!(!mais_nova("0.12.48", "0.12.49"));
        let n = parse(r#"{"versao":"0.12.50","data":"2026-11-15","notas":"Discos novo\n- formatar"}"#).unwrap();
        assert_eq!((n.versao.as_str(), n.notas.lines().count()), ("0.12.50", 2));
        assert_eq!(parse("{}"), None);
    }

    #[test]
    fn estado_do_dpkg() {
        assert!(dpkg_instalado("install ok installed"));
        assert!(dpkg_instalado("hold ok installed"));
        assert!(!dpkg_instalado("deinstall ok config-files"));
        assert!(!dpkg_instalado("unknown ok not-installed"));
        assert!(!dpkg_instalado("install ok half-configured"));
        assert!(!dpkg_instalado(""));
    }

    #[test]
    fn versao_do_pacote_instalado() {
        assert_eq!(versao_slackware("glove-0.12.74-x86_64-1").as_deref(), Some("0.12.74"));
        assert_eq!(versao_slackware("glove-extras-1.0-x86_64-1"), None);
        // With the mark of third-party packages (from 0.15.12).
        assert_eq!(versao_slackware("glove-0.15.12-x86_64-1_glove").as_deref(), Some("0.15.12"));
        assert_eq!(versao_slackware("glibc-2.33-x86_64-9_slack15.0"), None);
        assert_eq!(versao_pacman("glove 0.12.74-1").as_deref(), Some("0.12.74"));
        assert_eq!(versao_pacman("glove"), None);
    }

    /// A versão vem da rede e vai para um comando de administrador: só números e pontos.
    #[test]
    fn versao_que_vai_para_o_comando() {
        assert!(versao_valida("0.12.75"));
        for v in ["", "0.12.75; rm -rf /", "0.12.$(id)", "0..1", "1.2-3", "v0.12.75", "0.12.75\n"] {
            assert!(!versao_valida(v), "{v:?}");
            assert_eq!(script_atualizar(Pacote::Slackware, v, REPO), None);
        }
    }

    #[test]
    fn comandos_por_distribuicao() {
        let dnf = script_atualizar(Pacote::Dnf, "0.12.75", REPO).unwrap();
        assert!(dnf.starts_with("dnf -y upgrade --refresh glove && [ \"$(rpm -q --qf '%{VERSION}' glove)\" = 0.12.75 ] || "), "{dnf}");
        let pac = script_atualizar(Pacote::Pacman, "0.12.75", REPO).unwrap();
        assert_eq!(pac, "pacman -U --noconfirm https://fabioaacarneiro.github.io/glove/arch/glove-0.12.75-1-$(uname -m).pkg.tar.zst");
        let sl = script_atualizar(Pacote::Slackware, "0.12.75", REPO).unwrap();
        assert!(sl.contains("https://github.com/fabioaacarneiro/glove/releases/download/v0.12.75/$f"), "{sl}");
        assert!(sl.contains("sha256sum -c -") && sl.contains("/sbin/upgradepkg --install-new $f"), "{sl}");
        assert!(sl.contains("grep -q '^jangada-[2-9]'") && sl.contains("/sbin/upgradepkg --install-new $j"), "{sl}");
        // O script tem de ser shell válido (sh -n só lê, não roda nada).
        if std::path::Path::new("/bin/sh").exists() {
            let ok = std::process::Command::new("/bin/sh").args(["-n", "-c", &sl]).status().map(|s| s.success()).unwrap_or(true);
            assert!(ok, "{sl}");
        }
        // O apt tem o comando dele (com o andamento); pelo código não há o que rodar.
        assert_eq!(script_atualizar(Pacote::Apt, "0.12.75", REPO), None);
        assert_eq!(script_atualizar(Pacote::Nenhum, "0.12.75", REPO), None);
        let r = script_repo_dnf(REPO);
        assert!(r.contains("repo_gpgcheck=1") && r.contains("baseurl=https://fabioaacarneiro.github.io/glove/fedora") && r.contains("> /etc/yum.repos.d/glove.repo"), "{r}");
        let r = script_repo_pacman(REPO);
        assert!(r.contains(&format!("pacman-key --lsign-key {CHAVE}")) && r.contains("Server = https://fabioaacarneiro.github.io/glove/arch"), "{r}");
    }

    /// Glove OS BSD: the pkg repository only when it answers, with the key of the package,
    /// and the check without password; valid shell, both.
    #[test]
    fn the_pkg_of_the_bsd_base() {
        assert_eq!(script_atualizar(Pacote::Pkg, "0.15.161", REPO), None);
        let r = script_repo_pkg(REPO);
        assert!(r.starts_with("set -e\nfetch -q -o /dev/null https://fabioaacarneiro.github.io/glove/bsd/FreeBSD:15:amd64/meta.conf\n"), "{r}");
        assert!(r.contains("url: \"https://fabioaacarneiro.github.io/glove/bsd/${ABI}\"") && r.contains("pubkey: \"/usr/local/share/glove/glove-pkg.pub\"") && r.ends_with("> /usr/local/etc/pkg/repos/Glove.conf\n"), "{r}");
        assert!(PKG_CHECK.contains("INSTALL_AS_USER=1") && PKG_CHECK.contains("upgrade -n -U") && PKG_CHECK.contains("freebsd-update -d"));
        if std::path::Path::new("/bin/sh").exists() {
            for sc in [r.as_str(), PKG_CHECK] {
                let ok = std::process::Command::new("/bin/sh").args(["-n", "-c", sc]).status().map(|s| s.success()).unwrap_or(true);
                assert!(ok, "{sc}");
            }
            // What the check prints, from the outputs of pkg and freebsd-update.
            let pkg = "Installed packages to be UPGRADED:\n\tfirefox: 140.0,2 -> 141.0,2 [FreeBSD-ports]\n\tglove: 0.15.160 -> 0.15.161\n";
            let base = "The following files will be updated as part of updating to\n15.2-RELEASE-p1:\n/bin/sh\n";
            let sed = PKG_CHECK.lines().find(|l| l.contains("upgrade -n -U")).unwrap().split_once("| ").unwrap().1;
            let awk = PKG_CHECK.lines().find(|l| l.contains("freebsd-update -d")).unwrap().split_once("| ").unwrap().1;
            let run = |cmd: &str, input: &str| {
                let mut c = std::process::Command::new("/bin/sh").args(["-c", cmd]).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
                use std::io::Write;
                c.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
                String::from_utf8(c.wait_with_output().unwrap().stdout).unwrap()
            };
            assert_eq!(run(sed, pkg), "firefox 141.0,2\nglove 0.15.161\n");
            assert_eq!(run(awk.trim_end_matches("\"#"), base), "FreeBSD 15.2-RELEASE-p1\n");
        }
    }

    /// A impressão digital fixada é a da chave que vai no pacote e no repositório.
    #[test]
    fn impressao_da_chave() {
        let asc = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/glove-os/glove-os-repositorio.asc");
        let Ok(o) = Command::new("gpg").args(["--show-keys", "--with-colons", asc]).output() else { return };
        if !o.status.success() {
            return;
        }
        let out = String::from_utf8_lossy(&o.stdout);
        assert!(out.lines().any(|l| l.starts_with("fpr:") && l.contains(CHAVE)), "{out}");
    }

    /// Para os testes nos contêineres: imprime os comandos (com GLOVE_REPO, se houver).
    #[test]
    #[ignore]
    fn imprime_comandos() {
        let repo = repo_url();
        let v = std::env::var("GLOVE_TEST_VERSION").unwrap_or_else(|_| "0.12.74".into());
        println!("### repo-dnf\n{}### repo-pacman\n{}", script_repo_dnf(&repo), script_repo_pacman(&repo));
        for (n, p) in [("dnf", Pacote::Dnf), ("pacman", Pacote::Pacman), ("slackware", Pacote::Slackware)] {
            println!("### atualizar-{n}\n{}", script_atualizar(p, &v, &repo).unwrap());
        }
    }

    #[test]
    fn pendentes_do_apt() {
        let out = "Listing... Done\nlibc6/stable-security 2.41-12+deb13u1 amd64 [upgradable from: 2.41-12]\nglove/glove 0.12.62 amd64 [upgradable from: 0.12.61]\nfirefox-esr/stable-security 140.5 amd64 [upgradable from: 140.4]\n";
        assert_eq!(pendentes_de(out), vec!["firefox-esr".to_string(), "libc6".to_string()]);
        assert!(pendentes_de("Listing... Done\n").is_empty());
    }

    /// An empty folder of its own for a test (never the real home).
    fn test_dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("glove-update-notified-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn notified_paths_have_todays_names() {
        assert!(avisada_path().ends_with(".cache/glove/update-notified"));
        assert!(sistema_avisado_path().ends_with(".cache/glove/system-notified"));
    }

    #[test]
    fn old_notified_files_take_todays_names_once() {
        let d = test_dir("old");
        std::fs::write(d.join("atualizacao-avisada"), "0.15.1").unwrap();
        std::fs::write(d.join("sistema-avisado"), "firefox-esr\nlibc6").unwrap();
        move_old_notified(&d);
        assert!(!d.join("atualizacao-avisada").exists() && !d.join("sistema-avisado").exists());
        assert_eq!(std::fs::read_to_string(d.join("update-notified")).unwrap(), "0.15.1");
        assert_eq!(std::fs::read_to_string(d.join("system-notified")).unwrap(), "firefox-esr\nlibc6");
        // The second time there is nothing left to do.
        move_old_notified(&d);
        assert_eq!(std::fs::read_to_string(d.join("update-notified")).unwrap(), "0.15.1");
        assert_eq!(std::fs::read_to_string(d.join("system-notified")).unwrap(), "firefox-esr\nlibc6");
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn todays_notified_files_are_left_alone() {
        let d = test_dir("new");
        // The file in use wins: an old one beside it stays where it is.
        std::fs::write(d.join("update-notified"), "0.15.2").unwrap();
        std::fs::write(d.join("atualizacao-avisada"), "0.15.1").unwrap();
        move_old_notified(&d);
        assert_eq!(std::fs::read_to_string(d.join("update-notified")).unwrap(), "0.15.2");
        assert_eq!(std::fs::read_to_string(d.join("atualizacao-avisada")).unwrap(), "0.15.1");
        assert!(!d.join("system-notified").exists());
        // Nothing announced yet (not even the folder): nothing is created.
        let none = d.join("not-there");
        move_old_notified(&none);
        assert!(!none.exists());
        let _ = std::fs::remove_dir_all(&d);
    }
}
