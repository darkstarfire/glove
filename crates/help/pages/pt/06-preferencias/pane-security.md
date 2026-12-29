# Segurança

Muda a senha, cadastra as impressões digitais, protege o computador quando você se afasta e controla o firewall, que barra as conexões vindas de fora. Abra em Preferências ▸ Segurança.

## Senha

“Mudar Senha…” troca a senha desta conta: pede a atual e a nova, duas vezes. A senha vale para entrar, desbloquear a tela e como administrador. Numa conta sem senha, o botão é “Criar Senha…” e não pede a atual.

## Impressão Digital

Aparece quando o computador tem um leitor de impressão digital. O desenho das mãos mostra em verde os dedos cadastrados.

- “Adicionar Dedo…” abre o cadastro. Clique na ponta do dedo que você quer usar, clique em “Continuar” e confirme a senha da conta. Depois encoste e levante o dedo quantas vezes a janela pedir: o desenho da digital vai ganhando cor, e fica verde quando o dedo está cadastrado. Se uma leitura não servir, a janela diz o que fazer.
- “Adicionar Outro Dedo”, no fim do cadastro, começa outro. Vale a pena ter mais de um, para quando um dedo estiver molhado ou machucado.
- “Testar Impressão Digital…” abre uma janela que diz se o dedo foi reconhecido. É só um teste: nada é desbloqueado.
- “Remover” tira o dedo escolhido na lista.

A conta precisa ter uma senha para cadastrar um dedo. As imagens dos dedos não passam pelo Glove: quem guarda e compara as digitais é o serviço do sistema (fprintd), neste computador.

Os leitores Goodix de alguns ThinkPads (27c6:55b4) usam um driver feito pela comunidade. A ISO do Glove OS já o instala nesses computadores; nos outros casos, use “Instalar o Driver…”. Se o leitor já foi usado no Windows, aparece “Preparar o Leitor…”: ele grava a chave do driver e apaga para sempre o pareamento com o Windows, onde a impressão digital para de funcionar.

## Entrar e desbloquear com o dedo

Com um dedo cadastrado, a tela de login (depois de escolher o seu nome) e a tela de bloqueio mostram o desenho de uma digital no lugar da senha: encoste o dedo no leitor para entrar.

- “Usar a senha” mostra o campo da senha. Começar a digitar também. “Usar a impressão digital” volta ao desenho.
- Depois de três dedos errados no login, ou cinco no bloqueio, só a senha entra.
- Se o leitor falhar ou for desligado, a tela pede a senha.
- Depois de uns minutos sem ninguém, o leitor passa a ligar e desligar, para não esquentar. Encoste o dedo e espere um instante.
- Depois de entrar com o dedo, o chaveiro pede a senha na primeira vez que um programa precisar dele: a digital não serve para abri-lo.

As janelas que pedem a senha para mudar o sistema (nas Preferências, na Central de Apps, no Arquivos e nos programas do sistema) também aceitam o dedo, com o botão “Usar a senha” ao lado. O desenho ganha cor enquanto o leitor lê, e fica verde quando o dedo é reconhecido. Cadastrar ou remover um dedo pede sempre a senha.

No Terminal, o sudo aceita os dois na mesma linha: encoste o dedo, ou digite a senha e aperte Enter. Só Enter vai para a pergunta de sempre, e Ctrl+C desiste. Depois de três dedos errados ou de um minuto, só a senha. Por SSH, e nos scripts que usam sudo -S ou sudo -n, nada muda.

Remover todos os dedos devolve as telas como eram.

Se o serviço não estiver instalado, o botão “Instalar…” o instala. Se o painel disser que falta o driver do leitor, o sistema ainda não sabe usar esse modelo.

## Bloqueio e inatividade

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
