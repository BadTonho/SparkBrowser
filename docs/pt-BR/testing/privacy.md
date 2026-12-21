# Testes: privacidade e segurança

[English](../../en/testing/privacy.md) · [Índice, marcas e ambientes](README.md)

| Funcionalidade | Windows | Linux |
|---|---|---|
| [Proteção contra impressão digital em quadros](#proteção-contra-impressão-digital-em-quadros) | ✅ 0.1.9 | ❌ 0.2.0 |
| [Mudança de proteção na aba já aberta](#mudança-de-proteção-na-aba-já-aberta) | ✅ 0.1.9 | ⬜ |
| [Mudança de proteção sem perder as outras abas](#mudança-de-proteção-sem-perder-as-outras-abas) | ✅ 0.1.9 | ⬜ |
| [Global Privacy Control](#global-privacy-control) | 🟡 0.1.9 | ⬜ |
| [Limpeza de parâmetros de rastreamento](#cenários-de-regressão) | 🟡 0.1.9 | ⬜ |
| [Painel de privacidade](#cenários-de-regressão) | 🟡 0.1.9 | ⬜ |
| [Limites de segurança entre páginas e o app](#cenários-de-regressão) | 🟡 0.1.9 | ⬜ |
| [Permissões de sites](#cenários-de-regressão) | 🟡 0.1.9 | ⬜ |
| [Auto skip ads do YouTube](#auto-skip-ads-do-youtube) | 🟡 0.2.5 | ⬜ |
| [Endurecimento do cofre de senhas e autofill](#endurecimento-do-cofre-de-senhas-e-autofill) | 🟡 0.1.9 | 🟡 0.1.9 |
| [Lista de preenchimento e pergunta de salvar desenhadas pelo navegador](#lista-de-preenchimento-e-pergunta-de-salvar-desenhadas-pelo-navegador) | 🟡 0.2.0 | ⬜ |
| [Preenchimento só em campos visíveis](#preenchimento-só-em-campos-visíveis) | 🟡 0.2.0 | ⬜ |
| [Logins pelo host exato](#logins-pelo-host-exato) | 🟡 0.2.0 | ⬜ |
| [Cofre em backups e na sincronização, força da senha mestra](#cofre-em-backups-e-na-sincronização-força-da-senha-mestra) | 🟡 0.2.0 | ⬜ |
| [Troca da chave do cofre](#troca-da-chave-do-cofre) | 🟡 0.2.0 | ⬜ |
| [Exportação de senhas sem fórmulas de planilha](#exportação-de-senhas-sem-fórmulas-de-planilha) | 🟡 0.2.0 | ⬜ |
| [Cofre bloqueia com o computador](#cofre-bloqueia-com-o-computador) | 🟡 0.2.0 | ⬜ |
| [Cópias do cofre fora do histórico da área de transferência no Linux](#cópias-do-cofre-fora-do-histórico-da-área-de-transferência-no-linux) | ➖ | ⬜ |
| [Reforço do sistema de senhas (0.2.2)](#reforço-do-sistema-de-senhas-022) | 🟡 0.2.2 | ⬜ |
| [Pedido de permissão do site: visual, aba dona e pedidos em espera](#pedido-de-permissão-do-site-visual-aba-dona-e-pedidos-em-espera) | 🟡 0.2.2 | ⬜ |
| [Correções de segurança, isolamento, persistência e UI da auditoria (0.2.5)](#correções-de-segurança-isolamento-persistência-e-ui-da-auditoria-025) | 🟡 0.2.5 | ⬜ |

## Proteção contra impressão digital em quadros

- **Como testar:** cenário `fingerprint-frames`.
- **Windows:** 2026-12-01, 0.1.9, commit `4e2394b`, W-nativo. Página e quadros com endereço da mesma origem, `srcdoc`, `blob:`, em branco, de outro site, com `sandbox` e `data:`, com e sem exceção. Canvas, WebGL e áudio foram conferidos pela substituição das funções, sem comparar o que retornam.
- **Linux:** 2026-12-04, 0.2.0 em desenvolvimento, alterações locais sobre `b17ee2c0`, Fedora 45, KDE no Wayland, build `fast` de testes nativos. **Falhou** em `protected: every frame measured`: no Linux a verificação de navegação da guia também roda para os quadros e bloqueia quadros com endereço `data:` e `blob:`, que nunca carregam. Quadros com `srcdoc` e em branco eram bloqueados do mesmo jeito e são permitidos desde esta mudança; não foram conferidos sozinhos, porque o cenário para no primeiro quadro que falta. Veja as [pendências no Linux](../roadmap/linux-pending.md).
- **Limite conhecido:** workers não são cobertos.

## Mudança de proteção na aba já aberta

- **Como testar:** cenário `site-protection-open-tab`; no app, usar os interruptores do painel Proteção.
- **Windows:** 2026-12-01, 0.1.9, commit `4e2394b`, W-nativo. Impressão digital, rastreadores, escudo do site e botão geral (após recarregar), com o histórico mantido. O cenário chama o comando; **os cliques no painel não foram testados**.
- **Linux:** as páginas são recriadas, então perder histórico e estado é esperado. O cenário pula o botão geral e o histórico. Com formulário editado, mídia ou download, a mudança deve ser recusada; conferir se a mensagem, que vem do Rust em inglês, aparece de forma compreensível nos dois idiomas.

## Mudança de proteção sem perder as outras abas

- **Como testar:** cenário `site-protection-other-tabs`.
- **Windows:** 2026-12-01, 0.1.9, commit `4e2394b`, W-nativo. Texto de formulário e dados em memória mantidos após mudar cookies e impressão digital e trocar de aba. Outra aba do mesmo site recebeu a regra de impressão digital ao recarregar. Mídia tocando, downloads e tela dividida não foram testados especificamente.
- **Linux:** o cenário espera que mudar cookies mantenha as abas e que mudar a impressão digital com formulário editado seja recusado.

## Global Privacy Control

- **Como testar:** cenários `gpc` e `gpc-contexts`.
- **Windows:** 2026-12-02, 0.1.9 em desenvolvimento, commit `51d15cc`, Windows 11 build 26300 com WebView2 158.0.4370.45. Os cenários `gpc` e `gpc-contexts` passaram. A página de teste verificou o sinal nas requisições da página, do quadro e do worker e a ausência dele com uma exceção de site.

## Cenários de regressão

Cada cenário passou, mas **o que ele cobre não foi comparado com a funcionalidade inteira**, por isso 🟡. W-nativo, 2026-12-01, 0.1.9.

| Funcionalidade | Cenários | Commit |
|---|---|---|
| Limpeza de parâmetros de rastreamento | `tracking-cleaning`, `tracking-clicks` | `6ff76d5` |
| Painel de privacidade | `privacy` | `4e2394b` |
| Limites de segurança entre páginas e o app | `security-boundaries` | `4e2394b` |
| Permissões de sites | `permissions` | `6ff76d5` |

## Auto skip ads do YouTube

- **Como testar:** `node --test tests/auto-skip.test.mjs`, cenário nativo `privacy` e uma página de vídeo no YouTube com as proteções do site desativadas.
- **Windows:** 2026-12-02, 0.1.9 em desenvolvimento, commit `51d15cc`, Windows 11 build 26300 com WebView2 158.0.4370.45. A suíte JavaScript e o cenário nativo `privacy` passaram. Falta verificar no YouTube real com as proteções do site desligadas.
- **Linux:** 2026-12-02, 0.1.9 em desenvolvimento, commit `51d15cc`, Ubuntu 22.04 no GitHub Actions. A suíte JavaScript passou, incluindo os testes de Auto skip. As verificações nativas no WebKitGTK e no YouTube real estão pendentes. [Resultados do CI](README.md#validação-automatizada-da-019)
- **Windows, regras:** 2026-12-08, 0.2.2 em desenvolvimento, commit `e1b9b1e` + alterações locais, Windows 11 build 26300, W-auto. Os botões de pular, as classes de anúncio e os marcadores agora vêm das [regras do escudo](ad-blocking.md#regras-do-escudo); o `tests/auto-skip.test.mjs` passou com as regras embutidas no Spark. O cenário nativo e o YouTube real não foram executados.
- **Windows, nativo:** 2026-12-10, 0.2.2 em desenvolvimento, alterações locais sobre `a4aee95`, W-nativo (build `parallel`). O cenário `privacy` passou com o script preenchido com as regras do escudo embutidas no Spark, como o app faz. O YouTube real não foi testado.
- **Linux:** não testado desde que o script passou a ler as regras do escudo.
- **Windows, independente das proteções:** 2026-12-21, 0.2.5 em desenvolvimento, alterações locais sobre `150ad823`, Windows 11 build 26300. O Auto skip não é mais pausado quando o escudo, as proteções do site ou o bloqueio de anúncios estão desligados. `tests/auto-skip.test.mjs`, `tests/privacy-popover.test.mjs` e os testes unitários Rust passaram. O cenário nativo, a verificação real `--shield-off` e um pulo real com o bloqueio desligado no YouTube não foram executados.
- **Linux, independente das proteções:** não testado.

## Endurecimento do cofre de senhas e autofill

- **Como testar:** testes unitários Rust (`vault::`, `backup::`, `autofill::`, `security::sequence`), testes JS (`password-vault.test.mjs`, `vault-model.test.mjs`, `autofill-hardening.test.mjs`, `autofill-roles.test.mjs`, `isolation.test.mjs`, `freeze-prevention.test.mjs`), `npm run check` e cenários nativos `autofill` / `vault-totp`.
- **Windows:** 2026-12-02, 0.1.9 em desenvolvimento, commit `51d15cc`, Windows 11 build 26300 com WebView2 158.0.4370.45. As suítes Rust e JavaScript, as checagens do Svelte e o cenário `vault-totp` passaram. O cenário `autofill` atingiu o tempo limite em duas execuções e passou em uma execução diagnóstica com espera antes dos cliques. [Resultados da regressão nativa](README.md#regressão-nativa-no-windows)
- **Reexecução no Windows:** Na mesma data e ambiente, o cenário `autofill` passou depois que o teste passou a respeitar o intervalo de proteção do clique. O build isolado `fast` usou as alterações locais sobre `51d15cc`. O Windows Hello continua sendo uma verificação à parte.
- **Linux:** 2026-12-02, 0.1.9 em desenvolvimento, commit `51d15cc`, Ubuntu 22.04 no GitHub Actions. As suítes Rust e JavaScript e as checagens do Svelte passaram, incluindo os testes de regressão do cofre e do autofill. Os cenários nativos no WebKitGTK estão pendentes. [Resultados do CI](README.md#validação-automatizada-da-019)

## Lista de preenchimento e pergunta de salvar desenhadas pelo navegador

A lista de sugestões e a pergunta "salvar?" são web views do próprio Spark por cima da página, então a página não consegue cobri-las, escondê-las, movê-las nem clicar nelas; um clique só vale depois de 500 ms no mesmo lugar.

- **Como testar:** testes unitários Rust (`autofill::popup::`: posicionamento, teclas, ações aceitas, cliques recusados antes de 500 ms), `node --test tests/autofill-hardening.test.mjs` e o cenário nativo `autofill`, que clica na lista e na pergunta nas web views delas. À mão: uma página que cobre o campo com uma isca, com `pointer-events: none` por cima da lista, não pode receber um preenchimento por um clique na isca.
- **Windows:** 2026-12-04, 0.2.0 em desenvolvimento, alterações locais sobre `cd26d6e`, W-native. As suítes Rust (687) e JavaScript (699) passaram, e o cenário nativo `autofill` passou: login, cartão e contato preenchidos clicando na lista do Spark, nada desenhado dentro da página, cofre bloqueado, Esc, interruptor desligado e as perguntas de salvar, já salvo e Agora não. **Não testado:** a página com isca à mão, o Windows Hello pela lista, a tela dividida, o zoom da página e uma tela com escala acima de 100%.
- **Linux:** não testado. As superfícies são posicionadas com `linux_layout`, como as outras sobreposições; rode o cenário nativo `autofill` no WebKitGTK.

## Preenchimento só em campos visíveis

Além do campo com o foco, um preenchimento só escreve em campos do formulário que são grandes o bastante, ficam dentro da janela, estão à mostra, não são transparentes (a opacidade multiplicada ao longo da árvore) e são o elemento encontrado no meio da parte visível deles. Essas verificações e o setter de `value` usam funções capturadas antes de qualquer script da página rodar.

- **Como testar:** `node --test tests/autofill-hardening.test.mjs` (primitivas capturadas, o preenchimento pula campos cobertos) e o cenário nativo `autofill`: a página de teste tem campos de cartão e de contato fora da tela, transparentes, apagados por dois pais semitransparentes, cobertos e recortados, e antes da escolha ela troca `document.elementFromPoint` e `getComputedStyle` para fazer dois deles parecerem visíveis e põe o próprio setter de `value` no campo de telefone. Todo campo escondido deve ficar vazio, os visíveis preenchidos, e o setter da página não pode rodar.
- **Windows:** 2026-12-05, 0.2.0 em desenvolvimento, alterações locais sobre `304da19`, W-native. A suíte JavaScript (701) e o cenário nativo `autofill` passaram. **Não testado:** sites reais com formulários longos (campos fora da janela ficam vazios de propósito), campos dentro de uma shadow root.
- **Linux:** não testado. Rode o cenário nativo `autofill` no WebKitGTK; `elementFromPoint` e os getters capturados não foram verificados lá.

## Logins pelo host exato

Um login salvo para o host exato da página (ou o alias `www.`) aparece primeiro; um salvo para outro host do mesmo site aparece depois, sob um título próprio e marcado com esse host. **Atualizar** só é oferecido para um login do host exato; senão, uma senha trocada é oferecida como um login novo.

- **Como testar:** testes unitários Rust `autofill::matching::tests::only_the_exact_host_and_its_www_alias_count_as_the_same_host`, `autofill::login_items_tests` e `autofill::save::tests::a_changed_password_updates_only_a_login_of_the_exact_host`; `node --test tests/autofill-hardening.test.mjs` monta a superfície da lista com um DOM mínimo e confere o título e a marca do host. À mão: salve um login para um site, abra um subdomínio dele, confira o grupo e a marca, e troque a senha lá.
- **Windows:** 2026-12-05, 0.2.0 em desenvolvimento, alterações locais sobre `a7c33e9`, W-native. Os testes Rust de `autofill` (30), os testes JavaScript de endurecimento e o cenário nativo `autofill` (que usa um só host de loopback, então não chega ao grupo) passaram. **Não testado:** o grupo visto na superfície real num subdomínio e a pergunta de salvar num subdomínio, à mão.
- **Linux:** não testado.

## Cofre em backups e na sincronização, força da senha mestra

Arquivos de backup e backups no GitHub só levam o cofre com **Incluir senhas, cartões e contatos** ligado e a criptografia dos backups ligada; a sincronização só com o grupo `vault` escolhido (desligado por padrão) e a criptografia ligada. Senhas mestras novas precisam de 12 caracteres; um medidor estima a força delas e uma senha fraca digitada na sessão é avisada onde o cofre pode ser sincronizado.

- **Como testar:** testes unitários Rust `backup::vault_policy::tests`, `backup::sync_options::tests::the_vault_is_not_synced_by_default_and_a_saved_choice_needs_encryption`, `vault::strength::tests` e `vault::ops::tests::a_new_master_password_needs_twelve_characters_and_a_weak_one_is_reported`; `node --test tests/backup-sync-groups.test.mjs tests/password-strength.test.mjs`; o cenário nativo `backup` confere os padrões e que incluir o cofre sem criptografia é recusado. À mão: ligue a criptografia, inclua o cofre, salve um arquivo de backup e procure `"vault"` numa cópia descriptografada; sincronize com e sem criptografia; digite senhas nas janelas de criar e trocar e observe o medidor.
- **Windows:** 2026-12-05, 0.2.0 em desenvolvimento, alterações locais sobre `612a1bc`, W-native. A suíte Rust da biblioteca, a suíte JavaScript, as checagens do Svelte e os cenários nativos `backup`, `autofill` e `vault-totp` passaram. **Não testado:** um arquivo salvo ou uma sincronização com o cofre incluído (à mão), o medidor e os avisos vistos nas Configurações.
- **Linux:** não testado.

## Troca da chave do cofre

**Trocar a chave do cofre** cria uma chave de dados nova, criptografa de novo cada entrada, cartão e contato, define uma senha mestra e uma chave de recuperação novas e protege o Windows Hello de novo. As mesclagens de backup substituem um cofre com chave mais antiga pelo de chave mais nova, nunca o contrário.

- **Como testar:** testes unitários Rust `vault::ops::tests::replacing_the_key_encrypts_everything_again_and_the_old_secrets_stop_working` e `backup::merge::vault_rotation_tests`; `npm run check`. À mão: troque a chave com senha mestra, com Windows Hello e só com Windows Hello; confira que a chave de recuperação nova aparece, que a senha e a chave de recuperação antigas são recusadas e que entradas, cartões e contatos continuam abrindo; sincronize com um segundo computador e importe um backup mais antigo depois.
- **Windows:** 2026-12-05, 0.2.0 em desenvolvimento, alterações locais sobre `599e12a`, W-native. A suíte Rust da biblioteca, a suíte JavaScript, as checagens do Svelte e os cenários nativos `backup`, `autofill` e `vault-totp` passaram. **Não testado:** a janela nas Configurações, o Windows Hello e a sincronização entre dois computadores (à mão).
- **Linux:** não testado.

## Exportação de senhas sem fórmulas de planilha

A exportação CSV escreve um `'` na frente de um título, endereço, nome de usuário ou nota que começa com `=`, `+`, `-`, `@`, tab ou retorno de carro; a importação o tira. Senhas e segredos de 2FA são escritos exatamente.

- **Como testar:** o teste unitário Rust `vault::csv::tests::text_cells_cannot_start_a_formula_but_passwords_stay_exact`. À mão: salve um login com o título `=1+1`, exporte, abra o arquivo numa planilha (o título aparece como texto) e importe de volta (o título volta a ser `=1+1`).
- **Windows:** 2026-12-05, 0.2.0 em desenvolvimento, alterações locais sobre `ea54a42`, W-native. A suíte Rust da biblioteca passou. **Não testado:** o arquivo aberto numa planilha (à mão).
- **Linux:** não testado.

## Cofre bloqueia com o computador

Enquanto o cofre está aberto, a cada 5 segundos o Spark lê se a sessão está bloqueada (Windows: `WTSQuerySessionInformationW`; Linux: o `LockedHint` do logind, depois `org.freedesktop.ScreenSaver.GetActive`) e bloqueia o cofre se estiver (`vault/system_lock.rs`).

- **Como testar:** testes unitários Rust `vault::system_lock::tests` (o do Windows é ignorado por padrão: `cargo test --lib vault::system_lock -- --include-ignored` numa sessão desbloqueada). À mão: abra o cofre, bloqueie o computador por 10 segundos, desbloqueie: as Configurações pedem o cofre de novo. No Linux, teste GNOME e KDE Plasma.
- **Windows:** 2026-12-05, 0.2.0 em desenvolvimento, alterações locais sobre `6241c97`, W-native. A suíte Rust da biblioteca e o teste ignorado passaram: uma sessão aberta é lida como não bloqueada. **Não testado:** bloquear o computador com o cofre aberto (à mão).
- **Linux:** não testado, e não compilado: o caminho do Linux (`loginctl`, `gdbus`) só foi compilado nas partes comuns.

## Cópias do cofre fora do histórico da área de transferência no Linux

No Linux, uma cópia do cofre é oferecida com os alvos de texto do GTK mais `x-kde-passwordManagerHint` = `secret` (`vault/clipboard/platform_linux.rs`), para os gerenciadores de área de transferência que respeitam essa marca pularem o histórico. O Windows já deixa as cópias do cofre fora do histórico.

- **Como testar:** no KDE Plasma, copie uma senha do cofre e abra o Klipper: ela não pode aparecer; cole num campo de texto (cola normalmente); depois de 30 segundos a área de transferência está vazia. `wl-paste --list-types` (Wayland) ou `xclip -selection clipboard -t TARGETS -o` (X11) lista a marca.
- **Windows:** não se aplica (uma mudança só do Linux, feita sobre `494a38d`).
- **Linux:** não testado, e ainda não compilado.

## Reforço do sistema de senhas (0.2.2)

As sugestões do preenchimento e um formulário enviado leem o cofre sem adiar o bloqueio por inatividade; um cofre com chave mais nova vindo do sync só é aceito quando a chave daqui o endossou (cabeçalho assinado, cadeia de endossos); apagar o cofre guarda antes um backup local; ligar a senha mestra num cofre só com Windows Hello pede o Windows Hello; uma senha só é copiada por id para uma entrada que acabou de ser mostrada depois de uma prova; o freio contra senhas mestras erradas fica no disco e é compartilhado com o bloqueio do app; senhas mestras são comparadas em Unicode NFC; o medidor de força reconhece pedaços repetidos e palavras comuns; menos cópias de senhas em texto puro ficam na memória durante a importação e a captura de formulários.

- **Como testar:** testes unitários Rust `vault::crypto::tests` (`a_password_opens_the_vault_in_any_unicode_form`, `a_newer_key_is_accepted_only_when_the_key_here_endorsed_it`), `vault::service::tests` (`work_a_page_starts_never_keeps_the_vault_open`, `copying_without_a_new_proof_is_allowed_only_for_the_entry_just_shown`), `vault::ops::tests` (freio no disco, tentativas pelo bloqueio do app, cópia depois de uma prova, assinatura ao desbloquear, Windows Hello para ligar a senha), `backup::merge::vault_rotation_tests`, `backup::local::tests`, `app_lock::verifier::tests` e `vault::strength::tests`; `node --test tests/password-strength.test.mjs`; `npm run check`. À mão: deixe o cofre aberto numa página que chama `focus()` num campo de login a cada 10 segundos e confira que ele ainda bloqueia depois do tempo de inatividade; apague um cofre e restaure-o pelo backup *Antes de apagar o cofre*; ligue a senha mestra num cofre só com Windows Hello; abra um login e copie a senha, espere 5 minutos e copie de novo (recusado até abrir outra vez); digite três senhas mestras erradas, reinicie o Spark e confira que a espera continua; sincronize um cofre com chave trocada para um segundo computador que abriu o cofre uma vez desde a 0.2.2; digite uma senha mestra com `ç` em teclados diferentes.
- **Windows:** 🟡 2026-12-09, 0.2.2 em desenvolvimento, árvore de trabalho sobre `7db5088`, W-auto. A suíte da biblioteca Rust (742 passaram), a suíte JavaScript (829 passaram), as verificações do Svelte e o clippy passaram. **Não testado:** tudo o que está listado acima à mão, e os cenários nativos (`autofill`, `vault-totp`, `backup`, `app-lock`).
- **Linux:** ⬜ não testado. As mudanças são código compartilhado, sem ramo por plataforma; rode as suítes Rust e JavaScript e as conferências à mão acima (os passos do Windows Hello não se aplicam).

## Pedido de permissão do site: visual, aba dona e pedidos em espera

O cartão do pedido foi redesenhado (ícone do tipo, site, frase curta, seta, aviso de fila). Só os pedidos da aba ativa são mostrados e respondidos; fechar o cartão, Esc, um clique fora ou outro painel deixam o pedido pendente (o botão do site pulsa e o mostra de novo), e o lado nativo avisa a interface quando fecha o cartão sozinho, para o pedido ser oferecido de novo.

- **Como testar:** testes Rust `window::permission_popover::bridge::tests`; `npm test`; `npm run check`; o cenário nativo `permissions`. À mão: pedir o microfone numa página de teste, abrir o painel de Extensões por cima do cartão e conferir que o botão do site pulsa e traz o cartão de volta; no split view, pedir do lado que não está ativo e conferir que o cartão espera esse lado ser escolhido; clicar na barra de abas com o cartão aberto e conferir que o site não é bloqueado; responder com cada botão.
- **Windows:** 🟡 2026-12-09, 0.2.2 em desenvolvimento, alterações locais sobre `5888ca0`, W-auto. Os testes Rust de permissão, a suíte JavaScript (829 passaram), o `svelte-check` e a checagem de arquitetura passaram. O cartão foi renderizado no Edge headless com um pedido de exemplo e o painel do site atual, e os prints mostraram os botões inteiros, a seta, o aviso de fila e a confirmação de recarregar escondida. O cenário nativo `permissions` (W-native, build `fast`, Windows 11 build 26300 isolado com WebView2 158.0.4370.61) passou: fechou o cartão do pedido com ×, encontrou o pedido ainda pendente, abriu de novo pelo botão do site e respondeu com o próprio botão **Permitir uma vez** do cartão, que concedeu o microfone falso; o resto do cenário (painel de configurações, decisões lembradas, navegação, expiração, hibernação, frames) também passou. **Não testado:** outro painel aberto por cima do cartão, um pedido do outro lado do split view, um clique na barra de abas com o cartão aberto e o tema claro.
- **Linux:** ⬜ não testado. O cartão e a interface são compartilhados; o caminho de pedidos do Linux não mudou.

## Correções de segurança, isolamento, persistência e UI da auditoria (0.2.5)

Restringiu o preenchimento/captura de cartões a contextos seguros (`https://`/loopback), passou a exigir prova do Windows Hello em `vault_hello_disable`/`vault_hello_enable`, validou a prova do bloqueio do app antes de `ReplaceExisting`, endureceu `instance_link` (`0600`, leitura limitada, limite de conexões, comparação em tempo constante), bloqueou SSRF para rede local em feeds RSS, limitou chunks do sync do Google Drive, adicionou zeroização em chaves de backup e registros `Contact` com normalização NFC, propagou `ContentProfile` para popups de sites e janelas PiP, removeu handler duplicado de tela cheia no Windows, corrigiu ordem de locks da Regra 9 em `shutdown` e `backup/service`, limpou `download_jobs` ao limpar downloads, adicionou `journal_size_limit` e índice `site_icons(updated_at)`, envolveu `wnd_proc` e callbacks GTK Linux em `isolate::run`, corrigiu o loop de >200 ícones em `HistoryDrawer`/`siteIconStore` e adicionou abertura para cima nas sugestões da Nova Aba.

- **Como testar:** `cargo test --manifest-path src-tauri/Cargo.toml --lib`, `npm test`, `npm run check`, `npm run security:check` e cenários nativos (`autofill`, `backup`, `privacy`, `permissions`, `pip`, `downloads`).
- **Windows:** 🟡 2026-12-21, 0.2.5 em desenvolvimento, alterações locais sobre `794d71c3`, W-auto. Verificado com testes da biblioteca Rust, suíte JS e guardas estáticos (`isolation`, `freeze-prevention`, `app-security`, `documentation`, `architecture`), `svelte-check` e `security:check`. **Não testado:** cenários nativos ponta a ponta e verificação manual na interface.
- **Linux:** ⬜ não testado. Os caminhos específicos do Linux (`site_popup/linux.rs`, `fullscreen.rs`, `linux_layout.rs`, `process_failure.rs`, histórico nativo WebKitGTK em `webview_manager.rs`, permissões Unix `0600`/`0700`) foram atualizados para paridade e isolamento de pânico, mas ainda não foram compilados nem executados no Linux.
