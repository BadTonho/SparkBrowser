# Atualizações do bloqueador independentes das versões do app (planejado)

[English](../../en/roadmap/independent-adblock-updates.md)

Situação: ideia em estudo, registrada em 1º de dezembro de 2026. Na [ordem sugerida](#ordem-sugerida), a etapa 1 está implementada e o estudo da etapa 2 está feito.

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

Consultados em 1º de dezembro de 2026. O GitHub mostra os três como MPL-2.0 (dos arquivos de licença, só o do `adblock-lists` foi aberto, e é MPL 2.0).

| Repositório | Conteúdo | Para o Spark |
|---|---|---|
| [adblock-rust](https://github.com/brave/adblock-rust) | O motor de bloqueio | **Já é usado** (`adblock = "0.13.5"`) |
| [adblock-lists](https://github.com/brave/adblock-lists) | Listas do próprio Brave, como `brave-unbreak` (principalmente correções de sites quebrados), `brave-specific` e `brave-firstparty` | Podem ser baixadas e atualizadas sem lançar versão |
| [adblock-resources](https://github.com/brave/adblock-resources) | Scriptlets, recursos para o motor e o [catálogo de listas](https://github.com/brave/adblock-resources/blob/master/filter_lists/list_catalog.json) | A peça que falta para usar scriptlets |

O Brave não depende só das listas dele: o catálogo reúne fontes como EasyList, uBlock Origin e AdGuard, e as listas do Brave as complementam.

### O que dá para aproveitar

- **A arquitetura:** um catálogo diz quais listas baixar, de onde, quais vêm ativadas e que permissão cada uma tem para usar scriptlets (`permission_mask`). É um bom modelo para o manifesto acima.
- **As listas:** as mais simples de baixar, com os limites descritos na [análise](#análise-dos-arquivos-das-listas).
- **Os scriptlets:** segundo o README, o `pnpm build` gera um `resources.json` no formato que o `adblock-rust` lê. Não foi confirmado um arquivo pronto publicado.

### Cuidados

- **Não basta adicionar um endereço:** o Spark aceita exatamente três listas e exige cabeçalho `[Adblock` e uma quantidade mínima de regras (1.000 nas duas primeiras, 20 na terceira). Veja a [análise](#análise-dos-arquivos-das-listas).
- **Scriptlets exigem mais que listas:** o app precisa carregar os recursos no motor e injetar o resultado nas páginas antes dos scripts delas, no Windows e no Linux. Ainda falta testar a compatibilidade com a versão do motor em uso.
- **Licenças:** a MPL-2.0 desses repositórios não vale automaticamente para as listas de terceiros do catálogo. O motor também aceita recursos no formato do uBlock Origin, que é GPL-3.0. A pasta de recursos não foi aberta para ver o que vem de lá; conferir antes de distribuir.
- **Servidores:** o Brave empacota as listas como componentes para o navegador dele. As páginas consultadas não trazem termos que permitam ou proíbam outros apps de usar os servidores de atualização. Não depender deles.
- **Controle:** baixar direto do GitHub do Brave faz uma mudança ou um erro de lá chegar aos usuários do Spark. Scriptlets são código, então cada versão deve ser revisada e distribuída no pacote assinado do Spark.
- **YouTube:** as entradas do Brave sobre YouTube que foram confirmadas tratam principalmente de Shorts, recomendações e distrações. Adicioná-las não garante que os anúncios sejam bloqueados.

## Análise dos arquivos das listas

Arquivos baixados e lidos em 1º de dezembro de 2026. As contagens são aproximadas, feitas pelo texto das regras. As listas **não** foram carregadas no motor do Spark nem testadas em sites, e mudam com frequência.

| Lista | Regras | Rede | Scriptlets | O que é |
|---|---|---|---|---|
| [`brave-unbreak.txt`](https://github.com/brave/adblock-lists/blob/master/brave-unbreak.txt) (raiz) | 899 | 443 (213 exceções, 230 bloqueios) | **306 (34%)** | A principal. Apesar do nome, também bloqueia |
| `brave-lists/brave-specific.txt` | 82 | 65 | 16 | Ajustes específicos |
| `brave-lists/brave-firstparty.txt` | cerca de 4.260 | cerca de 580 | 25 | Principalmente esconde elementos |
| [`quick-fixes.txt`](https://github.com/uBlockOrigin/uAssets/blob/master/filters/quick-fixes.txt) do uBlock Origin | cerca de 372 | cerca de 106 | **173 (47%)** | Correções urgentes; declara validade de 8 horas |

- A `brave-unbreak.txt` com as regras é a da **raiz**. O arquivo de mesmo nome em `brave-lists/` tem um único comentário.
- O catálogo do Brave também baixa as listas do uBlock Origin, entre elas a `quick-fixes`. As listas do Brave foram feitas para esse conjunto todo, então parte das correções pode se referir a bloqueios que o Spark não tem.
- **O Spark as recusaria:** entre os arquivos do Brave analisados, só o da raiz começa com `[Adblock`. As 443 regras de rede dele passariam no mínimo de 20, não no de 1.000.
- **Poderiam quebrar sites:** algumas regras trocam um recurso bloqueado por um substituto (`$redirect`). O Spark só pergunta ao motor se deve bloquear e não entrega substituto, então o site provavelmente ficaria sem o recurso. Não testado.
- **YouTube:** as 6 regras sobre YouTube da `brave-specific` são todas scriptlets, e os nomes indicam modo cinema, navegação, velocidade e reprodução em segundo plano. As regras sobre YouTube vistas por amostra na `brave-firstparty` escondem principalmente avisos e pesquisas. Na `quick-fixes`, 39 regras são sobre YouTube e **26 delas são scriptlets**, algumas `trusted-*`, que exigem permissão especial.

**Conclusão:** adicionar as listas do Brave traria um ganho limitado hoje, e nada do que foi encontrado mostra que ajudariam a bloquear anúncios do YouTube. Sem executar scriptlets, o Spark não aproveita boa parte das correções do YouTube da `quick-fixes`.

## Ordem sugerida

Revista em 1º de dezembro de 2026, depois da análise acima: o estudo dos scriptlets agora vem antes das listas do Brave.

1. **Melhorar a atualização atual (feito):** uma tentativa com falha é repetida após 5 minutos, 15 minutos, 1 hora e depois a cada 4 horas, e cada lista é atualizada separadamente, então uma fonte fora do ar não segura mais as outras. Veja [proteções contra rastreamento](../features/tracking-protection.md).
2. **Estudar se scriptlets são viáveis (feito),** antes de escrever o recurso. Veja o [estudo e os resultados](scriptlet-feasibility.md): viável com o motor até onde foi testado, e o protótipo da injeção funcionou no Windows; faltam a decisão sobre a licença e o Linux. As perguntas foram:
   - de onde vem o código de cada scriptlet e qual é a licença, principalmente porque o uBlock Origin é GPL;
   - se a versão do `adblock-rust` em uso entende essas regras, inclusive as `trusted-*`;
   - se dá para injetar os scripts antes dos da página, no Windows e no Linux. O caso difícil é preparar o script certo para cada site a cada navegação;
   - como limitar quais listas podem executar código, já que isso aumenta o risco se uma fonte for comprometida.
3. **Conforme o estudo:** se for viável, adicionar o suporte a scriptlets e depois avaliar as listas do Brave e do uBlock Origin, testando antes em sites. Isso inclui aceitar mais de três listas, com validação própria, cópias embutidas com os devidos avisos e o tratamento de `$redirect`. Se não for viável, as correções vêm do pacote assinado do Spark.
4. **Criar o pacote assinado só com dados:** configuração das listas, domínios e regras de correção do Spark. Baixo risco.
5. **Tirar do binário os detalhes do YouTube:** manter a lógica no app e baixar só a configuração, como os campos a remover (`adPlacements`, `adSlots`) e os seletores. Se o YouTube mudar a técnica, o script ainda precisa ser atualizado.
6. **Avaliar JavaScript remoto** só se os passos acima não bastarem.

## A decidir

- Quando uma versão nova de script passa a valer. O script é injetado quando a página é preparada, então aplicá-lo em abas novas ou após reiniciar é mais simples do que trocá-lo em páginas abertas.
