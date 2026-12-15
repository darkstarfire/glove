# Correio
O Correio lê e envia e-mails pela sua conta (IMAP para ler e SMTP para enviar, com conexão segura). Abra pelo ícone Correio do Dock ou pela Busca Rápida (Super+espaço).
## A janela
- À esquerda ficam as contas e as caixas de cada uma: Entrada, Enviados, Rascunhos, Lixo Eletrônico, Lixo e as outras pastas do servidor.
- No meio fica a lista de mensagens, com as colunas De, Assunto e Data. A bolinha marca a mensagem não lida, a bandeira a marcada, a seta a já respondida e o clipe a que tem anexo.
- A mensagem escolhida aparece embaixo da lista. O menu Visualizar muda isso: Mensagem Embaixo da Lista, Mensagem ao Lado da Lista ou Mensagem numa Janela Separada. Arraste a divisória para dar mais espaço à lista ou à mensagem.
- O campo Buscar, no alto, mostra só as mensagens com o texto no assunto, no remetente ou no destinatário.
- O rodapé mostra o que o Correio está fazendo e os avisos de erro.
## Começar: a conta
- Na primeira vez, a janela Contas de Correio pede o nome completo, o e-mail e a senha. Os servidores dos provedores comuns (Gmail, Outlook, Yahoo, UOL, Terra) são preenchidos sozinhos quando você digita o e-mail.
- Para adicionar outra conta depois: Arquivo ▸ Contas… (Ctrl+vírgula) e Nova Conta…
- Confira Entrada (IMAP), Saída (SMTP), Usuário e Senha e clique em Salvar: o Correio testa a entrada antes de guardar a conta.
- Se o teste falhar e você tiver certeza dos dados, Salvar Mesmo Assim guarda a conta do mesmo jeito.
- Remover tira a conta deste computador. As mensagens continuam no servidor; só a cópia local e os ajustes saem.
## Senha de app (Gmail, Yahoo e iCloud)
- Gmail, Yahoo e iCloud não aceitam a senha normal da conta em apps como o Correio. No lugar dela vai uma senha de app: uma senha de 16 letras feita só para este app, que pode ser apagada quando você quiser sem mudar a senha da conta.
- Para criar uma senha de app, a conta precisa estar com a verificação em duas etapas ligada.
- O Google mostra a senha em grupos (abcd efgh ijkl mnop). Pode colar com os espaços: o Correio tira sozinho.
- Quando um desses provedores recusa a entrada, a janela Contas de Correio mostra o botão Criar Senha de App…, que abre a página certa no navegador.
- Gmail: ligue a verificação em duas etapas em myaccount.google.com ▸ Segurança e crie a senha em myaccount.google.com/apppasswords (dê um nome qualquer, como Glove). Use o e-mail completo no campo Usuário. Servidores: imap.gmail.com, porta 993, e smtp.gmail.com, porta 465.
- Yahoo: em login.yahoo.com ▸ Segurança da conta ▸ Gerar senha de app. Servidores: imap.mail.yahoo.com (993) e smtp.mail.yahoo.com (465).
- iCloud: em account.apple.com ▸ Entrar e Segurança ▸ Senhas de App. O usuário é o seu e-mail do iCloud. Servidores: imap.mail.me.com (993) e smtp.mail.me.com (587).
## Ler
- Clique numa mensagem para ler. As setas ↑ e ↓ passam para a anterior e a próxima.
- Clique duplo, Enter ou Ctrl+O abrem a mensagem numa janela separada.
- As imagens de fora vêm bloqueadas, para o remetente não saber que você abriu a mensagem. Carregar Imagens mostra as daquela mensagem.
- Os anexos têm o botão Salvar, que guarda o arquivo na pasta Downloads.
- Receber (Ctrl+Shift+N) busca mensagens novas; o Correio também confere sozinho a cada 5 minutos.
- As mensagens já abertas ficam guardadas no computador e podem ser lidas sem rede.
- Delete ou Backspace manda a mensagem escolhida para o Lixo.
## Escrever
- Nova Mensagem (Ctrl+N), Responder (Ctrl+R), Responder a Todos (Ctrl+Shift+R) e Encaminhar (Ctrl+Shift+F) abrem uma janela de escrever, com Para:, Cc: e Assunto.
- Anexar Arquivo… (Ctrl+Shift+A) junta um arquivo de até 25 MB.
- Enviar é Ctrl+Shift+D (ou Ctrl+Enter).
- Ao fechar a janela com texto escrito, o Correio pergunta se pode descartar a mensagem.
## Atalhos
- Ctrl+N: Nova Mensagem.
- Ctrl+Shift+A: Anexar Arquivo…
- Ctrl+Shift+D ou Ctrl+Enter: Enviar.
- Ctrl+vírgula: Contas…
- Ctrl+P: Imprimir…
- Ctrl+W: Fechar Janela.
- Ctrl+O ou Enter: Abrir numa Janela Separada.
- Ctrl+Shift+N: Receber Mensagens.
- Ctrl+R: Responder.
- Ctrl+Shift+R: Responder a Todos.
- Ctrl+Shift+F: Encaminhar.
- Ctrl+Shift+U: Marcar como Lida/Não Lida.
- Ctrl+Shift+L: Marcar com Bandeira.
- Delete ou Backspace: Apagar.
- ↑ e ↓: mensagem anterior e próxima.
## Ajustes
- As contas ficam em Arquivo ▸ Contas… (Ctrl+vírgula).
- O jeito de mostrar a mensagem fica no menu Visualizar e é lembrado, junto com a posição da divisória.
- A senha fica guardada só para você, em ~/.config/glove/mail.toml.
- O menu Ajuda abre a Ajuda do Correio e o tópico Contas e Senha de App.
## Limites e problemas
- Outlook e Hotmail: nas contas pessoais, a Microsoft passou a exigir a entrada pela página dela, e o Correio ainda não faz esse tipo de entrada: essas contas podem não funcionar.
- Usuário ou senha recusados: confira o e-mail completo no campo Usuário e, no Gmail, no Yahoo e no iCloud, use a senha de app, não a da conta.
- Não deu para conectar: confira a internet, o nome do servidor e a porta (993 para a entrada; 465 ou 587 para a saída).
