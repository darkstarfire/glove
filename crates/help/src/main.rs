//! Ajuda do Glove (como o Visualizador de Ajuda da era): os tópicos à
//! esquerda, com busca, e a página à direita. O texto mora aqui mesmo.

use glove_config::tr;
use glove_ui::{
    paint::{draw::*, Color},
    run, App, Menu, MenuItem, Rect, Ui, WindowOptions, SEARCH_H,
};

/// (título, texto). No texto: "# " é subtítulo e "- " é item de lista.
const PAGES: [(&str, &str); 15] = [
    ("Bem-vindo ao Glove", "O Glove é um ambiente de trabalho leve, feito para caber em computadores com pouca memória, com o jeito do Mac OS X da era do Tiger.\n# O essencial\n- A barra de menu fica no alto: à esquerda o menu do Glove (a bolinha) e os menus do app em uso; à direita o Wi-Fi, o som, a bateria, o relógio e a Busca Rápida.\n- O Dock fica embaixo: clique num ícone para abrir o app; o triângulo mostra os que estão abertos.\n- A Mesa mostra o Disco e os pendrives conectados.\n# Onde mudar as coisas\n- Abra as Preferências pelo Dock ou pelo menu do Glove. Use a busca no canto delas para achar um ajuste."),
    ("Janelas", "Cada janela tem os três botões no canto: vermelho fecha, amarelo minimiza para o Dock e verde faz o zoom.\n# Atalhos\n- Super+Q fecha a janela.\n- Super+M minimiza.\n- Super+Tab troca de app; segure o Super e aperte Tab de novo para andar na lista.\n- Super+H oculta o app; Super+Alt+H oculta os outros.\n# Exposé\n- F9 mostra todas as janelas lado a lado.\n- F10 mostra só as do app em uso.\n- F11 afasta as janelas para mostrar a Mesa.\n- Os cantos da tela podem fazer isso também: Preferências ▸ Mesa e Protetor de Tela."),
    ("O Dock", "O Dock guarda os apps que você mais usa e mostra os que estão abertos.\n# Dicas\n- Arraste um app aberto para o Dock, ou use o menu de contexto dele (clique com o botão direito) ▸ Manter no Dock.\n- Janelas minimizadas aparecem como miniaturas à direita.\n- A Lixeira fica na ponta direita; clique para ver o que está nela.\n- Tamanho, ampliação, posição e ocultar sozinho: Preferências ▸ Dock."),
    ("Arquivos", "O Arquivos mostra suas pastas como ícones, lista ou colunas.\n# Coisas que dá para fazer\n- Arraste para mover; segure Ctrl ao soltar para copiar.\n- Ctrl+C e Ctrl+V copiam e colam; Ctrl+X recorta.\n- Ctrl+Backspace manda para a Lixeira; Devolver traz de volta.\n- Clique com o botão direito para o menu: Obter Informações, Duplicar, Criar Atalho, Compactar.\n- A busca da barra cria uma pasta de resultados; Salvar a guarda na barra lateral.\n- Clique duplo num .zip expande o arquivo ao lado dele."),
    ("Busca Rápida", "Aperte Super+espaço (ou clique na lupa no canto da barra de menu) e comece a digitar. A Busca Rápida abre apps e arquivos, faz contas e dá comandos ao sistema, tudo pelo teclado.\n# As três teclas\n- Enter faz a ação principal do resultado escolhido (abrir, colar, calcular).\n- Ctrl+Enter faz a segunda ação (por exemplo, mostrar o arquivo no Arquivos).\n- Ctrl+K mostra todas as ações do resultado; digite para filtrar a lista.\n- As setas escolhem o resultado; Esc volta ou fecha. A faixa de baixo do painel sempre mostra as teclas que valem naquele momento.\n# O que dá para digitar\n- O nome de um app, de um painel das Preferências ou de um arquivo. Nos arquivos, as palavras valem em qualquer ordem: “fatura março” acha “março-fatura.pdf”.\n- Uma conta: “1250*1,1” ou “(3+4)/2”. Enter copia o resultado.\n- Uma conversão: “10 km em m”, “5 pol em cm”.\n- Uma ação do sistema pelo nome: bloquear, dormir, volume, esvaziar o Lixo, claro, escuro.\n- Arrumar a janela em uso: “metade esquerda”, “terço”, “maximizar”, “centralizar” (veja o tópico Arrumar janelas).\n# Telas da Busca\n- Buscar Arquivos: os arquivos recentes e a busca só em arquivos. Ctrl+P troca o tipo (imagens, documentos…) e Ctrl+Y mostra o arquivo sem abrir.\n- Histórico da Área de Transferência: veja o tópico Área de transferência.\n- Emoji e Símbolos, Buscar Trechos e Criar Trecho: veja o tópico Emoji e trechos de texto.\n# Do seu jeito\n- Em Preferências ▸ Busca Rápida você escolhe o que aparece nos resultados e as pastas que a busca não olha.\n- Atalhos Web: um nome e um endereço com {texto}. Digite o nome e o que quer procurar para abrir o site já na busca.\n- Comandos: um nome para um comando seu. Ele só roda quando você o escolhe, e nunca como administrador.\n- Pelo Ctrl+K dá para marcar um resultado como favorito (ele aparece antes de digitar) e dar a ele um apelido curto."),
    ("Área de transferência", "O Glove guarda o que você copia (texto, links, imagens, arquivos) para colar de novo depois.\n# Abrir\n- Shift+Super+V abre o histórico. Com a Busca Rápida aberta e vazia, Tab também.\n- Digite para procurar pelo que foi copiado; Ctrl+P mostra só um tipo (texto, links, imagens, arquivos).\n# Usar\n- Enter cola o item no app em uso. Ctrl+Enter só copia.\n- Ctrl+K mostra o resto: Colar como Texto Puro (sem a formatação), Fixar, Apagar e Apagar Tudo.\n- Os itens fixados ficam no alto, não vencem e não saem com Apagar Tudo. Os dez primeiros colam com Ctrl+1 até Ctrl+0.\n# Colar em sequência\n- Copie várias coisas seguidas e cole uma por vez, na ordem em que foram copiadas. O atalho vem sem tecla: escolha uma em Preferências ▸ Teclado ▸ Atalhos de Teclado (“Colar em Sequência”).\n# Privacidade\n- O que os gerenciadores de senhas copiam não entra no histórico.\n- Em Preferências ▸ Busca Rápida ▸ Área de Transferência você escolhe por quanto tempo guardar e os apps cujas cópias ficam de fora.\n- O histórico fica só no seu computador, numa pasta que só você lê."),
    ("Emoji e trechos de texto", "# Emoji e símbolos\n- Ctrl+Super+espaço abre a grade de emoji (ou digite “emoji” na Busca Rápida).\n- Digite o nome em português ou em inglês: “foguete”, “coração”, “bandeira”, “seta”. Os que você mais usa aparecem primeiro.\n- As setas andam pela grade; Enter cola o emoji no app em uso e Ctrl+Enter só copia. O clique do mouse também cola.\n- Ctrl+K num emoji de pessoa ou de mão mostra os tons de pele.\n# Trechos de texto\n- Um trecho é um texto que você usa sempre (uma assinatura, um endereço, uma resposta pronta), guardado com um nome.\n- Para colar: abra a Busca Rápida, digite “trechos”, escolha Buscar Trechos e depois o trecho. Enter cola no app em uso.\n- Para criar a partir do que está copiado: copie o texto, abra a Busca Rápida, escolha Criar Trecho e dê um nome.\n- Para criar, mudar e remover: Preferências ▸ Busca Rápida ▸ Trechos. A palavra-chave é um nome curto para achar o trecho mais depressa.\n# Partes que mudam sozinhas\n- No texto do trecho, {data} vira a data de hoje, {hora} vira a hora e {area} vira o que estiver copiado.\n- Exemplo: “Atenciosamente, Maria - {data}”."),
    ("Arrumar janelas", "A janela em uso pode ir para um lugar exato da tela sem arrastar: metade, um quarto, um terço, tela cheia, centro. Ela desliza até lá.\n# Pelo teclado\n- Super+← põe a janela na metade esquerda; Super+→ na metade direita.\n- Super+↓ devolve a janela ao lugar e ao tamanho de antes.\n# Pela Busca Rápida\n- Aperte Super+espaço e digite o lugar: “metade de cima”, “quarto”, “terço”, “dois terços”, “maximizar”, “quase maximizar”, “centralizar”, “maior”, “menor”, “próximo monitor”, “restaurar”.\n# Mais atalhos e ajustes\n- Todos os comandos podem ganhar uma tecla em Preferências ▸ Teclado ▸ Atalhos de Teclado (grupos Arrumar janelas e Tamanho e monitor da janela).\n- Em Preferências ▸ Busca Rápida ▸ Janelas: a folga entre as janelas e as bordas, e a alternância — repetir o comando da metade passa para um terço e depois para dois terços.\n- O botão verde da janela continua fazendo o zoom.\n- Com Reduzir efeitos ligado, a janela muda de lugar sem deslizar."),
    ("Atalhos de teclado", "Os atalhos principais (todos podem ser mudados em Preferências ▸ Teclado ▸ Atalhos de Teclado):\n- Super+Enter abre o Terminal.\n- Super+vírgula abre as Preferências.\n- Super+espaço abre a Busca Rápida.\n- Shift+Super+V abre o histórico da área de transferência.\n- Ctrl+Super+espaço abre Emoji e Símbolos.\n- Super+← e Super+→ põem a janela numa metade da tela; Super+↓ a devolve ao lugar.\n- Super+L bloqueia a tela.\n- Ctrl+Alt+Esc abre Forçar Encerrar.\n- Super+Shift+3 captura a tela; Super+Shift+4 captura uma área (a tecla Print também).\n- Super+Alt+espaço troca o layout do teclado.\n- Super+Alt+8 liga o zoom; Ctrl+Super+Alt+8 inverte as cores."),
    ("Correio", "O Correio lê e envia e-mails pela sua conta (IMAP e SMTP, com conexão segura).\n# Começar\n- Na primeira vez, a janela Contas de Correio pede nome, e-mail e senha; os servidores dos provedores comuns (Gmail, Outlook, Yahoo, UOL, Terra) são preenchidos sozinhos.\n- No Gmail, no Yahoo e no iCloud, use uma senha de app: veja o tópico Correio: contas e senha de app.\n# No dia a dia\n- Receber (Ctrl+Shift+N) busca mensagens novas; o Correio também confere sozinho a cada 5 minutos.\n- Responder (Ctrl+R), Responder a Todos (Ctrl+Shift+R) e Encaminhar (Ctrl+Shift+F) abrem uma janela de escrever; Enviar é Ctrl+Shift+D.\n- Apagar (Delete) manda a mensagem para o Lixo; os anexos têm o botão Salvar, que guarda na pasta Downloads.\n- As mensagens já abertas ficam guardadas no computador e podem ser lidas sem rede."),
    ("Correio: contas e senha de app", "Para entrar na sua caixa de e-mail, o Correio precisa do endereço, da senha e dos servidores de entrada (IMAP) e de saída (SMTP). Nos provedores conhecidos, os servidores são preenchidos sozinhos quando você digita o e-mail.\n# Adicionar uma conta\n- Abra Correio ▸ Contas… (Ctrl+vírgula) e clique em Nova Conta.\n- Digite o nome, o e-mail e a senha, confira os servidores e clique em Salvar: o Correio testa a entrada antes de guardar a conta.\n- Se o teste falhar e você tiver certeza dos dados, Salvar Mesmo Assim guarda a conta do mesmo jeito.\n# O que é a senha de app\n- Gmail, Yahoo e iCloud não aceitam a senha normal da conta em apps como o Correio. No lugar dela vai uma senha de app: uma senha de 16 letras feita só para este app, que pode ser apagada quando você quiser sem mudar a senha da conta.\n- Para criar uma senha de app, a conta precisa estar com a verificação em duas etapas ligada.\n- O Google mostra a senha em grupos (abcd efgh ijkl mnop). Pode colar com os espaços: o Correio tira sozinho.\n- Quando um desses provedores recusa a entrada, a janela Contas de Correio mostra o botão Criar Senha de App…, que abre a página certa no navegador.\n# Gmail\n- Ligue a verificação em duas etapas em myaccount.google.com ▸ Segurança.\n- Crie a senha de app em myaccount.google.com/apppasswords (dê um nome qualquer, como Glove).\n- No Correio, use o e-mail completo no campo Usuário e a senha de app no campo Senha. Servidores: imap.gmail.com, porta 993, e smtp.gmail.com, porta 465.\n# Yahoo\n- Em login.yahoo.com ▸ Segurança da conta ▸ Gerar senha de app. Servidores: imap.mail.yahoo.com (993) e smtp.mail.yahoo.com (465).\n# iCloud\n- Em account.apple.com ▸ Entrar e Segurança ▸ Senhas de App. O usuário é o seu e-mail do iCloud. Servidores: imap.mail.me.com (993) e smtp.mail.me.com (587).\n# Outlook e Hotmail\n- Nas contas pessoais, a Microsoft passou a exigir a entrada pela página dela, e o Correio ainda não faz esse tipo de entrada: essas contas podem não funcionar.\n# Se não entrar\n- Usuário ou senha recusados: confira o e-mail completo no campo Usuário e, nos provedores acima, use a senha de app, não a da conta.\n- Não deu para conectar: confira a internet, o nome do servidor e a porta (993 para a entrada; 465 ou 587 para a saída).\n- A senha fica guardada só para você, em ~/.config/glove/mail.toml."),
    ("Capturas de tela", "As capturas vão para a sua pasta Imagens e já ficam copiadas (é só colar com Ctrl+V).\n# Jeitos de capturar\n- Super+Shift+3 (ou Print): a tela inteira.\n- Super+Shift+4 (ou Shift+Print): arraste para escolher a área, em qualquer monitor; Esc cancela.\n- Depois da captura, a miniatura aparece no canto de baixo à direita por alguns segundos: clique para abrir no Visualizador e desenhar, ou arraste para uma janela (um chat, o Arquivos, a mesa).\n- O app Captura deixa escolher a tela inteira, uma área e um atraso de alguns segundos, e abre a foto no Visualizador."),
    ("Som, rede e energia", "Os ícones da barra de menu dão acesso rápido:\n- O alto-falante mostra o controle de volume; as teclas de volume do teclado também funcionam.\n- O leque do Wi-Fi lista as redes; as que pedem senha abrem as Preferências pedindo a senha.\n- A bateria mostra a carga e quanto tempo falta.\n# Mais ajustes\n- Preferências ▸ Som, Rede e Economizador de Energia."),
    ("Sair, bloquear e desligar", "Pelo menu do Glove (a luva no canto):\n- Bloquear Tela pede a sua senha para voltar.\n- Repouso deixa o computador dormindo.\n- Reiniciar, Desligar e Encerrar Sessão pedem confirmação e fecham os apps antes; um app com documento não salvo pode cancelar o encerramento."),
    ("Problemas comuns", "# Um app parou de responder\n- O cursor vira o disco girando sobre ele. Use Forçar Encerrar (Ctrl+Alt+Esc) para fechá-lo.\n# Sem som\n- Veja se o som não está mudo no ícone da barra e em Preferências ▸ Som ▸ Saída.\n# Sem rede\n- Abra Preferências ▸ Rede e veja a luz de cada interface; Wi-Fi desligado aparece em vermelho.\n# Ver o que aconteceu\n- O app Registros mostra o registro da sessão do Glove e do sistema."),
];

/// Quebra o texto em linhas que caibam em `max` (palavra por palavra).
fn wrap(ui: &Ui, text: &str, px: f32, bold: bool, max: f32) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    for word in text.split(' ') {
        let try_line = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if ui.text_width(&try_line, px, bold) > max && !line.is_empty() {
            out.push(std::mem::take(&mut line));
            line = word.to_string();
        } else {
            line = try_line;
        }
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

struct Ajuda {
    page: Option<usize>,
    query: String,
    scroll: f32,
}

impl App for Ajuda {
    fn ui(&mut self, ui: &mut Ui) {
        let (w, h) = (ui.c.w, ui.c.h);
        if ui.keys().iter().any(|k| k.combo == "Ctrl+W") || ui.menu_actions().iter().any(|a| a == "close") {
            ui.close = true;
        }
        // Barra com a busca.
        let bar = 40.0;
        ui.c.fill_rect(0.0, 0.0, w, bar, &vgrad(0.0, bar, &[(0.0, rgba(236, 236, 238, 255)), (1.0, rgba(206, 206, 210, 255))]));
        ui.c.hline(0.0, bar - 1.0, w, rgba(140, 140, 146, 255));
        ui.fonts.draw(ui.c, tr!("Ajuda do Glove"), 14.0, bar / 2.0 + 5.0, 13.0, true, rgba(30, 30, 34, 255));
        ui.search_field_in(Rect::new(w - 230.0, (bar - SEARCH_H) / 2.0, 216.0, SEARCH_H), &mut self.query, tr!("Buscar na ajuda"));
        // Tópicos (só os que têm as palavras da busca).
        let q = self.query.trim().to_lowercase();
        let found: Vec<usize> = (0..PAGES.len()).filter(|i| q.is_empty() || q.split_whitespace().all(|w| tr(PAGES[*i].0).to_lowercase().contains(w) || tr(PAGES[*i].1).to_lowercase().contains(w))).collect();
        let names: Vec<String> = found.iter().map(|i| tr(PAGES[*i].0).to_string()).collect();
        let mut sel = self.page.and_then(|p| found.iter().position(|i| *i == p));
        ui.area(Rect::new(8.0, bar + 8.0, 190.0, h - bar - 16.0), |ui| {
            ui.list(&mut sel, &names, 190.0, h - bar - 16.0);
        });
        if let Some(i) = sel.and_then(|s| found.get(s)) {
            if self.page != Some(*i) {
                self.page = Some(*i);
                self.scroll = 0.0;
            }
        }
        // A página.
        let r = Rect::new(206.0, bar + 8.0, w - 214.0, h - bar - 16.0);
        ui.c.fill_rect(r.x, r.y, r.w, r.h, &solid(Color::WHITE));
        ui.c.stroke(rrect(r.x - 0.5, r.y - 0.5, r.w + 1.0, r.h + 1.0, 0.0), &solid(rgba(150, 150, 156, 255)), 1.0);
        let Some(p) = self.page.filter(|p| found.contains(p)).or_else(|| found.first().copied()) else {
            ui.fonts.draw(ui.c, tr!("Nada encontrado para essa busca."), r.x + 20.0, r.y + 30.0, 12.0, false, rgba(130, 130, 136, 255));
            return;
        };
        let (title, body) = (tr(PAGES[p].0), tr(PAGES[p].1));
        let max = r.w - 50.0;
        let mut lines: Vec<(String, f32, bool, f32)> = vec![(title.to_string(), 18.0, true, 0.0)];
        for para in body.split('\n') {
            if let Some(h2) = para.strip_prefix("# ") {
                lines.push((String::new(), 6.0, false, 0.0));
                lines.push((h2.to_string(), 14.0, true, 0.0));
            } else if let Some(item) = para.strip_prefix("- ") {
                for (k, l) in wrap(ui, item, 12.0, false, max - 16.0).into_iter().enumerate() {
                    lines.push((if k == 0 { format!("•  {l}") } else { format!("    {l}") }, 12.0, false, 6.0));
                }
            } else {
                lines.extend(wrap(ui, para, 12.0, false, max).into_iter().map(|l| (l, 12.0, false, 0.0)));
            }
        }
        let total: f32 = lines.iter().map(|l| l.1 * 1.6).sum::<f32>() + 30.0;
        self.scroll = (self.scroll - ui.scroll_in(r)).clamp(0.0, (total - r.h).max(0.0));
        let mut y = r.y + 30.0 - self.scroll;
        for (t, px, bold, indent) in lines {
            if y > r.y + 10.0 && y < r.y + r.h {
                // Headings in navy on the light page; in the dark theme a light blue (the
                // navy is too saturated for the automatic lightening and stayed dark).
                let heading = if ui.theme.dark { rgba(128, 178, 255, 255) } else { rgba(20, 40, 90, 255) };
                let ink = if bold { heading } else { rgba(30, 30, 34, 255) };
                ui.fonts.draw(ui.c, &t, r.x + 22.0 + indent, y, px, bold, ink);
            }
            y += px * 1.6;
        }
    }

    fn menus(&self) -> Vec<Menu> {
        vec![Menu::new(tr!("Arquivo"), vec![MenuItem::new("close", tr!("Fechar"), "Ctrl+W")])]
    }
}

pub fn main() {
    // "glove-help tópico" abre direto num tópico (pela primeira palavra do título).
    let want = std::env::args().nth(1).map(|a| a.to_lowercase());
    let page = want.and_then(|w| PAGES.iter().position(|(t, _)| t.to_lowercase().contains(&w))).or(Some(0));
    let opts = WindowOptions { title: tr!("Ajuda").into(), app_id: "glove.Help".into(), size: (760, 500), fixed: false, min_size: None };
    if let Err(e) = run(opts, Ajuda { page, query: String::new(), scroll: 0.0 }) {
        eprintln!("glove-help: {e}");
    }
}
