# Atualizações do bloqueador independentes das versões do app (planejado)

[English](../../en/roadmap/independent-adblock-updates.md)

Situação: ideia em estudo, registrada em 1º de dezembro de 2026. Só a etapa 1 da [ordem sugerida](#ordem-sugerida) está implementada.

Objetivo: corrigir o bloqueio de anúncios mais rápido do que o Spark é lançado. O motor vai junto com o app; as regras devem poder ser baixadas a qualquer momento.

## Como o Spark está hoje

| Parte | Atualiza sem lançar versão? |
|---|---|
| EasyList, EasyPrivacy e NoCoin, incluindo as regras de esconder elementos | **Sim**, cada uma 24 horas após o último download ([updates.rs](../../../src-tauri/src/privacy/filter_lists/updates.rs)) |
| Endereços e quantidade de listas | Não, são fixos no código |
| `youtube_ads.js`, `content_shield.js` e auto skip | Não, são embutidos com `include_str!` |
| `BLOCKED_DOMAINS` | Não |
| Motor `adblock-rust` | Não |

O YouTube provavelmente é a parte mais urgente: ele muda com frequência, e hoje cada correção exige uma versão nova do Spark. Veja [proteções contra rastreamento](../features/tracking-protection.md).

## Proposta: um pacote de proteção separado

Um repositório próprio (por exemplo, `spark-adblock`), com versão e publicação independentes, que o app consulta a cada poucas horas. Pode ser servido pelo GitHub Releases ou Pages e teria:

- **Um manifesto:** versão do pacote, versão mínima do app e hash de cada arquivo.
- **As correções:** o script do YouTube, o auto skip, os domínios bloqueados e regras próprias do Spark para correções urgentes.
- **A configuração das listas:** os endereços, para trocar ou adicionar uma lista sem lançar versão.

### Requisitos de segurança

Baixar regras é bem menos arriscado que **baixar JavaScript** que roda dentro das páginas dos usuários. Quem tomar o repositório poderia injetar código em sites com a sessão aberta.

1. **Assinar o pacote** (Ed25519/minisign). A chave pública vai no app; a privada fica fora do repositório e, de preferência, fora do CI. Só HTTPS e hash não ajudam se quem publica for comprometido.
2. **Recusar volta de versão:** nunca aceitar um pacote mais antigo que o instalado, mesmo assinado.
3. **Manter um fallback:** validar tudo antes de trocar; se falhar, continuar com a última versão boa ou a embutida, como as listas de filtros já fazem.
4. **Permitir reverter:** publicar o conteúdo antigo de novo com um número de versão maior.
5. Falhas de download e validação vão para o [log de erros](../features/error-log.md) e não podem derrubar o resto do app.

### Alternativa: scriptlets

Em vez de baixar scripts próprios do Spark, o app pode embutir uma **biblioteca de scriptlets** e deixar as regras `##+js(...)` escolherem qual executar e com quais parâmetros. O `adblock-rust` tem suporte a isso; o Spark ainda não usa. Isso traz as correções que a comunidade publica nas listas, mas:

- um scriptlet novo ou alterado ainda exige atualizar a biblioteca;
- é preciso conferir se a licença dos scriptlets do uBlock Origin (GPL) é compatível;
- dar a listas de terceiros acesso a scriptlets exige decidir em quais confiar;
- nem toda correção do uBlock Origin funcionaria nas web views do sistema.

## Repositórios públicos do Brave

Consultados em 1º de dezembro de 2026. O GitHub mostra os três como MPL-2.0 (os arquivos de licença em si não foram abertos).

| Repositório | Conteúdo | Para o Spark |
|---|---|---|
| [adblock-rust](https://github.com/brave/adblock-rust) | O motor de bloqueio | **Já é usado** (`adblock = "0.13.5"`) |
| [adblock-lists](https://github.com/brave/adblock-lists) | Listas do próprio Brave, como `brave-unbreak` (corrige sites quebrados), `brave-specific` e `brave-firstparty` | Podem ser baixadas e atualizadas sem lançar versão |
| [adblock-resources](https://github.com/brave/adblock-resources) | Scriptlets, recursos para o motor e o [catálogo de listas](https://github.com/brave/adblock-resources/blob/master/filter_lists/list_catalog.json) | A peça que falta para usar scriptlets |

O Brave não depende só das listas dele: o catálogo reúne fontes como EasyList, uBlock Origin e AdGuard, e as listas do Brave as complementam.

### O que dá para aproveitar

- **A arquitetura:** um catálogo diz quais listas baixar, de onde, quais vêm ativadas e que permissão cada uma tem para usar scriptlets (`permission_mask`). É um bom modelo para o manifesto acima.
- **As listas:** o ganho mais simples.
- **Os scriptlets:** segundo o README, o `pnpm build` gera um `resources.json` no formato que o `adblock-rust` lê. Não foi confirmado um arquivo pronto publicado.

### Cuidados

- **Não basta adicionar um endereço:** o Spark aceita exatamente três listas e exige cabeçalho `[Adblock` e uma quantidade mínima de regras (1.000 nas duas primeiras, 20 na terceira). Listas pequenas de correção podem ser rejeitadas; os arquivos do Brave não foram conferidos quanto a isso.
- **Scriptlets exigem mais que listas:** o app precisa carregar os recursos no motor e injetar o resultado nas páginas antes dos scripts delas, no Windows e no Linux. Ainda falta testar a compatibilidade com a versão do motor em uso.
- **Licenças:** a MPL-2.0 desses repositórios não vale automaticamente para as listas de terceiros do catálogo. O motor também aceita recursos no formato do uBlock Origin, que é GPL-3.0. A pasta de recursos não foi aberta para ver o que vem de lá; conferir antes de distribuir.
- **Servidores:** o Brave empacota as listas como componentes para o navegador dele. As páginas consultadas não trazem termos que permitam ou proíbam outros apps de usar os servidores de atualização. Não depender deles.
- **Controle:** baixar direto do GitHub do Brave faz uma mudança ou um erro de lá chegar aos usuários do Spark. Scriptlets são código, então cada versão deve ser revisada e distribuída no pacote assinado do Spark.
- **YouTube:** as entradas do Brave sobre YouTube que foram confirmadas tratam principalmente de Shorts, recomendações e distrações. Adicioná-las não garante que os anúncios sejam bloqueados.

## Ordem sugerida

1. **Melhorar a atualização atual (feito):** uma tentativa com falha é repetida após 5 minutos, 15 minutos, 1 hora e depois a cada 4 horas, e cada lista é atualizada separadamente, então uma fonte fora do ar não segura mais as outras. Veja [proteções contra rastreamento](../features/tracking-protection.md).
2. **Adicionar as listas de correção do Brave,** como a `brave-unbreak`, depois de testá-las no Spark, usando o catálogo do Brave como modelo.
3. **Criar o pacote assinado só com dados:** configuração das listas, domínios e regras de correção do Spark. Baixo risco.
4. **Tirar do binário os detalhes do YouTube:** manter a lógica no app e baixar só a configuração, como os campos a remover (`adPlacements`, `adSlots`) e os seletores. Se o YouTube mudar a técnica, o script ainda precisa ser atualizado.
5. **Avaliar scriptlets ou JavaScript remoto** só se os passos acima não bastarem.

## A decidir

- Quando uma versão nova de script passa a valer. O script é injetado quando a página é preparada, então aplicá-lo em abas novas ou após reiniciar é mais simples do que trocá-lo em páginas abertas.
