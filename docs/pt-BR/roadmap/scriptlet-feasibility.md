# Estudo: o Spark consegue executar scriptlets das listas de filtros?

[English](../../en/roadmap/scriptlet-feasibility.md)

Feito em 1º de dezembro de 2026, como etapa 2 das [atualizações do bloqueador independentes das versões do app](independent-adblock-updates.md). Nada disto está implementado.

**Resultado: tecnicamente viável com o motor em uso, até onde foi testado. A licença precisa ser decidida antes de usar os scriptlets do uBlock Origin, e a injeção em páginas reais ainda não foi comprovada.**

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

Não testado em uma página real.

- **Windows:** o WebView2 [documenta](https://learn.microsoft.com/en-us/microsoft-edge/webview2/reference/win32/icorewebview2#addscripttoexecuteondocumentcreated) que o script roda depois que o objeto global é criado e antes dos scripts da página, em documentos principais e quadros internos. O registro é assíncrono e precisa ser aguardado. O que foi lido não diz se um script adicionado durante uma navegação vale para ela.
- **Linux:** um [user script](https://webkitgtk.org/reference/webkit2gtk/stable/ctor.UserScript.new.html) do WebKitGTK pode ser limitado por endereço com uma lista de permitidos. Ele recebe o momento da injeção e os quadros como parâmetros; quando ele roda e como se comporta nos quadros ainda precisa ser confirmado na prática.

**Primeira versão sugerida: só o YouTube.** Preparar os scripts na criação da aba, com uma verificação do domínio dentro deles. No Windows, as abas [começam em branco](../../../src-tauri/src/window/content_factory.rs) antes de abrir o site, o que ajuda. Listas novas valeriam para abas novas. Atender **todos os sites** é a parte difícil, porque os scripts mudam conforme o endereço; nenhuma abordagem para isso foi testada.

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

Fazer um protótipo da injeção no app com um scriptlet de teste escrito pelo projeto, para verificar se ele roda antes da página, inclusive ao navegar pelo YouTube e em quadros internos. Isso não depende da decisão sobre a licença. Pode começar pelo Windows, mas o recurso precisa funcionar também no Linux antes de ser lançado.
