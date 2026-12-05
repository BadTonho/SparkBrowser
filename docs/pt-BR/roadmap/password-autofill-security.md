# Senhas e preenchimento automático: trabalho de segurança restante

[English](../../en/roadmap/password-autofill-security.md)

Anotado em 2026-12-04, com a 0.2.0 em desenvolvimento, depois de uma revisão de segurança do cofre de senhas e do preenchimento automático. A revisão encontrou sete problemas, ordenados do mais ao menos grave. O primeiro está corrigido; esta página lista tudo o que ainda está aberto, para que o trabalho seja retomado em ordem.

## Feito

- [x] **1. A lista de sugestões e a pergunta de salvar eram desenhadas dentro da página** (commit `6a876c3`). Uma página hostil podia cobri-las, deixá-las invisíveis ou movê-las para baixo do ponteiro (clickjacking), e enviar mensagens falsas de "escolher", "desbloquear", "salvar" e "agora não". Agora elas são web views do próprio Spark por cima da página ([preenchimento automático](../features/autofill.md#preenchendo-nas-páginas)): o script da página só informa o campo com foco, onde ele está e as teclas apertadas nele, e um clique só vale depois que a superfície ficou visível no mesmo lugar por 500 ms.
  - Testado no Windows: suítes Rust e JavaScript e o cenário nativo `autofill` ([registro de testes](../testing/privacy.md#lista-de-preenchimento-e-pergunta-de-salvar-desenhadas-pelo-navegador)).
  - [ ] **Linux:** rodar o cenário nativo `autofill` no WebKitGTK. As superfícies usam `linux_layout` como as outras sobreposições, mas o posicionamento delas sobre uma página nunca foi visto lá.
  - [ ] **À mão, Windows:** uma página que cobre o campo com uma isca e põe `pointer-events: none` sobre a lista não pode receber um preenchimento; Windows Hello pela lista; tela dividida; zoom da página; tela com escala acima de 100%.

## Em aberto, na ordem de fazer

### 6. Preencher só campos que a pessoa vê

O preenchimento escreve em todos os campos do formulário que têm um papel, visíveis ou não. Uma página pode adicionar campos escondidos (`display: none`, tamanho zero, fora da tela, `opacity: 0`, atrás de outro elemento) com nome de endereço ou telefone e receber dados que a pessoa nunca viu sendo preenchidos. Isso pesa mais em dados de contato e cartões.

- [ ] Em `src-tauri/src/autofill/autofill.js`, preencher só o campo com foco e os campos visíveis: tamanho maior que zero, dentro da página, sem `visibility: hidden`/`display: none`, não transparentes e não cobertos no centro (`elementFromPoint`).
- [ ] Capturar `Element.prototype.getBoundingClientRect`, `getComputedStyle` e `document.elementFromPoint` quando o script começa, como as outras primitivas, para a página não poder trocá-las e fingir visibilidade.
- [ ] Capturar o setter de `value` de `HTMLInputElement`/`HTMLSelectElement` nos protótipos no início e usá-lo para preencher, para que um setter definido depois pela página não veja o valor antes.
- [ ] Testes: uma página com campos de contato e cartão escondidos em `tests/native/autofill.mjs` (nada preenchido neles) e uma checagem estática em `tests/autofill-hardening.test.mjs` de que as primitivas capturadas são usadas.

### 2. Logins oferecidos em subdomínios

`same_site` em `src-tauri/src/autofill/matching.rs` oferece um login salvo para `example.com` em `login.example.com` e o contrário, e em subdomínios aninhados. Se qualquer subdomínio de um site for tomado (um CNAME antigo, um host de conteúdo de usuários no mesmo domínio), ele recebe as senhas do site.

- [ ] Oferecer por padrão só logins salvos para o **host exato** (e o alias `www.`).
- [ ] Mostrar logins de outros hosts do mesmo site num grupo separado da lista, marcados com o host ("salvo para example.com"), ou atrás de uma configuração, para que preenchê-los seja uma escolha consciente.
- [ ] Atualizar os testes unitários de correspondência e a página de [preenchimento automático](../features/autofill.md) (EN e pt-BR).

### 3. "Atualizar a senha?" para um login de outro host

O `save.rs` já prefere um login com o host exato, mas recorre a um de outro host do mesmo site (`family_update`). Um subdomínio pode então oferecer sobrescrever a senha do site principal.

- [ ] Oferecer **Atualizar** só para um login salvo para o host exato; senão, oferecer **Salvar** como um login novo.
- [ ] Teste unitário em `autofill::save`.

### 4. O cofre sai do computador por padrão, e a documentação diz que não

Backups e a sincronização com WebDAV/Nextcloud, GitHub e Drive incluem o grupo do cofre por padrão (`RestoreGroup::ALL`). O cofre é criptografado, mas aí a segurança dele depende só da força da senha mestra contra um ataque offline a uma cópia que está fora do computador. O mínimo é 8 caracteres (`MIN_PASSWORD_CHARS` em `vault/crypto.rs`).

- [ ] Deixar o cofre fora da sincronização e dos backups por padrão, ou incluí-lo só quando o próprio backup é criptografado com uma chave separada; dizer isso onde os grupos são escolhidos.
- [ ] Aumentar o mínimo da senha mestra (por exemplo para 12) e mostrar uma estimativa de força ao criá-la ou trocá-la; avisar quando o cofre é sincronizado com uma senha fraca.
- [ ] Corrigir a documentação desatualizada: a [revisão de segurança](../security/account-containers-vault-review.md) diz que o cofre fica fora de backups, sincronização e janelas privadas e que "não há integração com páginas", e a seção Armazenamento do [preenchimento automático](../features/autofill.md#armazenamento) diz que cartões e contatos não entram em backups nem na sincronização. Nada disso vale mais (EN e pt-BR).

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
