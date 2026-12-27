# Delta for glove-packages

## ADDED Requirements

### Requirement: Package metadata and trust

O Glove Packages MUST definir origem, versão, dependências, integridade e política de confiança dos pacotes.

#### Scenario: Expected behavior

Um pacote sem origem ou integridade verificável MUST NOT ser tratado como confiável.

### Requirement: Transactional operations

Operações de instalação/atualização MUST detectar conflitos e falhas e documentar o estado resultante.

#### Scenario: Expected behavior

Quando uma transação falhar, o sistema MUST evitar declarar a atualização como concluída.

### Requirement: Compatibility

A solução MUST coexistir com APT/dpkg e Flatpak enquanto forem dependências do produto.

#### Scenario: Expected behavior

A remoção de um gerenciador existente exige migração, equivalência funcional e plano de rollback aprovados.

