# Pendências no Linux

[English](../../en/roadmap/linux-pending.md)

Anotado em 04/12/2026, com a 0.2.0 em desenvolvimento, na branch `fix/linux` (commit `b17ee2c0`), no Fedora 45 com GNOME no Wayland.

## Defeitos

- [ ] **Perguntar onde salvar não abre a janela.** Com a opção ligada (e continuando ligada), o download de uma página é salvo direto. Depois a janela foi vista abrindo, e fechá-la cancelou o download. Causa provável, a confirmar: a opção fica guardada no armazenamento da própria interface, que é separado para o app instalado (`tauri://localhost`) e para o app de desenvolvimento (`http://localhost:1420`), embora os dois usem a mesma pasta de dados. Em 04/12/2026 o perfil desta máquina a tinha **desligada** no app instalado e **ligada** no de desenvolvimento, então cada app segue um valor diferente. O defeito abaixo também pode desfazer uma mudança feita pouco antes de fechar.
- [x] **Configurações mudadas pouco antes de fechar se perdem.** No Linux, o que a interface grava no seu armazenamento (`localStorage`) mais ou menos no último meio segundo antes de o Spark fechar não chega ao disco: o WebKit grava com atraso e os processos dele são encerrados junto com o Spark. Visto no cenário `shutdown`: falha quando o app fecha logo depois de uma mudança, passa esperando 1 s e falha com 0,3 s. Corrigido em 04/12/2026: ao fechar, o Spark esconde as janelas e espera 1 s antes de encerrar; o `shutdown` passou três vezes seguidas. Falta ver à mão.
- [x] **O histórico mostra "Nova guia" como título das páginas visitadas.** No Linux o título da página chega depois que a página termina de carregar, quando a visita já foi gravada. Corrigido em 04/12/2026 no código compartilhado (vale também para o Windows): um título que chega depois renomeia a visita mais recente daquele endereço. Conferido pelos testes em Rust e pelo cenário `new-tab`.
- [x] **O Equalizador de áudio da nova guia nunca recebe som.** O Spark lia uma estrutura do PulseAudio com dois campos na ordem errada, então nunca achava onde o som da guia estava tocando. Corrigido em 04/12/2026; o `audio-background` agora passa das verificações de som e de silenciar.
- [x] **O papel de parede do sistema não aparece no KDE quando o usuário nunca escolheu um.** Corrigido em 04/12/2026: o Spark agora lê o papel de parede padrão do tema do KDE; o `system-wallpaper` passa.
- [x] **Nome do arquivo baixado vem errado.** O `graphite-v0.1.0-linux-fedora44-x64.rpm` foi salvo como `download-<64 caracteres>-download-graphite-v0.1.0-linux-fedora44-x64.rpm`. Corrigido em 04/12/2026 no código compartilhado (vale também para o Windows): o arquivo fica com o nome que o servidor enviou, com um número quando esse nome já existe. Conferido só pelos testes em Rust; falta ver no app, no Linux e no Windows.
- [ ] **Seletor de workspaces cortado com a tela dividida:** aparece "Gami" em vez de "Gaming", com uma barra de rolagem. Não investigado.
- [ ] **Regras de página são aplicadas a frames como se fossem a guia inteira.** No Linux a verificação de navegação de uma guia também roda para cada frame dentro da página, e o WebKitGTK não diz se uma navegação é da página ou de um frame. Assim: frames feitos de endereços `data:` ou `blob:` são bloqueados (visto no `fingerprint-frames`); com o Só HTTPS ligado, um frame `http` poderia levar a **guia inteira** para o endereço `https`; e regras de bloqueio feitas para páginas inteiras também valem para frames. Frames com `about:srcdoc` e `about:blank` também eram bloqueados e são permitidos desde 04/12/2026. Corrigir o resto precisa da escolha de uma abordagem: (a) deixar `data:` e `blob:` passarem por esta verificação e recusá-los para a página inteira no sinal `load-changed` do WebKit, por onde só passam as navegações da própria página; ou (b) achar outra forma de distinguir os frames. **Aguardando decisão.**
- [ ] **Depois de silenciar e reativar o som de uma guia, o Spark deixa de ver o som dela.** O WebKitGTK para de informar que a página toca áudio depois que a view é silenciada e reativada, embora o som volte. O ícone de som da guia some e o **Equalizador de áudio** da nova guia para. Volume 0 e de volta a 100 faz o mesmo, porque o volume 0 silencia a view. Visto no `audio-background` em 04/12/2026. Opções de correção: (a) no volume 0, baixar o volume pela página em vez de silenciar a view (não resolve o botão de silenciar); (b) quando o WebKit diz que nada toca, usar como reserva o relatório da própria página, com um campo novo que deixe de fora vídeos mudos (hoje `playing` os conta). **Aguardando decisão.**

## Próximos passos

- [ ] Decidir como corrigir **Regras de página são aplicadas a frames** e **Depois de silenciar e reativar o som de uma guia** (opções acima).
- [ ] Fazer `media-pip-continuity`, `media-pip-fps` e `media-pip-shadow` rodarem só no Windows (a suíte ainda não tem filtro por plataforma).
- [ ] Descobrir por que o `tab-docking` agora para em `leaving the edge restores full native width`.
- [ ] Mudar a página de teste do `dark-mode-probe` para não precisar, no Linux, de um vídeo feito do fluxo de um canvas.
- [ ] Rodar a suíte nativa inteira de novo com todas as correções de 04/12/2026.
- [ ] Fazer as conferências manuais abaixo.

## Sem teste

### Manuais

- [X] Download com **Perguntar onde salvar** ligado: a janela abre, o app continua respondendo, e fechar a janela cancela.
- [x] Clique do meio num link abre uma guia (conferido à mão em 04/12/2026).
- [x] Tela cheia pelo botão de uma página (um vídeo no Reddit, conferido à mão em 04/12/2026).
- [ ] Prévia e arraste com guias verticais.
- [ ] Arrastar uma guia até a borda para dividir a tela, inclusive com guias verticais (o `tab-docking` está instável aqui).
- [ ] Nova guia: fundo seguindo o papel de parede do sistema (no KDE, também com o papel de parede padrão do tema).
- [ ] Nova guia: **Equalizador de áudio** com música tocando em outra guia.
- [ ] Histórico: títulos das páginas depois de uma visita.
- [ ] Barra de endereço: a lista de sugestões não repete a animação enquanto se digita (`address-suggestions-motion`).
- [ ] X11 e outros ambientes além do GNOME no Wayland.
- [ ] Atualizações automáticas do AppImage, **ainda não compiladas no Linux**: uma atualização real entre duas releases beta, o reinício no AppImage novo, um AppImage numa pasta só de leitura e o reinício do motor a partir de um AppImage. Veja [atualizações](../features/updates.md#linux-o-appimage).
- [ ] Cofre de senhas, escrito no Windows e **ainda não compilado no Linux**: cópias marcadas com `x-kde-passwordManagerHint` (o Klipper as pula, colar continua funcionando) e o cofre bloqueando quando a tela bloqueia (`LockedHint` do `loginctl`, `org.freedesktop.ScreenSaver`) no GNOME e no KDE Plasma. Veja [senhas e autofill](password-autofill-security.md).
- [ ] No Windows: cartão de prévia (posição e sombra), nomes de download e títulos no histórico, já que o código compartilhado mudou.

### Cenários nativos que falharam

Suíte completa de 04/12/2026: 53 de 82 passaram e 29 falharam. Rodou **antes** das correções de arraste e downloads; é preciso rodar de novo.

**Sem suporte no Linux (falha esperada):**

- [ ] `extensions`

**Causa vista ou provável no próprio script de teste (a confirmar):**

- [x] `profiles`: o `pkill` lia o padrão `--profile …` como uma opção dele. Corrigido no script; passa (04/12/2026).
- [x] `vault-totp`: a parte do QR code conduz a janela de arquivos com ferramentas do Windows. Agora roda só no Windows, então no Linux o QR code de uma imagem continua sem teste; o resto passa (04/12/2026).
- [x] `shutdown`: a causa estava no Spark, não no script (veja **Configurações mudadas pouco antes de fechar se perdem** acima). Passa depois da correção.
- [x] `download-security`: depois do reinício forçado, o script reabria o app enquanto o processo encerrado ainda segurava a trava do perfil, e o app novo saía. O harness agora espera a trava ficar livre; passou 3 vezes seguidas (04/12/2026).

**Os 24 cenários que não tinham sido investigados:**

Investigados em 04/12/2026 (alterações locais sobre `b17ee2c0`, Fedora 45, KDE no Wayland, build `fast`). O harness agora mostra o erro do próprio WebDriver, não para mais quando uma view informa um endereço vazio, traz o elemento para a vista antes de clicar, troca de view só quando precisa e espera o app terminar de verdade antes de abri-lo de novo.

Passam agora (20):

- [x] `capture-probe`, `tracking-clicks`, `autofill`, `app-lock`, `new-tab-widgets`, `caret-browsing`, `webview-runtime`, `minimum-font-probe`: correções no harness ou no script.
- [x] `scriptlet-injection`: o script esperava o frame já pronto; no WebKitGTK ele ainda está carregando nesse momento.
- [x] `system-wallpaper`: corrigido no Spark (papel de parede padrão do KDE, veja **Defeitos**).
- [x] `new-tab`: corrigido no Spark (títulos no histórico, veja **Defeitos**).
- [x] `quick-settings-blur`: o desfoque funciona; o WebKit escreve o raio como `28.799999px` e o script esperava o texto `28.8px`.
- [x] `privacy`: conferia o **Voltar** depois de mudar a proteção de um site. No Linux essa mudança recria a view da página, que começa sem histórico; é um limite conhecido ([registro de testes](../testing/privacy.md#mudança-de-proteção-na-aba-já-aberta)), então a conferência agora roda só no Windows, como no `site-protection-open-tab`.

Falham por defeito no Spark:

- [ ] `fingerprint-frames`: frames com endereço `data:` são bloqueados (veja **Regras de página são aplicadas a frames**).
- [ ] `audio-background`: o som agora chega ao visualizador; ele para depois de volume 0 e de volta a 100 (veja **Depois de silenciar e reativar o som de uma guia**). A página de teste também teve de responder a pedidos parciais: sem eles o GStreamer para um som em loop quando ele recomeça.

Falham por causa do WebKitWebDriver ou do teste, com a função funcionando:

- [ ] `navigation-corrections`, `fullscreen-corrections`: um clique do WebDriver não conta como do usuário, então o WebKit recusa a tela cheia, e o WebKitWebDriver solta o botão esquerdo em vez do botão do meio. Os dois foram conferidos à mão e funcionam.
- [ ] `split-tab-groups`: o painel focado muda porque o WebKitWebDriver dá o foco do teclado à view que inspeciona.
- [ ] `address-suggestions-motion`: a lista anima duas vezes em vez de uma. Provavelmente a mesma mudança de foco; **conferir à mão** que a lista de sugestões não repete a animação enquanto se digita.
- [ ] `tab-docking`: o WebKit não tem ancoragem de rolagem do CSS, então o script agora confere a posição de rolagem no Linux. Depois dessa mudança ele para antes, em `leaving the edge restores full native width`, uma etapa que tinha passado na rodada anterior. Arrastar com o WebDriver depende do ponteiro real da sessão; **conferir à mão**.
- [ ] `dark-mode-probe`: a página de teste mostra um vídeo feito do fluxo de um canvas, que o WebKitGTK não consegue mostrar, então a página nunca fica pronta.
- [ ] `media-pip-continuity`, `media-pip-fps`, `media-pip-shadow`: testam o player flutuante do Windows, que mostra um fluxo do vídeo (`captureStream`). O WebKitGTK não tem `captureStream` em elementos de vídeo, e no Linux o Spark copia os quadros para um canvas; esse caminho é testado pelo `media-linux`. Deveriam rodar só no Windows.

Para rodar um: `npm run test:native:build:fast` e depois `SPARK_NATIVE_DRIVER=/usr/bin/WebKitWebDriver npm run test:native -- --case <nome>`. Precisa do `tauri-driver` 2.1.0 em `.cache/native-tools` ([guia](../contributing/native-tests.md)).

### Verificações de código

- [ ] `cargo clippy --all-targets -- -D warnings` falha no Linux (33 erros em 04/12/2026).
- [x] `cargo fmt --check` acusa `src-tauri/src/lib.rs` (formatado em 04/12/2026).

## Do ambiente, não do Spark

Nesta máquina (Fedora KDE com o GNOME instalado depois) o Nautilus não está instalado, e as janelas de arquivos pelo portal do GNOME falham.
