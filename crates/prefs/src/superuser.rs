//! Comandos de administrador dos painéis (no FreeBSD, onde não há polkit nem
//! AccountsService): pelo `sudo`, com a janela de senha do sistema quando ele pede.

use glove_config::tr;
use glove_ui::{admin, Ui};

/// Um trabalho que roda numa thread e diz se deu certo.
pub type Job = Box<dyn FnOnce() -> Result<(), String> + Send>;

/// A senha pedida para rodar `args`.
pub struct Ask {
    prompt: admin::Prompt,
    args: Vec<String>,
    pub ok: String,
}

pub enum Begin {
    /// Roda já (o sudo não pede senha).
    Now(Job),
    /// Falta a senha: mostrar `Ask::sheet` até ela chegar.
    Ask(Ask),
    /// A conta não é de administrador.
    Denied,
}

fn job(args: Vec<String>, password: Option<crate::admin::Credential>) -> Job {
    Box::new(move || admin::run(args, password).recv().unwrap_or_else(|_| Err(tr!("o sistema recusou").into())))
}

/// `what`: a frase da janela de senha; `ok`: a mensagem de sucesso (volta no `Ask`).
pub fn begin(what: &str, args: Vec<String>, ok: String) -> Begin {
    match admin::sudo_state() {
        admin::Sudo::Free => Begin::Now(job(args, None)),
        admin::Sudo::No => Begin::Denied,
        admin::Sudo::Password => Begin::Ask(Ask { prompt: admin::Prompt::new(what.to_string()), args, ok }),
    }
}

impl Ask {
    /// None enquanto espera; Some(None) se cancelou; Some(Some(job)) com a senha.
    pub fn sheet(&mut self, ui: &mut Ui) -> Option<Option<Job>> {
        match self.prompt.sheet(ui) {
            admin::Answer::Waiting => None,
            admin::Answer::Cancel => Some(None),
            admin::Answer::Password(pw) => Some(Some(job(std::mem::take(&mut self.args), Some(pw)))),
        }
    }
}

/// `sh -c script`, para vários comandos numa senha só.
pub fn sh(script: String) -> Vec<String> {
    vec!["/bin/sh".into(), "-c".into(), script]
}

/// Aspas simples para o `sh` (o texto vira um argumento só, sem expansões).
pub fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn quote() {
        assert_eq!(super::quote("Fabio's Mac"), "'Fabio'\\''s Mac'");
        assert_eq!(super::quote("$(rm -rf /)"), "'$(rm -rf /)'");
    }
}
