//! The commands of the Glove Code: each one with its id, its name in the command palette,
//! the shortcuts of the VS Code (the default) and the name the Zed gives it in `keymap.json`
//! (so a keymap of the Zed works here).

use glove_config::tr;
use std::collections::HashMap;

pub struct Cmd {
    pub id: &'static str,
    pub title: &'static str,
    pub keys: &'static [&'static str],
    pub zed: &'static [&'static str],
}

fn c(id: &'static str, title: &'static str, keys: &'static [&'static str], zed: &'static [&'static str]) -> Cmd {
    Cmd { id, title, keys, zed }
}

pub fn all() -> Vec<Cmd> {
    vec![
        c("file.new", tr!("Arquivo: Novo Arquivo"), &["Ctrl+N"], &["workspace::NewFile"]),
        c("file.open", tr!("Arquivo: Abrir Arquivo…"), &["Ctrl+O"], &["workspace::Open"]),
        c("file.open_folder", tr!("Arquivo: Abrir Pasta…"), &[], &["workspace::OpenFolder"]),
        c("file.recent", tr!("Arquivo: Abrir Recente…"), &["Ctrl+R"], &["projects::OpenRecent"]),
        c("file.new_window", tr!("Arquivo: Nova Janela"), &["Ctrl+Shift+N"], &["workspace::NewWindow"]),
        c("file.add_folder", tr!("Arquivo: Adicionar Pasta ao Projeto…"), &[], &["workspace::AddFolderToProject"]),
        c("file.close_project", tr!("Arquivo: Fechar Projeto"), &[], &["workspace::CloseWindow"]),
        c("file.save", tr!("Arquivo: Salvar"), &["Ctrl+S"], &["workspace::Save"]),
        c("file.save_as", tr!("Arquivo: Salvar Como…"), &["Ctrl+Shift+S"], &["workspace::SaveAs"]),
        c("file.save_all", tr!("Arquivo: Salvar Tudo"), &["Ctrl+Alt+S"], &["workspace::SaveAll"]),
        c("file.close", tr!("Arquivo: Fechar a Aba"), &["Ctrl+W", "Ctrl+F4"], &["pane::CloseActiveItem"]),
        c("file.close_all", tr!("Arquivo: Fechar Todas as Abas"), &[], &["pane::CloseAllItems"]),
        c("file.reopen", tr!("Arquivo: Reabrir a Aba Fechada"), &["Ctrl+Shift+T"], &["pane::ReopenClosedItem"]),
        c("file.revert", tr!("Arquivo: Voltar ao Salvo"), &[], &["workspace::Reload"]),
        c("app.quit", tr!("Sair do Glove Code"), &["Ctrl+Q"], &["zed::Quit"]),
        c("palette", tr!("Mostrar Todos os Comandos"), &["Ctrl+Shift+P", "F1"], &["command_palette::Toggle"]),
        c("quick_open", tr!("Ir para Arquivo…"), &["Ctrl+P", "Ctrl+E"], &["file_finder::Toggle"]),
        c("go.line", tr!("Ir para Linha…"), &["Ctrl+G"], &["go_to_line::Toggle"]),
        c("go.symbol", tr!("Ir para o Símbolo no Arquivo…"), &["Ctrl+Shift+O"], &["outline::Toggle"]),
        c("go.symbol_project", tr!("Ir para o Símbolo no Projeto…"), &["Ctrl+T"], &["project_symbols::Toggle"]),
        c("go.back", tr!("Ir: Voltar"), &["Alt+Left"], &["pane::GoBack"]),
        c("go.forward", tr!("Ir: Avançar"), &["Alt+Right"], &["pane::GoForward"]),
        c("find", tr!("Buscar"), &["Ctrl+F"], &["buffer_search::Deploy"]),
        c("replace", tr!("Substituir"), &["Ctrl+H"], &["buffer_search::DeployReplace"]),
        c("find.next", tr!("Buscar: Próximo"), &["F3"], &["search::SelectNextMatch"]),
        c("find.prev", tr!("Buscar: Anterior"), &["Shift+F3"], &["search::SelectPrevMatch"]),
        c("search.project", tr!("Buscar no Projeto"), &["Ctrl+Shift+F"], &["pane::DeploySearch"]),
        c("view.explorer", tr!("Ver: Arquivos"), &["Ctrl+Shift+E"], &["project_panel::ToggleFocus"]),
        c("view.java", tr!("Ver: Java"), &["Ctrl+Shift+J"], &[]),
        c("view.sidebar", tr!("Ver: Mostrar ou Esconder a Barra Lateral"), &["Ctrl+B"], &["workspace::ToggleLeftDock"]),
        c("agent.toggle", tr!("Claude: Mostrar o Painel do Agente"), &["Ctrl+Alt+I", "Ctrl+Shift+question"], &["agent::ToggleFocus", "workspace::ToggleRightDock"]),
        c("agent.new", tr!("Claude: Nova Conversa"), &[], &["agent::NewThread"]),
        c("agent.inline", tr!("Claude: Pedir uma Mudança na Seleção"), &["Ctrl+I"], &["assistant::InlineAssist", "agent::InlineAssist"]),
        c("agent.ask", tr!("Claude: Perguntar Sobre a Seleção"), &[], &["agent::AddSelectionToThread"]),
        c("agent.ask_problems", tr!("Claude: Perguntar Sobre os Problemas"), &[], &[]),
        c("agent.ask_test", tr!("Claude: Perguntar Sobre a Saída do Teste"), &[], &[]),
        c("agent.accept_all", tr!("Claude: Aceitar Todas as Mudanças do Agente"), &[], &["agent::KeepAll"]),
        c("agent.refuse_all", tr!("Claude: Recusar Todas as Mudanças do Agente"), &[], &["agent::RejectAll"]),
        c("agent.stop", tr!("Claude: Parar o Agente"), &[], &["agent::Cancel"]),
        c("view.terminal", tr!("Ver: Terminal"), &["Ctrl+grave", "Ctrl+apostrophe", "Ctrl+J"], &["terminal_panel::ToggleFocus", "workspace::ToggleBottomDock"]),
        c("terminal.new", tr!("Terminal: Novo Terminal"), &["Ctrl+Shift+grave"], &["workspace::NewTerminal"]),
        c("terminal.kill", tr!("Terminal: Fechar o Terminal"), &[], &["terminal_panel::Close"]),
        c("view.zoom_in", tr!("Ver: Aumentar a Fonte"), &["Ctrl+equal", "Ctrl+plus", "Ctrl+KP_Add"], &["zed::IncreaseBufferFontSize"]),
        c("view.zoom_out", tr!("Ver: Diminuir a Fonte"), &["Ctrl+minus", "Ctrl+KP_Subtract"], &["zed::DecreaseBufferFontSize"]),
        c("view.zoom_reset", tr!("Ver: Tamanho Normal da Fonte"), &["Ctrl+0", "Ctrl+KP_0"], &["zed::ResetBufferFontSize"]),
        c("view.whitespace", tr!("Ver: Mostrar os Espaços"), &[], &["editor::ToggleShowWhitespace"]),
        c("tab.next", tr!("Ir para a Próxima Aba"), &["Ctrl+Tab", "Ctrl+Next"], &["pane::ActivateNextItem"]),
        c("tab.prev", tr!("Ir para a Aba Anterior"), &["Ctrl+Shift+ISO_Left_Tab", "Ctrl+Shift+Tab", "Ctrl+Prior"], &["pane::ActivatePrevItem"]),
        c("settings", tr!("Preferências"), &["Ctrl+comma"], &["zed::OpenSettings"]),
        c("extensions", tr!("Extensões"), &["Ctrl+Shift+X"], &["zed::Extensions"]),
        c("theme.choose", tr!("Tema de Cores…"), &["Ctrl+K Ctrl+T"], &["theme_selector::Toggle"]),
        c("settings.json", tr!("Preferências: Abrir o settings.json"), &[], &["zed::OpenSettingsFile"]),
        c("settings.keymap", tr!("Preferências: Abrir o keymap.json"), &[], &["zed::OpenKeymap"]),
        c("settings.import_vscode", tr!("Preferências: Importar do VS Code"), &[], &[]),
        c("settings.import_zed", tr!("Preferências: Importar do Zed"), &[], &[]),
        c("edit.comment", tr!("Editar: Comentar a Linha"), &["Ctrl+slash", "Ctrl+semicolon"], &["editor::ToggleComments"]),
        c("edit.copy_down", tr!("Editar: Copiar a Linha para Baixo"), &["Shift+Alt+Down"], &["editor::DuplicateLineDown"]),
        c("edit.copy_up", tr!("Editar: Copiar a Linha para Cima"), &["Shift+Alt+Up"], &["editor::DuplicateLineUp"]),
        c("edit.move_down", tr!("Editar: Mover a Linha para Baixo"), &["Alt+Down"], &["editor::MoveLineDown"]),
        c("edit.move_up", tr!("Editar: Mover a Linha para Cima"), &["Alt+Up"], &["editor::MoveLineUp"]),
        c("edit.delete_line", tr!("Editar: Apagar a Linha"), &["Ctrl+Shift+K"], &["editor::DeleteLine"]),
        c("edit.line_below", tr!("Editar: Linha Nova Abaixo"), &["Ctrl+Return"], &["editor::NewlineBelow"]),
        c("edit.line_above", tr!("Editar: Linha Nova Acima"), &["Ctrl+Shift+Return"], &["editor::NewlineAbove"]),
        c("edit.indent", tr!("Editar: Recuar"), &["Ctrl+bracketright"], &["editor::Indent"]),
        c("edit.outdent", tr!("Editar: Desfazer o Recuo"), &["Ctrl+bracketleft"], &["editor::Outdent"]),
        c("edit.next_match", tr!("Seleção: Mais um Cursor na Próxima Ocorrência"), &["Ctrl+D"], &["editor::SelectNext"]),
        c("edit.all_matches", tr!("Seleção: Cursores em Todas as Ocorrências"), &["Ctrl+Shift+L"], &["editor::SelectAllMatches"]),
        c("edit.skip_match", tr!("Seleção: Pular para a Próxima Ocorrência"), &["Ctrl+K Ctrl+D"], &["editor::SelectNext"]),
        c("edit.expand", tr!("Seleção: Expandir a Seleção"), &["Alt+Shift+Right"], &["editor::SelectLargerSyntaxNode"]),
        c("edit.shrink", tr!("Seleção: Encolher a Seleção"), &["Alt+Shift+Left"], &["editor::SelectSmallerSyntaxNode"]),
        c("cursor.undo", tr!("Seleção: Desfazer o Último Movimento do Cursor"), &["Ctrl+U"], &["editor::UndoSelection"]),
        c("go.bracket", tr!("Ir para o Par do Colchete"), &["Ctrl+Shift+backslash", "Ctrl+Shift+bar"], &["editor::MoveToEnclosingBracket"]),
        c("edit.block_comment", tr!("Editar: Comentário de Bloco"), &["Alt+Shift+A"], &["editor::ToggleBlockComments"]),
        c("edit.join", tr!("Editar: Juntar as Linhas"), &[], &["editor::JoinLines"]),
        c("edit.sort_asc", tr!("Editar: Ordenar as Linhas (A–Z)"), &[], &["editor::SortLinesCaseInsensitive"]),
        c("edit.sort_desc", tr!("Editar: Ordenar as Linhas (Z–A)"), &[], &["editor::ReverseLines"]),
        c("edit.sort_unique", tr!("Editar: Ordenar e Tirar as Linhas Repetidas"), &[], &["editor::UniqueLinesCaseInsensitive"]),
        c("edit.upper", tr!("Editar: Maiúsculas"), &[], &["editor::ConvertToUpperCase"]),
        c("edit.lower", tr!("Editar: Minúsculas"), &[], &["editor::ConvertToLowerCase"]),
        c("edit.title", tr!("Editar: Iniciais Maiúsculas"), &[], &["editor::ConvertToTitleCase"]),
        c("edit.trim", tr!("Editar: Tirar os Espaços do Fim das Linhas"), &["Ctrl+K Ctrl+X"], &["editor::RemoveTrailingWhitespace"]),
        c("fold.fold", tr!("Dobrar a Região"), &["Ctrl+Shift+bracketleft", "Ctrl+Shift+braceleft"], &["editor::Fold"]),
        c("fold.unfold", tr!("Desdobrar a Região"), &["Ctrl+Shift+bracketright", "Ctrl+Shift+braceright"], &["editor::UnfoldLines"]),
        c("fold.toggle", tr!("Dobrar ou Desdobrar a Região"), &["Ctrl+K Ctrl+L"], &["editor::ToggleFold"]),
        c("fold.all", tr!("Dobrar Tudo"), &["Ctrl+K Ctrl+0"], &["editor::FoldAll"]),
        c("fold.level1", tr!("Dobrar o Nível 1"), &["Ctrl+K Ctrl+1"], &[]),
        c("fold.level2", tr!("Dobrar o Nível 2"), &["Ctrl+K Ctrl+2"], &[]),
        c("fold.level3", tr!("Dobrar o Nível 3"), &["Ctrl+K Ctrl+3"], &[]),
        c("fold.unfold_all", tr!("Desdobrar Tudo"), &["Ctrl+K Ctrl+J"], &["editor::UnfoldAll"]),
        c("bookmark.toggle", tr!("Marcador: Marcar ou Desmarcar a Linha"), &["Ctrl+Alt+K"], &[]),
        c("bookmark.next", tr!("Marcador: Ir para o Próximo"), &["Ctrl+Alt+L"], &[]),
        c("bookmark.prev", tr!("Marcador: Ir para o Anterior"), &["Ctrl+Alt+J"], &[]),
        c("bookmark.clear", tr!("Marcador: Tirar Todos"), &[], &[]),
        c("snippet.insert", tr!("Inserir Trecho…"), &[], &["snippets::InsertSnippet"]),
        c("snippet.configure", tr!("Configurar os Trechos da Linguagem"), &[], &["snippets::ConfigureSnippets"]),
        c("emmet.expand", tr!("Emmet: Expandir a Abreviação"), &[], &["emmet::ExpandAbbreviation"]),
        c("view.wrap", tr!("Ver: Quebrar as Linhas Longas"), &["Alt+Z", "Alt+z"], &["editor::ToggleSoftWrap"]),
        c("view.minimap", tr!("Ver: Minimapa"), &[], &["editor::ToggleMinimap"]),
        c("view.sticky", tr!("Ver: Cabeçalhos Fixos (Sticky Scroll)"), &[], &[]),
        c("view.breadcrumbs", tr!("Ver: Caminho e Blocos no Alto (Breadcrumbs)"), &[], &["breadcrumbs::Toggle"]),
        c("view.guides", tr!("Ver: Guias de Recuo"), &[], &["editor::ToggleIndentGuides"]),
        c("view.zen", tr!("Ver: Modo Zen"), &["Ctrl+K Z", "Ctrl+K z"], &["workspace::ToggleCenteredLayout"]),
        c("markdown.preview", tr!("Markdown: Abrir Prévia ao Lado"), &["Ctrl+Shift+V", "Ctrl+K V", "Ctrl+K v"], &["markdown::OpenPreviewToTheSide"]),
        c("lsp.format_selection", tr!("Formatar a Seleção"), &["Ctrl+K Ctrl+F"], &["editor::FormatSelections"]),
        c("edit.indentation", tr!("Editar: Trocar o Recuo (Espaços ou Tabulação)"), &[], &[]),
        c("edit.line_endings", tr!("Editar: Trocar o Fim de Linha (LF ou CRLF)"), &[], &[]),
        c("language.choose", tr!("Mudar a Linguagem do Arquivo…"), &[], &["language_selector::Toggle"]),
        c("lsp.complete", tr!("Sugerir (Completar o Código)"), &["Ctrl+space"], &["editor::ShowCompletions"]),
        c("lsp.signature", tr!("Mostrar a Assinatura"), &["Ctrl+Shift+space"], &["editor::ShowSignatureHelp"]),
        c("lsp.hover", tr!("Mostrar a Documentação"), &["Ctrl+K Ctrl+I"], &["editor::Hover"]),
        c("lsp.definition", tr!("Ir para a Definição"), &["F12"], &["editor::GoToDefinition"]),
        c("lsp.type_definition", tr!("Ir para a Definição do Tipo"), &[], &["editor::GoToTypeDefinition"]),
        c("lsp.implementation", tr!("Ir para as Implementações"), &["Ctrl+F12"], &["editor::GoToImplementation"]),
        c("lsp.references", tr!("Achar Todas as Referências"), &["Shift+F12", "Alt+Shift+F12"], &["editor::FindAllReferences"]),
        c("lsp.call_hierarchy", tr!("Ir: Hierarquia de Chamadas"), &["Ctrl+Alt+H", "Shift+Alt+H"], &[]),
        c("lsp.type_hierarchy", tr!("Ir: Hierarquia de Tipos"), &["Ctrl+Alt+U"], &[]),
        c("lsp.actions", tr!("Correção Rápida…"), &["Ctrl+period"], &["editor::ToggleCodeActions"]),
        c("lsp.organize_imports", tr!("Organizar os Imports"), &["Alt+Shift+O"], &["editor::OrganizeImports"]),
        c("lsp.format", tr!("Formatar o Documento"), &["Ctrl+Shift+I", "Alt+Shift+F"], &["editor::Format"]),
        c("lsp.rename", tr!("Renomear o Símbolo"), &["F2"], &["editor::Rename"]),
        c("lsp.next_problem", tr!("Ir para o Próximo Problema"), &["F8"], &["editor::GoToDiagnostic"]),
        c("lsp.prev_problem", tr!("Ir para o Problema Anterior"), &["Shift+F8"], &["editor::GoToPreviousDiagnostic"]),
        c("java.new_project", tr!("Arquivo: Novo Projeto…"), &[], &["projects::NewProject"]),
        c("java.new_class", tr!("Java: Novo Arquivo Java…"), &[], &[]),
        c("java.run", tr!("Executar: Executar"), &["F5", "Ctrl+F5"], &[]),
        c("task.spawn", tr!("Executar: Tarefa…"), &["Ctrl+Shift+R"], &["task::Spawn"]),
        c("task.rerun", tr!("Executar: Executar a Última Tarefa"), &["Ctrl+Alt+R"], &["task::Rerun"]),
        c("java.test", tr!("Executar: Testar"), &["Ctrl+Shift+F10"], &[]),
        c("java.run_configs", tr!("Executar: Configurações de Execução…"), &[], &[]),
        c("lsp.problems", tr!("Ver: Problemas"), &["Ctrl+Shift+M"], &["diagnostics::Deploy"]),
        c("lsp.restart", tr!("Reiniciar o Servidor da Linguagem"), &[], &["editor::RestartLanguageServer"]),
        c("lsp.install", tr!("Instalar o Servidor da Linguagem"), &[], &[]),
        c("lsp.servers", tr!("Servidores das Linguagens…"), &[], &[]),
        c("help", tr!("Ajuda do Glove Code"), &[], &[]),
    ]
}

/// The keymap: the defaults, then the user's `keymap.json` (by id or by the Zed name; an
/// empty or null action removes the shortcut).
pub fn keymap(user: &[(String, String)]) -> HashMap<String, &'static str> {
    let cmds = all();
    let mut map = HashMap::new();
    for c in &cmds {
        for k in c.keys {
            map.insert(canonical(k), c.id);
        }
    }
    for (combo, action) in user {
        let combo = canonical(combo);
        if action.is_empty() {
            map.remove(&combo);
            continue;
        }
        if let Some(c) = cmds.iter().find(|c| c.id == action || c.zed.contains(&action.as_str())) {
            map.insert(combo, c.id);
        }
    }
    map
}

/// A shortcut with its modifiers in the order the window gives them (Ctrl, Alt, Shift,
/// Super): "Shift+Alt+O" is "Alt+Shift+O".
pub fn canonical(combo: &str) -> String {
    // A chord: each key of it.
    if combo.contains(' ') {
        return combo.split_whitespace().map(canonical).collect::<Vec<_>>().join(" ");
    }
    let parts: Vec<&str> = combo.split('+').collect();
    if parts.len() < 2 {
        return combo.to_string();
    }
    let (mods, key) = parts.split_at(parts.len() - 1);
    let mut out: Vec<&str> = ["Ctrl", "Alt", "Shift", "Super"].into_iter().filter(|m| mods.iter().any(|x| x.eq_ignore_ascii_case(m))).collect();
    out.push(key[0]);
    out.join("+")
}

/// The first shortcut of a command, to show in the menus and in the palette.
pub fn shortcut_of(map: &HashMap<String, &'static str>, id: &str) -> String {
    let cmd = all().into_iter().find(|c| c.id == id);
    if let Some(k) = cmd.as_ref().and_then(|c| c.keys.iter().find(|k| map.get(&canonical(k)) == Some(&id))) {
        return (*k).to_string();
    }
    let mut ks: Vec<&String> = map.iter().filter(|(_, v)| **v == id).map(|(k, _)| k).collect();
    ks.sort();
    ks.first().map(|k| (*k).clone()).unwrap_or_default()
}

/// A shortcut as people read it ("Ctrl+slash" → "Ctrl+/").
pub fn pretty(combo: &str) -> String {
    combo
        .replace("backslash", "\\")
        .replace("slash", "/")
        .replace("grave", "`")
        .replace("apostrophe", "'")
        .replace("semicolon", ";")
        .replace("comma", ",")
        .replace("bracketright", "]")
        .replace("bracketleft", "[")
        .replace("equal", "=")
        .replace("minus", "-")
        .replace("ISO_Left_Tab", "Tab")
        .replace("Return", "Enter")
        .replace("Prior", "PgUp")
        .replace("Next", "PgDn")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_and_keys_are_unique() {
        let cmds = all();
        let mut ids = std::collections::HashSet::new();
        let mut keys = std::collections::HashSet::new();
        for c in &cmds {
            assert!(ids.insert(c.id), "{} twice", c.id);
            for k in c.keys {
                assert!(keys.insert(*k), "{k} twice");
            }
        }
    }

    #[test]
    fn the_user_keymap_wins() {
        let m = keymap(&[("Ctrl+Shift+O".into(), "file_finder::Toggle".into()), ("Ctrl+P".into(), String::new())]);
        assert_eq!(m.get("Ctrl+Shift+O"), Some(&"quick_open"));
        assert_eq!(m.get("Ctrl+P"), None);
        assert_eq!(shortcut_of(&m, "quick_open"), "Ctrl+E");
        assert_eq!(pretty("Ctrl+slash"), "Ctrl+/");
        // The order of the modifiers does not matter.
        assert_eq!(m.get("Alt+Shift+Down"), Some(&"edit.copy_down"));
        assert_eq!(canonical("Shift+Ctrl+K"), "Ctrl+Shift+K");
    }
}
