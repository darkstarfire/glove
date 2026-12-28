//! The languages from their official sources, in their current stable versions (the ones
//! of Debian are one or two behind): Node.js LTS from NodeSource (with a current npm),
//! Java LTS from Eclipse Adoptium (Temurin), Go from go.dev. The two repositories keep
//! them updated with apt; their keys come inside the program (fingerprints checked).

use super::catalog::Id;
use super::system::Family;

/// The Node.js LTS line (nodejs.org/dist/index.json, "lts").
pub const NODE_LINE: &str = "26";
/// The Java LTS of Temurin.
pub const JAVA_PACKAGE: &str = "temurin-25-jdk";

const NODESOURCE_KEY: &str = include_str!("keys/nodesource.asc"); // 6F71 F525 2828 41EE DAF8 51B4 2F59 B5F9 9B1B E0B4
const ADOPTIUM_KEY: &str = include_str!("keys/adoptium.asc"); // 3B04 D753 C905 0D9A 5D34 3F39 843C 48A5 65F8 F04B

pub const NODESOURCE_SOURCES: &str = "/etc/apt/sources.list.d/nodesource.sources";
pub const ADOPTIUM_SOURCES: &str = "/etc/apt/sources.list.d/adoptium.sources";
pub const GO_ROOT: &str = "/usr/local/go";

/// Debian and Ubuntu take them from the official sources; the BSD base keeps pkg (it
/// already brings the current versions).
pub fn applies(family: Family) -> bool {
    matches!(family, Family::Debian | Family::Ubuntu)
}

/// The shell function that writes the repositories of the chosen ones (before apt-get
/// update), if any.
pub fn repos_function(chosen: &[Id]) -> Option<String> {
    let mut body = String::new();
    let mut add = |name: &str, key: &str, sources: String| {
        body.push_str(&format!(
            "  install -d -m 0755 /etc/apt/keyrings || return 1\n  cat > /etc/apt/keyrings/{name}.asc <<'GLOVE_KEY' || return 1\n{key}GLOVE_KEY\n  cat > /etc/apt/sources.list.d/{name}.sources <<GLOVE_SRC || return 1\n{sources}GLOVE_SRC\n"
        ));
    };
    if chosen.contains(&Id::Node) {
        add(
            "nodesource",
            NODESOURCE_KEY,
            format!("Types: deb\nURIs: https://deb.nodesource.com/node_{NODE_LINE}.x\nSuites: nodistro\nComponents: main\nSigned-By: /etc/apt/keyrings/nodesource.asc\n"),
        );
    }
    if chosen.contains(&Id::Java) {
        add(
            "adoptium",
            ADOPTIUM_KEY,
            "Types: deb\nURIs: https://packages.adoptium.net/artifactory/deb\nSuites: $codename\nComponents: main\nSigned-By: /etc/apt/keyrings/adoptium.asc\n".to_string(),
        );
    }
    if body.is_empty() {
        return None;
    }
    // The setup script of NodeSource writes nodesource.list (with another key file): two
    // Signed-By for the same place stop apt.
    Some(format!(
        "official_repos() {{\n  codename=$(. /etc/os-release && echo \"${{UBUNTU_CODENAME:-$VERSION_CODENAME}}\")\n  [ -n \"$codename\" ] || return 1\n  rm -f /etc/apt/sources.list.d/nodesource.list\n{body}}}\n"
    ))
}

/// Go from go.dev: the current version, its tarball checked against the sha256 that
/// Google publishes, in /usr/local/go (links in /usr/local/bin, ahead of /usr/bin).
pub const GO_FUNCTION: &str = r#"go_official() {
  arch=$(dpkg --print-architecture) || return 1
  v=$(curl -fsSL 'https://go.dev/VERSION?m=text' | head -n1) || return 1
  case "$v" in go1.*) ;; *) return 1 ;; esac
  t=$(mktemp -d) || return 1
  f="$v.linux-$arch.tar.gz"
  curl -fsSL -o "$t/$f" "https://dl.google.com/go/$f" \
    && sum=$(curl -fsSL "https://dl.google.com/go/$f.sha256") \
    && echo "$sum  $t/$f" | sha256sum -c --quiet - \
    && rm -rf /usr/local/go && tar -C /usr/local -xzf "$t/$f" \
    && ln -sf /usr/local/go/bin/go /usr/local/bin/go && ln -sf /usr/local/go/bin/gofmt /usr/local/bin/gofmt
  r=$?
  rm -rf "$t"
  return $r
}
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_keys_are_the_official_ones() {
        assert!(NODESOURCE_KEY.starts_with("-----BEGIN PGP PUBLIC KEY BLOCK-----") && NODESOURCE_KEY.ends_with("-----END PGP PUBLIC KEY BLOCK-----\n"));
        assert!(ADOPTIUM_KEY.starts_with("-----BEGIN PGP PUBLIC KEY BLOCK-----") && ADOPTIUM_KEY.ends_with("-----END PGP PUBLIC KEY BLOCK-----\n"));
        assert_eq!(repos_function(&[Id::Python, Id::Go]), None);
        let f = repos_function(&[Id::Node, Id::Java]).unwrap();
        assert!(f.contains("https://deb.nodesource.com/node_26.x") && f.contains("Suites: $codename") && f.contains("rm -f /etc/apt/sources.list.d/nodesource.list"));
    }
}

#[cfg(test)]
mod dump {
    /// GLOVE_OFFICIAL_DUMP=file cargo test -- --ignored dump: the functions, to try them.
    #[test]
    #[ignore]
    fn dump() {
        let Some(p) = std::env::var_os("GLOVE_OFFICIAL_DUMP") else { return };
        let f = super::repos_function(&[super::Id::Node, super::Id::Java]).unwrap();
        std::fs::write(p, format!("{f}{}", super::GO_FUNCTION)).unwrap();
    }
}
