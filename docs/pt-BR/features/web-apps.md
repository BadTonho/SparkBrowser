# Painéis de apps da web: WhatsApp, Discord e ChatGPT

[English](../../en/features/web-apps.md)

A barra de título pode mostrar um botão monocromático para o **WhatsApp**, o **Discord** e o **ChatGPT**, disponível no Windows. Cada um abre o site do app (WhatsApp Web, Discord na web e ChatGPT) dentro da janela do navegador. Os botões vêm desligados: ative-os no menu do botão **Configurações**. Escolha o formato de cada um em **Configurações → Aparência e disposição** (**Exibição do WhatsApp**, **Exibição do Discord** e **Exibição do ChatGPT**); as opções ficam salvas após reiniciar.

## Comportamento

* **Popover compacto** é o formato padrão. Ele abre abaixo da barra de ferramentas, alinhado à direita com cantos arredondados, com até 780 × 700 pixels CSS, reduzindo-se automaticamente em janelas menores sem cobrir a barra superior.
* **Painel lateral** abre abaixo da barra de título, alinhado à borda direita da área de conteúdo. A página, inclusive painéis divididos, é redimensionada para abrir espaço e volta ao tamanho anterior quando o painel fecha. Arraste o divisor na borda esquerda do painel (ou use as teclas Seta esquerda/direita/Home com ele focado) para ajustar a largura; o tamanho escolhido vale para os três apps e fica salvo após reiniciar.
* Clique em um botão para mostrar ou ocultar o app. Os três dividem o mesmo lugar, então abrir um oculta o que está na tela.
* Faça login uma vez. O login fica no perfil padrão do navegador e continua após reiniciar.
* Ocultar um painel mantém a conexão e as notificações ativas. Um app só é carregado quando você o abre pela primeira vez depois de iniciar o Spark.
* Um link que abriria uma nova janela abre em uma nova aba do navegador. No popover, o painel se oculta para mostrar a página; o painel lateral continua ao lado dela.
* Os painéis não aparecem nas abas, no histórico nem nas sessões salvas, e não podem executar comandos do navegador.

## Segurança

Cada painel é um site em um WebView filho sem acesso aos comandos do navegador. O site nunca ganha uma janela própria. Um link só vira aba se for um endereço `http` ou `https` sem credenciais e vier do app que está na tela, então um app oculto não consegue abrir abas.

## Limites

* Clicar em outra parte do navegador não oculta o painel; use o botão dele.
* Disponível apenas no Windows. Nos outros sistemas os botões e as configurações deles ficam ocultos.
* O painel abre na janela principal do navegador.
* Pedidos de microfone, câmera e notificações de um painel são tratados pelo motor da web, e não pelo diálogo de [permissões de sites](./site-permissions.md) do Spark.
* Compartilhamento de tela, chamadas e download de arquivos no Discord dependem do motor da web e não são garantidos.
* Uma forma de login que precise de uma janela pop-up não funciona, porque o endereço abre em uma aba. Use e-mail, QR code ou um método que continue na mesma página.
* O WhatsApp Web exige um celular com o WhatsApp vinculado à conta.

## Implementação

`window/web_apps.rs` cuida dos WebViews filhos e da posição deles, `commands/web_apps.rs` expõe `toggle_web_app`, e `src/lib/services/web-apps.ts` lista os apps que a interface mostra. O uso de memória cresce a cada app aberto, pois os apps ocultos continuam carregados.
