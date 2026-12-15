# Instalar o Glove OS
O instalador copia o Glove OS do pendrive para o disco do computador. Ele funciona no Glove OS ao vivo, que é o sistema rodando direto do pendrive ou DVD da ISO.
## Abrir
- Ligue o computador pelo pendrive do Glove OS. O Glove ao vivo entra sozinho e abre Instalar o Glove OS.
- Dá para usar o Glove ao vivo antes de instalar e abrir o instalador depois, pela Busca Rápida (Super+espaço).
- Num Glove já instalado, o instalador só mostra o aviso “O instalador funciona só no Glove OS ao vivo.”
## Os passos
Continuar avança e Voltar retorna; nada é mexido no disco antes do último passo.
- Introdução: o que vai acontecer. Faça uma cópia dos seus arquivos antes: se você escolher apagar um disco, tudo o que está nele será perdido.
- Idioma e Teclado: o idioma do sistema e o tipo do teclado, com um campo para testar as teclas.
- Fuso Horário: use Procurar cidade e escolha a cidade mais perto de você.
- Disco: onde instalar (veja abaixo).
- Conta: Nome completo, Nome de usuário, Senha, Confirme a senha e Nome do computador. Essa é a sua conta de administrador.
- Aparência: o visual do sistema inteiro. Vale também para a tela de login, a abertura e o desligamento do sistema, o bloqueio e a saída, como ao trocar nas Preferências. Os visuais Moderno trazem o efeito Lâmpada Mágica ao minimizar. Dá para mudar depois nas Preferências.
- Resumo: confira tudo, marque “Entendi. Pode instalar.” e clique em Instalar.
## Onde instalar
- Apagar o disco inteiro e instalar o Glove OS: o aviso mostra qual disco será apagado. Tudo o que está nele se perde.
- Instalar ao lado do sistema atual: usa o espaço livre do disco e mantém o outro sistema (o Windows, por exemplo). É preciso que o computador inicie por UEFI, que o disco tenha uma partição EFI e 20 GB livres.
- Instalar numa partição escolhida (só ela é apagada): o resto do disco fica como está. É preciso UEFI, uma partição EFI no disco e uma partição de 20 GB ou mais.
- A página mostra o que o disco tem hoje e se o computador inicia por UEFI ou pelo modo BIOS (legado).
- Para abrir espaço livre, clique em Preparar o disco com o Discos…: no Discos, escolha a partição que vai diminuir e use Redimensionar… Quando você fechar o Discos, a lista de discos do instalador se atualiza sozinha.
## A instalação
- O instalador mostra cada etapa (Preparando o disco, Copiando o sistema, Configurando o sistema, Instalando o carregador de boot) e o registro do que está fazendo. Leva alguns minutos.
- No fim aparece “O Glove OS foi instalado. Tire o pendrive e reinicie.” Clique em Reiniciar.
- O sistema instalado já vem com o idioma, o teclado, o fuso, a conta e a aparência escolhidos.
- Se algo falhar, o instalador para, diz qual etapa falhou e mostra o registro. Nada mais é alterado depois do erro.
## Regras dos campos
- A senha precisa de pelo menos 4 caracteres, e as duas senhas têm de ser iguais.
- O nome de usuário usa só letras minúsculas, números, - e _, começando por letra.
- O nome do computador usa só letras sem acento, números e -.
## Limites
- É preciso um disco de pelo menos 8 GB, sem contar o pendrive do Glove OS ao vivo.
- O instalador não tem menus nem atalhos próprios.
- Para ver todas as páginas sem mexer em nada, em qualquer sistema, abra pelo Terminal com glove-installer --dry-run: a janela mostra SIMULAÇÃO e nenhum comando é executado.
- Para gravar a ISO num pendrive, veja o tópico Discos (Criar um disco inicializável).
