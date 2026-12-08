# Widgets da nova guia

Abra **Personalizar nova guia** no canto inferior direito. Por padrão o painel abre compacto, acima do botão; os botões pequenos **Posição do painel**, fixos no fim do menu (Canto ou Centro, cada um com um pequeno diagrama), o trocam por um painel largo no centro da tela, sem escurecer a página atrás dele, com as categorias em blocos. Os botões **Posição dos widgets de música**, ao lado, movem apenas os cartões do Spotify e do YouTube da coluna da esquerda para uma fileira centralizada na parte de baixo da página (quebrando em mais fileiras em janelas estreitas). Clima, Gmail e o cartão do relógio continuam onde estão. A escolha fica salva localmente no dispositivo, como as preferências do relógio.

O Spotify e o YouTube dividem a entrada **Música e vídeo** do menu de personalização, como uma lista vertical (Spotify, depois YouTube). Consulte [Widget do Spotify](spotify-widget.md) para configuração, controles e requisitos de plataforma, e [Widget do YouTube](youtube-widget.md) para o cartão do que está tocando nas suas abas do YouTube.

Abra **Personalizar nova guia** no canto inferior direito para configurar **Clima**, **Gmail**, **Spotify**, **Plano de fundo**, **Relógio**, **Calendário**, **Timer e alarme** e **Uso do PC**. O painel compacto abre acima do botão, com ícones SVG e um menu vertical de categorias. Seu tamanho responsivo permanece estável ao alternar entre categorias; configurações mais longas rolam dentro do painel. Ao selecionar uma categoria, o card dela cresce até virar a página da categoria, enquanto o nome voa para o título do painel e os outros cards encolhem e somem; depois as partes da página e a lista de grupos entram uma após a outra. O botão de voltar encolhe a página de volta para o card (`settings-morph.js` e `settings-morph.css`, com a API View Transitions). Onde a View Transitions não estiver disponível, a página entra pela direita, o menu volta pela esquerda e as partes continuam entrando uma após a outra. Não há movimento quando o sistema operacional pede movimento reduzido. As preferências são locais do dispositivo, compartilhadas entre workspaces e restauradas após reiniciar. O clima fica no canto superior esquerdo e o Gmail no superior direito; painéis estreitos os empilham acima da busca. O diálogo aceita Tab, Escape e clique externo, devolvendo o foco ao botão ao fechar. Rascunhos da busca e sites recentes são preservados durante as atualizações dos widgets.

## Clima

Escolha uma cidade nos resultados da busca, incluindo estado e país, ou selecione **Usar localização atual**. O Windows obtém uma posição pontual após consentimento do sistema; não há localização por IP nem rastreamento contínuo. Coordenadas automáticas ficam em memória. Localização negada ou indisponível mantém a escolha manual disponível. Outras plataformas aceitam seleção manual.

O widget mostra temperatura atual, condição, sensação térmica e três dias de previsão. Celsius é o padrão; Fahrenheit é convertido localmente. As previsões são atualizadas a cada 15 minutos enquanto uma nova guia estiver visível, com um único cache compartilhado em memória. Falhas preservam a última previsão e mostram um erro. **Atualizar** tenta novamente sem recarregar o documento. Não há consultas de clima com o widget desativado.

Previsão e busca de cidades usam o [Open-Meteo](https://open-meteo.com/). Coordenadas são enviadas ao provedor de previsão; nomes de cidades ao serviço de geocodificação. O endpoint gratuito é destinado aqui ao uso pessoal não comercial; [uso comercial exige o plano adequado](https://open-meteo.com/en/pricing). Os ícones são SVGs locais empacotados. A atribuição abre o site do provedor no painel atual.

## Integração com o Gmail

O widget suporta dois modos de conexão:

### 1. Sessão Direta do Navegador (Padrão e Recomendado)
O Spark configura as WebViews com um User-Agent desktop padrão de navegador, permitindo login direto no Google em abas comuns sem avisos de aplicativo de terceiro. Quando você está conectado ao Gmail (`mail.google.com`) em qualquer aba, o widget detecta automaticamente os cookies da sessão e exibe o número de mensagens não lidas e as mensagens recentes por meio do feed da caixa de entrada. Não é necessário nenhum projeto nem credenciais no Google Cloud Console. Clicar em **Conectar Gmail** abre o `https://mail.google.com/` na guia atual para realizar o login.

### 2. Configuração Desktop OAuth (Opcional / Testes Automatizados)
Para cenários de testes nativos automatizados ou uso de desenvolvedor via OAuth:
1. Crie um projeto no [Google Cloud Console](https://console.cloud.google.com/) e ative a Gmail API.
2. Configure a tela de consentimento OAuth para testes pessoais e adicione sua conta Google como usuário de teste. Adicione somente `https://www.googleapis.com/auth/gmail.metadata`.
3. Crie um cliente OAuth do tipo **Aplicativo para computador** e baixe sua configuração JSON.
4. Coloque o arquivo baixado em `<diretório-de-configuração-do-aplicativo>/oauth/google-desktop.credentials.json`. No Windows, o diretório normal é `%APPDATA%/org.spark.browser`; desenvolvimento e perfis de teste isolados podem usar outros diretórios. Reinicie o Spark após adicionar ou alterar esse arquivo.
5. Ative **Mostrar Gmail** e selecione **Conectar Gmail**. A autorização abre o Microsoft Edge fora do Spark e retorna por um callback temporário em `127.0.0.1`. Conclua o consentimento e volte ao Spark. A conexão pode ser cancelada pelas configurações.

Nunca coloque a configuração baixada, tokens da conta ou dados de usuário exportados no repositório. O aplicativo lê a configuração padrão `installed` do Google e usa endpoints fixos de autorização/API do Google. Ele não pede a senha Google. Configuração ausente ou armazenamento seguro indisponível produz um estado explicativo, sem simular uma conexão.

O widget aceita uma conta e mostra a quantidade de mensagens não lidas da caixa de entrada e as cinco mais recentes, com remetente, assunto, data e indicação de não lida. Somente metadados são solicitados: corpos, anexos e imagens remotas não são baixados. **Abrir Gmail** navega o painel de origem para a caixa da conta; o Gmail ainda pode exigir um login separado no site. O widget não envia, exclui nem marca mensagens como lidas.

Refresh tokens usam o Gerenciador de Credenciais do Windows, isolados por aplicativo/perfil. Access tokens e resumos da caixa ficam em memória. O e-mail é atualizado a cada 60 segundos enquanto uma nova guia estiver visível; páginas compartilham requisições e falhas aumentam o intervalo. Desativar o widget interrompe consultas e preserva a conexão. **Desconectar** limpa imediatamente o estado local da conta, apaga a credencial salva e tenta revogar o acesso. Acesso expirado ou revogado oferece reconexão.

O modo de testes do Google pode [expirar refresh tokens após sete dias](https://developers.google.com/identity/protocols/oauth2). `gmail.metadata` é um [escopo restrito](https://developers.google.com/workspace/gmail/api/auth/scopes); distribuição pública exige um processo separado de verificação e preparação. Outros provedores e a configuração para distribuição pública ficam fora desta primeira versão. A conexão Gmail exige atualmente armazenamento seguro do Windows e Microsoft Edge.

## Plano de fundo (Imagens e Vídeos)

Ative o [plano de fundo que reage ao áudio](audio-background.md) nesta categoria para mostrar barras reais de frequência sobre o fundo atual, com controles de cor e intensidade visual.

Você pode definir uma imagem ou vídeo em loop personalizado a partir do seu dispositivo pelo painel **Personalizar nova guia** (`⚙️`).
- **Escolher imagem ou vídeo**: Abre o seletor de arquivos do sistema para escolher uma imagem (`.png`, `.jpg`, `.jpeg`, `.webp`, `.gif`, `.bmp`, `.avif`) ou vídeo (`.mp4`, `.webm`, `.ogg`).
- **Reprodução de vídeo**: Vídeos são reproduzidos automaticamente em loop contínuo, sem som (*muted*) e ajustados para cobrir a tela (`object-fit: cover`) sob a busca e os widgets. Há suporte para arquivos de até 1 GB.
- **Escala e Otimização de imagens**: Imagens de alta resolução são redimensionadas e otimizadas localmente via HTML Canvas para manter a fluidez e reduzir o uso de memória.
- **Escurecimento do fundo**: Um controle deslizante ajusta a camada escura na prévia e na nova aba (0% a 90%, padrão de 40%).
- **Efeito translúcido (Glassmorphism)**: Com uma mídia de fundo ativa, os cartões de busca e widgets adotam transparência com desfoque de fundo (*backdrop blur*).
- **Sincronização entre guias e persistência**: A mídia escolhida fica salva localmente no armazenamento do dispositivo (Blobs no IndexedDB e preferências locais) e sincroniza entre todas as novas guias abertas em tempo real, sem vazar para backups.
- **Remover**: Excluir a mídia limpa as URLs de objetos e restaura imediatamente a cor sólida padrão.
- **Enquadramento**: A prévia tem as mesmas proporções da nova aba e inclui uma grade de terços. Role sobre ela para ajustar o zoom de 25% a 300%. Em 100%, a mídia preenche o fundo. Arraste para posicionar a mídia ou ajustar o recorte. Mídias menores podem encostar nas bordas e nos cantos da moldura. Passe o mouse sobre o ícone **?** ou dê foco a ele para ver as dicas de mouse e teclado.
- **Salvamento do enquadramento**: Os ajustes aparecem na nova aba enquanto você edita. O zoom preserva a posição escolhida e os dois ajustes são salvos automaticamente e sincronizados entre novas abas. Escolher outra imagem ou vídeo restaura a posição central e o zoom de 100%.
- **Encaixe no centro**: Segure Shift enquanto arrasta. Uma guia aparece quando a mídia encaixa no centro horizontal ou vertical. Solte o mouse com Shift pressionado para salvar a posição encaixada.

## Organização da página

**Organizar tela**, na barra de baixo do painel de personalização, tem **Mover itens** e **Restaurar padrão**. **Mover itens** fecha o painel e entra no modo de edição: cada item visível ganha uma alça tracejada, uma barra oferece **Restaurar padrão**, **Cancelar** (também `Esc`) e **Concluir**, e a página em si fica inerte, então nada abre nem toca sem querer.

- **Itens**: a busca (com as sugestões), os cartões de atalho, o relógio grande (acima da busca e embaixo guardam cada um a própria posição), o cartão do relógio, Clima, Spotify, YouTube, Discord, Timer e alarme, Uso do PC, Gmail e Calendário. Só o que está na tela pode ser movido; um item desligado guarda a posição para quando voltar.
- **O arrasto** é livre. Segurar **Shift** encaixa o item no centro horizontal ou vertical da janela, ou alinha suas bordas e seu centro com os dos outros itens, com linhas-guia. Os itens podem se sobrepor.
- **Remover**: todo item tem um **X** no canto superior direito (ou aperte `Delete` na alça em foco). Ele desliga o item pelo próprio interruptor em *Personalizar nova guia* (nos atalhos, *Desligado*; na busca, **Mostrar barra de pesquisa** em *Atalhos*, guardado por dispositivo em `spark_search_enabled`), então fica salvo onde esse interruptor sempre salva. **Cancelar** religa o que foi removido nessa edição; **Concluir** mantém desligado. Para religar, use as configurações do item.
- **Teclado**: `Tab` escolhe o item e as setas o movem 10 px (`Alt` + setas, 1 px).
- **Armazenamento**: `localStorage` (`spark_layout_positions`), por dispositivo e sincronizado entre as novas guias abertas. Cada item guarda o centro horizontal e o topo como frações da janela, então acompanha o tamanho dela e continua dentro. Em janelas com até 720 px de largura vale o layout empilhado normal, sem apagar as posições salvas, e a movimentação fica desativada.
- Os itens mantêm o lugar no layout normal e são apenas deslocados com a propriedade CSS `translate` (`public/new-tab/arrange.js`), então mover um não mexe nos outros. Uma falha ali é registrada no log e deixa os itens nos lugares padrão.

## Relógio

O widget de relógio personalizável oferece exibição de horário local e offline na nova guia:
- **Habilitado por Padrão**: Inicia ativo e centralizado na parte inferior da página, abaixo dos atalhos recentes.
- **Estilos**: **Digital** (padrão) ou **Medalhão (24 h)**, um mostrador analógico com ponteiros de hora, minuto e, opcionalmente, segundo, e um arco claro entre os ponteiros de hora e minuto. O anel dentado de fora leva quatro medalhões (dia, entardecer, noite, amanhecer) e dá uma volta a cada 24 horas: o medalhão do dia fica no topo às 12:00, o do entardecer às 18:00, o da noite às 00:00 e o do amanhecer às 06:00. O medalhão do período atual (o mais próximo do topo) fica aceso e os outros apagados, e todos continuam em pé. **Mostrar hora digital** inclui ou remove a hora escrita abaixo do mostrador. A arte é um SVG próprio desenhado por `public/new-tab/clock-dial.js`; se não puder ser desenhado, a hora digital é exibida e o erro é registrado no log.
- **Tela de Opções**: Uma prévia ao vivo e os blocos **Estilo**, **Texto**, **Posição** e **Exibir**. Só aparecem as opções que valem (a fonte e o formato somem no medalhão sem hora digital). No painel centralizado, quando a janela deixa espaço à direita do painel, a prévia vai para uma coluna flutuante ali (`clock-preview-side.js`): ela desliza de baixo do painel quando a página Relógio abre com o relógio ligado, e volta para baixo dele quando você sai da página ou desliga o relógio. O painel fica onde está. No painel de canto, ou quando não há espaço ao lado do painel, a prévia fica acima das opções.
- **Opções de Posição**: Selecionáveis pela categoria Relógio nas configurações:
  - **Parte de baixo (centralizado)** (padrão): Exibição ampla posicionada abaixo dos atalhos recentes.
  - **Acima da busca**: Estilo dashboard com hora em destaque acima do formulário de busca.
  - **Cartão de widget**: Cartão retangular na grade superior de widgets ao lado de Clima e Gmail.
- **Seleção de Fonte**: Escolha entre **Padrão do sistema**, **Digital (Monoespaçada)**, **Clássica (Serifada)**, **Moderna arredondada** e **Elegante display**. Todas as fontes utilizam números tabulares (`font-variant-numeric: tabular-nums`) para evitar oscilações na largura dos dígitos.
- **Opções de Formato**: Alternância entre formato 24 horas (`14:30`) e 12 horas (`2:30 PM`).
- **Segundos e Data**: Opções para exibir segundos em tempo real e data por extenso localizada (ex: `quinta-feira, 5 de novembro`).
- **Saudação Dinâmica**: Saudação opcional baseada na hora do dia (*Bom dia*, *Boa tarde*, *Boa noite*).
- **Eficiência**: As atualizações se alinham à virada do próximo minuto quando os segundos estão desativados, eliminando temporizadores desnecessários e poupando bateria. Sincroniza em tempo real entre guias abertas por eventos de armazenamento local.

### Plano de fundo por horário

No fim das opções do Relógio, **Plano de fundo por horário** (desligado por padrão e independente de **Mostrar relógio**) troca o fundo da nova guia em quatro períodos: **Amanhecer** (05:00), **Dia** (08:00), **Entardecer** (17:00) e **Noite** (19:00). Todos os horários de início podem ser alterados; vale o período que começou por último, inclusive passando pela meia-noite.

- Cada período aceita **Manter o fundo atual**, um dos visuais animados (padrões: Gotas, Mar, Pôr do sol e Galáxia), um preset salvo no [editor de plano de fundo](wallpaper-editor.md) ou **Minha foto ou vídeo** (até 1 GB).
- O horário nunca altera o fundo escolhido em outros lugares; apenas passa por cima dele. Desligar, um período sem arquivo, um preset apagado ou um arquivo que não possa ser exibido trazem o fundo do usuário de volta.
- Fotos e vídeos usam o escurecimento comum e ficam centralizados preenchendo a janela, sem zoom ou enquadramento próprios. A troca é imediata, sem transição.
- A configuração fica em `localStorage` (`spark_background_schedule`). Os arquivos ficam neste computador, no mesmo armazenamento IndexedDB da mídia de fundo (vídeos em OPFS), um por período, e não entram em backups.
- A página confere de novo no próximo horário de início, pelo menos uma vez por minuto (temporizadores atrasam enquanto o computador dorme) e quando a guia volta a ficar visível. Código: `public/new-tab/background-schedule.js`.

## Calendário

O widget de calendário local e offline oferece uma grade mensal com lembretes por dia diretamente na nova guia:
- **Navegação mensal**: Alterne entre meses pelos botões de anterior/próximo ou volte instantaneamente para a data atual com **Hoje**.
- **Lembretes por dia e resumo de hoje**: A parte inferior do cartão exibe a data de hoje e os lembretes do dia. Clique em qualquer data do calendário para abrir a janela de lembretes e adicionar, marcar como concluído ou excluir itens. Dias com lembretes exibem um ponto indicador na cor de destaque.
- **Personalização**: Escolha a **Posição** (coluna **Direita** ou **Esquerda**), o início da semana (**Domingo** ou **Segunda**), exiba o **Número da semana** (ISO) e ative ou desative o destaque de **Fins de semana**.
- **Persistência local e sincronização**: Preferências e lembretes ficam salvos por dispositivo em `localStorage`, sincronizam em tempo real entre novas guias abertas e atualizam automaticamente à meia-noite.

## Timer, cronômetro e alarme

O widget offline **Timer e alarme** reúne três ferramentas em abas dentro de um único cartão na nova guia:
- **Timer**: Contagem regressiva com barra de progresso, atalhos rápidos (`1m`, `5m`, `10m`, `15m`, `25m`), entrada personalizada de horas/minutos/segundos, Iniciar/Pausar e Reiniciar. Mantém o tempo preciso entre guias usando marcação de horário.
- **Cronômetro**: Contagem de alta precisão (`MM:SS.cc`) com Iniciar/Pausar, registro de **Voltas** (parcial e total) e Reiniciar.
- **Alarme**: Adicione alarmes locais com horário e rótulo opcional, ative/desative ou exclua. Alarmes disparados e timers concluídos exibem um banner de alerta no cartão e tocam um sinal sonoro suave via Web Audio quando **Tocar som de alerta** está ativado.
- **Personalização**: Escolha a posição na coluna **Esquerda** ou **Direita** e ative ou desative o som de alerta. Estado e preferências sincronizam entre novas guias abertas via `localStorage`.

## Uso do PC

O widget **Uso do PC** mostra o quanto o computador inteiro está sendo usado. Ele vem desligado; ligue em **Personalizar nova guia → Uso do PC** e escolha a coluna **Esquerda** ou **Direita**.
- **Processador** e **Placa de vídeo** são barras com a porcentagem. Embaixo da barra da placa de vídeo aparece a memória dela em uso e o total. Quando a placa de vídeo não pode ser lida, a barra mostra "—" e avisa.
- **Memória** é um anel com a parte em uso no meio e a quantidade usada e o total embaixo.
- **Disco** (leitura e gravação) e **Rede** (download e upload) são pequenos gráficos do último minuto, com a velocidade atual de cada linha. O gráfico do disco mostra também o espaço livre da unidade do sistema.

A página pede uma nova leitura a cada 2 segundos, a cada 5 segundos no nível **Ultra desempenho**, e só enquanto a guia está visível e o widget ligado. Uma pergunta é respondida antes de a próxima ser enviada. Os gráficos recomeçam quando a guia volta a aparecer. Duas guias pedindo ao mesmo tempo dividem a mesma leitura.

Os números vêm do Spark pela ponte autenticada dos widgets (`system_usage_read`, que não leva dados); nada é enviado para lugar nenhum. Código: `src-tauri/src/system_usage/` e `public/new-tab/system-usage.js`.
- **Windows**: contadores de desempenho (processador, motores e memória da placa de vídeo, disco e rede), adicionados pelos nomes em inglês para funcionar no Windows em qualquer idioma; o nome e a memória total da placa de vídeo vêm do DXGI.
- **Linux**: `/proc/stat`, `/proc/meminfo`, `/proc/diskstats`, `/proc/net/dev` e o espaço livre de `/`. Placas AMD são lidas em `/sys/class/drm`, placas NVIDIA pelo `nvidia-smi` (com limite de 1 segundo, tentado de novo após 60 segundos quando não existe). Outras placas aparecem como indisponíveis.
- Uma parte que não pode ser lida é escrita uma vez no log de erros como Aviso, não a cada leitura.

## Dados e validação

Uma migração SQLite idempotente armazena somente preferências dos widgets e a cidade escolhida manualmente. Backups excluem essas configurações, configuração OAuth, coordenadas, credenciais e e-mails. O documento local mantém `connect-src 'none'`: o Rust faz as consultas remotas e envia dados seguros de apresentação pela ponte autenticada existente. Respostas antigas não restauram widgets desativados nem e-mails desconectados. Abrir configurações cancela prévias de arraste de guias sem ocultar ou recarregar páginas.

Execute `npm run validate` e os cenários isolados `new-tab`, `keyboard`, `split-tab-groups`, `workspace-switcher` e `backup`. Os testes usam fixtures geradas de clima/Gmail/OAuth em loopback com contas artificiais, sem autorização real nem acesso ao cofre de credenciais do usuário. Consentimento real de localização no Windows e autorização com uma conta de teste Google fornecida pelo responsável continuam como verificações manuais. Consulte [testes nativos](../contributing/native-tests.md).
