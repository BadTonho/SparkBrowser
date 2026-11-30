# Spark 0.1.7

## Novas funcionalidades

- Aplique o fundo de janela escolhido, incluindo Vidro líquido, às barras de guias, de endereços, de favoritos e de ações em **Aparência e disposição**.
- Mova os botões de ação da barra superior para a lateral direita em **Configurações rápidas**. As duas posições compartilham os botões ativados e a ordem personalizada. A lateral mantém a engrenagem de configurações no rodapé.
- Painel **Proteção** expandido com controles por site: interruptor para o domínio atual, contador de bloqueios por site, **Bloquear scripts**, **Bloquear impressões digitais**, **Bloquear cookies de terceiros / todos**, **Esqueça de mim quando fechar este site**, seção **Listas de filtros** nas Configurações e atalho para **Configurações globais**.
- Adicionada uma opção de **Cor personalizada** ao lado das paletas padrão em **Configurações → Aparência e disposição → Paleta de cores**, permitindo escolher qualquer cor de destaque para o navegador e a página Nova guia.

## Melhorias

- As sugestões da barra de endereço abrem e fecham com uma breve animação elástica.

- A busca das Configurações se estica ao abrir e volta ao ícone com uma animação elástica ao fechar.

- O Vidro líquido contorna todo o navegador quando a janela está restaurada.

- O Vidro líquido mantém o contorno nas bordas expostas e remove as linhas brilhantes onde as barras do navegador se encontram.
- Ao trocar de workspace, o destaque agora desliza do workspace antigo para o novo em vez de pular.
- Melhorado o contraste de textos, guias, barra de endereço e botões nas barras horizontais do navegador ao usar o modo Vidro líquido.
- A barra de pesquisa, os cartões de atalho, os widgets e o painel **Personalizar nova guia** agora acompanham o estilo de fundo das janelas escolhido (Fosco, Vidro, Vidro líquido ou Gelo), além da opacidade e do desfoque.
- O modo compacto agora também controla o tamanho da barra horizontal de guias: ativado mantém a altura compacta (`38 px` na barra / `28 px` nas guias), enquanto desativado usa guias um pouco maiores (`44 px` na barra / `34 px` nas guias).
- Ícone do WhatsApp na barra de ações redesenhado, popover do WhatsApp melhorado (`780 × 700` sem corte horizontal, alinhado à direita abaixo da barra com cantos arredondados) e painel lateral do WhatsApp agora redimensionável ao arrastar sua borda esquerda (com largura padrão maior de `520 px` e tamanho salvo).
- Visual de **Workspaces e tema** e **Contêineres de contas** redesenhado nas Configurações, com criação inline de contêineres, cartões de workspace com faixa de cor, prévia ao vivo, seletor visual de ícones com 1 clique e seletores compactos de cores com combinações prontas.
- O Histórico (tanto em guia quanto no pop-up) agora carrega registros mais antigos automaticamente ao rolar perto do fim da lista em vez de exigir cliques em **Carregar mais**, mantendo o botão apenas como alternativa se ocorrer erro.
- O pop-up do Histórico agora entra deslizando da esquerda para a direita ao abrir e sai deslizando para a esquerda ao fechar (respeitando movimento reduzido).
- Estilizado o controle de **Limite de abas residentes** nas configurações de Desempenho como um seletor numérico com borda e botões `−` e `+`.
- Perfis nas Configurações reorganizados em blocos verticais em grade responsiva (incluindo o cartão de **Novo perfil**), com botões de ação compactos e renomeação direta ao clicar no nome do perfil.
- Perfis nas Configurações reorganizados em blocos verticais em grade responsiva (incluindo o cartão de **Novo perfil**), com botões de ação compactos e renomeação direta ao clicar no nome do perfil.

## Correções

- Corrigido o fundo nítido das Configurações rápidas com Vidro ou Gelo quando o desfoque das janelas estava ligado.

- Corrigido um problema que redefinia as opções de Adblock e Auto skip ads ao reabrir o Spark.

- Apertar **Alt+S** (ou um botão do modo split) várias vezes seguidas não abre mais vários splits ao mesmo tempo nem cria um monte de guias em branco. Os toques feitos enquanto o split ainda está abrindo ou fechando são ignorados.
- Os controles de volume e de Picture-in-Picture não param mais de funcionar em páginas onde um frame embutido (geralmente um anúncio) demora para responder. Esse frame agora é ignorado em vez de fazer a guia inteira falhar.
- Definir o seletor de workspaces como **Flutuante** agora também oculta os botões de workspace na barra lateral vertical, e não apenas na barra horizontal.
- Corrigido o alinhamento do painel lateral do WhatsApp, que abria com folgas na direita/base e cortado horizontalmente quando os cantos arredondados do conteúdo estavam desativados.
- Corrigida a falta de rolagem na barra lateral de categorias das Configurações em janelas mais baixas, que impedia acessar as opções inferiores.
- Corrigido o acesso às abas horizontais em janelas menores: os botões de nova aba permanecem sempre visíveis e setas de rolagem esquerda/direita aparecem automaticamente quando há mais guias do que cabe na largura.
- Corrigida a visibilidade do popover de Proteção nos modos Vidro líquido e Vidro (que deixava o conteúdo atrás atravessar sem contraste), agora com cartões de opções, bordas, brilho e interruptores seguindo o estilo de janela e tema ativos.
- Corrigido o registro da recarga normal de páginas ao alternar o isolamento por workspace, que aparecia como erro em vez de informação no log, e melhorada a mensagem de capturas tardias de prévia de abas.
- Corrigido o cabeçalho fixo da guia de Histórico (`spark://history`), que ficava transparente ao rolar nos modos Vidro e Vidro líquido e deixava os itens passarem atrás do título, da busca e do botão Limpar tudo.
- Melhorado o contraste do fundo do Histórico em pop-up e dos botões **Limpar tudo** e fechar (`×`) nos modos Vidro e Vidro líquido para evitar que a barra atrás do painel atravesse o cabeçalho.
- Corrigida a legibilidade dos menus suspensos nas Configurações (como DNS sobre HTTPS e retenção de histórico), que exibiam texto claro sobre fundo branco no tema escuro.
- Corrigido o pop-up das Configurações para desfocar de verdade a página aberta atrás dele quando o **Desfoque das janelas** (Vidro, Vidro líquido ou Gelo) ou o **Desfoque atrás de diálogos** estiverem ativos.
- Corrigido o diálogo de **QR Code** da barra de ações, que abria atrás da WebView da página ativa em vez de aparecer por cima.
- Corrigido o pop-up de **Pedido de permissão do site**, que mostrava `undefined` no lugar do domínio e travava os botões e a página atrás quando o site mudava de rota na mesma origem (como no Gemini), além de permitir fechar o pedido pelo botão `×` ou clicando fora.
- Corrigidos os links que abrem em nova guia (`target="_blank"`) dentro de sites (como Gemini, Google e GitHub), que eram bloqueados por padrão pelo bloqueador de pop-ups; agora abrem em uma nova guia respeitando o bloqueador de anúncios, mantendo janelas pop-up dimensionadas sujeitas à configuração **Permitir pop-ups**.
- Corrigido o erro `Command plugin:dialog|message not allowed by ACL` ao exibir diálogos de alerta ou confirmação (`window.alert` / `window.confirm`) na interface, e reduzida a frequência de consulta de mídia em guias sem áudio/vídeo ativos.
