//! O Glove Init (openspec/changes/02-glove-init), num programa só:
//!
//! - como PID 1 (o kernel o chama com `init=/usr/lib/glove/glove-init`): monta o básico,
//!   recolhe os órfãos, inicia o supervisor e desliga (`pid1`);
//! - `glove-init svc`: o supervisor dos serviços (`svc`);
//! - `glove-init seat`: o glove-seat, o assento no protocolo do seatd (`seat`);
//! - `glove-svc …` (ou `glove-init ctl …`): o comando que o resto do Glove usa para
//!   desligar, reiniciar, suspender, confirmar o boot e ativar ou desativar o Glove Init (`ctl`).
//!
//! A volta automática ao init anterior não depende de nada disto: quem conta as tentativas
//! é o GRUB, antes de o kernel começar (`grub`).

mod config;
mod ctl;
mod grub;
mod pid1;
mod seat;
mod svc;
mod sys;
mod units;

fn main() {
    if std::process::id() == 1 {
        match std::env::args().nth(1).as_deref() {
            Some("fim-desligar") => pid1::fim_discos(pid1::Fim::Desligar),
            Some("fim-reiniciar") => pid1::fim_discos(pid1::Fim::Reiniciar),
            _ => pid1::run(),
        }
    }
    let args: Vec<String> = std::env::args().collect();
    let prog = std::path::Path::new(args.first().map(String::as_str).unwrap_or("")).file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
    let rest: Vec<String> = args.iter().skip(1).cloned().collect();
    let code = if prog == "glove-svc" {
        ctl::main(&rest)
    } else {
        match rest.first().map(String::as_str) {
            Some("svc") => svc::run(),
            Some("seat") => seat::run(),
            Some("user") => svc::run_user(),
            Some("ctl") => ctl::main(&rest[1..]),
            _ => {
                eprintln!("uso: glove-init svc | seat | ctl COMANDO  (como PID 1, sem argumentos)");
                2
            }
        }
    };
    std::process::exit(code);
}
