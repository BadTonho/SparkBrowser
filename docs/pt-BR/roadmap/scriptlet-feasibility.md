# Estudo: o Spark consegue executar scriptlets das listas de filtros?

[English](../../en/roadmap/scriptlet-feasibility.md)

Feito em 1º de dezembro de 2026, como etapa 2 das [atualizações do bloqueador independentes das versões do app](independent-adblock-updates.md). Os usuários ainda não recebem nada disto: existe apenas um protótipo de teste da injeção.

**Resultado: tecnicamente viável com o motor em uso, até onde foi testado. A licença precisa ser decidida antes de usar os scriptlets do uBlock Origin. A injeção em páginas reais funcionou no Windows para um conjunto fixo de sites.**

## 1. De onde vem o código, e sob qual licença

| Fonte | Conteúdo | Licença |
|---|---|---|
| [uBlock Origin](https://github.com/gorhill/uBlock/tree/master/src/js/resources) | Os scriptlets genéricos | **GPL-3.0**: os 32 arquivos `.js` da pasta de scriptlets mencionam a GPL |
| [brave/adblock-resources](https://github.com/brave/adblock-resources) | 34 recursos prontos em `dist/resources.json` | Repositório sob MPL-2.0, com arquivos que citam outras licenças, como MIT e BSD |

- **Só os recursos do Brave não bastam:** foram procurados cinco scriptlets usados pelas listas (`set-constant`, `json-prune`, `abort-on-property-read`, `no-fetch-if`, `trusted-set-local-storage-item`) e nenhum está lá.
- O [empacotador do Brave](https://github.com/brave/brave-core-crx-packager/blob/master/lib/adBlockRustUtils.js) junta os recursos de redirecionamento do uBlock Origin, os recursos do Brave e os scriptlets do uBlock Origin.
- Os scriptlets do uBlock Origin hoje são módulos JavaScript. O empacotador os importa com o Node para transformar cada função em um recurso. A feature `resource-assembler` do `adblock-rust` lê o formato antigo de scriptlets, baseado em linhas.
- O Spark é [Apache-2.0](../../../LICENSE), e os [reconhecimentos](../legal/acknowledgements.md) dizem que nenhuma dependência exige GPL.

## 2. O motor entende as regras?

Um protótipo descartável, fora do repositório, carregou as listas reais no `adblock` 0.13.5. Os scriptlets eram **funções vazias escritas para o teste**, então nenhum código baixado foi executado. Os nomes que começam com `trusted-` foram marcados como restritos; as permissões dos scriptlets reais podem ser diferentes.

Chamadas geradas para `www.youtube.com` a partir da `quick-fixes` do uBlock Origin:

| Situação | Chamadas |
|---|---|
| Sem recursos, como o Spark está hoje | 0 |
| Lista sem permissão especial | 9 |
| Lista marcada como confiável | **25** |

Sim, neste teste: as regras são lidas, associadas ao endereço e separadas por permissão. Isso **não** mostra que anúncios são bloqueados.

Dois problemas encontrados:

- **`!#if` é ignorado:** o motor carregou regras dos dois lados de uma condição. O Spark teria que filtrar esses blocos, ou receberia regras destinadas a outros ambientes. A `quick-fixes` tinha 13 deles.
- **`$redirect` sem substituto:** o recurso é bloqueado e nada é entregue no lugar.

## 3. Os scripts conseguem rodar antes dos da página?

**Sim no Windows, no protótipo da injeção.** O Linux não foi testado.

O protótipo ([`scriptlet_prototype.rs`](../../../src-tauri/src/privacy/scriptlet_prototype.rs)) faz o caminho que um recurso real faria: regras e um scriptlet de teste **escritos pelo projeto** passam pelo `adblock-rust`, cada resultado ganha uma verificação do site, e o conjunto é registrado na criação da aba, em todos os quadros. Ele só fica ativo no app isolado de testes nativos; o app normal não injeta nada. Ele não segue o interruptor do escudo nem as exceções por site.

Executado em 1º de dezembro de 2026 no WebView2 real, em páginas locais (`npm run test:native -- --case scriptlet-injection`, passou nas quatro execuções com a verificação final do site):

| Caso | Resultado |
|---|---|
| Primeira navegação de uma aba nova, navegação seguinte, recarregar | Rodou antes do primeiro script da página, uma vez |
| Voltar | Já estava ativo antes do primeiro script da página |
| Navegação dentro da página (`history.pushState`) | Continuou ativo, sem rodar de novo |
| Política de segurança de conteúdo rígida (só nonce) | Rodou |
| Quadro da mesma origem | Rodou, depois da correção abaixo |
| Quadro de um site sem regras | Não rodou |
| Quadro de um site com regras dentro de um site sem elas | Rodou só nesse quadro |
| Quadro em branco lido na mesma tarefa que o cria | Já estava coberto |

No YouTube, pela internet (`node tools/testing/scriptlet-youtube.mjs`): rodou com o documento carregando, ainda sem nenhum script da página e antes de a página definir os dados do player. A alteração continuou ativa depois do carregamento e após uma navegação dentro da página, sem rodar de novo. Isso **não** mostra que anúncios são bloqueados.

O que o protótipo ensinou:

- **Verificar o site só por `location.hostname` deixa de fora os quadros da mesma origem.** O WebView2 rodou os scripts apenas no primeiro documento do quadro, em branco, que não tem nome de domínio; o documento real manteve a mesma janela e os scripts não rodaram de novo nele. A verificação agora recorre ao domínio da origem herdada (`self.origin`). Quadros com `sandbox`, de origem opaca, não foram testados.
- **A mesma falha existia no produto:** a [proteção contra impressão digital](../features/tracking-protection.md#proteção-contra-impressão-digital) desistia quando não havia nome de domínio. Um teste posterior confirmou que os quadros ficavam sem proteção, e ela foi corrigida com a mesma verificação pela origem herdada, agora [compartilhada](../../../src-tauri/src/privacy/frame_host.rs).
- **Proteções existentes já alteram o que os scriptlets alteram.** No YouTube, a [remoção de anúncios do próprio Spark](../../../src-tauri/src/privacy/youtube_ads.js) roda primeiro, define `ytInitialPlayerResponse` e envolve `JSON.parse`. Scriptlets reais que agem sobre as mesmas coisas precisam ser testados junto com ela, ou substituí-la.
- Um clique no logo do YouTube antes de a aplicação dele estar rodando carregou um documento novo; o script rodou de novo nele, como esperado para um documento novo.

Em aberto:

- **Linux:** o mesmo código é compilado lá, mas nada foi executado. O WebKitGTK pode tratar quadros de outro jeito, e um user script pode ser limitado por endereço com uma [lista de permitidos](https://webkitgtk.org/reference/webkit2gtk/stable/ctor.UserScript.new.html).
- **Todos os sites:** o protótipo cobre um conjunto fixo de sites, conhecido na criação da aba. Os scripts de todos os sites não podem ser escolhidos assim, e nenhuma outra abordagem foi testada.
- **Atualizações:** regras novas valeriam para abas novas. Trocar o script de abas abertas não foi testado.

## 4. Como limitar o risco

- Dar a permissão `trusted` somente a fontes escolhidas. O motor a define por lista.
- **Revisar e fixar a versão** do código dos scriptlets, e distribuí-lo em um pacote assinado.
- As regras podem se atualizar automaticamente, mas regras confiáveis também podem alterar bastante uma página: quem controla essas listas ganha esse poder.

## Decisão em aberto: licença

Isto não é parecer jurídico. Antes da opção A ou B, convém consultar alguém que entenda de licenças de software.

| Opção | Vantagem | Problema |
|---|---|---|
| **A.** Incluir os scriptlets do uBlock Origin no app | Reaproveita o trabalho deles | Traz obrigações da GPL, e talvez o app distribuído precise seguir a GPL-3.0 |
| **B.** Baixá-los de um pacote GPL separado | Mantém o código fora do instalador | Não garante que o app fique livre das obrigações; precisa de avaliação |
| **C.** Escrever scriptlets próprios do Spark | O Spark escolhe a licença, desde que o código deles não seja copiado | Mais manutenção, e cada scriptlet novo é trabalho do Spark |

Para as regras do YouTube da `quick-fixes`, a opção C envolve **10 nomes de scriptlet em 26 regras**, 17 delas `trusted-*`. Outras listas podem pedir mais, e reproduzir o comportamento pode ser trabalhoso.

## Próximo passo

Decidir a licença (A, B ou C) e planejar o recurso real: ele precisa seguir o interruptor do escudo e as exceções por site, filtrar os blocos `!#if` e funcionar junto com a remoção do YouTube que o Spark já tem. As duas verificações de injeção estão [pendentes no Linux](../testing/ad-blocking.md#protótipo-de-injeção-de-scriptlets), o que não impede o trabalho ([Regra 6](../contributing/rules-and-standards.md#regra-6-suporte-multiplataforma-windows-e-linux)).
