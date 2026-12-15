# Segurança

Protege o computador quando você se afasta e controla o firewall, que barra as conexões vindas de fora. Abra em Preferências ▸ Segurança.

## Senha e inatividade

- “Pedir a senha ao sair do repouso ou do protetor de tela” exige a sua senha para voltar a usar o computador. Vem ligado.
- “Encerrar a sessão depois de um tempo sem uso” sai da sua conta sozinho quando o computador fica parado. Vem desligado; ao ligar, começa em 1 hora.
- “Depois de:” aparece com a opção acima ligada e define o tempo sem uso, de 1 minuto a 3 horas. Levar o controle até “Nunca” desliga a opção.

Antes de sair, aparece o aviso com a contagem (mexer no mouse cancela).

Estas opções valem na hora e não pedem senha.

## Firewall

O painel mostra o estado do firewall do sistema (ufw):

- “Ligado: as conexões que chegam de fora são bloqueadas (as que você abre passam).”
- “Desligado: o computador aceita conexões de fora.”

O botão muda conforme o estado:

- “Ligar o firewall” liga a proteção.
- “Desligar o firewall” desliga a proteção.

Ligar ou desligar o firewall pede a senha de administrador. Só uma conta de administrador pode mudar o firewall.

Se o firewall não estiver instalado, o painel avisa e mostra o comando para instalar pelo Terminal: sudo apt install ufw
