# Testes: navegação e páginas

[English](../../en/testing/browsing.md) · [Índice, marcas e ambientes](README.md)

Cada cenário passou, mas **o que ele cobre não foi comparado com a funcionalidade inteira**, por isso 🟡. Windows: W-nativo, 2026-12-01, 0.1.9. No Linux, rodar os mesmos cenários; o suporte deles lá não foi conferido.

| Funcionalidade | Windows | Linux | Cenários | Commit (Windows) |
|---|---|---|---|---|
| Voltar, avançar e troca do escudo sem recarregar | 🟡 0.1.9 | ⬜ | `navigation` | `6ff76d5` |
| Nova guia | 🟡 0.1.9 | ⬜ | `new-tab` | `6ff76d5` |
| Pop-ups de sites | 🟡 0.1.9 | ⬜ | `site-popup` | `6ff76d5` |
| Modo escuro forçado | 🟡 0.1.9 | ⬜ | `forced-dark` | `6ff76d5` |
| Preenchimento automático | 🟡 0.1.9 | ⬜ | `autofill` | `6ff76d5` |
| Botões de função da página abaixo da barra de pesquisa na barra lateral vertical | ⬜ | ⬜ | — | — |
| Desfoque real do fundo e contraste da janela de downloads nos modos Vidro / Vidro Líquido | ⬜ | ⬜ | — | — |
| Botões de abrir arquivo, abrir local do arquivo e copiar link na lista de downloads | ⬜ | ⬜ | — | — |
| Ícones embutidos de executáveis e prévias de mais formatos em Downloads | 🟡 0.1.9 | ⬜ | `downloads-list`, testes de prévia em Rust | `beb7557` + alterações locais |
| Níveis de segurança dos downloads para tipos de arquivo de risco | 🟡 0.1.9 | ⬜ | `download-security`, testes de downloads em Rust, verificação visual no Edge | `ba777c1` + alterações locais |
| Cancelar um download não registra mais aviso de arquivo parcial ausente; downloads interrompidos no Windows registram o motivo | 🟡 0.1.9 | ⬜ | `downloads` | — |
| Arquivo perigoso iniciado por uma página pergunta Manter / Descartar em vez de travar em 100% | ✅ 0.1.9 | ➖ | `downloads` | — |
| Vigia dos downloads iniciados por páginas no Windows (lista acompanha o WebView2, travamentos registrados) | 🟡 0.1.9 | ➖ | `downloads` | — |
| Papel de parede animado Micro-ondas | ⬜ | ⬜ | — | — |
| Arrastar a janela pela barra lateral vertical com a barra de pesquisa dentro dela | ⬜ | ⬜ | — | — |
| Registro como navegador padrão e abertura de links HTTP/HTTPS externos | 🟡 0.2.0 | ⬜ | `default-browser.test.mjs`, testes Rust `launch_action` e `default_browser` | alterações locais |

## Detalhes

- **Visual do controle de segurança dos downloads (Windows):** 2026-12-02, 0.1.9, alterações locais sobre `ba777c1`. A trilha do controle foi atualizada para exibir verde em Bloquear, amarelo em Perguntar e vermelho em Permitir. A verificação visual das novas cores por nível ainda está pendente no Windows (WebView2) e no Linux (WebKitGTK).

- **Níveis de segurança dos downloads (Windows):** 2026-12-02, 0.1.9, alterações locais sobre `ba777c1`, W-native. O cenário `download-security` passou nos três níveis com arquivos comuns e de risco iniciados por página e por URL direta, incluindo uma URL sem extensão com nome de executável na resposta. Conferiu as três posições do controle deslizante, o arraste, as setas do teclado e a confirmação ou o cancelamento ao escolher Permitir. Também conferiu Manter e Descartar, limpeza de parciais, alteração do parcial após a verificação, falha de checksum no modo Permitir, persistência da preferência e descarte de tarefas sem resposta após uma reinicialização forçada. Três downloads chegaram à confirmação sem ocupar as duas vagas de transferência. Os testes Rust cobriram a preferência do perfil e a classificação por extensão. A validação nativa no Linux está pendente.

- **Prévias de downloads (Windows):** 2026-12-02, 0.1.9, mudança ainda não commitada sobre `beb7557`, W-native. O cenário `downloads-list` passou com Poppler 26.09 e FFmpeg 9.0.2 no `PATH` e passou novamente sem as duas ferramentas. Conferiu o ícone por tipo durante a transferência, o ícone PE embutido após a conclusão, o mesmo ícone no histórico para um arquivo de 34 MiB, prévias sem cortes em áreas de 40 × 40 px e o ícone por tipo para arquivos ausentes ou inválidos. Com as ferramentas instaladas, exibiu a primeira página de um PDF e o primeiro quadro de um MP4 com metadados após os dados de mídia. Os testes de prévia em Rust também passaram, incluindo a decodificação de WebP. Ainda faltam no Windows os cenários com MOV, WebM e MKV e o limite de tempo do conversor. O teste nativo no Linux está pendente.

- **Vigia dos downloads iniciados por páginas (Windows):** 2026-12-02, 0.1.9, mudança ainda não commitada sobre `d288c5a`, W-native. O cenário `downloads` passou. Antes da correção de Manter / Descartar, clicar em **Download para Windows** no `minecraft.net` deixava o instalador de 32,3 MB em andamento em 100%, e a vigia registrou `native download stalled` no log de erros depois de 30 s, como previsto. Ainda falta: a lista se corrigindo depois de eventos perdidos não foi observada, por isso 🟡. Linux é ➖: lá os downloads nativos não usam o WebView2.
- **Arquivo perigoso Manter / Descartar (Windows):** 2026-12-02, 0.1.9, mudança ainda não commitada sobre `d288c5a`, W-native. O cenário `downloads` serve `setup.exe` a partir de uma página de teste e confere que a tarefa espera como `AwaitingConfirmation`, que o painel abre sozinho com os botões, que **Manter** conclui o download byte a byte e que **Descartar** cancela sem deixar arquivo parcial. Conferido também à mão com o botão real **Download para Windows** do `minecraft.net`: Manter concluiu o instalador, Descartar cancelou, e o painel abriu com o foco dentro da página. Linux é ➖: essa verificação é do WebView2.
- **Arquivo parcial ausente ao cancelar / motivo da interrupção (Windows):** 2026-12-02, 0.1.9, W-native. Descartar e cancelar downloads nativos nas execuções acima não gravou nenhum aviso `NotFound`. Não observado: uma interrupção pelo WebView2 com o motivo no log, por isso 🟡. Linux não testado.
- **Registro como navegador padrão e abertura de links HTTP/HTTPS externos (Windows):** 2026-12-03, 0.2.0, alterações locais, W-auto. Passaram os testes unitários em Rust (`default_browser` 4/4, `launch_action` 3/3), a suíte completa de testes JavaScript incluindo `tests/default-browser.test.mjs`, `svelte-check`, build do frontend, `architecture:check`, `security:check`, `cargo fmt` e `cargo clippy --all-targets -- -D warnings`. Ainda pendente: verificação manual do instalador NSIS empacotado, confirmação nos Aplicativos padrão do Windows e abertura real de links externos no Windows e no Linux.
