//! Cliente do protocolo do greetd: mensagens JSON precedidas do tamanho (u32 na
//! ordem do processador), pelo socket em $GREETD_SOCK. Sem dependências: as
//! mensagens são objetos simples de texto.

use glove_config::tr;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

#[derive(Debug, PartialEq)]
pub enum Reply {
    Success,
    /// `auth`: senha errada (auth_error); senão, outro erro.
    Error { auth: bool, description: String },
    /// Pergunta do PAM: tipo ("visible", "secret", "info" ou "error") e texto.
    Auth { kind: String, message: String },
}

/// Texto JSON entre aspas, com escapes.
pub fn quote(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Valor de texto de uma chave num objeto JSON simples (sem objetos aninhados).
pub fn field(json: &str, key: &str) -> Option<String> {
    let pat = format!("{}:", quote(key));
    let start = json.find(&pat)? + pat.len();
    let rest = json[start..].trim_start();
    if !rest.starts_with('"') {
        return None;
    }
    let mut out = String::new();
    let mut chars = rest[1..].chars();
    while let Some(c) = chars.next() {
        match c {
            '"' => return Some(out),
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                'u' => {
                    let hex: String = chars.by_ref().take(4).collect();
                    out.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?).unwrap_or('?'));
                }
                c => out.push(c),
            },
            c => out.push(c),
        }
    }
    None
}

pub fn parse_reply(json: &str) -> Option<Reply> {
    Some(match field(json, "type")?.as_str() {
        "success" => Reply::Success,
        "error" => Reply::Error { auth: field(json, "error_type").as_deref() == Some("auth_error"), description: field(json, "description").unwrap_or_default() },
        "auth_message" => Reply::Auth { kind: field(json, "auth_message_type").unwrap_or_default(), message: field(json, "auth_message").unwrap_or_default() },
        _ => return None,
    })
}

pub struct Greetd {
    stream: UnixStream,
}

impl Greetd {
    pub fn connect() -> std::io::Result<Self> {
        let path = std::env::var_os("GREETD_SOCK").ok_or_else(|| std::io::Error::other("GREETD_SOCK não definido (rode pelo greetd)"))?;
        Ok(Self { stream: UnixStream::connect(path)? })
    }

    fn send(&mut self, json: &str) -> std::io::Result<Reply> {
        let len = json.len() as u32;
        self.stream.write_all(&len.to_ne_bytes())?;
        self.stream.write_all(json.as_bytes())?;
        let mut lb = [0u8; 4];
        self.stream.read_exact(&mut lb)?;
        let n = u32::from_ne_bytes(lb) as usize;
        if n > 1 << 20 {
            return Err(std::io::Error::other(tr!("resposta grande demais")));
        }
        let mut buf = vec![0u8; n];
        self.stream.read_exact(&mut buf)?;
        let text = String::from_utf8_lossy(&buf);
        parse_reply(&text).ok_or_else(|| std::io::Error::other(tr!("resposta inesperada: {}", text)))
    }

    pub fn create_session(&mut self, user: &str) -> std::io::Result<Reply> {
        self.send(&format!("{{\"type\":\"create_session\",\"username\":{}}}", quote(user)))
    }

    /// Resposta à pergunta do PAM (None = só confirmar uma mensagem).
    pub fn respond(&mut self, response: Option<&str>) -> std::io::Result<Reply> {
        match response {
            Some(r) => self.send(&format!("{{\"type\":\"post_auth_message_response\",\"response\":{}}}", quote(r))),
            None => self.send("{\"type\":\"post_auth_message_response\"}"),
        }
    }

    pub fn start_session(&mut self, cmd: &[String], env: &[String]) -> std::io::Result<Reply> {
        let list = |v: &[String]| v.iter().map(|s| quote(s)).collect::<Vec<_>>().join(",");
        self.send(&format!("{{\"type\":\"start_session\",\"cmd\":[{}],\"env\":[{}]}}", list(cmd), list(env)))
    }

    pub fn cancel(&mut self) -> std::io::Result<Reply> {
        self.send("{\"type\":\"cancel_session\"}")
    }
}

/// The question of pam_glove.so (see crates/pam): how it starts, and the answers.
const QUESTION: &str = "glove-auth-method:";
const FINGERPRINT: &str = "fingerprint";
const PASSWORD: &str = "password";

fn io(e: std::io::Error) -> String {
    tr!("Erro ao falar com o greetd: {}", e)
}

/// What the screen asks of the talk that waits for a finger.
pub enum Ask {
    /// The finger was accepted: starts this session (command, environment).
    Start(Vec<String>, Vec<String>),
    /// Enters with the password instead; the answer goes to the sender.
    Password { password: String, cmd: Vec<String>, env: Vec<String>, done: Sender<Result<(), String>> },
}

/// What the talk tells the screen.
#[derive(Debug, PartialEq)]
pub enum Said {
    /// The state of the reader: "start", "waiting", "nomatch", "retry:…", "finger:…".
    Finger(String),
    /// There is no finger to wait for (or no more): the password.
    NoFinger,
    /// Recognized: waits for `Ask::Start`.
    Accepted,
    Started,
    Failed(String),
}

/// How long the login waits before each answer when nobody has come for a while: the
/// computer rests, and a finger still enters in less than half a second.
const REST: Duration = Duration::from_millis(400);
const REST_AFTER: Duration = Duration::from_secs(30);

/// Waits for a finger of `user`. Ends when `ask` is dropped (another user, or the list).
pub fn wait_finger(user: &str, ask: &Receiver<Ask>, tell: &Sender<Said>) {
    match Greetd::connect() {
        Ok(mut g) => {
            if g.wait_finger(user, ask, tell).is_err() {
                let _ = tell.send(Said::NoFinger);
            }
        }
        Err(_) => drop(tell.send(Said::NoFinger)),
    }
}

impl Greetd {
    fn wait_finger(&mut self, user: &str, ask: &Receiver<Ask>, tell: &Sender<Said>) -> std::io::Result<()> {
        let since = Instant::now();
        let mut reply = self.create_session(user)?;
        loop {
            reply = match reply {
                Reply::Auth { kind, message } if kind == "visible" && message.starts_with(QUESTION) => {
                    let _ = tell.send(Said::Finger(message[QUESTION.len()..].to_string()));
                    let rest = if since.elapsed() > REST_AFTER { REST } else { Duration::ZERO };
                    match ask.recv_timeout(rest) {
                        Err(RecvTimeoutError::Timeout) => self.respond(Some(FINGERPRINT))?,
                        Err(RecvTimeoutError::Disconnected) => return self.cancel().map(drop),
                        Ok(Ask::Password { password, cmd, env, done }) => {
                            let r = match self.respond(Some(PASSWORD)) {
                                Ok(reply) => self.enter(reply, user, &password, &cmd, &env),
                                Err(e) => Err(io(e)),
                            };
                            wipe(password);
                            let _ = done.send(r);
                            return Ok(());
                        }
                        Ok(Ask::Start(..)) => self.respond(Some(FINGERPRINT))?,
                    }
                }
                Reply::Auth { kind, .. } if kind == "info" || kind == "error" => self.respond(None)?,
                Reply::Success => {
                    let _ = tell.send(Said::Accepted);
                    let r = match ask.recv() {
                        Ok(Ask::Start(cmd, env)) => self.start(&cmd, &env),
                        // The password was sent in the same instant: the finger already entered.
                        Ok(Ask::Password { password, cmd, env, done }) => {
                            wipe(password);
                            let r = self.start(&cmd, &env);
                            let _ = done.send(r.clone());
                            r
                        }
                        Err(_) => return self.cancel().map(drop),
                    };
                    let _ = tell.send(r.map_or_else(Said::Failed, |_| Said::Started));
                    return Ok(());
                }
                // The password's turn (no finger enrolled, three wrong ones, no reader).
                Reply::Auth { .. } | Reply::Error { .. } => {
                    self.cancel()?;
                    let _ = tell.send(Said::NoFinger);
                    return Ok(());
                }
            };
        }
    }

    fn start(&mut self, cmd: &[String], env: &[String]) -> Result<(), String> {
        match self.start_session(cmd, env).map_err(io)? {
            Reply::Success => Ok(()),
            Reply::Error { description, .. } => {
                let _ = self.cancel();
                Err(tr!("Não foi possível iniciar a sessão: {}", description))
            }
            other => {
                let _ = self.cancel();
                Err(format!("Resposta inesperada: {other:?}"))
            }
        }
    }
}

/// Apaga a senha da memória.
pub fn wipe(password: String) {
    let mut bytes = password.into_bytes();
    bytes.iter_mut().for_each(|b| *b = 0);
    std::hint::black_box(&bytes);
}

/// Entra: cria a sessão, responde ao PAM com a senha e inicia `cmd`.
/// Erro: texto para mostrar (a sessão é cancelada).
pub fn log_in(user: &str, password: &str, cmd: &[String], env: &[String]) -> Result<(), String> {
    let mut g = Greetd::connect().map_err(io)?;
    let reply = g.create_session(user).map_err(io)?;
    g.enter(reply, user, password, cmd, env)
}

impl Greetd {
    fn enter(&mut self, mut reply: Reply, user: &str, password: &str, cmd: &[String], env: &[String]) -> Result<(), String> {
        let g = self;
        // Algumas perguntas podem vir em sequência (ex.: aviso + senha).
        for _ in 0..8 {
            match reply {
                Reply::Auth { kind, message } => {
                    reply = match kind.as_str() {
                        "secret" => g.respond(Some(password)),
                        "visible" if message.starts_with(QUESTION) => g.respond(Some(PASSWORD)),
                        "visible" => g.respond(Some(user)),
                        _ => g.respond(None),
                    }
                    .map_err(io)?;
                }
                Reply::Success => return g.start(cmd, env),
                Reply::Error { auth, description } => {
                    let _ = g.cancel();
                    return Err(if auth { tr!("Senha incorreta.").into() } else { description });
                }
            }
        }
        let _ = g.cancel();
        Err(tr!("O login pediu mais informações do que o esperado.").into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json() {
        assert_eq!(quote("a\"b\\c\n"), "\"a\\\"b\\\\c\\n\"");
        let r = r#"{"type":"auth_message","auth_message_type":"secret","auth_message":"Senha: "}"#;
        assert_eq!(parse_reply(r), Some(Reply::Auth { kind: "secret".into(), message: "Senha: ".into() }));
        assert_eq!(parse_reply(r#"{"type":"success"}"#), Some(Reply::Success));
        let e = r#"{"type":"error","error_type":"auth_error","description":"falhou \"x\""}"#;
        assert_eq!(parse_reply(e), Some(Reply::Error { auth: true, description: "falhou \"x\"".into() }));
    }

    /// Conversa completa com um greetd de mentira (outro lado de um socketpair).
    #[test]
    fn conversa() {
        let (a, mut b) = UnixStream::pair().unwrap();
        fn read(b: &mut UnixStream) -> String {
            let mut lb = [0u8; 4];
            b.read_exact(&mut lb).unwrap();
            let mut buf = vec![0u8; u32::from_ne_bytes(lb) as usize];
            b.read_exact(&mut buf).unwrap();
            String::from_utf8(buf).unwrap()
        }
        fn write(b: &mut UnixStream, s: &str) {
            b.write_all(&(s.len() as u32).to_ne_bytes()).unwrap();
            b.write_all(s.as_bytes()).unwrap();
        }
        let server = std::thread::spawn(move || {
            let mut got = vec![read(&mut b)];
            write(&mut b, r#"{"type":"auth_message","auth_message_type":"secret","auth_message":"Password:"}"#);
            got.push(read(&mut b));
            write(&mut b, r#"{"type":"success"}"#);
            got
        });
        let mut g = Greetd { stream: a };
        assert!(matches!(g.create_session("ana").unwrap(), Reply::Auth { .. }));
        assert_eq!(g.respond(Some("s3nh@")).unwrap(), Reply::Success);
        let got = server.join().unwrap();
        assert_eq!(got[0], r#"{"type":"create_session","username":"ana"}"#);
        assert_eq!(got[1], r#"{"type":"post_auth_message_response","response":"s3nh@"}"#);
    }

    /// A greetd that asks `script` in order and keeps what it was answered.
    fn fake(script: &'static [&'static str]) -> (Greetd, std::thread::JoinHandle<Vec<String>>) {
        let (a, mut b) = UnixStream::pair().unwrap();
        let server = std::thread::spawn(move || {
            let mut got = Vec::new();
            for s in script {
                let mut lb = [0u8; 4];
                if b.read_exact(&mut lb).is_err() {
                    break;
                }
                let mut buf = vec![0u8; u32::from_ne_bytes(lb) as usize];
                b.read_exact(&mut buf).unwrap();
                let t = String::from_utf8(buf).unwrap();
                got.push(field(&t, "response").or(field(&t, "type")).unwrap());
                b.write_all(&(s.len() as u32).to_ne_bytes()).unwrap();
                b.write_all(s.as_bytes()).unwrap();
            }
            got
        });
        (Greetd { stream: a }, server)
    }

    const WAITING: &str = r#"{"type":"auth_message","auth_message_type":"visible","auth_message":"glove-auth-method:waiting"}"#;
    const SECRET: &str = r#"{"type":"auth_message","auth_message_type":"secret","auth_message":"Password: "}"#;
    const OK: &str = r#"{"type":"success"}"#;

    #[test]
    fn finger_enters() {
        let (mut g, server) = fake(&[WAITING, WAITING, OK, OK]);
        let (ask_tx, ask) = std::sync::mpsc::channel();
        let (tell, said) = std::sync::mpsc::channel();
        let t = std::thread::spawn(move || g.wait_finger("ana", &ask, &tell).unwrap());
        assert_eq!(said.recv().unwrap(), Said::Finger("waiting".into()));
        assert_eq!(said.recv().unwrap(), Said::Finger("waiting".into()));
        assert_eq!(said.recv().unwrap(), Said::Accepted);
        ask_tx.send(Ask::Start(vec!["x".into()], vec![])).unwrap();
        assert_eq!(said.recv().unwrap(), Said::Started);
        t.join().unwrap();
        assert_eq!(server.join().unwrap(), ["create_session", "fingerprint", "fingerprint", "start_session"]);
    }

    #[test]
    fn password_in_the_middle_of_the_wait() {
        let (mut g, server) = fake(&[WAITING, SECRET, OK, OK]);
        let (ask_tx, ask) = std::sync::mpsc::channel();
        let (tell, _said) = std::sync::mpsc::channel();
        let (done, result) = std::sync::mpsc::channel();
        ask_tx.send(Ask::Password { password: "abc".into(), cmd: vec!["x".into()], env: vec![], done }).unwrap();
        g.wait_finger("ana", &ask, &tell).unwrap();
        assert_eq!(result.recv().unwrap(), Ok(()));
        drop(g);
        assert_eq!(server.join().unwrap(), ["create_session", "password", "abc", "start_session"]);
    }

    #[test]
    fn without_a_finger_or_leaving() {
        let (mut g, server) = fake(&[SECRET, OK]);
        let (ask_tx, ask) = std::sync::mpsc::channel();
        let (tell, said) = std::sync::mpsc::channel();
        g.wait_finger("ana", &ask, &tell).unwrap();
        assert_eq!(said.recv().unwrap(), Said::NoFinger);
        assert_eq!(server.join().unwrap(), ["create_session", "cancel_session"]);
        let (mut g, server) = fake(&[WAITING, OK]);
        drop(ask_tx);
        g.wait_finger("ana", &ask, &tell).unwrap();
        assert_eq!(server.join().unwrap(), ["create_session", "cancel_session"]);
    }
}
