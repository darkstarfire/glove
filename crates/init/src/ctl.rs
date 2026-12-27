//! O comando `glove-svc` (o resto do Glove e o terminal falam com o supervisor por ele).

use crate::grub;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;

const AJUDA: &str = "uso: glove-svc COMANDO
  status                 os serviços e o estado de cada um
  start|stop|restart N   (root) inicia, para ou reinicia um serviço
  log N                  o log de um serviço
  poweroff|reboot        desliga ou reinicia
  suspend|hibernate      suspende ou hiberna
  confirm                a sessão chegou à área de trabalho (as tentativas voltam a 3)
  estado                 o Glove Init está ativado? quantas tentativas restam?
  config [CHAVE VALOR]   mostra ou muda o /etc/glove/init.toml (ex.: config mostrar_log true)
  plano [--user]         o que seria iniciado neste computador (sem iniciar nada)
  ativar|desativar       (root) liga ou desliga o Glove Init a partir do próximo boot
Com o systemd (o Glove Init desligado), poweroff, reboot, suspend e hibernate vão ao systemctl.";

pub fn main(args: &[String]) -> i32 {
    let cmd = args.first().map(String::as_str).unwrap_or("");
    let com_init = Path::new("/run/glove/init").exists();
    match cmd {
        "" | "-h" | "--help" | "ajuda" => {
            println!("{AJUDA}");
            0
        }
        "estado" => {
            let e = grub::estado();
            let rodando = if com_init { "este boot é pelo Glove Init" } else { "este boot é pelo init anterior (systemd)" };
            let modo = match e.modo.as_str() {
                "on" => format!("ativado, {} tentativa(s) antes de voltar", e.tentativas.unwrap_or(0)),
                "voltou" => "voltou ao init anterior (o Glove Init não chegou à área de trabalho)".into(),
                _ => "desativado".into(),
            };
            println!("{modo}; {rodando}");
            0
        }
        "config" => match (args.get(1), args.get(2)) {
            (None, _) => {
                print!("{}", std::fs::read_to_string(crate::config::ARQUIVO).unwrap_or_else(|_| crate::config::MODELO.to_string()));
                0
            }
            (Some(k), Some(v)) => {
                let texto = crate::config::mudar(&std::fs::read_to_string(crate::config::ARQUIVO).unwrap_or_default(), k, v);
                if toml::from_str::<crate::config::Config>(&texto).is_err() {
                    eprintln!("glove-svc: {k} = {v} não é uma opção válida");
                    return 2;
                }
                let _ = std::fs::create_dir_all("/etc/glove");
                if let Err(e) = std::fs::write(crate::config::ARQUIVO, &texto) {
                    eprintln!("glove-svc: {}: {e}", crate::config::ARQUIVO);
                    return 1;
                }
                match grub::sincronizar_log(crate::config::de(&texto).mostrar_log) {
                    Ok(()) => 0,
                    Err(e) => {
                        eprintln!("glove-svc: {e}");
                        1
                    }
                }
            }
            _ => {
                eprintln!("glove-svc config [CHAVE VALOR]");
                2
            }
        },
        // O postinst do pacote: o trecho do menu de uma versão anterior trocado pelo atual.
        "atualizar-menu" => match grub::atualizar_menu() {
            Ok(true) => {
                println!("o menu do GRUB foi atualizado para esta versão do Glove Init");
                0
            }
            Ok(false) => 0,
            Err(e) => {
                eprintln!("glove-svc: {e}");
                1
            }
        },
        "plano" => crate::svc::plano(args.get(1).is_some_and(|a| a == "--user")),
        "pode-ativar" => match grub::pode_ativar() {
            Ok(()) => 0,
            Err(e) => {
                eprintln!("{e}");
                1
            }
        },
        "ativar" | "desativar" => {
            if cmd == "ativar" {
                grupos_do_assento();
            }
            let r = if cmd == "ativar" { grub::ativar() } else { grub::desativar() };
            match r {
                Ok(()) => {
                    println!("{}", if cmd == "ativar" { "o Glove Init liga no próximo boot (3 tentativas; sem chegar à área de trabalho, volta sozinho ao init anterior)" } else { "o boot volta a ser pelo init anterior" });
                    0
                }
                Err(e) => {
                    eprintln!("glove-svc: {e}");
                    1
                }
            }
        }
        "log" => {
            let Some(n) = args.get(1) else {
                eprintln!("glove-svc log NOME");
                return 2;
            };
            for d in ["/var/log/glove/services", "/var/log/glove", "/run/glove/log"] {
                if let Ok(t) = std::fs::read_to_string(format!("{d}/{n}.log")) {
                    print!("{t}");
                    return 0;
                }
            }
            eprintln!("glove-svc: sem log de {n}");
            1
        }
        "poweroff" | "reboot" | "suspend" | "hibernate" | "suspend-then-hibernate" | "hybrid-sleep" if !com_init => {
            std::process::Command::new("systemctl").arg(cmd).status().map(|s| s.code().unwrap_or(1)).unwrap_or(1)
        }
        "confirm" if !com_init => 0,
        _ => pedir(&args.join(" ")),
    }
}

/// Um pedido ao supervisor (o socket em /run/glove/svc.sock).
fn pedir(linha: &str) -> i32 {
    let mut c = match UnixStream::connect(crate::svc::SOCKET) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("glove-svc: o supervisor não respondeu ({e})");
            return 1;
        }
    };
    let _ = c.write_all(format!("{linha}\n").as_bytes());
    let mut r = String::new();
    let _ = c.read_to_string(&mut r);
    if let Some(e) = r.strip_prefix("erro: ") {
        eprint!("glove-svc: {e}");
        return 1;
    }
    if r != "ok\n" {
        print!("{r}");
    }
    0
}

/// Sem o logind, quem usa a placa de vídeo e a entrada é quem está no grupo `video` (o
/// glove-seat confere): os administradores (o grupo `sudo`) entram nele, se ainda não estão.
fn grupos_do_assento() {
    let Ok(g) = std::fs::read_to_string("/etc/group") else { return };
    let membros = |nome: &str| -> Vec<String> {
        g.lines().find(|l| l.split(':').next() == Some(nome)).and_then(|l| l.split(':').nth(3)).map(|m| m.split(',').filter(|x| !x.is_empty()).map(str::to_string).collect()).unwrap_or_default()
    };
    for u in membros("sudo") {
        if !crate::svc::passwd().iter().any(|c| c.nome == u && crate::svc::no_grupo(c.uid, "video")) {
            println!("glove-svc: {u} entra no grupo video (o assento do Glove Init)");
            let _ = std::process::Command::new("usermod").args(["-aG", "video", &u]).status();
        }
    }
}
