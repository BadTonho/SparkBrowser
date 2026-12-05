# Senhas e preenchimento automático: trabalho de segurança restante

[English](../../en/roadmap/password-autofill-security.md)

Anotado em 2026-12-04, com a 0.2.0 em desenvolvimento, depois de uma revisão de segurança do cofre de senhas e do preenchimento automático. A revisão encontrou sete problemas, ordenados do mais ao menos grave. O primeiro está corrigido; esta página lista tudo o que ainda está aberto, para que o trabalho seja retomado em ordem.

## Feito

- [x] **1. A lista de sugestões e a pergunta de salvar eram desenhadas dentro da página** (commit `6a876c3`). Uma página hostil podia cobri-las, deixá-las invisíveis ou movê-las para baixo do ponteiro (clickjacking), e enviar mensagens falsas de "escolher", "desbloquear", "salvar" e "agora não". Agora elas são web views do próprio Spark por cima da página ([preenchimento automático](../features/autofill.md#preenchendo-nas-páginas)): o script da página só informa o campo com foco, onde ele está e as teclas apertadas nele, e um clique só vale depois que a superfície ficou visível no mesmo lugar por 500 ms.
  - Testado no Windows: suítes Rust e JavaScript e o cenário nativo `autofill` ([registro de testes](../testing/privacy.md#lista-de-preenchimento-e-pergunta-de-salvar-desenhadas-pelo-navegador)).
  - [ ] **Linux:** rodar o cenário nativo `autofill` no WebKitGTK. As superfícies usam `linux_layout` como as outras sobreposições, mas o posicionamento delas sobre uma página nunca foi visto lá.
  - [ ] **À mão, Windows:** uma página que cobre o campo com uma isca e põe `pointer-events: none` sobre a lista não pode receber um preenchimento; Windows Hello pela lista; tela dividida; zoom da página; tela com escala acima de 100%.

- [x] **6. O preenchimento escrevia em campos que a pessoa não via.** Além do campo com o foco, um preenchimento agora só escreve em campos do formulário que são grandes o bastante, ficam dentro da janela, estão à mostra, não são transparentes (a opacidade multiplicada ao longo da árvore) e não estão cobertos no meio da parte visível deles (`elementFromPoint`). Essas verificações e o setter de `value` usam funções capturadas antes de qualquer script da página rodar ([preenchimento automático](../features/autofill.md#preenchendo-nas-páginas)).
  - Testado no Windows: suíte JavaScript e o cenário nativo `autofill`, com campos escondidos, cobertos, recortados e apagados e uma página que falsifica `elementFromPoint`, `getComputedStyle` e o setter de `value` do campo ([registro de testes](../testing/privacy.md#preenchimento-só-em-campos-visíveis)).
  - [ ] **Linux:** rodar o cenário nativo `autofill` no WebKitGTK.

- [x] **2. Logins oferecidos em subdomínios** e **3. "Atualizar a senha?" para um login de outro host.** Um login salvo para o host exato da página (ou o alias `www.`) aparece primeiro; um salvo para outro host do mesmo site vem depois, sob *Salvos para outros endereços deste site*, cada um marcado com o host para o qual foi salvo. **Atualizar** só é oferecido para um login do host exato; senão, uma senha trocada é oferecida como um login novo ([preenchimento automático](../features/autofill.md#preenchendo-nas-páginas)).
  - Testado no Windows: testes unitários Rust da correspondência, da ordem da lista e da decisão de salvar, e a superfície da lista montada com um DOM mínimo ([registro de testes](../testing/privacy.md#logins-pelo-host-exato)).
  - [ ] **À mão:** o grupo na superfície real num subdomínio, e a pergunta de salvar lá. O cenário nativo usa um só host de loopback e não chega nisso.
  - [ ] **Linux:** não testado.

- [x] **4. O cofre saía do computador por padrão, e a documentação dizia que não.** Decisão (2026-12-05): o cofre só sai quando escolhido e só dentro de um backup criptografado com a senha de backup; escolhas de sincronização salvas antes mantêm o grupo do cofre, mas não enviam nada até a criptografia ser ligada, com um aviso. Arquivos de backup e o GitHub o levam com **Incluir senhas, cartões e contatos** (desligado por padrão); a sincronização com o grupo `vault` (desligado por padrão); os backups locais na pasta de dados do Spark o mantêm (`backup/vault_policy.rs`). Senhas mestras novas precisam de 12 caracteres, um medidor estima a força delas (`vault/strength.rs`, espelhado em `services/vault/password-strength.ts`) e uma senha fraca digitada na sessão é avisada nas configurações do cofre e ao lado do grupo de sincronização. As páginas da revisão de segurança, do gerenciador de senhas, do Armazenamento do preenchimento automático, de backup, de backups automáticos e do GitHub foram corrigidas ([backups automáticos](../features/backup-automation.md#o-cofre-de-senhas-nos-backups)).
  - Testado no Windows: suítes Rust e JavaScript e o cenário nativo `backup` ([registro de testes](../testing/privacy.md#cofre-em-backups-e-na-sincronização-força-da-senha-mestra)).
  - [ ] **À mão:** um arquivo salvo e uma sincronização com o cofre incluído; o medidor e os avisos nas Configurações.
  - [ ] **Linux:** não testado.

## Em aberto, na ordem de fazer

### 5. Trocar a senha mestra não troca a chave do cofre

`change_password` em `vault/crypto.rs` embrulha a **mesma** chave de dados com a senha nova. Quem copiou o arquivo do cofre ou um backup antes da troca, e sabia ou quebrou a senha antiga, continua abrindo todas as cópias seguintes. A chave de recuperação também não muda.

- [ ] Oferecer uma **rotação**: chave de dados nova, todas as entradas e registros criptografados de novo, uma chave de recuperação nova mostrada uma vez e o Windows Hello embrulhado de novo.
- [ ] Decidir como a sincronização lida com isso: `same_vault` em `backup/merge.rs` compara o embrulho de recuperação, então depois de uma rotação as duas cópias contam como cofres diferentes e não se mesclam. A cópia rotacionada precisa vencer, e a antiga não pode voltar por outro dispositivo.
- [ ] Recomendar a rotação na interface depois de uma troca de senha feita por suspeita de vazamento.

### 7. Endurecimentos menores

- [ ] **Exportar CSV:** `push_cell` em `vault/csv.rs` escreve as células como estão. Um título ou URL que começa com `=`, `+`, `-`, `@`, tab ou retorno de carro roda como fórmula quando o arquivo é aberto numa planilha. Prefixar essas células com `'`, menos as colunas de senha e TOTP, que precisam ficar exatas (documentar).
- [ ] **Bloquear o cofre quando o sistema bloqueia** (bloqueio de sessão do Windows, `org.freedesktop.login1`/protetor de tela no Linux), junto do bloqueio por inatividade.
- [ ] **Área de transferência no Linux:** `vault/clipboard/platform_linux.rs` coloca texto simples. Adicionar o alvo `x-kde-passwordManagerHint: secret` para gerenciadores de área de transferência não guardarem a senha no histórico (o Windows já a exclui do histórico).
- [ ] **Windows Hello:** documentar que o desbloqueio pelo Hello embrulha a chave com uma assinatura que é sempre a mesma para o mesmo desafio, então protege contra alguém sem o dispositivo, não contra código rodando como o usuário; recomendar a senha mestra para uso de alto risco.

## Como continuar

Cada item é uma mudança com seu próprio commit, entrada no changelog (EN e pt-BR, na versão em andamento) e linha no [registro de testes](../testing/README.md), como no item 1. Os itens 2 e 3 podem ir juntos; o item 4 precisa de uma decisão sobre o padrão antes do código.
