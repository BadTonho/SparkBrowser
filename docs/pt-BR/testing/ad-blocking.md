# Testes: bloqueador de anúncios

[English](../../en/testing/ad-blocking.md) · [Índice, marcas e ambientes](README.md)

| Funcionalidade | Windows | Linux |
|---|---|---|
| [Bloqueio de rede pelas listas e exceção do escudo](#bloqueio-de-rede-pelas-listas-e-exceção-do-escudo) | ✅ 0.1.9 | ⬜ |
| [Atualização das listas, uma a uma e com novas tentativas](#atualização-das-listas) | 🟡 0.1.9 | 🟡 0.1.9 |
| [Remoção de anúncios do YouTube](#remoção-de-anúncios-do-youtube) | 🟡 0.2.2 | ⬜ |
| [Regras do escudo: assinadas, conferidas e atualizadas sem versão nova](#regras-do-escudo) | 🟡 0.2.2 | ⬜ |
| [Protótipo de injeção de scriptlets (só no app de testes)](#protótipo-de-injeção-de-scriptlets) | ✅ 0.1.9 | ⬜ |

## Bloqueio de rede pelas listas e exceção do escudo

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
