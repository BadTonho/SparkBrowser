# Widget do Discord

[English](../../en/features/discord-widget.md)

Um card com a sua **chamada** e as **mensagens não lidas** do Discord, na página de nova guia e na base da barra de abas vertical. Somente no Windows. Vem desligado: ative em **Personalizar nova guia → Discord**, com **Mostrar na nova guia** e **Mostrar na barra lateral de guias verticais**.

> **Este não é um recurso oficial do Discord.** O Discord não oferece uma interface para isso, então o Spark lê a página do seu [painel do Discord](./web-apps.md) e clica nos botões da própria página quando você clica no card. Os termos do Discord restringem modificar ou automatizar o aplicativo, e uma atualização do Discord pode quebrar o card.

## O que ele mostra

| Parte | Conteúdo |
| --- | --- |
| Tela transmitida | Enquanto você assiste à transmissão de tela de alguém, uma imagem dela no topo do card, com a marca **AO VIVO** e o nome que o Discord mostra. É atualizada cerca de uma vez por segundo (não é um vídeo fluido e não tem som). Clicar nela abre o painel |
| Chamada | Canal e servidor, até 8 pessoas com a foto de perfil (quem está falando ganha um anel verde) e os botões **silenciar microfone**, **ensurdecer** e **sair da chamada** |
| Não lidas | O total de menções e mensagens diretas e até 5 conversas ou servidores com seus contadores. Clicar em um abre o painel nele |
| Outros estados | Conectando, "Entre no Discord", "O Spark não conseguiu ler o Discord" ou "Nada novo" |

O logo do Discord no card abre o painel. As pessoas de uma chamada só são listadas enquanto o servidor da chamada é o selecionado no Discord; caso contrário, o card mostra apenas o canal.

## Conexão

Enquanto um card está na tela, o Spark carrega o painel do Discord escondido (alguns segundos depois de iniciar), então o card funciona sem abrir o painel. Um cliente do Discord ocupa algumas centenas de megabytes, e o Discord mostra você como online enquanto ele está carregado. Não acontece em janela privada nem com o [bloqueio do app](./app-lock.md) fechado. Se a página do painel cair, ela é carregada de novo no máximo uma vez por minuto.

- **Na tela** quer dizer: **Mostrar na barra lateral de guias verticais** está ligado, ou uma página de nova aba com o card está visível numa janela que não está minimizada.
- Depois de **2 minutos** sem nenhum card na tela, a página escondida é fechada para devolver a memória. Quando um card volta, ele começa vazio e se preenche quando a página reconecta, o que leva alguns segundos.
- **Desligar o widget** fecha a página escondida na hora.
- Um painel que **você abriu** (pelo botão da barra) nunca é fechado pelo widget: ele continua conectado até o Spark fechar, como antes.

A página é lida a cada 2 segundos durante uma chamada e a cada 5 segundos nos demais momentos.

## Privacidade

- São lidos **nomes, contadores e fotos de perfil**. O texto das mensagens nunca é lido.
- As fotos de perfil são baixadas pelo Spark, sem cookies, apenas dos servidores que o Discord usa para elas e somente quando são imagens pequenas. Anexos de mensagens nunca são baixados.
- A tela transmitida só é capturada enquanto você a assiste e enquanto um card que a mostra está na tela. Quem olhar para o seu monitor pode vê-la na nova guia ou na barra lateral.
- O que é lido fica na memória. Não é salvo, registrado nem incluído em backups.
- Os nomes aparecem na nova guia e na barra lateral, então ficam visíveis para quem olhar a sua tela.
- A página do Discord não tem acesso aos comandos do navegador nem uma ponte com o Spark: o Spark pergunta e lê a resposta. A resposta é tratada como não confiável: tem tamanho limitado, campos desconhecidos são recusados, textos e listas são limitados e a interface os mostra como texto puro.
- O único valor da página que volta para ela é o id numérico de uma entrada não lida.

## Solução de problemas

Se você está logado e o card diz que o Spark não conseguiu ler o Discord, o [registro de erros](./error-log.md) tem uma entrada `discord-widget` dizendo quais partes da página foram encontradas (apenas verdadeiro ou falso). Os seletores ficam em `src-tauri/src/window/new_tab/widgets/discord_page.js`. Os rótulos dos botões são reconhecidos em inglês e português: com o Discord em outro idioma, os botões da chamada ficam ocultos.

## Limites

- Uma página escondida pode atualizar mais devagar que uma visível. Se o Discord parar o vídeo com o painel escondido, a imagem congela ou some.
- Uma transmissão de tela é reconhecida pela marca de ao vivo do Discord ou pelo botão "Parar de assistir", por isso câmeras não são mostradas.
- O card não atende chamadas recebidas nem envia mensagens.
- Os controles agem sobre os botões do próprio Discord, então seguem o que o Discord permite naquele momento.

## Implementação

`widgets/discord.rs` executa o laço, valida as respostas e aplica as ações; `discord_page.js` é o único código que roda na página, por `eval_with_callback`; `web_apps::preload` carrega o painel; `public/new-tab/discord.js` e `DiscordCard.svelte` desenham o card. Abrir o painel passa pela interface (`services/web-app-panel.ts`), o mesmo caminho do botão da barra.
