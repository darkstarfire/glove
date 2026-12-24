//! The Generate window (as Source ▸ Generate of the Eclipse): the fields or methods to use,
//! with a box each, for getters and setters, constructors, toString, hashCode and equals and
//! the methods to override. The language server (jdtls) lists them and writes the code.

use glove_config::tr;
use glove_ui::paint::draw::{rgba, rrect, solid};
use glove_ui::{Rect, Ui, WindowOptions};
use serde_json::{json, Value};

pub const WIN: u32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Accessors,
    Constructors,
    ToString,
    HashCodeEquals,
    Override,
    Delegates,
}

impl Kind {
    /// The kind of a `java.action.*Prompt` command.
    pub fn of_command(c: &str) -> Option<Kind> {
        Some(match c {
            "java.action.generateAccessorsPrompt" => Kind::Accessors,
            "java.action.generateConstructorsPrompt" => Kind::Constructors,
            "java.action.generateToStringPrompt" => Kind::ToString,
            "java.action.hashCodeEqualsPrompt" => Kind::HashCodeEquals,
            "java.action.overrideMethodsPrompt" => Kind::Override,
            "java.action.generateDelegateMethodsPrompt" => Kind::Delegates,
            _ => return None,
        })
    }

    /// The request that lists what can be used.
    pub fn check_method(self) -> &'static str {
        match self {
            Kind::Accessors => "java/resolveUnimplementedAccessors",
            Kind::Constructors => "java/checkConstructorsStatus",
            Kind::ToString => "java/checkToStringStatus",
            Kind::HashCodeEquals => "java/checkHashCodeEqualsStatus",
            Kind::Override => "java/listOverridableMethods",
            Kind::Delegates => "java/checkDelegateMethodsStatus",
        }
    }

    fn generate_method(self) -> &'static str {
        match self {
            Kind::Accessors => "java/generateAccessors",
            Kind::Constructors => "java/generateConstructors",
            Kind::ToString => "java/generateToString",
            Kind::HashCodeEquals => "java/generateHashCodeEquals",
            Kind::Override => "java/addOverridableMethods",
            Kind::Delegates => "java/generateDelegateMethods",
        }
    }

    fn title(self) -> &'static str {
        match self {
            Kind::Accessors => tr!("Gerar Getters e Setters"),
            Kind::Constructors => tr!("Gerar Construtor"),
            Kind::ToString => tr!("Gerar toString()"),
            Kind::HashCodeEquals => tr!("Gerar hashCode() e equals()"),
            Kind::Override => tr!("Sobrescrever ou Implementar Métodos"),
            Kind::Delegates => tr!("Gerar Métodos Delegados"),
        }
    }
}

/// The code action's parameters inside the arguments of its command.
pub fn params_of(args: &Value) -> Option<Value> {
    args.as_array()?.iter().find(|a| a.get("textDocument").is_some()).cloned()
}

pub fn window(kind: Kind) -> WindowOptions {
    WindowOptions { title: kind.title().into(), app_id: "glove.Code".into(), size: (460, 420), fixed: false, min_size: Some((380, 300)) }
}

struct Item {
    label: String,
    detail: String,
    on: bool,
    raw: Value,
}

pub struct GenWin {
    pub kind: Kind,
    pub server: usize,
    pub tab: u64,
    params: Value,
    items: Vec<Item>,
    /// Constructors: those of the superclass (one is called).
    supers: Vec<(String, Value)>,
    sup: usize,
    /// hashCode/equals or toString exist already (they are replaced).
    exists: bool,
    scroll: f32,
}

/// What the window asks: the request that writes the code (method, params).
pub enum Done {
    None,
    Cancel,
    Generate(&'static str, Value),
}

fn params_text(p: &Value) -> String {
    p.as_array().map(|a| a.iter().filter_map(Value::as_str).map(|t| t.rsplit('.').next().unwrap_or(t)).collect::<Vec<_>>().join(", ")).unwrap_or_default()
}

impl GenWin {
    /// From the answer of the check request. None when there is nothing to choose.
    pub fn new(kind: Kind, server: usize, tab: u64, params: Value, answer: &Value) -> Result<Self, String> {
        let mut w = GenWin { kind, server, tab, params, items: Vec::new(), supers: Vec::new(), sup: 0, exists: false, scroll: 0.0 };
        // A field, or a method without parameters (toString can show `getX()`).
        let var = |v: &Value, on: bool| {
            let name = v["name"].as_str().unwrap_or("");
            let label = if v["isField"].as_bool().unwrap_or(true) { name.to_string() } else { format!("{name}()") };
            Item { label, detail: v["type"].as_str().unwrap_or("").to_string(), on, raw: v.clone() }
        };
        match kind {
            Kind::Accessors => {
                for f in answer.as_array().into_iter().flatten() {
                    let what = match (f["generateGetter"].as_bool().unwrap_or(false), f["generateSetter"].as_bool().unwrap_or(false)) {
                        (true, true) => tr!("getter e setter"),
                        (true, false) => "getter",
                        _ => "setter",
                    };
                    let st = if f["isStatic"].as_bool().unwrap_or(false) { " static" } else { "" };
                    w.items.push(Item { label: f["fieldName"].as_str().unwrap_or("").to_string(), detail: format!("{}{st} — {what}", f["typeName"].as_str().unwrap_or("")), on: true, raw: f.clone() });
                }
                if w.items.is_empty() {
                    return Err(tr!("Todos os campos já têm getters e setters.").to_string());
                }
            }
            Kind::Constructors => {
                for c in answer["constructors"].as_array().into_iter().flatten() {
                    w.supers.push((format!("{}({})", c["name"].as_str().unwrap_or(""), params_text(&c["parameters"])), c.clone()));
                }
                // All the fields, as the Eclipse.
                for f in answer["fields"].as_array().into_iter().flatten() {
                    w.items.push(var(f, true));
                }
            }
            Kind::ToString | Kind::HashCodeEquals => {
                for f in answer["fields"].as_array().into_iter().flatten() {
                    // hashCode/equals: every field, as the Eclipse (the server marks none);
                    // toString: those the server marks (the fields, not the getters).
                    let on = if kind == Kind::HashCodeEquals { f["isField"].as_bool().unwrap_or(true) } else { f["isSelected"].as_bool().unwrap_or(true) };
                    w.items.push(var(f, on));
                }
                w.exists = answer["exists"].as_bool().unwrap_or(false) || answer["existingMethods"].as_array().is_some_and(|a| !a.is_empty());
                if w.items.is_empty() && kind == Kind::HashCodeEquals {
                    return Err(tr!("A classe não tem campos para usar no hashCode() e no equals().").to_string());
                }
            }
            Kind::Override => {
                for m in answer["methods"].as_array().into_iter().flatten() {
                    let unimpl = m["unimplemented"].as_bool().unwrap_or(false);
                    w.items.push(Item { label: format!("{}({})", m["name"].as_str().unwrap_or(""), params_text(&m["parameters"])), detail: m["declaringClass"].as_str().unwrap_or("").to_string(), on: unimpl, raw: m.clone() });
                }
                if w.items.is_empty() {
                    return Err(tr!("Não há métodos para sobrescrever.").to_string());
                }
            }
            // A method of a field that the class answers by calling the field's.
            Kind::Delegates => {
                for f in answer["delegateFields"].as_array().into_iter().flatten() {
                    let field = &f["field"];
                    let fname = field["name"].as_str().unwrap_or("");
                    for m in f["delegateMethods"].as_array().into_iter().flatten() {
                        w.items.push(Item { label: format!("{fname}.{}({})", m["name"].as_str().unwrap_or(""), params_text(&m["parameters"])), detail: field["type"].as_str().unwrap_or("").to_string(), on: false, raw: json!({ "field": field, "delegateMethod": m }) });
                    }
                }
                if w.items.is_empty() {
                    return Err(tr!("A classe não tem campos com métodos para delegar.").to_string());
                }
            }
        }
        Ok(w)
    }

    fn request(&self) -> Value {
        let chosen: Vec<Value> = self.items.iter().filter(|i| i.on).map(|i| i.raw.clone()).collect();
        let ctx = self.params.clone();
        match self.kind {
            Kind::Accessors => json!({ "context": ctx, "accessors": chosen }),
            Kind::Constructors => json!({ "context": ctx, "constructors": self.supers.get(self.sup).map(|s| vec![s.1.clone()]).unwrap_or_default(), "fields": chosen }),
            Kind::ToString => json!({ "context": ctx, "fields": chosen }),
            Kind::HashCodeEquals => json!({ "context": ctx, "fields": chosen, "regenerate": self.exists }),
            Kind::Override => json!({ "context": ctx, "overridableMethods": chosen }),
            Kind::Delegates => json!({ "context": ctx, "delegateEntries": chosen }),
        }
    }

    pub fn ui(&mut self, ui: &mut Ui) -> Done {
        let (w, h) = (ui.c.w, ui.c.h);
        let dark = ui.theme.dark;
        let text = ui.theme.text;
        let dim = if dark { rgba(150, 154, 160, 255) } else { rgba(110, 114, 120, 255) };
        let mut y = 14.0;
        let note = match self.kind {
            Kind::Accessors => tr!("Os campos que ganham getter e setter:"),
            Kind::Constructors => tr!("Os campos que o construtor recebe:"),
            Kind::ToString => tr!("Os campos que o toString() mostra:"),
            Kind::HashCodeEquals => tr!("Os campos que contam no hashCode() e no equals():"),
            Kind::Override => tr!("Os métodos (os que faltam implementar já vêm marcados):"),
            Kind::Delegates => tr!("Os métodos que a classe passa ao campo:"),
        };
        ui.fonts.draw(ui.c, note, 16.0, y + 12.0, 12.5, false, text);
        y += 24.0;
        if self.kind == Kind::Constructors && self.supers.len() > 1 {
            let mut sup = self.sup;
            let opts: Vec<String> = self.supers.iter().map(|s| s.0.clone()).collect();
            ui.area(Rect::new(16.0, y, w - 32.0, 26.0), |ui| {
                ui.horizontal(|ui| {
                    ui.label(tr!("Chamar:"));
                    ui.popup(&mut sup, &opts, 260.0);
                });
            });
            self.sup = sup;
            y += 32.0;
        }
        if self.exists {
            ui.fonts.draw(ui.c, tr!("A classe já tem: o código novo fica no lugar do antigo."), 16.0, y + 11.0, 11.5, false, dim);
            y += 20.0;
        }
        // The list.
        let list = Rect::new(16.0, y, w - 32.0, (h - y - 92.0).max(60.0));
        let border = if dark { rgba(70, 72, 78, 255) } else { rgba(200, 202, 208, 255) };
        let field = if dark { rgba(30, 31, 34, 255) } else { rgba(255, 255, 255, 255) };
        ui.c.fill(rrect(list.x, list.y, list.w, list.h, 5.0), &solid(border));
        ui.c.fill(rrect(list.x + 1.0, list.y + 1.0, list.w - 2.0, list.h - 2.0, 4.0), &solid(field));
        let row = 24.0;
        let content = self.items.len() as f32 * row;
        self.scroll = (self.scroll + ui.scroll_in(list)).clamp(0.0, (content - list.h + 4.0).max(0.0));
        let s = ui.c.scale;
        let old = ui.c.clip();
        ui.c.set_clip(Some([(list.x * s) as i32, ((list.y + 1.0) * s) as i32, ((list.x + list.w) * s) as i32, ((list.y + list.h - 1.0) * s) as i32]));
        let accent = ui.theme.accent;
        for (i, it) in self.items.iter_mut().enumerate() {
            let ry = list.y + 2.0 + i as f32 * row - self.scroll;
            if ry + row < list.y || ry > list.y + list.h {
                continue;
            }
            let rr = Rect::new(list.x + 2.0, ry, list.w - 4.0, row);
            let hit = ui.hit(rr);
            if hit.hover {
                ui.c.fill_rect(rr.x, rr.y, rr.w, rr.h, &solid(rgba(128, 128, 128, 25)));
            }
            let bx = Rect::new(rr.x + 8.0, rr.y + 5.0, 14.0, 14.0);
            ui.c.fill(rrect(bx.x, bx.y, bx.w, bx.h, 3.0), &solid(if it.on { accent } else { border }));
            if it.on {
                ui.fonts.draw(ui.c, "✓", bx.x + 2.0, bx.y + 11.5, 11.0, true, rgba(255, 255, 255, 255));
            } else {
                ui.c.fill(rrect(bx.x + 1.0, bx.y + 1.0, bx.w - 2.0, bx.h - 2.0, 2.0), &solid(field));
            }
            let name = format!("{}  ", it.label);
            ui.fonts.draw(ui.c, &name, rr.x + 30.0, rr.y + 16.5, 12.5, false, text);
            let nw = ui.fonts.measure(&name, 12.5, false);
            let det = ui.fonts.ellipsize(&it.detail, 11.5, false, (rr.w - 40.0 - nw).max(0.0));
            ui.fonts.draw(ui.c, &det, rr.x + 30.0 + nw, rr.y + 16.5, 11.5, false, dim);
            if hit.clicked {
                it.on = !it.on;
            }
        }
        ui.c.set_clip(old);
        // Buttons.
        let mut out = Done::None;
        let by = h - 46.0;
        let mut all = None;
        ui.area(Rect::new(16.0, list.y + list.h + 8.0, w - 32.0, 26.0), |ui| {
            ui.horizontal(|ui| {
                if ui.small_button(tr!("Marcar Todos")) {
                    all = Some(true);
                }
                if ui.small_button(tr!("Nenhum")) {
                    all = Some(false);
                }
            });
        });
        if let Some(a) = all {
            for it in &mut self.items {
                it.on = a;
            }
        }
        let mut go = ui.keys().iter().any(|k| k.combo == "Return");
        if ui.keys().iter().any(|k| k.combo == "Escape") {
            out = Done::Cancel;
        }
        ui.area(Rect::new(w - 220.0, by, 210.0, 32.0), |ui| {
            ui.horizontal(|ui| {
                if ui.button(tr!("Cancelar")) {
                    out = Done::Cancel;
                }
                go |= ui.button(tr!("Gerar"));
            });
        });
        let none = !self.items.iter().any(|i| i.on);
        if go && !(none && matches!(self.kind, Kind::Accessors | Kind::Override | Kind::Delegates)) {
            out = Done::Generate(self.kind.generate_method(), self.request());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_answers() {
        let a = json!([{ "fieldName": "nome", "isStatic": false, "generateGetter": true, "generateSetter": true, "typeName": "String" }]);
        let mut w = GenWin::new(Kind::Accessors, 0, 1, json!({ "textDocument": { "uri": "file:///x" } }), &a).unwrap();
        assert_eq!(w.items[0].label, "nome");
        let r = w.request();
        assert_eq!(r["accessors"][0]["fieldName"], "nome");
        w.items[0].on = false;
        assert_eq!(w.request()["accessors"].as_array().unwrap().len(), 0);
        let c = json!({ "constructors": [{ "bindingKey": "k", "name": "Object", "parameters": [] }], "fields": [{ "bindingKey": "f", "name": "idade", "type": "int", "isField": true, "isSelected": true }] });
        let w = GenWin::new(Kind::Constructors, 0, 1, json!({}), &c).unwrap();
        assert_eq!(w.request()["constructors"][0]["name"], "Object");
        assert!(GenWin::new(Kind::Accessors, 0, 1, json!({}), &json!([])).is_err());
        assert_eq!(params_of(&json!(["x", { "textDocument": {} }])).unwrap()["textDocument"], json!({}));
    }
}
