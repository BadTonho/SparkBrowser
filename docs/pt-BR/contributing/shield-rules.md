# Regras do escudo (mantenedores)

[English](../../en/contributing/shield-rules.md)

Como mudar as [regras do escudo](../features/shield-rules.md) e como o Spark as lê.

## Onde ficam

No [TonhoStudios/spark-filters](https://github.com/TonhoStudios/spark-filters), ligado aqui como submodule do git em [`tools/spark-filters`](../../../tools/spark-filters). O README dele explica cada campo e cada verificação.

- Clone com `git clone --recurse-submodules`, ou rode `git submodule update --init`.
- O Spark compila sem o submodule: o CI e os pacotes não o baixam.

## Mudar uma regra

1. Edite `rules/shield.json` em `tools/spark-filters`. Confira com `scripts/check-rules.sh rules/shield.json` (precisa de `jq`).
2. Faça commit e push **no spark-filters**, na `main` ou por pull request (pull requests só rodam a verificação).
3. O workflow **Publish rules** confere as regras, as assina com o secret `FILTERS_SIGNING_KEY`, aumenta o serial e faz o commit de `published/shield.json`.
4. As instalações do Spark recebem em até 6 horas. Traga o novo commit para este repositório com `git submodule update --remote tools/spark-filters`.

Uma regra que precisa de um Spark mais novo (porque um script aprendeu algo novo) deve aumentar o `min_spark` na mesma mudança. As versões mais antigas mantêm as regras que já têm.

## Como o Spark as usa

O código fica em [`src-tauri/src/privacy/shield_rules/`](../../../src-tauri/src/privacy/shield_rules/mod.rs):

- `PUBLIC_KEYS` guarda a metade pública da chave do spark-filters. As assinaturas são conferidas por `crate::security::signed`, o mesmo código do manifesto do FFmpeg, mas com outra chave.
- `bundled.json` é uma cópia de `published/shield.json` embutida no Spark. O serial dela é o menor que o Spark aceita.
- `check` repete todas as verificações do `scripts/check-rules.sh`. Mantenha os dois iguais.
- `current()` devolve as regras em uso. O `adblock_engine::should_block_url` a lê a cada verificação. O `build_content_shield_script_with_exceptions` e o `auto_skip::initializer` a escrevem nos scripts da página quando uma web view é criada.
- `start_updates` confere o `published/shield.json` no GitHub 2 minutos depois de abrir e a cada 6 horas.

Ao preparar uma versão do Spark, copie o `published/shield.json` atual para `src-tauri/src/privacy/shield_rules/bundled.json`. Com o submodule baixado, o `tests/shield-rules.test.mjs` falha enquanto a cópia for mais antiga. O teste Rust `the_bundled_rules_are_signed_and_valid` confere a cópia, e o ignorado `downloads_and_verifies_the_published_rules` confere o arquivo publicado (`cargo test --lib published_rules -- --ignored`).

## A chave de assinatura

- A chave privada é o secret `FILTERS_SIGNING_KEY` do environment `signing` do spark-filters, que só workflows rodando a partir da `main` conseguem ler. O workflow a confere com a chave pública antes de assinar. O mantenedor guarda uma cópia offline, fora de qualquer repositório.
- É uma chave diferente da do spark-tools: uma chave de regras vazada pode mudar o que o escudo esconde ou bloqueia, mas nunca autorizar um programa.
- Para trocar a chave, adicione a nova chave pública em `PUBLIC_KEYS` e lance uma versão do Spark primeiro. Só depois troque o secret e o `keys/signing-key.pub.pem` no spark-filters.
