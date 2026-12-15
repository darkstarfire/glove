# Senha de administrador
Algumas ações mexem no sistema inteiro e não só na sua conta: instalar e atualizar programas, formatar um disco, mudar a tela de login, ligar o firewall. Antes delas o Glove pede uma senha.
## A janela Autenticação
- O título é “Autenticação necessária”. Logo abaixo vem o que está para ser feito, escrito pelo programa que pediu.
- “Digite a senha de … para continuar.” diz de quem é a senha pedida: a de uma conta de administrador.
- Digite em “Senha:” e clique em “Autenticar” (ou aperte Enter). “Cancelar” desiste: a ação não acontece.
- Enquanto a senha é conferida aparece “Conferindo…”. Senha errada: “Senha incorreta. Tente de novo.”.
## Quem pede
- Os apps do Glove que precisam de permissão de administrador, como a Atualização de Software, a Central de Apps e o Discos.
- Painéis das Preferências: Telas do Sistema (tela de login e abertura do sistema) e Segurança (firewall), entre outros.
- Programas de outros sistemas que pedem permissão pelo serviço padrão do Linux (polkit), como o Flatpak e os utilitários de disco.
## A mesma janela para outras senhas
- Ela também serve de formulário quando é preciso digitar a senha de uma rede Wi-Fi, ou trocar a senha da conta ou do chaveiro. Na troca, a senha nova e a confirmação precisam ser iguais.
## Segurança
- A senha é conferida pelo próprio sistema. O Glove não guarda a senha: usa só o que foi digitado na janela, naquele momento.
- Leia o texto da janela antes de digitar. Se você não pediu nada que precise de administrador, clique em “Cancelar”.
## Se não funcionar
- Só uma conta de administrador pode autorizar. As contas ficam em Preferências ▸ Contas.
- “O ajudante do polkit (polkit-agent-helper-1) não está instalado.” quer dizer que falta uma peça do sistema que confere a senha.
