//! The Prettier of a project (code-06): the `node_modules/prettier` of the project, run by a
//! node that stays (formatting a file takes milliseconds then, not the second of a new node),
//! with the configuration of the project (`resolveConfig`) and its `.prettierignore`.

use super::colorizer::WakeHandle;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};

const SCRIPT: &str = r#"
const path = require('path');
const { pathToFileURL } = require('url');
const lib = process.argv[1];
let prettier;
async function load() {
  if (prettier) return prettier;
  try { prettier = require(lib); } catch (e) { prettier = await import(pathToFileURL(path.join(lib, 'index.mjs')).href); }
  if (prettier.default && !prettier.format) prettier = prettier.default;
  return prettier;
}
const rl = require('readline').createInterface({ input: process.stdin });
rl.on('line', async (line) => {
  let req;
  try { req = JSON.parse(line); } catch (e) { return; }
  try {
    const p = await load();
    const info = await p.getFileInfo(req.file, { ignorePath: path.join(req.root, '.prettierignore'), resolveConfig: false });
    if (info.ignored || !info.inferredParser) { process.stdout.write(JSON.stringify({ id: req.id, skip: true }) + '\n'); return; }
    const opts = (await p.resolveConfig(req.file, { editorconfig: true })) || {};
    const text = await p.format(req.text, { ...opts, filepath: req.file });
    process.stdout.write(JSON.stringify({ id: req.id, text }) + '\n');
  } catch (e) {
    process.stdout.write(JSON.stringify({ id: req.id, error: String(e && e.message || e).split('\n')[0] }) + '\n');
  }
});
"#;

/// What came back: the formatted text, nothing to do (the file is ignored), or the error.
pub enum Answer {
    Text(String),
    Skip,
    Error(String),
}

pub struct Prettier {
    pub lib: PathBuf,
    child: Child,
    stdin: ChildStdin,
    rx: Receiver<(u64, Answer)>,
    next: u64,
}

impl Prettier {
    pub fn start(lib: &Path, waker: WakeHandle) -> std::io::Result<Prettier> {
        let mut child = Command::new("node").arg("-e").arg(SCRIPT).arg(lib).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
        let stdin = child.stdin.take().ok_or_else(|| std::io::Error::other("stdin"))?;
        let out = child.stdout.take().ok_or_else(|| std::io::Error::other("stdout"))?;
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
                let Some(id) = v["id"].as_u64() else { continue };
                let a = if let Some(t) = v["text"].as_str() {
                    Answer::Text(t.to_string())
                } else if v["skip"].as_bool() == Some(true) {
                    Answer::Skip
                } else {
                    Answer::Error(v["error"].as_str().unwrap_or("?").to_string())
                };
                if tx.send((id, a)).is_err() {
                    break;
                }
                waker.wake();
            }
        });
        Ok(Prettier { lib: lib.to_path_buf(), child, stdin, rx, next: 1 })
    }

    /// Asks the text of `file` formatted; the answer comes by `poll`, with this number.
    pub fn format(&mut self, root: &Path, file: &Path, text: &str) -> Option<u64> {
        let id = self.next;
        self.next += 1;
        let line = json!({ "id": id, "root": root, "file": file, "text": text }).to_string();
        writeln!(self.stdin, "{line}").ok()?;
        Some(id)
    }

    pub fn poll(&mut self) -> Vec<(u64, Answer)> {
        self.rx.try_iter().collect()
    }

    pub fn alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
}

impl Drop for Prettier {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With a Prettier installed for the tests (`GLOVE_TEST_PRETTIER=…/node_modules/prettier`).
    #[test]
    fn formats_with_the_prettier_of_the_project() {
        let Some(lib) = std::env::var_os("GLOVE_TEST_PRETTIER").map(PathBuf::from) else { return };
        let w = crate::core::colorizer::Waker::new().unwrap();
        let mut p = Prettier::start(&lib, w.handle()).unwrap();
        let d = std::env::temp_dir().join(format!("glove-prettier-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join(".prettierrc"), r#"{ "semi": false, "singleQuote": true }"#).unwrap();
        let id = p.format(&d, &d.join("a.ts"), "const a = \"x\";\n").unwrap();
        let start = std::time::Instant::now();
        loop {
            if let Some((i, a)) = p.poll().into_iter().next() {
                assert_eq!(i, id);
                match a {
                    Answer::Text(t) => assert_eq!(t, "const a = 'x'\n"),
                    _ => panic!("no text"),
                }
                break;
            }
            assert!(start.elapsed().as_secs() < 20);
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}
