//! The Change Signature window (Ctrl+. ▸ Change signature): the name, the visibility, the
//! return type, the parameters (add, remove, reorder, rename, retype) and the exceptions of a
//! method. The Java server changes the method and every call.

use glove_config::tr;
use glove_ui::paint::draw::rgba;
use glove_ui::{Rect, Ui, WindowOptions};
use serde_json::{json, Value};

pub const WIN: u32 = 8;

pub fn window() -> WindowOptions {
    WindowOptions { title: tr!("Mudar Assinatura").into(), app_id: "glove.Code".into(), size: (620, 520), fixed: false, min_size: Some((520, 420)) }
}

/// The visibilities as jdtls names them (package is the empty one).
const VIS: [&str; 4] = ["public", "protected", "", "private"];

struct Param {
    ty: String,
    name: String,
    /// The value the calls pass, for a new parameter.
    default: String,
    /// Its place now; -1 for a new one.
    original: i64,
}

struct Exc {
    ty: String,
    handle: Value,
}

pub enum Done {
    None,
    Cancel,
    /// The arguments of the `changeSignature` refactoring.
    Change(Value),
}

pub struct SigWin {
    pub server: usize,
    pub tab: u64,
    pub params: Value,
    method: String,
    name: String,
    vis: usize,
    ret: String,
    args: Vec<Param>,
    excs: Vec<Exc>,
    delegate: bool,
    error: String,
}

impl SigWin {
    /// From the answer of `java/getChangeSignatureInfo`.
    pub fn new(server: usize, tab: u64, params: Value, info: &Value) -> Result<Self, String> {
        if let Some(e) = info["errorMessage"].as_str().filter(|e| !e.is_empty()) {
            return Err(e.to_string());
        }
        let Some(method) = info["methodIdentifier"].as_str() else { return Err(tr!("Não é um método.").to_string()) };
        let modifier = info["modifier"].as_str().unwrap_or("");
        let args = info["parameters"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|p| Param { ty: p["type"].as_str().unwrap_or("").into(), name: p["name"].as_str().unwrap_or("").into(), default: String::new(), original: p["originalIndex"].as_i64().unwrap_or(-1) })
            .collect();
        let excs = info["exceptions"].as_array().into_iter().flatten().map(|e| Exc { ty: e["type"].as_str().unwrap_or("").into(), handle: e["typeHandleIdentifier"].clone() }).collect();
        Ok(SigWin {
            server,
            tab,
            params,
            method: method.into(),
            name: info["methodName"].as_str().unwrap_or("").into(),
            vis: VIS.iter().position(|v| *v == modifier).unwrap_or(0),
            ret: info["returnType"].as_str().unwrap_or("void").into(),
            args,
            excs,
            delegate: false,
            error: String::new(),
        })
    }

    /// The method as it will be: `public String saudar(String nome, int vezes)`.
    fn preview(&self) -> String {
        let vis = VIS[self.vis];
        let args: Vec<String> = self.args.iter().map(|a| format!("{} {}", a.ty.trim(), a.name.trim())).collect();
        let mut s = format!("{}{}{} {}({})", vis, if vis.is_empty() { "" } else { " " }, self.ret.trim(), self.name.trim(), args.join(", "));
        if !self.excs.is_empty() {
            s.push_str(" throws ");
            s.push_str(&self.excs.iter().map(|e| e.ty.trim()).collect::<Vec<_>>().join(", "));
        }
        s
    }

    fn check(&self) -> Result<(), String> {
        let ident = |s: &str| s.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_' || c == '$') && s.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '$');
        if !ident(self.name.trim()) {
            return Err(tr!("“{}” não é um nome de método do Java.", self.name.trim()).to_string());
        }
        if self.ret.trim().is_empty() {
            return Err(tr!("Falta o tipo de retorno.").to_string());
        }
        let mut seen = std::collections::HashSet::new();
        for a in &self.args {
            if a.ty.trim().is_empty() || !ident(a.name.trim()) {
                return Err(tr!("Cada parâmetro precisa de um tipo e de um nome.").to_string());
            }
            if !seen.insert(a.name.trim().to_string()) {
                return Err(tr!("Há dois parâmetros chamados “{}”.", a.name.trim()).to_string());
            }
            if a.original < 0 && a.default.trim().is_empty() {
                return Err(tr!("O parâmetro novo “{}” precisa do valor que as chamadas passam.", a.name.trim()).to_string());
            }
        }
        if self.excs.iter().any(|e| e.ty.trim().is_empty()) {
            return Err(tr!("Falta o tipo de uma exceção.").to_string());
        }
        Ok(())
    }

    fn arguments(&self) -> Value {
        let params: Vec<Value> = self.args.iter().map(|a| json!({ "type": a.ty.trim(), "name": a.name.trim(), "defaultValue": if a.original < 0 { Value::String(a.default.trim().into()) } else { Value::Null }, "originalIndex": a.original })).collect();
        let excs: Vec<Value> = self.excs.iter().map(|e| json!({ "type": e.ty.trim(), "typeHandleIdentifier": e.handle })).collect();
        json!([self.method, self.delegate, self.name.trim(), VIS[self.vis], self.ret.trim(), params, excs, false])
    }

    pub fn ui(&mut self, ui: &mut Ui) -> Done {
        let (w, h) = (ui.c.w, ui.c.h);
        let text = ui.theme.text;
        let dim = if ui.theme.dark { rgba(150, 154, 160, 255) } else { rgba(110, 114, 120, 255) };
        let pad = 16.0;
        let lw = 110.0;
        let fw = w - 2.0 * pad - lw - 12.0;
        let vis_names: Vec<String> = [tr!("public"), tr!("protected"), tr!("pacote"), tr!("private")].iter().map(|s| s.to_string()).collect();
        let (mut name, mut vis, mut ret, mut delegate) = (std::mem::take(&mut self.name), self.vis, std::mem::take(&mut self.ret), self.delegate);
        ui.area(Rect::new(pad, 12.0, w - 2.0 * pad, 100.0), |ui| {
            ui.form_row(tr!("Nome"), lw, |ui| {
                ui.text_field(&mut name, fw);
            });
            ui.form_row(tr!("Visibilidade"), lw, |ui| {
                ui.popup(&mut vis, &vis_names, 160.0);
            });
            ui.form_row(tr!("Retorno"), lw, |ui| {
                ui.text_field(&mut ret, fw);
            });
        });
        (self.name, self.vis, self.ret) = (name, vis, ret);
        // The parameters: type, name, the value for the calls (new ones), ↑ ↓ −.
        let mut y = 118.0;
        ui.fonts.draw(ui.c, tr!("Parâmetros"), pad, y + 12.0, 12.5, true, text);
        y += 20.0;
        let bw = 26.0;
        let cols = w - 2.0 * pad - 3.0 * (bw + 4.0);
        let (tw, nw) = (cols * 0.36, cols * 0.30);
        let dw = cols - tw - nw - 12.0;
        for (label, x) in [(tr!("Tipo"), pad), (tr!("Nome"), pad + tw + 6.0), (tr!("Valor nas chamadas"), pad + tw + nw + 12.0)] {
            ui.fonts.draw(ui.c, label, x + 2.0, y + 11.0, 11.0, false, dim);
        }
        y += 16.0;
        let (mut up, mut down, mut del) = (None, None, None);
        let n = self.args.len();
        for (i, a) in self.args.iter_mut().enumerate() {
            ui.text_field_in(Rect::new(pad, y, tw, 24.0), &mut a.ty, false);
            ui.text_field_in(Rect::new(pad + tw + 6.0, y, nw, 24.0), &mut a.name, false);
            if a.original < 0 {
                ui.text_field_in(Rect::new(pad + tw + nw + 12.0, y, dw, 24.0), &mut a.default, false);
            } else {
                ui.fonts.draw(ui.c, "—", pad + tw + nw + 18.0, y + 16.0, 12.0, false, dim);
            }
            let bx = w - pad - 3.0 * (bw + 4.0) + 4.0;
            if ui.key_button(Rect::new(bx, y + 1.0, bw, 22.0), "↑", 12.0, false) && i > 0 {
                up = Some(i);
            }
            if ui.key_button(Rect::new(bx + bw + 4.0, y + 1.0, bw, 22.0), "↓", 12.0, false) && i + 1 < n {
                down = Some(i);
            }
            if ui.key_button(Rect::new(bx + 2.0 * (bw + 4.0), y + 1.0, bw, 22.0), "−", 12.0, false) {
                del = Some(i);
            }
            y += 28.0;
        }
        if let Some(i) = up {
            self.args.swap(i, i - 1);
        }
        if let Some(i) = down {
            self.args.swap(i, i + 1);
        }
        if let Some(i) = del {
            self.args.remove(i);
        }
        if ui.key_button(Rect::new(pad, y, 150.0, 22.0), tr!("Adicionar Parâmetro"), 11.5, false) {
            self.args.push(Param { ty: "String".into(), name: format!("p{}", self.args.len() + 1), default: "null".into(), original: -1 });
        }
        y += 34.0;
        // The exceptions.
        ui.fonts.draw(ui.c, tr!("Exceções (throws)"), pad, y + 12.0, 12.5, true, text);
        y += 20.0;
        let mut del = None;
        for (i, e) in self.excs.iter_mut().enumerate() {
            ui.text_field_in(Rect::new(pad, y, tw + nw, 24.0), &mut e.ty, false);
            if ui.key_button(Rect::new(pad + tw + nw + 6.0, y + 1.0, bw, 22.0), "−", 12.0, false) {
                del = Some(i);
            }
            y += 28.0;
        }
        if let Some(i) = del {
            self.excs.remove(i);
        }
        if ui.key_button(Rect::new(pad, y, 150.0, 22.0), tr!("Adicionar Exceção"), 11.5, false) {
            self.excs.push(Exc { ty: "Exception".into(), handle: Value::Null });
        }
        y += 34.0;
        ui.area(Rect::new(pad, y, w - 2.0 * pad, 24.0), |ui| {
            ui.checkbox(&mut delegate, tr!("Manter o método antigo, chamando o novo"));
        });
        self.delegate = delegate;
        // How it looks, or what is wrong.
        let by = h - 44.0;
        let msg = match self.check() {
            Ok(()) if self.error.is_empty() => self.preview(),
            Ok(()) => self.error.clone(),
            Err(e) => e,
        };
        let ok = self.check().is_ok();
        let m = ui.fonts.ellipsize(&msg, 11.5, false, w - 2.0 * pad);
        ui.fonts.draw(ui.c, &m, pad, by - 10.0, 11.5, false, if ok { dim } else { rgba(200, 40, 40, 255) });
        let mut out = Done::None;
        if ui.keys().iter().any(|k| k.combo == "Escape") {
            out = Done::Cancel;
        }
        let mut go = false;
        ui.area(Rect::new(w - 220.0, by, 210.0, 32.0), |ui| {
            ui.horizontal(|ui| {
                if ui.button(tr!("Cancelar")) {
                    out = Done::Cancel;
                }
                go = ui.button(tr!("Mudar"));
            });
        });
        if go && ok {
            out = Done::Change(self.arguments());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature_of_a_method() {
        let info = json!({ "methodIdentifier": "=p/src<x{A.java[A~saudar~QString;~I", "modifier": "public", "returnType": "String", "methodName": "saudar",
            "parameters": [{ "type": "String", "name": "nome", "originalIndex": 0 }, { "type": "int", "name": "vezes", "originalIndex": 1 }], "exceptions": [] });
        let mut w = SigWin::new(0, 1, json!({}), &info).unwrap();
        assert_eq!(w.preview(), "public String saudar(String nome, int vezes)");
        w.args.swap(0, 1);
        w.args.push(Param { ty: "boolean".into(), name: "alto".into(), default: String::new(), original: -1 });
        assert!(w.check().is_err());
        w.args[2].default = "false".into();
        w.vis = 2;
        let a = w.arguments();
        assert_eq!(a[3], "");
        assert_eq!(a[5][0]["originalIndex"], 1);
        assert_eq!(a[5][2]["defaultValue"], "false");
        assert_eq!(w.preview(), "String saudar(int vezes, String nome, boolean alto)");
        assert!(SigWin::new(0, 1, json!({}), &json!({ "errorMessage": "Cannot change signature." })).is_err());
    }
}
