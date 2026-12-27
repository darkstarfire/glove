# Design: Criar o Glove Packages


## Estratégia

Começar como camada de integração ou frontend sobre APT/dpkg e Flatpak se isso resolver a necessidade. Um formato de pacote próprio só deve ser criado se houver requisito concreto que os formatos atuais não atendam.

## Requisitos de projeto

- Metadados determinísticos e versionados.
- Repositórios autenticados e metadados assinados.
- Verificação de hash e origem.
- Resolução de dependências e conflitos.
- Transações observáveis, logs e tratamento de interrupção.
- Política de downgrade/rollback.
- Integração com atualização do sistema e geração da ISO.
- Separação entre pacotes do sistema, aplicativos isolados e conteúdo de usuário.

## Segurança

Não executar scripts de pacote sem modelo de confiança e isolamento apropriado. Não aceitar downgrade silencioso. Não armazenar chaves privadas de assinatura no cliente. Testar repositórios adulterados, metadados expirados e falhas de rede.

## Não objetivos

- Não remover APT/dpkg ou Flatpak nesta change.
- Não inventar formato incompatível por preferência estética.
- Não implementar loja gráfica como parte obrigatória do gerenciador.
