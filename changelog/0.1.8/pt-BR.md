# Spark 0.1.8

## Novas funcionalidades

- Widget do **Discord** no Windows para a página de nova guia e a barra de abas vertical: sua chamada (pessoas com foto e quem está falando, silenciar, ensurdecer, sair), a tela transmitida que você está assistindo no topo do card e as mensagens não lidas com contadores. Ative em **Personalizar nova guia > Discord**; o Spark passa a manter seu Discord conectado em segundo plano. Ele nunca lê o texto das mensagens. Não é um recurso oficial do Discord, então uma atualização dele pode quebrá-lo.
- Painéis do **Discord** e do **ChatGPT** no Windows, como o do WhatsApp: ative os botões no menu do botão **Configurações** e use cada um como pop-up ou painel lateral. O login é mantido, e um painel oculto continua conectado.
- Seis novos visuais no editor de plano de fundo personalizado: **Mar**, **Pôr do sol**, **Buraco negro**, **Nevasca**, **Chuva** e **Gotas**. Cada visual agora mantém as próprias cores e o próprio gradiente.
- Clicar com o botão direito no ícone do Spark na barra de tarefas do Windows agora oferece **Nova janela** e **Nova janela privada**, além dos sites **Mais visitados** e das abas **Fechadas recentemente**. Com o Spark fechado, **Nova janela privada** abre só a janela privada. Os sites ficam ocultos com bloqueio do app ou com o histórico em Nunca, e podem ser desativados em **Configurações > Privacidade e segurança**. No Linux (deb e rpm), o ícone oferece as duas ações de janela.
- **Luz noturna**: escurece a janela do Spark, incluindo sites e vídeos. Escolha a tonalidade (o preto apenas escurece) e a intensidade, programe por dia, por dia da semana ou em faixas de horário com transição gradual, e ligue ou desligue quando quiser, em **Configurações > Aparência e disposição**.
- Suporte nativo ao **Snap Layouts do Windows 11** ao passar o mouse sobre o botão de maximizar da janela.
- Novo widget de **Calendário** para a Nova guia com navegação mensal, retorno rápido para **Hoje**, resumo do dia atual com os lembretes de hoje, diálogo ao clicar em qualquer data para adicionar/gerenciar lembretes locais com marcação de concluído, exibição opcional do número da semana (ISO), destaque de fins de semana, início da semana configurável (Domingo/Segunda) e posicionamento à direita ou à esquerda.
- Novo widget de **Timer, cronômetro e alarme** para a Nova guia reunindo **Timer** regressivo (atalhos rápidos, duração personalizada e barra de progresso), **Cronômetro** (precisão em centésimos e registro de voltas) e **Alarmes** locais (horário, rótulo, ativar/desativar e sinal sonoro opcional via Web Audio), com sincronização entre guias e posicionamento à esquerda ou à direita.
- Novo estilo de relógio **Medalhão**: um mostrador analógico inspirado nos relógios de meditação de jogos de fantasia. O anel de fora, com os medalhões de dia, entardecer, noite e amanhecer, dá uma volta a cada 24 horas, então o período atual fica sempre no topo. Ative em **Personalizar nova guia > Relógio > Estilo**.
- Escolha o que os cartões abaixo da busca da nova guia mostram, em **Personalizar nova guia > Atalhos**: o **Histórico** (como antes), os **Favoritos** (até dez) ou **Desligado** para escondê-los.
- **Organize a nova guia**: em **Personalizar nova guia > Organizar tela > Mover itens**, arraste a busca, os atalhos, o relógio e os widgets para onde quiser. Segure **Shift** para encaixar no centro da tela ou alinhar com outros itens. **Restaurar padrão** traz a disposição original de volta.
- **Plano de fundo por horário**: em **Personalizar nova guia > Relógio**, o fundo da nova guia pode mudar no amanhecer, no dia, no entardecer e na noite. Para cada um, escolha um fundo animado, um preset seu ou sua própria foto ou vídeo, e defina quando começa. O seu fundo de sempre volta ao desligar.
- Com abas verticais, você pode levar a **barra de endereço, voltar, avançar, recarregar e os botões de ações para a barra lateral**, em **Configurações > Aparência e disposição** ou nas configurações rápidas. A barra do topo some e a página ganha toda a altura. Com a lateral recolhida ou no modo Zen, aponte para a borda esquerda para mostrá-la. Clicar na busca, ou apertar **Ctrl+L**, abre uma barra de busca grande que desliza até o topo central da tela, com as sugestões de sempre.

## Melhorias

- No **Vidro líquido**, os botões de **Personalizar nova guia** ficaram bem mais fáceis de ver sobre qualquer plano de fundo: superfície própria mais escura (ou mais clara), bordas e ícones mais fortes e a opção marcada preenchida.
- As opções do **Relógio** ficaram mais fáceis de usar: prévia ao vivo, cartões grandes de estilo, opções agrupadas em blocos que mostram só o que vale para o estilo escolhido e a opção marcada bem visível sobre qualquer plano de fundo.
- **Configurações rápidas** não tem mais o título, sobrando mais espaço para as opções.
- Os links do painel do WhatsApp que abririam uma nova janela, e antes não faziam nada, agora abrem em uma nova aba (o mesmo vale para os painéis do Discord e do ChatGPT).
- O plano de fundo **Galaxy** parece muito mais uma galáxia de verdade: braços irregulares, aglomerados de estrelas, faixas de poeira mais suaves, um núcleo que brilha em vez de uma mancha branca chapada, paleta azulada própria e vista inclinada por padrão.
- O painel **Personalizar nova guia** no layout Centro não escurece mais a página atrás dele, então você vê as mudanças enquanto as faz.
- Removida a linha brilhante superior redundante na barra de guias em modo janela restaurada com Vidro líquido.
- Aumentado o limite de tamanho para imagens e vídeos de plano de fundo da Nova guia de 20 MB / 50 MB para **1 GB**.
- Melhorada a legibilidade dos textos no modo **Vidro líquido** (nos temas Escuro e Claro) com cores mais fortes para textos principais, secundários e discretos, além de sombra sutil de contraste em configurações, painéis e barras do navegador.

## Correções

- Corrigidos os ícones dos botões da barra que perdiam as partes retangulares nas **Configurações rápidas** (o ícone de **Baixar vídeo** aparecia incompleto).
- Corrigido um possível travamento de todos os painéis caso o navegador estivesse ocupado demais para fechar um painel ocioso.
- Um erro interno em uma função não fecha mais o navegador inteiro: a ação que falhou é cancelada e registrada, e o Spark continua funcionando.
- Uma interface que trava agora é detectada: o Spark a recarrega após cerca de 45 segundos e só reinicia se isso não resolver.
- Uma falha no motor das páginas não deixa mais o Spark inutilizável: uma aba, um painel ou a interface de uma janela que cair é recuperado sozinho, e o Spark só reinicia, trazendo suas abas de volta, quando o motor da interface deixa de existir. Toda falha desse tipo é registrada no log de erros.
- Corrigido o problema em que a janela principal não voltava à posição e ao tamanho salvos quando o Spark era reaberto.
- Corrigido o problema em que a página não recuperava o foco do teclado depois que o seletor de workspaces fechava.
- Corrigido o problema em que a nova janela abria atrás de outros programas ao iniciar o Spark com ele já aberto.
- Corrigido o título da janela, que mantinha o nome antigo do perfil depois de renomeá-lo.
- Corrigido o problema em que janelas adicionais do navegador continuavam na tela depois de fechadas, o que também impedia abrir uma nova janela em seguida.
- Corrigidos os botões de login que abrem uma janela separada. O provedor agora pode devolver o resultado ao site que abriu a janela.

- Corrigido um possível travamento ao abrir o vídeo flutuante enquanto a aba informa mudanças na reprodução.
- Corrigido o erro `Command plugin:dialog|message not allowed by ACL` ao exibir diálogos de alerta ou confirmação (`window.alert` / `window.confirm`) na interface, e reduzida a frequência de consulta de mídia em guias sem áudio/vídeo ativos.
- Corrigida a detecção de adblock no YouTube quando o bloqueio é desativado (globalmente ou por site no painel **Proteção**): os scripts de conteúdo, regras cosméticas e o pulo automático de anúncios agora respeitam o interruptor por site e não instalam proxies em `JSON.parse`/`Response.prototype.json`/`fetch`/`XMLHttpRequest` quando o bloqueio está desligado.
- Corrigido o loop prematuro após poucos segundos em vídeos grandes de plano de fundo da Nova guia, armazenando vídeos no Origin Private File System (OPFS) em vez de reproduzir blobs grandes diretamente do IndexedDB e descarregando o preview de vídeo enquanto o painel de personalização está fechado.
- Corrigida a demora na tela **"Salvando suas alterações…"** ao fechar o navegador mesmo sem nada ter sido editado: o carregamento inicial do banco e novas guias em branco não marcam mais dados de backup como alterados, os backups locais automáticos e a sincronização em nuvem passam a salvar continuamente em segundo plano durante o uso, e o fechamento não espera mais por snapshots ou envios de rede.
- Corrigido o alerta crítico falso positivo **"O Spark não foi fechado normalmente"** após instalar uma atualização (tanto nas atualizações automáticas aplicadas ao iniciar quanto em **Instalar e reiniciar**), removendo o marcador de sessão ativa antes de o atualizador encerrar o navegador.
- Corrigido o **F7** (navegação por cursor de texto), que não fazia nada no Windows depois de uma atualização do WebView2. Agora o próprio Spark move o cursor: o **F7** liga e desliga na hora, sem pedir confirmação, inclusive dentro de quadros incorporados.
