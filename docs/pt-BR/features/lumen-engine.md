# Motor Lumen (experimental)

[English](../../en/features/lumen-engine.md)

O [Lumen](https://github.com/TonhoStudios/lumen) é um segundo motor web, opcional. O WebView2 no Windows e o WebKitGTK no Linux continuam sendo os motores principais: as abas normais sempre os usam, e nada nesta página muda o funcionamento deles.

## Como usar

1. Ative **Motor web Lumen** em **Configurações → Diagnósticos locais → Recursos experimentais**. Ele vem desligado, e nada é baixado enquanto estiver assim.
2. Escolha o canal **Estável** ou **Beta**. O Spark baixa o Lumen, cerca de 9 MB no Windows e 10 MB no Linux. O instalador do Spark não inclui nada dele.
3. Abra uma página HTTP ou HTTPS e pressione o botão do Lumen na barra de título.

É possível clicar, digitar, rolar, seguir links, voltar e avançar. **Voltar ao motor padrão** retorna à aba normal, que mantém a página como estava. O Lumen tem os próprios cookies, então os logins feitos nas abas normais não estão disponíveis nele. Shift e Ctrl ainda não alteram as setas e a tecla Tab.

## Canais e atualizações

| Canal | O que instala |
|---|---|
| **Estável** (padrão) | O lançamento mais novo do GitHub sem a marca *Pre-release* |
| **Beta** | O lançamento mais novo de todos, incluindo os marcados como *Pre-release* |

Um Lumen novo não exige um Spark novo. Com o experimento ligado e o Lumen instalado, o Spark procura uma versão mais nova 90 segundos após iniciar e depois a cada 6 horas. **Procurar atualizações** faz isso na hora. A versão nova vale na próxima vez que o Lumen abrir uma aba; as visualizações abertas continuam com a delas.

- **Ainda sem versão estável:** o Spark avisa e sugere o Beta.
- **Voltar do Beta para o Estável:** o Spark nunca instala uma versão mais antiga. Ele mantém a atual até sair uma estável mais nova.
- **Versão que não inicia:** o Spark volta para a anterior, se estiver instalada, e espera o próximo lançamento. **Procurar atualizações** tenta de novo a versão recusada.
- **Versão que precisa de um Spark mais novo:** não é instalada, e a atual continua funcionando.

## Segurança

Todo download é assinado com a chave Ed25519 do Lumen, e o Spark traz embutida a parte pública. A lista de lançamentos do GitHub só diz qual arquivo buscar: um arquivo com assinatura, sistema ou versão diferente do esperado é descartado. O arquivo assinado fica ao lado dos programas, em `tools/lumen-<versão>` na pasta de dados do Spark, e o Spark compara os programas com ele antes do primeiro uso em cada execução. Um arquivo alterado nunca é iniciado.

A verificação acessa `api.github.com` e o download, `github.com`. Os pedidos não levam informações sobre o usuário.

## Como roda

Cada aba aberta tem um processo `LumenRuntime` próprio, que cuida da rede e pinta a página, e um segundo processo para o conteúdo da página. O Spark conversa com o primeiro pela entrada e saída padrão, fora da thread da interface. Se um dos processos terminar, o erro fica na visualização do Lumen e as abas normais continuam funcionando. No máximo 8 visualizações ficam abertas.

- Download, assinatura e versões: `src-tauri/src/tools/lumen/`
- Processos e visualizações: `src-tauri/src/lumen/`
- Interface: `src/lib/components/lumen/` e `src/lib/components/settings/LumenEngineSettings.svelte`

## Para mantenedores

**Publicação:** uma tag no repositório do Lumen publica os arquivos assinados `windows-x64-update.lup` e `linux-x64-update.lup`. Um lançamento marcado como *Pre-release* chega só ao Beta. Para promovê-lo ao Estável, desmarque *Pre-release* no GitHub. Não é preciso lançar um Spark novo, a menos que o protocolo do motor mude: este Spark aceita o protocolo 1.

**Lumen local:** os builds de desenvolvimento do Spark podem rodar um Lumen compilado por você. Defina `SPARK_LUMEN_RUNTIME` com a pasta `target/release` dele antes de `npm run tauri dev`. Os builds de lançamento ignoram a variável.

**Chave de assinatura:** para trocar a chave do Lumen, é preciso antes lançar um Spark com a nova chave pública em `bundle.rs`. Sem isso, as cópias instaladas recusam todo Lumen novo.

As falhas são gravadas no [log de erros](error-log.md) com a origem `lumen`.
