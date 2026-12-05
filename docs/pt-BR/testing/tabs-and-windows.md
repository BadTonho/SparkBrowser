# Testes: abas, janelas e sessão

[English](../../en/testing/tabs-and-windows.md) · [Índice, marcas e ambientes](README.md)

Cada cenário passou, mas **o que ele cobre não foi comparado com a funcionalidade inteira**, por isso 🟡. Windows: W-nativo, 2026-12-01, 0.1.9. No Linux, rodar os mesmos cenários; o suporte deles lá não foi conferido.

| Funcionalidade | Windows | Linux | Cenários | Commit (Windows) |
|---|---|---|---|---|
| Criação, troca e descarte repetido de abas | 🟡 0.1.9 | ⬜ | `tab-churn` | `4e2394b` |
| Listas de abas na tela dividida | 🟡 0.1.9 | ⬜ | `split-tab-groups`, `downloads-popover` | Alterações locais sobre `a8a2305` |
| Encaixe de aba em segundo plano no próprio painel | ✅ 0.1.9 | ⬜ | `tab-docking`, `tab-drag-lifecycle.test.mjs` | Alterações locais sobre `51d15cc` |
| Persistência da tela dividida | 🟡 0.1.9 | ⬜ | `persistence-split` | `6ff76d5` |
| Persistência do escudo | 🟡 0.1.9 | ⬜ | `persistence-shield` | `4e2394b` |
| Encerramento protegido | 🟡 0.1.9 | 🟡 0.2.0 | `shutdown` | `4e2394b`; Linux: `b17ee2c0` + alterações locais |
| Linux: configurações mudadas pouco antes de fechar são mantidas | ➖ | 🟡 0.2.0 | `shutdown`, `shutdown-skip.test.mjs` | Linux: `b17ee2c0` + alterações locais |
| Revisão ao fechar: downloads de páginas perdidos pelo nome, downloads antigos ignorados, "Não perguntar de novo" só quando vale | ⬜ | ⬜ | — | — |
| Recuperação de sessão | 🟡 0.1.9 | ⬜ | `recovery` | `4e2394b` |
| Várias janelas | 🟡 0.1.9 | ⬜ | `browser-windows` | `6ff76d5` |
| Abas fechadas | 🟡 0.1.9 | ⬜ | `closed-tabs` | `6ff76d5` |
| Limpeza de abas efêmeras | 🟡 0.1.9 | ⬜ | `ephemeral-cleanup` | `6ff76d5` |
| Diagnóstico de abas | 🟡 0.1.9 | ⬜ | `tab-diagnostics` | `6ff76d5` |
| Workspaces: seletor e persistência | 🟡 0.1.9 | ⬜ | `workspace-switcher`, `persistence-workspaces` | `6ff76d5` |
| Identidades no backup | 🟡 0.1.9 | ⬜ | `backup-identities` | `6ff76d5` |
| Backup v8: aparência, presets de papel de parede, privacidade por site e histórico recente | ⬜ | ⬜ | — | — |
| Backup v8: metadados de extensões e reinstalação da Chrome Web Store ao restaurar | ⬜ | ⬜ | — | — |
| Backup v8: cofre de senhas criptografado (exportação opcional, mesclagem e substituição) | ⬜ | ⬜ | — | — |
| Prévia da guia seguindo o tema ativo e o modo Vidro Líquido | ⬜ | ⬜ | — | — |
| Linux: prévia ao lado da guia, e prévias da guia e de arraste sem fechar o Spark | ➖ | 🟡 0.2.0 | `tab-preview-surfaces.test.mjs` | Linux: alterações locais sobre `f63ddfa9` |
| Linux: reordenar guias arrastando | ➖ | ✅ 0.2.0 | Teste manual | Linux: `b17ee2c0` + alterações locais |
| Linux: cancelar o arraste de uma guia com Esc | ➖ | ✅ 0.2.0 | Teste manual | Linux: `b17ee2c0` + alterações locais |
| Atualizações automáticas: AppImage do Linux, e o instalador do Windows depois da limpeza de saída compartilhada | 🟡 0.2.0 | ⬜ | Testes unitários Rust (`updates::`) | Alterações locais sobre `1b68dad` |
| Linux: um reinício reabre o arquivo AppImage e espera o processo anterior | ➖ | ⬜ | — | — |
| Linux: o Spark nas centrais de programas (metadados AppStream no .deb, .rpm e AppImage) | ➖ | ⬜ | `linux-metainfo.test.mjs`; `appstreamcli validate` no CI do Linux | — |
| Linux: pacote do Fedora pelo Copr, atualizado pelo `dnf upgrade` | ➖ | 🟡 0.1.9 | `copr.test.mjs` | — |
| Linux: o `.deb` adiciona o repositório APT do Spark, atualizado pelo `apt upgrade` | ➖ | 🟡 0.2.0 | `apt-repo.test.mjs` | — |

- **Encaixe de aba em segundo plano no Windows** passou em 2026-12-02 para a 0.1.9 em desenvolvimento, com alterações locais sobre `51d15cc`, no Windows 11 build 26300 com WebView2 158.0.4370.45. O build isolado `fast` permitiu arrastar uma aba em segundo plano para o próprio painel e confirmou que a página anterior ficou no mesmo grupo e que a proporção da divisão foi preservada. A regressão JavaScript também passou. A verificação nativa no Linux está pendente.

- **Listas de abas na tela dividida no Windows** passaram em 2026-12-02 para a 0.1.9 em desenvolvimento, com alterações locais sobre `a8a2305`, no Windows 11 build 26300 com WebView2 158.0.4370.45. O build isolado `fast` passou em `split-tab-groups` com várias larguras e proporções. A regressão `downloads-popover` reproduziu o erro do observador de tamanho em 780 × 620 no build anterior e passou no build corrigido, com os dois painéis visíveis após a restauração. A verificação nativa no Linux está pendente.

- **Encerramento protegido e configurações mantidas ao fechar (Linux):** 2026-12-04, 0.2.0 em desenvolvimento, alterações locais sobre `b17ee2c0`, Fedora 45, KDE no Wayland, WebKitGTK 2.54.3, build de testes nativos `fast`. Antes da correção, o `shutdown` falhava sempre: um valor gravado no `localStorage` logo antes de fechar sumia ao reabrir; passava com 1 s de espera no script e falhava com 0,3 s. Depois da correção (janelas escondidas, espera de 1 s, nova fase `closing` que não mostra nada) o `shutdown` passou três vezes seguidas sem espera no script, e o `shutdown-skip.test.mjs` passou. Não testado: fechar à mão e ver que uma configuração mudada fica, e quanto o fechamento parece demorar. O Windows só recebe a fase `closing` (sem espera) e não foi testado depois desta mudança.
- **Prévia da guia no Linux:** 2026-12-04, 0.2.0 em desenvolvimento, alterações locais sobre `f63ddfa9`, Fedora 45, GNOME no Wayland, WebKitGTK 2.54.3, teste manual de um build `debug` feito pelo usuário. O cartão foi visto abaixo da guia em vez de no meio da tela; depois da correção da sombra, o usuário informou que funcionou. O fechamento de guias e a prévia de arraste para dividir não foram relatados item a item, e as guias verticais, o X11 e outros ambientes não foram testados. A posição e a sombra do cartão não foram testadas no Windows.

- **Dividir arrastando uma guia no Linux:** 2026-12-04, 0.2.0 em desenvolvimento, alterações locais sobre `b609d823`, Fedora 45, GNOME no Wayland, teste manual de um build `debug` feito pelo usuário: depois que a prévia passou para dentro da janela do navegador, arrastar uma guia criou a divisão. A reordenação, o cancelamento com Esc e o cartão de prévia depois desta mudança não foram relatados.
- **Reordenar guias no Linux:** 2026-12-04, 0.2.0 em desenvolvimento, alterações locais sobre `b17ee2c0`, Fedora 45, GNOME no Wayland, teste manual de um build `debug` feito pelo usuário: as guias foram reordenadas arrastando. As guias verticais, o cancelamento com Esc e o X11 não foram relatados.
- **Esc, cartão de prévia e fechar guias no Linux:** 2026-12-04, 0.2.0 em desenvolvimento, alterações locais sobre `b17ee2c0`, Fedora 45, GNOME no Wayland, teste manual de um build `debug` feito pelo usuário: o Esc cancelou o arraste de uma guia, o cartão de prévia que deixa o mouse atravessar funcionou e guias foram fechadas várias vezes sem problema. A linha do cartão de prévia continua 🟡: faltam as guias verticais e o X11.

- **Atualizações automáticas (AppImage):** 2026-12-05, 0.2.0 em desenvolvimento, alterações locais sobre `1b68dad`, Windows 11 build 26300. A suíte Rust (que decide quando um AppImage pode se atualizar e confere que a atualização de AppImage pertence à release e tem assinatura), `updater_signatures` e os cenários nativos `webview-runtime` e `shutdown` (o reinício do motor agora abre `current_binary`) passaram. **Não testado:** uma atualização real no Windows depois que a limpeza de saída passou para uma função compartilhada, e tudo no Linux, onde esse código não foi compilado. No Linux: publique duas releases beta com AppImage, rode a mais antiga a partir de `~/Applications`, deixe-a encontrar, baixar e instalar a mais nova com **Reiniciar para atualizar** e de novo na abertura seguinte, e confira a versão, a sessão restaurada e que não aparece "saída inesperada". Teste também um AppImage numa pasta só de leitura (precisa falhar com aviso) e o reinício do motor a partir de um AppImage.

- **O Spark nas centrais de programas (Linux):** 2026-12-05, 0.2.0 em desenvolvimento, alterações locais sobre `0a22d27`. `src-tauri/resources/linux/org.spark.browser.metainfo.xml` é instalado em `/usr/share/metainfo` pelos três pacotes Linux; `linux-metainfo.test.mjs` passou no Windows (o id, o atalho, o binário, a versão e os dois idiomas batem com o app). **Não testado:** o `appstreamcli validate` (roda no CI do Linux, ainda não rodou) e como o GNOME Software e o Discover o mostram.

- **Pacote do Fedora pelo Copr (Linux):** 2026-12-05, 0.2.0 em desenvolvimento, `91da1f0`. `copr.test.mjs` passou no Windows (o workflow só roda para releases estáveis publicadas, preenche todos os marcadores da receita e mantém o token fora dos scripts; a receita substitui o pacote `spark`; a release publica o rpm com o nome que o workflow baixa). **Não testado:** o workflow em si, a criação do pacote fonte e a compilação no Copr (não há `rpmbuild` aqui), e instalar e atualizar no Fedora. Para testar: rodar **Actions → Fedora (Copr)** com `v0.1.9`, depois no Fedora `sudo dnf copr enable tonho/SparkBrowser`, `sudo dnf install spark-browser`, abrir o Spark e, depois da próxima release estável, conferir se o `sudo dnf upgrade` a traz; também instalar antes o `.rpm` do GitHub e conferir se o `spark-browser` o substitui.
- **Pacote do Fedora pelo Copr, instalação (Linux):** 2026-12-05, pacote publicado `spark-browser` 0.1.9-1.fc45 (release 0.1.9, `2462bd8`), Fedora 45 KDE Plasma no Wayland, à mão. `sudo dnf copr enable tonho/SparkBrowser` e `sudo dnf install spark-browser` funcionaram, a chave de assinatura foi importada, o `spark-browser` substituiu o pacote `spark` 0.1.9 instalado antes, e o Spark abriu depois. **Falta:** receber uma release estável mais nova pelo `sudo dnf upgrade` e pelo GNOME Software.
- **Repositório APT do `.deb` (Linux):** 2026-12-05, 0.2.0 em desenvolvimento, alterações locais sobre `5df27a8`, simulado em containers `podman` (Debian stable, Ubuntu 24.04 e 22.04) no Fedora 45. O `.deb` 0.1.9 publicado foi reempacotado com os novos scripts como 0.2.0 e 0.2.1, assinado com uma chave descartável e servido por HTTP local. O pacote adicionou o arquivo de fontes, o `apt upgrade` passou da 0.2.0 para a 0.2.1, uma reinstalação manteve `Enabled: no`, a remoção apagou o arquivo, e uma chave ausente ou diferente foi recusada. Não apareceu outro pacote `spark` nessas distribuições. No mesmo dia, um `.deb` gerado pelo Tauri no Fedora com a chave pública real foi instalado e removido num container Debian stable: os scripts e a chave eram iguais aos arquivos do repositório, o arquivo de fontes foi adicionado e depois removido (o Spark não foi aberto). **Falta:** o workflow de release, o download pelo endereço do GitHub, um sistema com desktop e seu atualizador, e abrir o Spark depois da atualização.
