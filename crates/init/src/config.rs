//! A configuração do Glove Init: um arquivo só, `/etc/glove/init.toml`, comentado, e tudo nele
//! é opcional (sem o arquivo, valem os padrões).

use serde::Deserialize;

pub const ARQUIVO: &str = "/etc/glove/init.toml";

pub const MODELO: &str = r#"# Glove Init: a configuração. Tudo aqui é opcional; apague uma linha e vale o padrão.
# A Preferências (Atualização de Software ▸ Glove Init) muda as mesmas opções.

# Mostrar as mensagens do boot (cada serviço subindo, com o tempo) no lugar da tela do Glove.
mostrar_log = false

# Terminais de texto (Ctrl+Alt+F2, F3…), para quando a tela gráfica não abre. 0 desliga.
terminais = 2

# Serviços ativados no systemd que o Glove Init não deve iniciar (os nomes sem ".service").
pular = []
"#;

#[derive(Deserialize, Debug, Clone, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub mostrar_log: bool,
    pub terminais: u32,
    pub pular: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Config { mostrar_log: false, terminais: 2, pular: Vec::new() }
    }
}

pub fn ler() -> Config {
    de(&std::fs::read_to_string(ARQUIVO).unwrap_or_default())
}

/// Um erro no arquivo não impede o boot: vale o padrão, e o log diz o motivo.
pub fn de(texto: &str) -> Config {
    match toml::from_str(texto) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("glove-init: {ARQUIVO}: {e} (usando os padrões)");
            Config::default()
        }
    }
}

/// Muda uma linha `chave = valor` do arquivo, mantendo o resto (os comentários). Sem a linha,
/// ela entra no fim; sem o arquivo, ele nasce do modelo.
pub fn mudar(texto: &str, chave: &str, valor: &str) -> String {
    let base = if texto.trim().is_empty() { MODELO.to_string() } else { texto.to_string() };
    let mut achou = false;
    let mut out: Vec<String> = base
        .lines()
        .map(|l| {
            let t = l.trim_start();
            if !t.starts_with('#') && t.split('=').next().map(str::trim) == Some(chave) {
                achou = true;
                format!("{chave} = {valor}")
            } else {
                l.to_string()
            }
        })
        .collect();
    if !achou {
        out.push(format!("{chave} = {valor}"));
    }
    out.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn o_modelo_e_os_padroes() {
        assert_eq!(de(MODELO), Config::default());
        assert_eq!(de(""), Config::default());
        assert_eq!(de("isto não é toml ["), Config::default());
        let c = de("mostrar_log = true\npular = [\"cron\"]\n");
        assert!(c.mostrar_log && c.pular == ["cron"] && c.terminais == 2);
    }

    #[test]
    fn mudar_mantem_os_comentarios() {
        let t = mudar(MODELO, "mostrar_log", "true");
        assert!(t.contains("# Mostrar as mensagens do boot") && t.contains("mostrar_log = true\n"));
        assert!(de(&t).mostrar_log);
        assert_eq!(mudar("", "terminais", "0").matches("terminais = 0").count(), 1);
        assert!(mudar("pular = []\n", "mostrar_log", "true").ends_with("mostrar_log = true\n"));
    }
}
