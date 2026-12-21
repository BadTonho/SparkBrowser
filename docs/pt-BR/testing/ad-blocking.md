# Testes: bloqueador de anúncios

[English](../../en/testing/ad-blocking.md) · [Índice, marcas e ambientes](README.md)

| Funcionalidade | Windows | Linux |
|---|---|---|
| [Bloqueio de rede pelas listas e exceção do escudo](#bloqueio-de-rede-pelas-listas-e-exceção-do-escudo) | ✅ 0.2.4-beta.2 | ⬜ |
| [Atualização das listas, uma a uma e com novas tentativas](#atualização-das-listas) | 🟡 0.1.9 | 🟡 0.1.9 |
| [Remoção de anúncios do YouTube](#remoção-de-anúncios-do-youtube) | 🟡 0.2.4-beta.2 | ⬜ |
| [Regras do escudo: assinadas, conferidas e atualizadas sem versão nova](#regras-do-escudo) | 🟡 0.2.2 | ⬜ |
| [Protótipo de injeção de scriptlets (só no app de testes)](#protótipo-de-injeção-de-scriptlets) | ✅ 0.1.9 | ⬜ |

## Bloqueio de rede pelas listas e exceção do escudo

- **Exceções em quadros, 2026-12-21, 0.2.4-beta.2, árvore de trabalho sobre `53422e57`, Windows, Node 24.18 e WebView2 isolado.** Os 891 testes JavaScript passaram. O cenário nativo `shield-frames` confirmou que a página principal, um quadro vazio, um quadro de terceiros e seu quadro interno respeitam a exceção do site. Alterar a configuração por site ou global com a guia em segundo plano atualizou os filtros sem recarregar os documentos. Falta testar no Linux. Os testes de listas de filtros e persistência do escudo também passaram. Após duas tentativas em que a troca de Privacidade para Configurações rápidas por clique sintético excedeu o tempo, o cenário de privacidade passou com um clique do WebDriver.

- **Windows, 2026-12-21, 0.2.4-beta.2, árvore de trabalho sobre `53422e57`, compilação isolada com WebView2.** Passaram os cenários `filter-lists`, `persistence-shield` e `privacy`. Desativar e reativar o bloqueio de rastreadores atualizou os estilos na página em segundo plano sem recarregá-la. Falta testar no Linux.

- **Como testar:** cenário `filter-lists`.
- **Windows:** 2026-12-01, 0.1.9, commit `4e2394b`, W-nativo. Um script coberto pela EasyList não chegou ao servidor de teste; com a exceção do site ele carregou, e a exceção continuou após reiniciar.
- **Reexecução no Windows:** 2026-12-02, 0.1.9 em desenvolvimento, commit `51d15cc`, Windows 11 build 26300 com WebView2 158.0.4370.45 e o app isolado compilado no perfil de lançamento. O cenário `filter-lists` passou.
- **Linux:** no Linux o cenário não confere o bloqueio do script, só a exceção e a persistência. Conferir o bloqueio manualmente.

## Atualização das listas

Cada lista vence e é atualizada separadamente; falhas são tentadas de novo após 5 min, 15 min, 1 h e depois a cada 4 h.

- **Como testar:** testes `filter_lists` do Rust; no app, abrir sem internet com as listas vencidas, conferir no [log de erros](../features/error-log.md) qual lista falhou, reconectar e esperar a nova tentativa.
- **Windows:** 2026-12-01, 0.1.9, commit `67ba5b4`, W-auto: download simulado, incluindo falha de uma lista, lista inválida, cache antigo e sequência de esperas. Os testes Rust passaram de novo no commit `4e2394b`.
- **Falta:** rede real e falta de internet no app aberto.
- **Linux:** 2026-12-02, 0.1.9 em desenvolvimento, commit `51d15cc`, Ubuntu 22.04 no GitHub Actions. A suíte Rust passou com atualizações e novas tentativas simuladas. Faltam os testes com rede real e em uma página do WebKitGTK aberta após uma atualização de lista. [Resultados do CI](README.md#validação-automatizada-da-019)

## Remoção de anúncios do YouTube

- **Conta logada, 2026-12-21, 0.2.4-beta.2, árvore de trabalho sobre `53422e57`, Windows, build `tauri dev` com o perfil de uso diário.** A conta que mostrava o aviso "Bloqueadores de anúncios violam os Termos de Serviço do YouTube" com o instalador 0.2.4-beta.2 (gerado em 2026-12-17, sem esta correção) abriu um vídeo com as proteções do `youtube.com` desligadas e o escudo global ligado. O anúncio em vídeo tocou com o botão Pular, o aviso não apareceu e o Auto skip ads apareceu desligado e indisponível. O teste foi manual e curto (alguns vídeos); falta testar no Linux.

- **Verificação dos quadros, 2026-12-21, 0.2.4-beta.2, árvore de trabalho sobre `53422e57`, Windows, WebView2 isolado.** O teste `node tools/testing/auto-skip-youtube.mjs --shield-off --check-frames` rodou sem login e com o Auto skip desligado. Antes da correção, um quadro de publicidade do Google ainda tinha o filtro de requisições e o CSS do Spark. Depois, nenhum dos dois apareceu nos quadros vazios nem em `tpc.googlesyndication.com`. Das 19 amostras, 14 mostraram anúncio em reprodução e as três últimas mostraram o vídeo tocando, sem avisos. Faltam testar em uma conta afetada e no Linux.

- **Windows, 2026-12-21, 0.2.4-beta.2, árvore de trabalho sobre `53422e57`, compilação isolada com WebView2.** Com o Auto skip ads salvo como ligado e as proteções do site desligadas, `node tools/testing/auto-skip-youtube.mjs --shield-off` confirmou a pausa no painel. Após duas tentativas em que o WebDriver excedeu o tempo de carregamento da página, o teste passou a esperar diretamente pelo player. Das 29 amostras de um vídeo público sem login, 23 mostraram anúncio em reprodução e as três últimas mostraram o vídeo tocando. Não houve aviso nem sinal de filtragem pelo Spark.

- **Windows, 2026-12-21, 0.2.4-beta.2, árvore de trabalho sobre `53422e57`, Node 24.18.** Os 890 testes JavaScript passaram. Páginas simuladas do YouTube confirmaram o cancelamento de cliques pendentes, a ausência de alvos para cliques nativos e de avanços no anúncio, a preservação dos novos dados do player, as mudanças de exceção e o botão em pausa. Faltam testar no Linux e em uma conta que recebeu o aviso.

- **Como testar:** `tests/youtube-ads.test.mjs`; no app, assistir a vídeos com o escudo ligado e desligado.
- **Windows:** 2026-12-01, 0.1.9, commit `4e2394b`, W-auto: passou em uma página **simulada**.
- **Linux:** 2026-12-02, 0.1.9 em desenvolvimento, commit `51d15cc`, Ubuntu 22.04 no GitHub Actions. Os testes JavaScript passaram em página simulada. [Resultados do CI](README.md#validação-automatizada-da-019)
- **Windows, regras:** Sobre `e1b9b1e` + alterações locais, 2026-12-08, 0.2.2 em desenvolvimento, Windows 11 build 26300, W-auto: o script agora lê as listas das [regras do escudo](#regras-do-escudo), e os testes JavaScript passaram de novo com as regras embutidas no Spark numa página simulada.
- **Linux:** não testado desde que o script passou a ler as regras do escudo.
- **Falta:** verificar no YouTube real se os anúncios são bloqueados. Nenhum teste desta data mostra isso.

## Regras do escudo

As regras próprias do escudo vêm assinadas do [spark-filters](https://github.com/TonhoStudios/spark-filters) ([Regras do escudo](../features/shield-rules.md)).

- **Como testar:** os testes Rust de `privacy::shield_rules` e `security::signed`, o `tests/shield-rules.test.mjs` e o ignorado `downloads_and_verifies_the_published_rules`; no app, publicar uma mudança e esperar a próxima verificação.
- **Windows:** 2026-12-08, 0.2.2 em desenvolvimento, commit `e1b9b1e` + alterações locais, Windows 11 build 26300, W-auto. `cargo clippy --all-targets` (0 avisos), a suíte Rust e os testes JavaScript (824) passaram. Os testes aceitam regras assinadas e recusam outra chave, um payload alterado, seletores que poderiam fechar a própria regra CSS ou importar algo, um domínio de topo sozinho, nomes com espaços e regras para um Spark mais novo. O workflow do spark-filters ([execução de `9ade086`](https://github.com/TonhoStudios/spark-filters/actions)) conferiu, assinou e fez o commit do serial 2, e o teste ignorado o baixou do GitHub e conferiu. **Não testado:** regras novas chegando com o app aberto, uma página aberta depois disso e o YouTube real.
- **Linux:** não testado.

## Protótipo de injeção de scriptlets

Não chega aos usuários. Veja o [estudo](../roadmap/scriptlet-feasibility.md).

- **Como testar:** cenário `scriptlet-injection` e `node tools/testing/scriptlet-youtube.mjs`.
- **Windows:** 2026-12-01, 0.1.9, W-nativo. `scriptlet-injection` no commit `4e2394b`: antes do primeiro script da página, navegações, política de segurança rígida e quadros. YouTube no commit `6ff76d5`: antes dos scripts da página e mantido na navegação interna. Não mostra que anúncios são bloqueados.
- **Falta:** quadros com `sandbox`.
- **Linux:** o roteiro espera que o quadro da mesma origem seja alcançado pelo documento em branco (`complete`), um comportamento visto no WebView2.
