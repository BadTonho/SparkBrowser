# Reorganizar atalhos rápidos

Segure o botão esquerdo do mouse sobre um atalho à direita da barra superior por meio segundo e arraste na horizontal. O botão destacado acompanha o ponteiro e uma linha vertical indica a posição de inserção. Solte dentro da faixa para salvar a ordem automaticamente para as próximas aberturas.

Um clique rápido continua abrindo a função. Pressione **Esc**, saia da janela ou solte fora da faixa para cancelar. Mover mais de 6 pixels antes de completar meio segundo cancela o gesto e impede um clique acidental.

A ordem é compartilhada entre os layouts de abas horizontal e vertical. O atalho de favoritos mantém sua posição salva enquanto estiver oculto no layout vertical. O menu compacto **Mais** mantém a ordem existente. Os controles da janela permanecem fixos.

A preferência é salva localmente neste dispositivo e não faz parte das exportações de backup. Se o armazenamento estiver indisponível, a nova ordem continua disponível durante a sessão atual.

## Barra de ferramentas na barra vertical

Com abas verticais, **Configurações > Aparência e disposição > Barra de endereço e botões** (também nas configurações rápidas) escolhe **No topo** (padrão) ou **Na barra vertical**. Na barra vertical, a barra do topo some e a lateral reúne, de cima para baixo: o botão da barra lateral, nome, ícone do workspace (o nome aparece ao passar o ponteiro), selo de janela privada e os controles da janela; voltar, avançar e recarregar; a barra de endereço em largura total, cuja dica é apenas **Pesquisar**, com os botões da página (mídia, vídeo flutuante, loja, leitura, zoom, favorito) numa segunda linha; e os botões de ações numa grade que quebra de linha e pode ser reordenada entre linhas. O espaço vazio da primeira linha arrasta a janela. Enquanto isso, **Posição da barra de ações** é ignorada e fica desativada, e o valor salvo é mantido.

- **Busca centralizada**: o campo da lateral só a abre (com um clique, ou com **Enter** ou digitando quando está com o foco do teclado), assim como **Ctrl+L** / **Ctrl+E**, que não precisam da lateral na tela. Ela desliza da lateral até o topo central e volta ao fechar (sem movimento quando o sistema pede movimento reduzido; trocá-la pela barra de comandos ou mudar de guia a fecha na hora), começa com o endereço atual selecionado e os sites recentes e lista as mesmas sugestões da barra de endereço. As setas escolhem, **Enter** abre na guia atual, e **Esc**, um clique fora, o atalho de novo ou a troca de guia a fecham. A página fica escurecida ao fundo: ela usa a camada nativa da barra de comandos (`titlebar/AddressLauncher.svelte`), e só uma das duas fica aberta.
- **Barra lateral recolhida ou modo Zen**: a página ocupa a janela, exceto uma faixa de 6 px na borda esquerda. Apontar para a faixa ou abrir por atalho um dos painéis da barra mostra a lateral. Ela se esconde cerca de 0,3 s depois que o ponteiro sai, a não ser que um campo dela esteja sendo digitado, um dos seus painéis esteja aberto ou algo esteja sendo arrastado. O botão da barra lateral a fixa de novo.
- **Limites do motor**: a página é uma visualização nativa desenhada acima da interface, então a barra que aparece empurra a página em vez de flutuar sobre ela. O Windows abre o Snap Layouts no canto superior direito da janela, então passar o ponteiro no maximizar da barra vertical não o abre (**Win+Z** continua abrindo).
- Os pop-ups do WhatsApp, Discord e ChatGPT abrem ao lado do botão. Os avisos de erro, somente HTTPS e mídia ocupam uma linha acima da página.
- A escolha é salva localmente (`spark_toolbar_location`), seguida pelas outras janelas abertas e não entra em backups. É o mesmo componente da barra de título colocado na lateral e empilhado por `sidebar/sidebar-toolbar.css`, então existe uma única barra de endereço.

## Escolher quais botões aparecem

Por padrão, só **Configurações**, **Downloads**, **Proteção** e **Extensões** ficam na barra superior. Todos os outros botões (Ferramentas, Barra de favoritos, Comandos, Histórico, Modo Zen, QR Code, [Baixar vídeo](video-download.md) e, no Windows, WhatsApp) ficam desligados até você ligá-los. Abra **Configurações** (a engrenagem) e use **Botões da barra** nas configurações rápidas: cada botão é um interruptor com o seu ícone. Um botão desligado mantém a sua posição, então volta ao mesmo lugar quando é ligado de novo. O botão Configurações não pode ser ocultado, porque é ele que abre este menu. Da esquerda para a direita, a ordem padrão é Extensões, Proteção, Downloads e Configurações; os botões que você ligar aparecem à esquerda deles, e você ainda pode arrastá-los para qualquer lugar. A escolha é salva localmente neste dispositivo e não entra nos backups.

## Aparência dos ícones

Todos os atalhos usam SVGs decorativos de contorno, com tamanho de 16 × 16 pixels e traço uniforme de 1,8 unidade. Ferramentas usa uma chave inglesa, favoritos uma estrela, comandos um raio, histórico um relógio, downloads uma seta para baixo, privacidade um escudo, configurações uma engrenagem e foco quatro cantos de enquadramento.

Os ícones herdam a propriedade CSS `color` do botão por meio de `stroke="currentColor"`. Altere o `color` do botão ou as variáveis existentes do tema (`--text-secondary`, `--text-primary` ao passar o mouse e `--accent-primary` para favoritos ativos) para recolori-los. O indicador verde de privacidade permanece separado. As cores dos ícones não possuem um seletor nas configurações.


## QR Code

A ação QR Code abre um painel local para a página HTTP(S) ativa. Ela gera um PNG sem serviço de rede e permite copiar a imagem ou salvá-la pelo diálogo nativo. Se a cópia falhar, o painel informa o erro e mantém a opção de salvar. Páginas internas e endereços acima da capacidade do formato exibem uma explicação. A ação pode ser reordenada e sua posição é salva junto à faixa da barra de título.